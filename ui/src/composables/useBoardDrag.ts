/**
 * 原理图画板的节点拖动会话：
 * - 没拖动前不触发快照 / 不改位置；
 * - 拖动中按 pointermove 合帧，1px 连续跟手，只吸附对齐参考线；
 * - 靠近舞台边缘自动平移；
 * - 松手时按 5px 网格吸附（Alt 绕过），并清掉拖动状态触发全图重排。
 */
import { onBeforeUnmount, ref } from 'vue'

interface DragNode {
  key: string
  width: number
  height: number
}
import type { BoardPoint, BoardPositions } from '../ui/schematicBoardLayout'
import {
  BOARD_GRID_STEP,
  computeGuideSnap,
  emptyGuides,
  gridSnapDelta,
  type BoardGuides,
  type BoardRect
} from '../ui/boardArrange'

interface UseBoardDragOptions {
  zoom: () => number
  pan: () => BoardPoint
  setPan: (next: BoardPoint) => void
  stage: () => HTMLElement | null
  nodes: () => DragNode[]
  positions: () => BoardPositions
  onBegin: (keys: string[]) => void
  onPreview: (updates: Record<string, BoardPoint>, guides: BoardGuides) => void
  onFinish: (updates: Record<string, BoardPoint>) => void
}

interface DragState {
  keys: string[]
  orig: Map<string, BoardPoint>
  startClientX: number
  startClientY: number
  startPan: BoardPoint
  lastClientX: number
  lastClientY: number
  active: boolean
  dirtyFrame: boolean
  altKey: boolean
  raf: number | null
}

const EDGE_PAN = 42
const EDGE_PAN_SPEED = 12

