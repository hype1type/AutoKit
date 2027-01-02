/**
 * 读图指针交互：单指 / 鼠标左键拖动平移，双指捏合缩放。
 * 只算视图状态，不碰底图与高清层。
 */
import { ref, type Ref } from 'vue'

import type { PdfReaderPage } from '../api/pdf'

export interface PdfReaderPointerArgs {
  page: Ref<PdfReaderPage | null>
  viewportEl: Ref<HTMLElement | null>
  viewportW: Ref<number>
  viewportH: Ref<number>
  getFitScale: () => number
  zoom: Ref<number>
  panX: Ref<number>
  panY: Ref<number>
  clampZoom: (value: number) => number
  cancelPendingFocus: () => void
  scheduleDetail: (delay?: number) => void
}

export function usePdfReaderPointer(args: PdfReaderPointerArgs) {
  const dragging = ref(false)
  let dragStartX = 0
  let dragStartY = 0
  let dragPanX = 0
  let dragPanY = 0
  let activePointerId: number | null = null
  const activePointers = new Map<number, { x: number; y: number }>()
  let pinching = false
  let pinchStartDist = 1
  let pinchStartZoom = 1
  let pinchStartOx = 0
  let pinchStartOy = 0

  function beginPinch(): void {
    const meta = args.page.value
    if (!meta) return
    const pts = [...activePointers.values()]
    if (pts.length < 2) return
    const [a, b] = pts
    const scale = args.getFitScale() * args.zoom.value
    if (!Number.isFinite(scale) || scale <= 0) return
    const rect = args.viewportEl.value?.getBoundingClientRect()
    const midX = (a.x + b.x) / 2 - (rect?.left ?? 0)
    const midY = (a.y + b.y) / 2 - (rect?.top ?? 0)
    const dispW = meta.view.w * scale
    const dispH = meta.view.h * scale
    const left = args.viewportW.value / 2 - dispW / 2 + args.panX.value
    const top = args.viewportH.value / 2 - dispH / 2 + args.panY.value
    pinchStartDist = Math.max(1, Math.hypot(a.x - b.x, a.y - b.y))
    pinchStartZoom = args.zoom.value
    pinchStartOx = (midX - left) / scale
    pinchStartOy = (midY - top) / scale
    pinching = true
    dragging.value = false
    activePointerId = null
  }

  function updatePinch(): void {
    const meta = args.page.value
    if (!meta || !pinching) return
    args.cancelPendingFocus()
    const pts = [...activePointers.values()]
    if (pts.length < 2) return
    const [a, b] = pts
    const rect = args.viewportEl.value?.getBoundingClientRect()
    const midX = (a.x + b.x) / 2 - (rect?.left ?? 0)
    const midY = (a.y + b.y) / 2 - (rect?.top ?? 0)
    const dist = Math.max(1, Math.hypot(a.x - b.x, a.y - b.y))
    const nextZoom = args.clampZoom(pinchStartZoom * (dist / pinchStartDist))
    const scale = args.getFitScale() * nextZoom
    const dispW = meta.view.w * scale
    const dispH = meta.view.h * scale
    const left = midX - pinchStartOx * scale
    const top = midY - pinchStartOy * scale
    args.panX.value = left - (args.viewportW.value / 2 - dispW / 2)
    args.panY.value = top - (args.viewportH.value / 2 - dispH / 2)
    args.zoom.value = nextZoom
  }

  function onPointerDown(event: PointerEvent): void {
    if (event.pointerType === 'mouse' && event.button !== 0) return
    if (!args.page.value) return
    // 右下角缩放工具条在画布里面，别把它的点击当成拖动画布
    const target = event.target as Element | null
    if (target?.closest?.('.rd-zoom')) return
    args.cancelPendingFocus()
    activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
    try {
      args.viewportEl.value?.setPointerCapture(event.pointerId)
    } catch {
      /* 某些环境不支持捕获，不影响后续事件 */
    }
    if (activePointers.size >= 2) {
      beginPinch()
      return
    }
    dragging.value = true
    activePointerId = event.pointerId
    dragStartX = event.clientX
    dragStartY = event.clientY
    dragPanX = args.panX.value
    dragPanY = args.panY.value
  }

  function onPointerMove(event: PointerEvent): void {
    if (!activePointers.has(event.pointerId)) return
    activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
    if (pinching && activePointers.size >= 2) {
      updatePinch()
      return
    }
    if (!dragging.value || event.pointerId !== activePointerId) return
    args.panX.value = dragPanX + (event.clientX - dragStartX)
    args.panY.value = dragPanY + (event.clientY - dragStartY)
  }

  function onPointerUp(event: PointerEvent): void {
    activePointers.delete(event.pointerId)
    try {
      args.viewportEl.value?.releasePointerCapture(event.pointerId)
    } catch {
      /* 指针可能已释放 */
    }
    if (activePointers.size < 2) pinching = false
    if (activePointers.size === 1 && args.page.value) {
      // 松开一根手指后，剩下那根接着拖，不跳回原位
      const [id, pos] = [...activePointers.entries()][0]
      dragging.value = true
      activePointerId = id
      dragStartX = pos.x
      dragStartY = pos.y
      dragPanX = args.panX.value
      dragPanY = args.panY.value
      return
    }
    if (activePointers.size === 0) {
      dragging.value = false
      activePointerId = null
      if (args.page.value) args.scheduleDetail(120)
    }
  }

  // 双指缩放时浏览器/系统不再用右键菜单或手势滚动干扰
  function onContextMenu(event: MouseEvent): void {
    if (args.page.value) event.preventDefault()
  }

  function interacting(): boolean {
    return dragging.value || pinching || activePointers.size > 0
  }

  return {
    dragging,
    interacting,
    onPointerDown,
    onPointerMove,
    onPointerUp,
    onContextMenu
  }
}
