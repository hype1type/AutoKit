/**
 * 原理图画板视口：缩放 / 平移 / 适应窗口与滚轮缩放。
 * 只管理视图变换，不碰节点坐标与版面。
 */
import { computed, onBeforeUnmount, ref } from 'vue'

import type { BoardPoint } from '../ui/schematicBoardLayout'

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
    const w = stage.clientWidth || 960
    const h = stage.clientHeight || 640
    if (w !== stageSize.value.w || h !== stageSize.value.h) stageSize.value = { w, h }
  }

  function fitView(): void {
    measureStage()
    const { w, h } = stageSize.value
    const box = opts.bounds()
    if (!box || !Number.isFinite(box.width) || !Number.isFinite(box.height)) return
    if (opts.isNetTable()) {
      // 网络轨道图按「适应宽度 + 顶部对齐」显示：字号保持可读，纵向靠拖动平移查看后续网络。
      const z = Math.min(1, Math.max(0.35, (w - 28) / box.width))
      zoom.value = z
      pan.value = { x: (w - box.width * z) / 2, y: 14 }
      return
    }
    const z = Math.min(1, Math.max(0.22, Math.min((w - 28) / box.width, (h - 28) / box.height)))
    zoom.value = Math.round(z * 100) / 100
    pan.value = {
      x: (w - box.width * zoom.value) / 2,
      y: (h - box.height * zoom.value) / 2
    }
  }

  function zoomBy(factor: number): void {
    measureStage()
    const { w, h } = stageSize.value
    const nextZoom = Math.min(2.6, Math.max(0.2, zoom.value * factor))
    const cx = w / 2
    const cy = h / 2
    pan.value = {
      x: cx - ((cx - pan.value.x) / zoom.value) * nextZoom,
      y: cy - ((cy - pan.value.y) / zoom.value) * nextZoom
    }
    zoom.value = Math.round(nextZoom * 100) / 100
  }

  /** 以 stage 内坐标 (px, py) 为锚点缩放到 nextZoom：锚点下的图上内容保持不动。 */
  function zoomAtPoint(nextZoom: number, px: number, py: number): void {
    const clamped = Math.min(2.6, Math.max(0.2, nextZoom))
    const worldX = (px - pan.value.x) / zoom.value
    const worldY = (py - pan.value.y) / zoom.value
    pan.value = { x: px - worldX * clamped, y: py - worldY * clamped }
    zoom.value = Math.round(clamped * 100) / 100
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

  function onWheel(event: WheelEvent): void {
    const stage = opts.stage()
    if (!stage) return
    const rect = stage.getBoundingClientRect()
    const px = event.clientX - rect.left
    const py = event.clientY - rect.top
    zoomAtPoint(zoom.value * (event.deltaY < 0 ? 1.1 : 1 / 1.1), px, py)
  }

  let panState: { startX: number; startY: number; origX: number; origY: number; moved: boolean } | null = null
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
    pan.value = { x: panState.origX + dx, y: panState.origY + dy }
  }
  function onPanEnd(): void {
    if (panState?.moved) opts.onPanMoved()
    panState = null
    panning.value = false
    window.removeEventListener('pointermove', onPanMove)
    window.removeEventListener('pointerup', onPanEnd)
    window.removeEventListener('pointercancel', onPanEnd)
  }

  onBeforeUnmount(onPanEnd)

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