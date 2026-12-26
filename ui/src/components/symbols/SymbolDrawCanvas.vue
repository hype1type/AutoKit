<script setup lang="ts">
/**
 * 符号绘制画布：24×24 坐标系，pointer 事件绘制直线 / 折线 / 矩形 / 圆 / 圆弧 / 文字。
 *
 * 只负责交互与预览，提交出去的图元由父组件写进历史栈并落盘。
 */
import { computed, onBeforeUnmount, ref } from 'vue'

import type { SymbolElement } from '../../ui/symbolLibrary'
import { elementMarkup } from '../../ui/symbolLibrary'
import {
  toSymbolPoint,
  topmostHit,
  type DrawTool
} from '../../ui/symbolDrawing'

const props = defineProps<{
  elements: SymbolElement[]
  tool: DrawTool
  selected: number
  grid: boolean
  snapStep: number
  textContent: string
  textSize?: number
}>()

const emit = defineEmits<{
  commit: [element: SymbolElement]
  select: [index: number]
}>()

const svg = ref<SVGSVGElement | null>(null)
const preview = ref<SymbolElement | null>(null)
const polyPoints = ref<[number, number][]>([])
const dragStart = ref<[number, number] | null>(null)

const selectedElement = computed(() =>
  props.selected >= 0 ? props.elements[props.selected] ?? null : null
)
const previewMarkup = computed(() => (preview.value ? elementMarkup(preview.value) : ''))
const polyMarkup = computed(() =>
  polyPoints.value.length > 0
    ? `<polyline points="${polyPoints.value.map((p) => `${p[0]},${p[1]}`).join(' ')}" fill="none" />`
    : ''
)

function pointOf(e: PointerEvent): [number, number] {
  const el = svg.value
  if (!el) return [0, 0]
  return toSymbolPoint(e.clientX, e.clientY, el.getBoundingClientRect(), props.snapStep)
}

function buildDrag(a: [number, number], b: [number, number]): SymbolElement | null {
  const [x1, y1] = a
  const [x2, y2] = b
  if (props.tool === 'line') {
    if (Math.hypot(x2 - x1, y2 - y1) < 0.5) return null
    return { kind: 'line', x: x1, y: y1, x2, y2 }
  }
  if (props.tool === 'rect') {
    const w = Math.abs(x2 - x1)
    const h = Math.abs(y2 - y1)
    if (w < 0.5 || h < 0.5) return null
    return { kind: 'rect', x: Math.min(x1, x2), y: Math.min(y1, y2), w, h }
  }
  if (props.tool === 'circle') {
    const r = Math.min(16, Math.max(0, Math.round(Math.hypot(x2 - x1, y2 - y1) * 2) / 2))
    if (r < 0.5) return null
    return { kind: 'circle', x: x1, y: y1, r }
  }
  if (props.tool === 'arc') {
    if (Math.hypot(x2 - x1, y2 - y1) < 1) return null
    return { kind: 'arc', x: x1, y: y1, x2, y2, sweep: 1 }
  }
  return null
}

function onPointerDown(e: PointerEvent): void {
  if (e.button !== 0) return
  const p = pointOf(e)
  if (props.tool === 'select') {
    emit('select', topmostHit(props.elements, p[0], p[1]))
    return
  }
  if (props.tool === 'text') {
    const text = props.textContent.trim() || 'T'
    emit('commit', { kind: 'text', x: p[0], y: p[1], text, size: props.textSize ?? 5 })
    return
  }
  if (props.tool === 'polyline') {
    const last = polyPoints.value[polyPoints.value.length - 1]
    if (!last || last[0] !== p[0] || last[1] !== p[1]) polyPoints.value = [...polyPoints.value, p]
    preview.value = { kind: 'polyline', points: polyPoints.value }
    return
  }
  dragStart.value = p
  preview.value = null
  svg.value?.setPointerCapture(e.pointerId)
}

function onPointerMove(e: PointerEvent): void {
  if (dragStart.value) {
    const p = pointOf(e)
    preview.value = buildDrag(dragStart.value, p)
    return
  }
  if (polyPoints.value.length > 0) {
    const p = pointOf(e)
    preview.value = { kind: 'polyline', points: [...polyPoints.value, p] }
  }
}

