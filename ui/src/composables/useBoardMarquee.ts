/**
 * 原理图画板框选：Shift+拖空白或开启框选模式后拖出世界坐标选框。
 * 只负责选框与命中结果，选中状态的权威仍在调用方。
 */
import { onBeforeUnmount, ref } from 'vue'

import type { BoardNode } from '../ui/schematicBoard'
import type { BoardPoint, BoardPositions } from '../ui/schematicBoardLayout'
import { nodesInMarquee, type BoardRect } from '../ui/boardArrange'

interface UseBoardMarqueeOptions {
  stage: () => HTMLElement | null
  zoom: () => number
  pan: () => BoardPoint
  nodes: () => BoardNode[]
  positions: () => BoardPositions
  selectedKeys: () => string[]
  setSelection: (keys: string[], primary?: string) => void
  onBlankGesture: () => void
}

interface MarqueeState {
  startX: number
  startY: number
  additive: boolean
  moved: boolean
}

export function useBoardMarquee(opts: UseBoardMarqueeOptions) {
  const marqueeMode = ref(false)
  const marqueeRect = ref<{ x1: number; y1: number; x2: number; y2: number } | null>(null)
  let marqueeState: MarqueeState | null = null

  function worldPoint(event: PointerEvent): BoardPoint {
    const stage = opts.stage()
    if (!stage) return { x: 0, y: 0 }
    const rect = stage.getBoundingClientRect()
    return {
      x: (event.clientX - rect.left - opts.pan().x) / opts.zoom(),
      y: (event.clientY - rect.top - opts.pan().y) / opts.zoom()
    }
  }

  function onMove(event: PointerEvent): void {
    if (!marqueeState) return
    const p = worldPoint(event)
    const dx = p.x - marqueeState.startX
    const dy = p.y - marqueeState.startY
    if (Math.abs(dx) + Math.abs(dy) > 3) marqueeState.moved = true
    marqueeRect.value = { x1: marqueeState.startX, y1: marqueeState.startY, x2: p.x, y2: p.y }
  }

  function stopListeners(): void {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onEnd)
    window.removeEventListener('pointercancel', onEnd)
  }

  function onEnd(): void {
    const stateRef = marqueeState
    const box = marqueeRect.value
    marqueeState = null
    marqueeRect.value = null
    stopListeners()
    if (!stateRef?.moved || !box) return
    opts.onBlankGesture()
    const rects: BoardRect[] = []
    const positions = opts.positions()
    for (const node of opts.nodes()) {
      const pos = positions[node.key]
      if (!pos) continue
      rects.push({ key: node.key, x: pos.x, y: pos.y, width: node.width, height: node.height })
    }
    const hits = nodesInMarquee(rects, box)
    const next = stateRef.additive ? [...new Set([...opts.selectedKeys(), ...hits])] : hits
    opts.setSelection(next, hits[hits.length - 1])
  }

  function start(event: PointerEvent): void {
    if (event.button !== 0) return
    const startPoint = worldPoint(event)
    marqueeState = { startX: startPoint.x, startY: startPoint.y, additive: event.shiftKey, moved: false }
    marqueeRect.value = { x1: startPoint.x, y1: startPoint.y, x2: startPoint.x, y2: startPoint.y }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onEnd)
    window.addEventListener('pointercancel', onEnd)
  }

  function cancel(): void {
    marqueeState = null
    marqueeRect.value = null
    stopListeners()
  }

  onBeforeUnmount(cancel)

  return { marqueeMode, marqueeRect, start, cancel }
}