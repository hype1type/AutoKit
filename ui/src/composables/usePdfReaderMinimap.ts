/**
 * 读图小地图拖动：按住小地图（或直接点某个位置）平移画布视野。
 * 只负责指针抓取与坐标换算，底图 / 高清层仍由视口 composable 驱动。
 */
import { onBeforeUnmount, ref, type Ref } from 'vue'

import type { PdfReaderPage } from '../api/pdf'
import { minimapGrabOffset, minimapPanForPoint } from '../ui/pdfReaderDisplay'

export interface PdfReaderMinimapArgs {
  page: Ref<PdfReaderPage | null>
  viewportW: Ref<number>
  viewportH: Ref<number>
  getFitScale: () => number
  zoom: Ref<number>
  panX: Ref<number>
  panY: Ref<number>
  cancelPendingFocus: () => void
  scheduleDetail: (delay?: number) => void
}

export function usePdfReaderMinimap(args: PdfReaderMinimapArgs) {
  const minimapDragging = ref(false)
  let pointerId: number | null = null
  let minimapEl: HTMLElement | null = null
  let grabDx = 0
  let grabDy = 0

  function pointOf(event: PointerEvent, el: HTMLElement): { fx: number; fy: number } | null {
    const rect = el.getBoundingClientRect()
    if (rect.width <= 0 || rect.height <= 0) return null
    return {
      fx: Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width)),
      fy: Math.min(1, Math.max(0, (event.clientY - rect.top) / rect.height))
    }
  }

  function panFrom(event: PointerEvent, el: HTMLElement, captureGrab: boolean): void {
    const meta = args.page.value
    if (!meta) return
    const point = pointOf(event, el)
    if (!point) return
    if (captureGrab) {
      const offset = minimapGrabOffset(
        meta,
        args.getFitScale(),
        args.zoom.value,
        args.viewportW.value,
        args.viewportH.value,
        args.panX.value,
        args.panY.value,
        point.fx,
        point.fy
      )
      grabDx = offset.dx
      grabDy = offset.dy
    }
    const next = minimapPanForPoint(
      meta,
      args.getFitScale(),
      args.zoom.value,
      args.viewportW.value,
      args.viewportH.value,
      point.fx,
      point.fy,
      grabDx,
      grabDy
    )
    if (!next) return
    args.cancelPendingFocus()
    args.panX.value = next.panX
    args.panY.value = next.panY
  }

  function onWindowMove(event: PointerEvent): void {
    if (pointerId !== event.pointerId || !minimapEl) return
    event.preventDefault()
    panFrom(event, minimapEl, false)
  }

  function stopDrag(): void {
    window.removeEventListener('pointermove', onWindowMove, true)
    window.removeEventListener('pointerup', onWindowEnd, true)
    window.removeEventListener('pointercancel', onWindowEnd, true)
    pointerId = null
    minimapEl = null
    minimapDragging.value = false
  }

  function onWindowEnd(event: PointerEvent): void {
    if (pointerId !== event.pointerId) return
    if (minimapEl) {
      try {
        minimapEl.releasePointerCapture(event.pointerId)
      } catch {
        /* 指针可能已经释放 */
      }
    }
    stopDrag()
    if (args.page.value) args.scheduleDetail(120)
  }

  function onMinimapPointerDown(event: PointerEvent, elArg?: HTMLElement | null): void {
    if (event.pointerType === 'mouse' && event.button !== 0) return
    const el = elArg ?? (event.currentTarget as HTMLElement | null)
    if (!el || !args.page.value) return
    event.preventDefault()
    event.stopPropagation()
    if (pointerId !== null) stopDrag()
    pointerId = event.pointerId
    minimapEl = el
    minimapDragging.value = true
    try {
      el.setPointerCapture(event.pointerId)
    } catch {
      /* 某些环境不支持捕获；window 上的 move / up 仍会继续跟手 */
    }
    panFrom(event, el, true)
    window.addEventListener('pointermove', onWindowMove, true)
    window.addEventListener('pointerup', onWindowEnd, true)
    window.addEventListener('pointercancel', onWindowEnd, true)
  }

  function interacting(): boolean {
    return pointerId !== null
  }

  onBeforeUnmount(stopDrag)

  return { minimapDragging, interacting, onMinimapPointerDown }
}

export type PdfReaderMinimapApi = ReturnType<typeof usePdfReaderMinimap>