function finishPolyline(): void {
  const cleaned: [number, number][] = []
  for (const p of polyPoints.value) {
    const last = cleaned[cleaned.length - 1]
    if (!last || last[0] !== p[0] || last[1] !== p[1]) cleaned.push(p)
  }
  polyPoints.value = []
  preview.value = null
  if (cleaned.length >= 2) emit('commit', { kind: 'polyline', points: cleaned })
}

function cancelDrawing(): void {
  polyPoints.value = []
  preview.value = null
  dragStart.value = null
}

function onPointerUp(e: PointerEvent): void {
  if (!dragStart.value) return
  const el = buildDrag(dragStart.value, pointOf(e))
  dragStart.value = null
  preview.value = null
  try {
    svg.value?.releasePointerCapture(e.pointerId)
  } catch {
    // 指针捕获可能已被系统释放，忽略
  }
  if (el) emit('commit', el)
}

function onDblClick(): void {
  if (props.tool === 'polyline') finishPolyline()
}

defineExpose({ finishPolyline, cancelDrawing })
onBeforeUnmount(cancelDrawing)
</script>

<template>
  <svg
    ref="svg"
    class="draw-canvas"
    :class="`tool-${tool}`"
    viewBox="0 0 24 24"
    preserveAspectRatio="xMidYMid meet"
    @pointerdown.prevent="onPointerDown"
    @pointermove="onPointerMove"
    @pointerup="onPointerUp"
    @dblclick="onDblClick"
  >
    <defs>
      <pattern id="sym-grid-fine" width="1" height="1" patternUnits="userSpaceOnUse">
        <path d="M 1 0 L 0 0 0 1" fill="none" stroke="var(--color-border-lighter)" stroke-width="0.05" />
      </pattern>
      <pattern id="sym-grid-strong" width="4" height="4" patternUnits="userSpaceOnUse">
        <path d="M 4 0 L 0 0 0 4" fill="none" stroke="var(--color-border-light)" stroke-width="0.09" />
      </pattern>
    </defs>
    <rect v-if="grid" x="0" y="0" width="24" height="24" fill="url(#sym-grid-fine)" />
    <rect v-if="grid" x="0" y="0" width="24" height="24" fill="url(#sym-grid-strong)" />
    <line x1="12" y1="0" x2="12" y2="24" class="axis" />
    <line x1="0" y1="12" x2="24" y2="12" class="axis" />

    <g class="art">
      <g v-for="(el, i) in elements" :key="i" v-html="elementMarkup(el)" />
    </g>

    <g v-if="selectedElement" class="selected-hint" v-html="elementMarkup(selectedElement)" />
    <g v-if="polyMarkup" class="preview" v-html="polyMarkup" />
    <g v-if="previewMarkup" class="preview" v-html="previewMarkup" />
  </svg>
</template>

<style scoped>
.draw-canvas {
  display: block;
  width: 100%;
  aspect-ratio: 1;
  background: var(--color-surface);
  color: var(--color-text);
  border-radius: var(--radius-panel);
  touch-action: none;
  user-select: none;
  cursor: crosshair;
}
.draw-canvas.tool-select { cursor: default; }
.draw-canvas.tool-text { cursor: text; }
.axis {
  stroke: var(--color-accent-border);
  stroke-width: 0.08;
  stroke-dasharray: 0.5 0.4;
  opacity: 0.55;
  pointer-events: none;
}
.art {
  stroke: currentColor;
  stroke-width: 1.4;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.selected-hint {
  stroke: var(--color-accent);
  stroke-width: 2.2;
  stroke-linecap: round;
  stroke-linejoin: round;
  opacity: 0.55;
  pointer-events: none;
}
.selected-hint :deep(text) { stroke: none; fill: var(--color-accent); }
.preview {
  stroke: var(--color-accent);
  stroke-width: 1.2;
  stroke-linecap: round;
  stroke-linejoin: round;
  stroke-dasharray: 1 0.6;
  opacity: 0.8;
  pointer-events: none;
}
.preview :deep(text) { stroke: none; fill: var(--color-accent); }
</style>