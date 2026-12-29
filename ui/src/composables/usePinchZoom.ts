/**
 * 画布的双指缩放 + 双指平移。
 *
 * 触摸屏没有滚轮，`@wheel` 不会触发。这里在目标元素上监听触摸指针：
 * 两根手指落下即进入捏合 —— 以两指中点为锚点缩放，同时跟随中点位移平移。
 *
 * 约定：
 * - 只在 `pointerType === 'touch'` 时工作，鼠标 / 触控笔保持原样；
 * - 第二根手指落下时回调 `onPinchStart`，调用方应在那里取消单指拖动 / 平移，
 *   否则单指手势会继续跑（拖节点、拉选框）；
 * - 指针监听挂在 `window` 上：手指滑出画布照样能收到 move / up。
 *
 * 安卓端「丝滑」的三个关键：
 * 1. pointermove 只记录最新两指位置，真正写视图用 requestAnimationFrame 合并到每帧一次；
 * 2. 缩放不再按两位小数取整（0.2 → 0.21 在 20% 时是 5% 的跳变）；
 * 3. 缩到最小 / 最大倍率时把捏合基准重置到当前手指间距 —— 否则手指继续捏到底后
 *    反向必须先「退回」之前多捏的那一段才会动，表现为缩到最小后再放大卡住然后猛地跳一下；
 * 4. 提供 `getPan` + `setViewport` + `previewEl` 时，手势期间直接改 DOM 的 transform，
 *    不触发整棵 Vue 画板重渲染，松手才把最终视口同步回响应式状态。
 */
import { onBeforeUnmount, watch } from 'vue'

import { pinchMetrics } from '../ui/pinch'

interface ViewPoint {
  x: number
  y: number
}

export interface PinchZoomOptions {
  /** 承载手势的元素（画布 / stage；SVG 根元素也行）。 */
  target: () => Element | null
  enabled?: () => boolean
  /** 当前缩放值（每次手势开始时读一次）。 */
  getZoom: () => number
  minZoom?: number
  maxZoom?: number
  /** 把缩放设为 nextZoom，并让元素内坐标 (px, py) 处的内容保持不动。 */
  zoomAtPoint: (nextZoom: number, px: number, py: number) => void
  /** 双指同向平移的屏幕像素增量。 */
  panBy: (dx: number, dy: number) => void
  /** 第二根手指落下、准备进入捏合时调用（取消单指手势）。 */
  onPinchStart?: () => void
  /** 捏合结束（抬起任一指 / pointercancel / 组件卸载）时调用，用于恢复手势期间的临时 UI 状态。 */
  onPinchEnd?: () => void
  /** 可选：当前平移。与 `setViewport` 一起启用「手势中直接写 DOM」的高性能路径。 */
  getPan?: () => ViewPoint
  /** 可选：直接把最终视口写回状态（不做坐标换算，手势结束时调用一次）。 */
  setViewport?: (zoom: number, pan: ViewPoint) => void
  /** 可选：手势期间直接写 transform 的元素（如画板的 `.viewport` <g>），绕开 Vue 重渲染。 */
  previewEl?: () => Element | null
  /** `true` 时手势帧写元素 CSS `transform`（配合 GPU 合成层，避免整棵 SVG 逐帧重绘）；默认写 SVG transform 属性。 */
  previewStyle?: boolean
}

interface TrackedPointer {
  x: number
  y: number
}

interface PinchSession {
  /** 建立基准时的缩放与两指间距（触到上下限时会重置）。 */
  startZoom: number
  startDist: number
  /** 基准锚点在画布世界坐标中的位置（固定点，跟着两指中点走）。 */
  worldX: number
  worldY: number
  rectLeft: number
  rectTop: number
  /** 最近一次两指中点与间距。 */
  midX: number
  midY: number
  dist: number
  /** 兼容旧调用方：上次已经应用的中点（用于 panBy 增量）。 */
  lastMidX: number
  lastMidY: number
  anchored: boolean
  raf: number
  result: { zoom: number; pan: ViewPoint } | null
}

