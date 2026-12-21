/**
 * 原理图画板框选：Shift+拖空白或开启框选模式后拖出选框。
 * 只负责选框与命中结果，选中状态的权威仍在调用方。
 *
 * 选框是画布上方的屏幕坐标 HTML 浮层，拖动时直接写 DOM 样式，
 * 不触发布局 / 节点重算，保证选框始终贴着鼠标。
 */
import { onBeforeUnmount, ref } from 'vue'

interface MarqueeNode {
  key: string
  width: number
  height: number
}
import type { BoardPoint, BoardPositions } from '../ui/schematicBoardLayout'
import { nodesInMarquee, type BoardBox, type BoardRect } from '../ui/boardArrange'

interface UseBoardMarqueeOptions {
  stage: () => HTMLElement | null
  marqueeBox: () => HTMLElement | null
  zoom: () => number
  pan: () => BoardPoint
  nodes: () => MarqueeNode[]
  positions: () => BoardPositions
  selectedKeys: () => string[]
  setSelection: (keys: string[], primary?: string) => void
  onBlankGesture: () => void
}

interface MarqueeState {
  startWorldX: number
  startWorldY: number
  startLocalX: number
  startLocalY: number
  stageLeft: number
  stageTop: number
  /** 页面字号通过 CSS zoom 缩放内容区时，clientX/Y 与画布本地坐标之间差一个缩放比。 */
  scaleX: number
  scaleY: number
  borderLeft: number
  borderTop: number
  zoom: number
  panX: number
  panY: number
  additive: boolean
  moved: boolean
  box: BoardBox | null
}

interface LocalPoint {
  x: number
  y: number
}

function localPoint(event: PointerEvent, state: MarqueeState): LocalPoint {
  return {
    x: (event.clientX - state.stageLeft) / state.scaleX - state.borderLeft,
    y: (event.clientY - state.stageTop) / state.scaleY - state.borderTop
  }
}

function worldPoint(point: LocalPoint, state: MarqueeState): BoardPoint {
  return {
    x: (point.x - state.panX) / state.zoom,
    y: (point.y - state.panY) / state.zoom
  }
}

function syncBoxDom(el: HTMLElement | null, start: LocalPoint, current: LocalPoint): void {
  if (!el) return
  const left = Math.min(start.x, current.x)
  const top = Math.min(start.y, current.y)
  el.style.left = `${left}px`
  el.style.top = `${top}px`
  el.style.width = `${Math.abs(current.x - start.x)}px`
  el.style.height = `${Math.abs(current.y - start.y)}px`
}

export function useBoardMarquee(opts: UseBoardMarqueeOptions) {
  const marqueeMode = ref(false)
  let marqueeState: MarqueeState | null = null

  function applyMove(event: PointerEvent): void {
    const state = marqueeState
    if (!state) return
    const local = localPoint(event, state)
    const world = worldPoint(local, state)
    if (Math.abs(local.x - state.startLocalX) + Math.abs(local.y - state.startLocalY) > 3) {
      state.moved = true
    }
    const nextBox = { x1: state.startWorldX, y1: state.startWorldY, x2: world.x, y2: world.y }
    state.box = nextBox
    syncBoxDom(opts.marqueeBox(), { x: state.startLocalX, y: state.startLocalY }, local)
  }

  function stopListeners(): void {
    window.removeEventListener('pointermove', applyMove)
    window.removeEventListener('pointerup', onEnd)
    window.removeEventListener('pointercancel', onEnd)
  }

  function hideBox(): void {
    const el = opts.marqueeBox()
    if (el) el.style.display = 'none'
  }

  function onEnd(event: PointerEvent): void {
    const state = marqueeState
    if (!state) return
    if (event.type === 'pointerup') applyMove(event)
    const box = state.box
    marqueeState = null
    hideBox()
    stopListeners()
    if (!state.moved || !box) return
    opts.onBlankGesture()
    const rects: BoardRect[] = []
    const positions = opts.positions()
    for (const node of opts.nodes()) {
      const pos = positions[node.key]
      if (!pos) continue
      rects.push({ key: node.key, x: pos.x, y: pos.y, width: node.width, height: node.height })
    }
    const hits = nodesInMarquee(rects, box)
    const next = state.additive ? [...new Set([...opts.selectedKeys(), ...hits])] : hits
    opts.setSelection(next, hits[hits.length - 1])
  }

  function start(event: PointerEvent): void {
    if (event.button !== 0) return
    const stage = opts.stage()
    if (!stage) return
    event.preventDefault()
    // 拖动期间不会缩放 / 平移，开始时缓存几何，pointermove 里不再触发 getBoundingClientRect。
    const rect = stage.getBoundingClientRect()
    const scaleX = stage.offsetWidth > 0 ? rect.width / stage.offsetWidth : 1
    const scaleY = stage.offsetHeight > 0 ? rect.height / stage.offsetHeight : 1
    const zoom = opts.zoom()
    const pan = opts.pan()
    const borderLeft = stage.clientLeft
    const borderTop = stage.clientTop
    const startLocalX = (event.clientX - rect.left) / scaleX - borderLeft
    const startLocalY = (event.clientY - rect.top) / scaleY - borderTop
    const state: MarqueeState = {
      startWorldX: (startLocalX - pan.x) / zoom,
      startWorldY: (startLocalY - pan.y) / zoom,
      startLocalX,
      startLocalY,
      stageLeft: rect.left,
      stageTop: rect.top,
      scaleX,
      scaleY,
      borderLeft,
      borderTop,
      zoom,
      panX: pan.x,
      panY: pan.y,
      additive: event.shiftKey,
      moved: false,
      box: null
    }
    marqueeState = state
    const el = opts.marqueeBox()
    if (el) {
      el.style.display = 'block'
      syncBoxDom(el, { x: startLocalX, y: startLocalY }, { x: startLocalX, y: startLocalY })
    }
    window.addEventListener('pointermove', applyMove)
    window.addEventListener('pointerup', onEnd)
    window.addEventListener('pointercancel', onEnd)
  }

  function cancel(): void {
    marqueeState = null
    hideBox()
    stopListeners()
  }

  onBeforeUnmount(cancel)

  return { marqueeMode, start, cancel }
}