export function useBoardDrag(opts: UseBoardDragOptions) {
  const draggingKeys = ref<string[]>([])
  const guides = ref<BoardGuides>(emptyGuides())
  let state: DragState | null = null

  function stopListeners(): void {
    window.removeEventListener('pointermove', onPointerMove)
    window.removeEventListener('pointerup', onPointerUp)
    window.removeEventListener('pointercancel', onPointerUp)
  }

  function cleanup(): void {
    if (state?.raf != null) cancelAnimationFrame(state.raf)
    state = null
    stopListeners()
    draggingKeys.value = []
    guides.value = emptyGuides()
  }

  function schedule(stateRef: DragState): void {
    if (stateRef.raf != null) return
    stateRef.raf = requestAnimationFrame(() => tick(stateRef))
  }

  function applyPreview(stateRef: DragState, release: boolean, altKey: boolean): void {
    const zoom = Math.max(0.01, opts.zoom())
    const panNow = opts.pan()
    const dx = (stateRef.lastClientX - stateRef.startClientX - (panNow.x - stateRef.startPan.x)) / zoom
    const dy = (stateRef.lastClientY - stateRef.startClientY - (panNow.y - stateRef.startPan.y)) / zoom
    const raw: Record<string, BoardPoint> = {}
    for (const [key, orig] of stateRef.orig) raw[key] = { x: orig.x + dx, y: orig.y + dy }

    const current = opts.positions()
    const movingRects: BoardRect[] = []
    const stationaryRects: BoardRect[] = []
    for (const node of opts.nodes()) {
      const isMoving = stateRef.orig.has(node.key)
      const pos = isMoving ? raw[node.key] : current[node.key]
      if (!pos) continue
      const rect: BoardRect = { key: node.key, x: pos.x, y: pos.y, width: node.width, height: node.height }
      if (isMoving) movingRects.push(rect)
      else stationaryRects.push(rect)
    }

    const snap = altKey || movingRects.length === 0
      ? { dx: 0, dy: 0, guides: emptyGuides() }
      : computeGuideSnap(movingRects, stationaryRects, 6 / zoom)
    const updates: Record<string, BoardPoint> = {}
    for (const key of stateRef.orig.keys()) {
      const point = raw[key]
      updates[key] = { x: point.x + snap.dx, y: point.y + snap.dy }
    }

    if (release) {
      if (!altKey) {
        const finalRects = movingRects.map((rect) => ({
          ...rect,
          x: updates[rect.key].x,
          y: updates[rect.key].y
        }))
        const adjust = gridSnapDelta(finalRects, BOARD_GRID_STEP, snap.guides.x.length > 0, snap.guides.y.length > 0)
        if (adjust.dx !== 0 || adjust.dy !== 0) {
          for (const key of stateRef.orig.keys()) {
            updates[key] = { x: updates[key].x + adjust.dx, y: updates[key].y + adjust.dy }
          }
        }
      }
      guides.value = emptyGuides()
      opts.onFinish(updates)
      draggingKeys.value = []
      return
    }

    guides.value = snap.guides
    opts.onPreview(updates, snap.guides)
  }

  function tick(stateRef: DragState): void {
    stateRef.raf = null
    if (!state || state !== stateRef || !stateRef.active) return

    let panned = false
    const stage = opts.stage()
    if (stage) {
      const rect = stage.getBoundingClientRect()
      const x = stateRef.lastClientX - rect.left
      const y = stateRef.lastClientY - rect.top
      let pdx = 0
      let pdy = 0
      if (rect.width > 0) {
        if (x < EDGE_PAN) {
          const strength = Math.min(1, (EDGE_PAN - x) / EDGE_PAN + 0.35)
          pdx = Math.ceil(EDGE_PAN_SPEED * strength)
        } else if (x > rect.width - EDGE_PAN) {
          const strength = Math.min(1, (x - (rect.width - EDGE_PAN)) / EDGE_PAN + 0.35)
          pdx = -Math.ceil(EDGE_PAN_SPEED * strength)
        }
      }
      if (rect.height > 0) {
        if (y < EDGE_PAN) {
          const strength = Math.min(1, (EDGE_PAN - y) / EDGE_PAN + 0.35)
          pdy = Math.ceil(EDGE_PAN_SPEED * strength)
        } else if (y > rect.height - EDGE_PAN) {
          const strength = Math.min(1, (y - (rect.height - EDGE_PAN)) / EDGE_PAN + 0.35)
          pdy = -Math.ceil(EDGE_PAN_SPEED * strength)
        }
      }
      if (pdx !== 0 || pdy !== 0) {
        const pan = opts.pan()
        opts.setPan({ x: pan.x + pdx, y: pan.y + pdy })
        panned = true
      }
    }

    if (stateRef.dirtyFrame || panned) {
      stateRef.dirtyFrame = false
      applyPreview(stateRef, false, stateRef.altKey)
    }
    if (panned && state === stateRef) schedule(stateRef)
  }

  function onPointerMove(event: PointerEvent): void {
    if (!state) return
    state.lastClientX = event.clientX
    state.lastClientY = event.clientY
    state.altKey = event.altKey
    if (!state.active) {
      const moved = Math.abs(event.clientX - state.startClientX) + Math.abs(event.clientY - state.startClientY)
      if (moved < 3) return
      state.active = true
      draggingKeys.value = [...state.keys]
      opts.onBegin(state.keys)
    }
    state.dirtyFrame = true
    schedule(state)
  }

  function onPointerUp(event: PointerEvent): void {
    if (!state) return
    const stateRef = state
    if (stateRef.raf != null) {
      cancelAnimationFrame(stateRef.raf)
      stateRef.raf = null
    }
    stateRef.lastClientX = event.clientX
    stateRef.lastClientY = event.clientY
    if (stateRef.active) {
      applyPreview(stateRef, true, event.altKey)
    }
    state = null
    stopListeners()
    draggingKeys.value = []
    guides.value = emptyGuides()
  }

  function begin(event: PointerEvent, keys: string[]): void {
    if (event.button !== 0 || keys.length === 0) return
    cleanup()
    const current = opts.positions()
    const orig = new Map<string, BoardPoint>()
    for (const key of keys) {
      const point = current[key]
      if (point) orig.set(key, { x: point.x, y: point.y })
    }
    if (orig.size === 0) return
    const pan = opts.pan()
    state = {
      keys: [...orig.keys()],
      orig,
      startClientX: event.clientX,
      startClientY: event.clientY,
      startPan: { x: pan.x, y: pan.y },
      lastClientX: event.clientX,
      lastClientY: event.clientY,
      active: false,
      dirtyFrame: false,
      altKey: event.altKey,
      raf: null
    }
    window.addEventListener('pointermove', onPointerMove)
    window.addEventListener('pointerup', onPointerUp)
    window.addEventListener('pointercancel', onPointerUp)
  }

  onBeforeUnmount(cleanup)

  return {
    draggingKeys,
    guides,
    begin,
    cancel: cleanup
  }
}