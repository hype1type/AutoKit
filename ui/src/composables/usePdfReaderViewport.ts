/**
 * 读图视口：缩放 / 平移 / 小地图点击 / 双击放大与尺寸监听。
 * 只持视图状态，不碰底图与高清层；视图变化后通过回调通知上层安排高清重绘。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue'

import type { PdfReaderPage } from '../api/pdf'
import { holdZoomOnResize } from '../ui/pdfReader'
import {
  READER_ZOOM_MAX,
  READER_ZOOM_MIN,
  layerStyleFor,
  minimapViewportBox
} from '../ui/pdfReaderDisplay'
import { usePdfReaderPointer } from './usePdfReaderPointer'

export interface PdfReaderViewportHooks {
  cancelPendingFocus: () => void
  scheduleDetail: (delay?: number) => void
}

export function usePdfReaderViewport(
  page: Ref<PdfReaderPage | null>,
  hooks: PdfReaderViewportHooks
) {
  const viewportEl = ref<HTMLElement | null>(null)
  const viewportW = ref(0)
  const viewportH = ref(0)
  let resizeObserver: ResizeObserver | null = null

  const zoom = ref(1)
  const panX = ref(0)
  const panY = ref(0)

  const fitScale = computed(() => {
    const meta = page.value
    if (!meta || !meta.view.w || !meta.view.h) return 1
    const vw = Math.max(viewportW.value - 28, 120)
    const vh = Math.max(viewportH.value - 28, 120)
    return Math.min(vw / meta.view.w, vh / meta.view.h)
  })

  const layerStyle = computed(() =>
    layerStyleFor(page.value, fitScale.value, zoom.value, panX.value, panY.value, viewportW.value, viewportH.value)
  )

  const zoomLabel = computed(() => `${Math.round(zoom.value * 100)}%`)

  const minimapViewport = computed(() =>
    minimapViewportBox(
      page.value,
      fitScale.value,
      zoom.value,
      panX.value,
      panY.value,
      viewportW.value,
      viewportH.value
    )
  )

  function resetView(): void {
    hooks.cancelPendingFocus()
    zoom.value = 1
    panX.value = 0
    panY.value = 0
  }

  function clampZoom(value: number): number {
    return Math.min(READER_ZOOM_MAX, Math.max(READER_ZOOM_MIN, value))
  }

  function zoomAround(factor: number, px: number, py: number): void {
    const meta = page.value
    if (!meta) return
    hooks.cancelPendingFocus()
    const oldZoom = zoom.value
    const nextZoom = clampZoom(oldZoom * factor)
    if (Math.abs(nextZoom - oldZoom) < 1e-4) return
    const ratio = nextZoom / oldZoom
    const oldScale = fitScale.value * oldZoom
    const dispW = meta.view.w * oldScale
    const dispH = meta.view.h * oldScale
    const cx = viewportW.value / 2
    const cy = viewportH.value / 2
    const oldLeft = cx - dispW / 2 + panX.value
    const oldTop = cy - dispH / 2 + panY.value
    const newDispW = dispW * ratio
    const newDispH = dispH * ratio
    panX.value = px - (px - oldLeft) * ratio - cx + newDispW / 2
    panY.value = py - (py - oldTop) * ratio - cy + newDispH / 2
    zoom.value = nextZoom
  }

  function onWheel(event: WheelEvent): void {
    if (!page.value) return
    event.preventDefault()
    const rect = viewportEl.value?.getBoundingClientRect()
    if (!rect) return
    const px = event.clientX - rect.left
    const py = event.clientY - rect.top
    const factor = event.deltaY < 0 ? 1.12 : 1 / 1.12
    zoomAround(factor, px, py)
  }

  function zoomBy(factor: number): void {
    zoomAround(factor, viewportW.value / 2, viewportH.value / 2)
  }

  function onMinimapClick(event: MouseEvent): void {
    const meta = page.value
    if (!meta) return
    hooks.cancelPendingFocus()
    const el = event.currentTarget as HTMLElement | null
    const rect = el?.getBoundingClientRect()
    if (!rect || rect.width <= 0 || rect.height <= 0) return
    const fx = Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width))
    const fy = Math.min(1, Math.max(0, (event.clientY - rect.top) / rect.height))
    const scale = fitScale.value * zoom.value
    const dispW = meta.view.w * scale
    const dispH = meta.view.h * scale
    panX.value = dispW * (0.5 - fx)
    panY.value = dispH * (0.5 - fy)
  }

  function onViewportDblClick(event: MouseEvent): void {
    const meta = page.value
    const el = viewportEl.value
    if (!meta || !el) return
    const target = event.target as Element | null
    if (target?.closest?.('.rd-zoom, .rd-minimap')) return
    const rect = el.getBoundingClientRect()
    zoomAround(1.8, event.clientX - rect.left, event.clientY - rect.top)
    hooks.scheduleDetail(60)
  }

  const pointer = usePdfReaderPointer({
    page,
    viewportEl,
    viewportW,
    viewportH,
    getFitScale: () => fitScale.value,
    zoom,
    panX,
    panY,
    clampZoom,
    cancelPendingFocus: hooks.cancelPendingFocus,
    scheduleDetail: hooks.scheduleDetail
  })

  // 视图变化后延迟补一张高清图；正在拖动 / 捏合中不排渲染，松手后再补
  watch([zoom, panX, panY, viewportW, viewportH], () => {
    if (!page.value) return
    if (pointer.interacting()) return
    hooks.scheduleDetail()
  })

  // 尺寸监听：viewport 只会在打开 PDF 之后出现，所以 ref 变化时重新挂
  function applyViewportSize(width: number, height: number): void {
    const nextW = Math.max(0, width)
    const nextH = Math.max(0, height)
    const prevW = viewportW.value
    const prevH = viewportH.value
    if (Math.abs(nextW - prevW) < 0.5 && Math.abs(nextH - prevH) < 0.5) return
    // 收起 / 展开左右侧栏会改变画布宽度；此时保持页面实际显示比例不变，
    // 只把相对“适应视口”的 zoom 换算到新视口（缩放百分比随新视口更新）。
    const hadLayout = !!page.value && prevW > 1 && prevH > 1
    const oldFit = fitScale.value
    const oldZoom = zoom.value
    viewportW.value = nextW
    viewportH.value = nextH
    if (hadLayout) {
      const nextZoom = holdZoomOnResize(oldZoom, oldFit, fitScale.value, READER_ZOOM_MIN, READER_ZOOM_MAX)
      if (Math.abs(nextZoom - zoom.value) > 1e-6) zoom.value = nextZoom
    }
  }

  function observeViewport(el: HTMLElement | null): void {
    resizeObserver?.disconnect()
    if (!el) return
    if (!resizeObserver) {
      resizeObserver = new ResizeObserver((entries) => {
        const box = entries[0]?.contentRect
        if (!box) return
        applyViewportSize(box.width, box.height)
      })
    }
    resizeObserver.observe(el)
    const rect = el.getBoundingClientRect()
    applyViewportSize(rect.width, rect.height)
  }

  function setViewportEl(el: HTMLElement | null): void {
    viewportEl.value = el
  }

  watch(viewportEl, (el) => observeViewport(el), { flush: 'post' })
  onMounted(() => observeViewport(viewportEl.value))
  onBeforeUnmount(() => {
    resizeObserver?.disconnect()
    resizeObserver = null
  })

  return {
    viewportEl,
    viewportW,
    viewportH,
    zoom,
    panX,
    panY,
    dragging: pointer.dragging,
    fitScale,
    layerStyle,
    zoomLabel,
    minimapViewport,
    setViewportEl,
    resetView,
    clampZoom,
    zoomAround,
    onWheel,
    zoomBy,
    onMinimapClick,
    onViewportDblClick,
    onPointerDown: pointer.onPointerDown,
    onPointerMove: pointer.onPointerMove,
    onPointerUp: pointer.onPointerUp,
    onContextMenu: pointer.onContextMenu
  }
}

export type PdfReaderViewportApi = ReturnType<typeof usePdfReaderViewport>
