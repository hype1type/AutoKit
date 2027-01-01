/**
 * 原理图画板视口：缩放 / 平移 / 适应窗口与滚轮缩放。
 * 只管理视图变换，不碰节点坐标与版面。
 */
import { computed, onBeforeUnmount, ref } from 'vue'

import type { BoardPoint } from '../ui/schematicBoardLayout'
import { clampWheelBurst, wheelZoomFactor } from '../ui/wheelZoom'

interface UseBoardViewportOptions {
  stage: () => HTMLElement | null
  bounds: () => { width: number; height: number }
  isNetTable: () => boolean
  exporting: () => boolean
  onPanMoved: () => void
}

export function useBoardViewport(opts: UseBoardViewportOptions) {
  const zoom = ref(1)
  const pan = ref<BoardPoint>({ x: 0, y: 0 })
  const panning = ref(false)
  const stageSize = ref({ w: 960, h: 640 })

  const viewportTransform = computed(() => {
    if (opts.exporting()) return 'translate(0 0) scale(1)'
    return `translate(${pan.value.x} ${pan.value.y}) scale(${zoom.value})`
  })

  function measureStage(): void {
    const stage = opts.stage()
    if (!stage) return
    // 用真实小数尺寸（如 1013.51×604.44）而不是 clientWidth 的四舍五入整数：
    // viewBox 与 CSS 像素 1:1 后，缩放锚点不再每步带零点几像素的偏差。
    const rect = stage.getBoundingClientRect()
    const w = rect.width || stage.clientWidth || 960
    const h = rect.height || stage.clientHeight || 640
    if (Math.abs(w - stageSize.value.w) > 0.01 || Math.abs(h - stageSize.value.h) > 0.01) {
      stageSize.value = { w, h }
    }
  }

  /** 按钮 / 适应窗口的倍率统一保留 3 位小数（0.1%），仍按同一倍率算平移，避免跳档和漂移。 */
  const roundZoom = (z: number): number => Math.round(z * 1000) / 1000
  const roundPan = (p: BoardPoint): BoardPoint => ({
    x: Math.round(p.x * 100) / 100,
    y: Math.round(p.y * 100) / 100
  })

  function fitView(): void {
    measureStage()
    const { w, h } = stageSize.value
    const box = opts.bounds()
    if (!box || !Number.isFinite(box.width) || !Number.isFinite(box.height)) return
    if (opts.isNetTable()) {
      // 网络轨道图按「适应宽度 + 顶部对齐」显示：字号保持可读，纵向靠拖动平移查看后续网络。
      const z = roundZoom(Math.min(1, Math.max(0.35, (w - 28) / box.width)))
      zoom.value = z
      pan.value = roundPan({ x: (w - box.width * z) / 2, y: 14 })
      return
    }
    const z = roundZoom(Math.min(1, Math.max(0.22, Math.min((w - 28) / box.width, (h - 28) / box.height))))
    zoom.value = z
    pan.value = roundPan({
      x: (w - box.width * z) / 2,
      y: (h - box.height * z) / 2
    })
  }

  function zoomBy(factor: number): void {
    measureStage()
    const { w, h } = stageSize.value
    // 先取整再算平移：平移用的倍率和最终写入的倍率必须是同一个数，
    // 否则每次点 +/- 都会残留不到 1% 的坐标误差，连续缩放时画面会左右「波动」。
    const nextZoom = roundZoom(Math.min(2.6, Math.max(0.2, zoom.value * factor)))
    if (nextZoom === zoom.value) return
    const cx = w / 2
    const cy = h / 2
    pan.value = roundPan({
      x: cx - ((cx - pan.value.x) / zoom.value) * nextZoom,
      y: cy - ((cy - pan.value.y) / zoom.value) * nextZoom
    })
    zoom.value = nextZoom
  }

  /** 以 stage 内坐标 (px, py) 为锚点缩放到 nextZoom：锚点下的图上内容保持不动。 */
  function zoomAtPoint(nextZoom: number, px: number, py: number): void {
    const clamped = roundZoom(Math.min(2.6, Math.max(0.2, nextZoom)))
    const worldX = (px - pan.value.x) / zoom.value
    const worldY = (py - pan.value.y) / zoom.value
    pan.value = roundPan({ x: px - worldX * clamped, y: py - worldY * clamped })
    zoom.value = clamped
  }

  /** 直接写入视口（双指缩放手势用，不再按两位小数取整，避免小倍率下一格一格跳）。 */
  function setViewport(nextZoom: number, nextPan: BoardPoint): void {
    zoom.value = Math.min(2.6, Math.max(0.2, nextZoom))
    pan.value = { x: nextPan.x, y: nextPan.y }
  }

  /** 双指平移：按屏幕像素平移视图。 */
  function panBy(dx: number, dy: number): void {
    pan.value = { x: pan.value.x + dx, y: pan.value.y + dy }
  }

  const requestFrame = (cb: FrameRequestCallback): number => {
    if (typeof requestAnimationFrame === 'function') return requestAnimationFrame(cb)
    return window.setTimeout(() => cb(Date.now()), 16)
  }
  const cancelFrame = (id: number): void => {
    if (typeof cancelAnimationFrame === 'function') cancelAnimationFrame(id)
    else window.clearTimeout(id)
  }

  // 滚轮 / 触控板会在一帧内连发多个事件：按 deltaY 做连续指数缩放，并合并到下一帧。
  // 旧实现每个事件固定 ±10%，触控板的细碎增量会被当成大步长来回跳。
  let wheelRaf = 0
  let wheelPending: { factor: number; px: number; py: number } | null = null
  function flushWheel(): void {
    wheelRaf = 0
    const pending = wheelPending
    wheelPending = null
    if (!pending) return
    zoomAtPoint(zoom.value * clampWheelBurst(pending.factor), pending.px, pending.py)
  }
  function onWheel(event: WheelEvent): void {
    const stage = opts.stage()
    if (!stage) return
    const factor = wheelZoomFactor(event.deltaY, event.deltaMode)
    if (!Number.isFinite(factor) || factor === 1) return
    const rect = stage.getBoundingClientRect()
    const px = event.clientX - rect.left
    const py = event.clientY - rect.top
    if (wheelPending) {
      wheelPending.factor *= factor
      wheelPending.px = px
      wheelPending.py = py
    } else {
      wheelPending = { factor, px, py }
    }
    if (!wheelRaf) wheelRaf = requestFrame(flushWheel)
  }

  let panState: { startX: number; startY: number; origX: number; origY: number; moved: boolean } | null = null
  let panRaf = 0
  let panPending: BoardPoint | null = null
  function flushPan(): void {
    panRaf = 0
    if (panPending && panState) pan.value = panPending
    panPending = null
  }
  function startPan(event: PointerEvent): void {
    if (event.button !== 0 && event.button !== 1) return
    if (event.button === 1) event.preventDefault()
    panning.value = true
    panState = { startX: event.clientX, startY: event.clientY, origX: pan.value.x, origY: pan.value.y, moved: false }
    window.addEventListener('pointermove', onPanMove)
    window.addEventListener('pointerup', onPanEnd)
    window.addEventListener('pointercancel', onPanEnd)
  }
  function onPanMove(event: PointerEvent): void {
    if (!panState) return
    const dx = event.clientX - panState.startX
    const dy = event.clientY - panState.startY
    if (Math.abs(dx) + Math.abs(dy) > 3) panState.moved = true
    panPending = { x: panState.origX + dx, y: panState.origY + dy }
    if (!panRaf) panRaf = requestFrame(flushPan)
  }
  function onPanEnd(): void {
    if (panRaf) {
      cancelFrame(panRaf)
      panRaf = 0
      if (panPending && panState) pan.value = panPending
      panPending = null
    }
    if (panState?.moved) opts.onPanMoved()
    panState = null
    panning.value = false
    window.removeEventListener('pointermove', onPanMove)
    window.removeEventListener('pointerup', onPanEnd)
    window.removeEventListener('pointercancel', onPanEnd)
  }

  onBeforeUnmount(() => {
    onPanEnd()
    if (wheelRaf) {
      cancelFrame(wheelRaf)
      wheelRaf = 0
      wheelPending = null
    }
  })

  return {
    zoom,
    pan,
    panning,
    stageSize,
    viewportTransform,
    measureStage,
    fitView,
    zoomBy,
    zoomAtPoint,
    setViewport,
    panBy,
    onWheel,
    startPan,
    cancelPan: onPanEnd
  }
}