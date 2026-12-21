/**
 * 旧线束图风格的拓扑画布：
 * - 只负责把 `buildBoard` 的模型按旧 `drawBoard` 画法画到 canvas；
 * - 视口缩放 / 平移、标尺、小地图、框选、导出由外层公共画板内核统一管理；
 * - 这块不再做结构编辑，结构增删改统一去「走向」页签。
 */
<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type { DrawingMeta } from '../../ui/drawingSheet'
import { drawBoard, paletteFor, type BoardView } from '../../ui/harnessBoard/boardDraw'
import { drawBoardChrome } from '../../ui/harnessBoard/boardChrome'
import type { Board } from '../../ui/harnessBoard/boardModel'

const props = defineProps<{
  board: Board
  frame: { x1: number; y1: number; x2: number; y2: number }
  zoom: number
  pan: { x: number; y: number }
  stageSize: { w: number; h: number }
  dark: boolean
  exporting: boolean
  drawingMeta: DrawingMeta
  selectedHouseId?: string
  branchFocus?: string
  spliceFocus?: string
  checked?: Set<string>
  flagged?: Set<string>
  trace?: BoardView['trace']
  linkStyle?: 'elbow' | 'diagonal'
}>()

const canvasRef = ref<HTMLCanvasElement | null>(null)
let rafId = 0
let observer: ResizeObserver | null = null

function paint(): void {
  const el = canvasRef.value
  if (!el) return
  const dpr = window.devicePixelRatio || 1
  const w = el.clientWidth || props.stageSize.w || 960
  const h = el.clientHeight || props.stageSize.h || 640
  const bw = Math.round(w * dpr)
  const bh = Math.round(h * dpr)
  if (el.width !== bw || el.height !== bh) {
    el.width = bw
    el.height = bh
  }
  const ctx = el.getContext('2d')
  if (!ctx) return
  const dark = props.dark && !props.exporting
  const pal = paletteFor(dark)
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  ctx.clearRect(0, 0, w, h)
  ctx.fillStyle = pal.sheet
  ctx.fillRect(0, 0, w, h)

  const { x1, y1 } = props.frame
  ctx.save()
  ctx.translate(props.pan.x, props.pan.y)
  ctx.scale(props.zoom, props.zoom)
  ctx.translate(-x1, -y1)
  drawBoardChrome(ctx, props.board.bounds, props.drawingMeta, dark)
  drawBoard(ctx, props.board, {
    zoom: props.zoom,
    checked: props.checked,
    spliceFocus: props.spliceFocus ?? '',
    flagged: props.flagged,
    branchFocus: props.branchFocus ?? '',
    dark,
    linkStyle: props.linkStyle ?? 'elbow',
    trace: props.trace
  })
  // 选中接插件：在整个旧风格护套外圈一个轻量强调框（不改变原图绘制）
  if (props.selectedHouseId) {
    const house = props.board.houses.find((item) => item.id === props.selectedHouseId)
    if (house) {
      ctx.save()
      ctx.strokeStyle = pal.accent
      ctx.lineWidth = Math.max(1.4, 1.2 / Math.max(props.zoom, 0.2))
      ctx.setLineDash([5, 3])
      ctx.strokeRect(house.x - 5, house.y - 5, house.w + 10, house.h + 10)
      ctx.restore()
    }
  }
  ctx.restore()
}

function schedulePaint(): void {
  if (rafId !== 0) return
  rafId = requestAnimationFrame(() => {
    rafId = 0
    paint()
  })
}

watch(
  () => [
    props.board,
    props.frame.x1,
    props.frame.y1,
    props.zoom,
    props.pan.x,
    props.pan.y,
    props.stageSize.w,
    props.stageSize.h,
    props.dark,
    props.exporting,
    props.selectedHouseId,
    props.branchFocus,
    props.spliceFocus,
    props.trace,
    props.linkStyle,
    props.drawingMeta
  ],
  schedulePaint,
  { immediate: true }
)

onMounted(() => {
  observer = new ResizeObserver(schedulePaint)
  if (canvasRef.value) observer.observe(canvasRef.value)
  schedulePaint()
})

onBeforeUnmount(() => {
  if (rafId !== 0) {
    cancelAnimationFrame(rafId)
    rafId = 0
  }
  observer?.disconnect()
  observer = null
})

defineExpose({ paint, schedulePaint })
</script>

<template>
  <canvas ref="canvasRef" class="hb-legacy-canvas" aria-label="线束拓扑图（旧线束图样式）"></canvas>
</template>

<style scoped>
.hb-legacy-canvas {
  position: absolute;
  inset: 0;
  display: block;
  width: 100%;
  height: 100%;
  user-select: none;
}
</style>