function writePreviewTransform(el: Element, zoom: number, pan: ViewPoint, useStyle = false): void {
  const text = `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`
  if (useStyle) {
    ;(el as HTMLElement).style.transform = text
    return
  }
  const svgText = `translate(${pan.x} ${pan.y}) scale(${zoom})`
  if (el.namespaceURI === 'http://www.w3.org/2000/svg') el.setAttribute('transform', svgText)
  else (el as HTMLElement).style.transform = svgText
}

export function usePinchZoom(options: PinchZoomOptions): void {
  const minZoom = options.minZoom ?? 0.2
  const maxZoom = options.maxZoom ?? 2.6

  const pointers = new Map<number, TrackedPointer>()
  let pinch: PinchSession | null = null
  let attached: Element | null = null

  const requestFrame = (cb: FrameRequestCallback): number => {
    if (typeof requestAnimationFrame === 'function') return requestAnimationFrame(cb)
    return window.setTimeout(() => cb(Date.now()), 16)
  }
  const cancelFrame = (id: number): void => {
    if (typeof cancelAnimationFrame === 'function') cancelAnimationFrame(id)
    else window.clearTimeout(id)
  }

  function reset(): void {
    const wasPinching = pinch !== null
    if (pinch && pinch.raf) cancelFrame(pinch.raf)
    pointers.clear()
    pinch = null
    if (wasPinching) options.onPinchEnd?.()
  }

  function beginPinch(): void {
    const [a, b] = [...pointers.values()]
    if (!a || !b) return
    const target = attached
    if (!target) return
    options.onPinchStart?.()
    const m = pinchMetrics(a.x, a.y, b.x, b.y)
    const rect = target.getBoundingClientRect()
    const zoom0 = options.getZoom()
    const pan0 = options.getPan?.() ?? { x: 0, y: 0 }
    const safeZoom = Math.abs(zoom0) < 1e-6 ? 1 : zoom0
    const anchored = typeof options.getPan === 'function' && typeof options.setViewport === 'function'
    pinch = {
      startZoom: zoom0,
      startDist: Math.max(m.dist, 0.001),
      worldX: (m.midX - rect.left - pan0.x) / safeZoom,
      worldY: (m.midY - rect.top - pan0.y) / safeZoom,
      rectLeft: rect.left,
      rectTop: rect.top,
      midX: m.midX,
      midY: m.midY,
      dist: Math.max(m.dist, 0.001),
      lastMidX: m.midX,
      lastMidY: m.midY,
      anchored,
      raf: 0,
      result: null
    }
  }

  function applyFrame(p: PinchSession): void {
    const target = attached
    if (!target) return
    if (p.dist <= 0.001 || p.startDist <= 0.001) return
    const raw = p.startZoom * (p.dist / p.startDist)
    if (!Number.isFinite(raw) || raw <= 0) return

    if (p.anchored && options.setViewport) {
      let nextZoom = raw
      let clamped = false
      if (nextZoom <= minZoom) {
        nextZoom = minZoom
        clamped = true
      } else if (nextZoom >= maxZoom) {
        nextZoom = maxZoom
        clamped = true
      }
      // 触到上下限就重置基准：手指继续捏过头后反向时立刻有响应，不用先退回死区。
      if (clamped) {
        p.startZoom = nextZoom
        p.startDist = p.dist
      }
      const pan = {
        x: p.midX - p.rectLeft - p.worldX * nextZoom,
        y: p.midY - p.rectTop - p.worldY * nextZoom
      }
      p.result = { zoom: nextZoom, pan }
      const el = options.previewEl?.() ?? null
      if (el) writePreviewTransform(el, nextZoom, pan, options.previewStyle === true)
      else options.setViewport(nextZoom, pan)
      return
    }

    // 兼容旧调用方：没有 getPan / setViewport 时按增量走原来的两条回调。
    // 先把两指中点的位移补上，再以新中点为中心缩放：上一帧中点下的内容先被平移到
    // 当前中点，再被 zoomAtPoint 原地留住。反过来先缩放再平移会把中点位移按旧比例
    // 漏掉一部分（放大时画面会往一根手指那边偏）。
    const rect = target.getBoundingClientRect()
    let nextZoom = Math.min(maxZoom, Math.max(minZoom, raw))
    if (raw <= minZoom || raw >= maxZoom) {
      p.startZoom = nextZoom
      p.startDist = p.dist
    }
    const dx = p.midX - p.lastMidX
    const dy = p.midY - p.lastMidY
    if (dx !== 0 || dy !== 0) {
      options.panBy(dx, dy)
      p.lastMidX = p.midX
      p.lastMidY = p.midY
    }
    options.zoomAtPoint(nextZoom, p.midX - rect.left, p.midY - rect.top)
  }

  function flushFrame(): void {
    const p = pinch
    if (!p) return
    p.raf = 0
    applyFrame(p)
  }

  function scheduleFrame(): void {
    const p = pinch
    if (!p || p.raf) return
    p.raf = requestFrame(flushFrame)
  }

  function finishPinch(): void {
    const p = pinch
    if (!p) return
    if (p.raf) {
      cancelFrame(p.raf)
      p.raf = 0
    }
    // 把最后一帧落到 DOM，再把最终视口同步回响应式状态（工具栏 / 标尺 / 小地图一次更新）
    applyFrame(p)
    if (p.result && p.anchored && options.setViewport) {
      options.setViewport(p.result.zoom, p.result.pan)
    }
    pinch = null
    options.onPinchEnd?.()
  }

  function onPointerDown(event: PointerEvent): void {
    if (options.enabled && !options.enabled()) return
    if (event.pointerType !== 'touch') return
    // 监听挂在 window 捕获阶段：画板内部常有节点 / 背景各自的 pointerdown（拖动、框选、点选），
    // 任何一层 stopPropagation 都不该让双指捏合失效；只接受从目标区域里起手的触摸。
    const target = attached
    const node = event.target as Node | null
    if (!target || !node || !target.contains(node)) return
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
    if (pointers.size === 2) {
      // 第二根手指落下就截住本次事件：先取消第一根手指已启动的单指平移 / 拖节点 / 框选，
      // 也不让画板把新落下的手指当成新的单指拖动重新启动。
      event.stopPropagation()
      beginPinch()
    }
  }

  function onPointerMove(event: PointerEvent): void {
    const tracked = pointers.get(event.pointerId)
    if (!tracked) return
    tracked.x = event.clientX
    tracked.y = event.clientY
    if (!pinch || pointers.size !== 2) return
    const [a, b] = [...pointers.values()]
    if (!a || !b) return
    const m = pinchMetrics(a.x, a.y, b.x, b.y)
    pinch.midX = m.midX
    pinch.midY = m.midY
    pinch.dist = Math.max(m.dist, 0.001)
    scheduleFrame()
  }

  function onPointerEnd(event: PointerEvent): void {
    const tracked = pointers.get(event.pointerId)
    if (!tracked) return
    if (pinch && pointers.size === 2) {
      tracked.x = event.clientX
      tracked.y = event.clientY
      const [a, b] = [...pointers.values()]
      if (a && b) {
        const m = pinchMetrics(a.x, a.y, b.x, b.y)
        pinch.midX = m.midX
        pinch.midY = m.midY
        pinch.dist = Math.max(m.dist, 0.001)
      }
      finishPinch()
    }
    pointers.delete(event.pointerId)
    // 从两指变一指（或全抬起）：结束捏合，避免剩下那根手指继续按旧基准缩放
    if (pointers.size < 2 && pinch) finishPinch()
  }

  function detach(): void {
    attached = null
    reset()
  }

  function attach(el: Element | null): void {
    if (attached === el) return
    detach()
    attached = el
  }

  watch(
    () => options.target(),
    (el) => attach(el),
    { immediate: true, flush: 'post' }
  )

  document.addEventListener('pointerdown', onPointerDown, true)
  window.addEventListener('pointermove', onPointerMove)
  window.addEventListener('pointerup', onPointerEnd)
  window.addEventListener('pointercancel', onPointerEnd)

  onBeforeUnmount(() => {
    detach()
    document.removeEventListener('pointerdown', onPointerDown, true)
    window.removeEventListener('pointermove', onPointerMove)
    window.removeEventListener('pointerup', onPointerEnd)
    window.removeEventListener('pointercancel', onPointerEnd)
  })
}