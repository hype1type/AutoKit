<script setup lang="ts">
/**
 * 原理图绘制画布：A3 纸、符号卡片、引脚吸附、正交连线、连接点与缩放平移。
 *
 * 连线采用「先点起点引脚，再点终点引脚」的触摸友好方式；连线过程中点空白可加拐点。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import type { SchematicNode, SchematicPage, SchematicPoint } from '../../api/schematicEditor'
import {
  GRID_STEP,
  NODE_HEIGHT,
  NODE_WIDTH,
  orthogonalPath,
  PAPER_SIZES,
  pinAnchor,
  pinAnchorLocal,
  polylineMidpoint,
  snap,
  wirePolyline
} from '../../ui/schematicEditorModel'
import { nearestJunctionPoint, symbolMarkup } from '../../ui/schematicEditorOps'
import { clampWheelBurst, wheelZoomFactor } from '../../ui/wheelZoom'
import type { SymbolDef } from '../../ui/symbolLibrary'

export interface EditorSelection {
  kind: 'node' | 'wire' | 'junction'
  id: string
}

const props = withDefaults(
  defineProps<{
    page: SchematicPage
    symbols: SymbolDef[]
    selected: EditorSelection | null
    tool: 'select' | 'wire' | 'junction'
    fullscreen?: boolean
  }>(),
  { fullscreen: false }
)

const emit = defineEmits<{
  select: [selection: EditorSelection | null]
  'begin-drag': []
  'node-move': [payload: { id: string; x: number; y: number }]
  'end-drag': []
  'wire-create': [
    payload: { fromNodeId: string; fromPinId: string; toNodeId: string; toPinId: string; points: SchematicPoint[] }
  ]
  'junction-create': [payload: { x: number; y: number }]
  'place-symbol': [payload: { symbolId: string; x: number; y: number }]
  'pending-change': [text: string]
}>()

interface PendingWire {
  nodeId: string
  pinId: string
  points: SchematicPoint[]
}

interface DragState {
  id: string
  offsetX: number
  offsetY: number
  moved: boolean
}

const wrap = ref<HTMLDivElement | null>(null)
const worldRef = ref<SVGGElement | null>(null)
const scale = ref(2.2)
const tx = ref(40)
const ty = ref(30)
const cursor = ref<SchematicPoint>({ x: 0, y: 0 })
const pending = ref<PendingWire | null>(null)
const dragging = ref<DragState | null>(null)
const pan = ref<{ pointerId: number; x: number; y: number; tx: number; ty: number } | null>(null)
const pointers = new Map<number, { x: number; y: number }>()
let pinchPrev: { dist: number; midX: number; midY: number } | null = null

const size = computed(() => PAPER_SIZES[props.page.paper] ?? PAPER_SIZES['A3-landscape'])
const symbolMap = computed(() => new Map(props.symbols.map((symbol) => [symbol.id, symbol])))
// 世界层 transform 用独立 watch 直接写 DOM，不绑在模板里：缩放拖动时不再重渲染整页符号 / 导线。
function applyWorldTransform(): void {
  worldRef.value?.setAttribute('transform', `translate(${tx.value} ${ty.value}) scale(${scale.value})`)
}
watch([scale, tx, ty, worldRef], applyWorldTransform, { immediate: true, flush: 'post' })
const gridSize = GRID_STEP
const pendingPolyline = computed(() => {
  if (!pending.value) return ''
  const node = props.page.nodes.find((item) => item.id === pending.value?.nodeId)
  const start = node ? pinAnchor(node, pending.value.pinId) : null
  if (!start) return ''
  const points = orthogonalPath(start, pending.value.points, cursor.value)
  return toPoints(points)
})

function toPoints(points: SchematicPoint[]): string {
  return points.map((point) => `${point.x},${point.y}`).join(' ')
}

function clientToWorld(clientX: number, clientY: number): SchematicPoint {
  const rect = wrap.value?.getBoundingClientRect()
  if (!rect) return { x: 0, y: 0 }
  return {
    x: (clientX - rect.left - tx.value) / scale.value,
    y: (clientY - rect.top - ty.value) / scale.value
  }
}

function setPending(next: PendingWire | null): void {
  pending.value = next
  emit(
    'pending-change',
    next
      ? '连线中：点目标引脚完成；点空白加拐点；右键 / Esc 取消'
      : '点引脚开始连线，点空白可加拐点，Esc 取消'
  )
}

function cancelPending(): void {
  if (pending.value) setPending(null)
}

function fit(): void {
  const rect = wrap.value?.getBoundingClientRect()
  const width = rect?.width ?? 900
  const height = rect?.height ?? 620
  const next = Math.min(width / size.value.width, height / size.value.height) * 0.92
  scale.value = Math.max(0.6, Math.min(16, next || 2.2))
  tx.value = (width - size.value.width * scale.value) / 2
  ty.value = (height - size.value.height * scale.value) / 2
}

function zoomBy(factor: number, clientX?: number, clientY?: number): void {
  const rect = wrap.value?.getBoundingClientRect()
  const px = clientX ?? (rect ? rect.left + rect.width / 2 : 400)
  const py = clientY ?? (rect ? rect.top + rect.height / 2 : 300)
  const before = clientToWorld(px, py)
  const next = Math.max(0.6, Math.min(16, scale.value * factor))
  scale.value = next
  if (rect) {
    tx.value = px - rect.left - before.x * next
    ty.value = py - rect.top - before.y * next
  }
}

let wheelRaf = 0
let wheelPending: { factor: number; x: number; y: number } | null = null
function flushWheel(): void {
  wheelRaf = 0
  const pending = wheelPending
  wheelPending = null
  if (pending) zoomBy(clampWheelBurst(pending.factor), pending.x, pending.y)
}
function onWheel(event: WheelEvent): void {
  const factor = wheelZoomFactor(event.deltaY, event.deltaMode, 0.0016)
  if (!Number.isFinite(factor) || factor === 1) return
  if (wheelPending) {
    wheelPending.factor *= factor
    wheelPending.x = event.clientX
    wheelPending.y = event.clientY
  } else {
    wheelPending = { factor, x: event.clientX, y: event.clientY }
  }
  if (!wheelRaf) wheelRaf = requestAnimationFrame(flushWheel)
}

function onBackgroundDown(event: PointerEvent): void {
  const target = event.target as Element | null
  if (target?.closest('[data-node],[data-wire],[data-junction],[data-pin]')) return
  if (event.button === 2) return
  pointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
  const point = clientToWorld(event.clientX, event.clientY)
  if (pending.value) {
    pending.value.points.push({ x: snap(point.x), y: snap(point.y) })
    return
  }
  if (props.tool === 'junction' && event.button === 0) {
    const hit = nearestJunctionPoint(props.page, point, 6)
    if (hit) emit('junction-create', hit)
    return
  }
  if (event.button === 0 || event.button === 1) {
    emit('select', null)
    pan.value = { pointerId: event.pointerId, x: event.clientX, y: event.clientY, tx: tx.value, ty: ty.value }
  }
}

function onNodeDown(event: PointerEvent, node: SchematicNode): void {
  if (event.button === 2) return
  pointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
  emit('select', { kind: 'node', id: node.id })
  if (props.tool !== 'select' || event.button !== 0) return
  const world = clientToWorld(event.clientX, event.clientY)
  dragging.value = {
    id: node.id,
    offsetX: world.x - node.x,
    offsetY: world.y - node.y,
    moved: false
  }
  emit('begin-drag')
}

function onPinDown(event: PointerEvent, node: SchematicNode, pinId: string): void {
  if (event.button === 2) return
  event.stopPropagation()
  if (pending.value) {
    if (pending.value.nodeId === node.id && pending.value.pinId === pinId) {
      cancelPending()
      return
    }
    emit('wire-create', {
      fromNodeId: pending.value.nodeId,
      fromPinId: pending.value.pinId,
      toNodeId: node.id,
      toPinId: pinId,
      points: pending.value.points
    })
    setPending(null)
    return
  }
  setPending({ nodeId: node.id, pinId, points: [] })
}

function onWireDown(_event: PointerEvent, wireId: string): void {
  if (props.tool !== 'select') return
  emit('select', { kind: 'wire', id: wireId })
}

function onJunctionDown(_event: PointerEvent, junctionId: string): void {
  if (props.tool !== 'select') return
  emit('select', { kind: 'junction', id: junctionId })
}

function onDrop(event: DragEvent): void {
  const symbolId = event.dataTransfer?.getData('text/plain')?.trim() ?? ''
  if (!symbolId) return
  const point = clientToWorld(event.clientX, event.clientY)
  emit('place-symbol', { symbolId, x: snap(point.x), y: snap(point.y) })
}

function onPointerMove(event: PointerEvent): void {
  const point = clientToWorld(event.clientX, event.clientY)
  cursor.value = { x: snap(point.x), y: snap(point.y) }
  if (pointers.has(event.pointerId)) {
    pointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
  }
  if (pointers.size >= 2) {
    const values = [...pointers.values()].slice(0, 2)
    const dist = Math.hypot(values[0].x - values[1].x, values[0].y - values[1].y)
    const midX = (values[0].x + values[1].x) / 2
    const midY = (values[0].y + values[1].y) / 2
    if (pinchPrev && pinchPrev.dist > 1 && dist > 1) {
      zoomBy(dist / pinchPrev.dist, midX, midY)
    }
    pinchPrev = { dist, midX, midY }
    if (dragging.value) {
      emit('end-drag')
      dragging.value = null
    }
    pan.value = null
    return
  }
  pinchPrev = null
  if (dragging.value) {
    const next = {
      x: snap(point.x - dragging.value.offsetX),
      y: snap(point.y - dragging.value.offsetY)
    }
    dragging.value.moved = true
    emit('node-move', { id: dragging.value.id, ...next })
    return
  }
  if (pan.value && pan.value.pointerId === event.pointerId) {
    tx.value = pan.value.tx + (event.clientX - pan.value.x)
    ty.value = pan.value.ty + (event.clientY - pan.value.y)
  }
}

function onPointerUp(event: PointerEvent): void {
  pointers.delete(event.pointerId)
  if (pointers.size < 2) pinchPrev = null
  if (dragging.value) {
    emit('end-drag')
    dragging.value = null
  }
  if (pan.value && pan.value.pointerId === event.pointerId) pan.value = null
}

function onKeyDown(event: KeyboardEvent): void {
  if (event.key === 'Escape') {
    if (pending.value) setPending(null)
    else emit('select', null)
  }
  if (event.key === 'Enter' && pending.value) setPending(null)
}

function resetView(): void {
  setPending(null)
  requestAnimationFrame(fit)
}

function viewportCenter(): SchematicPoint {
  const rect = wrap.value?.getBoundingClientRect()
  const width = rect?.width ?? 900
  const height = rect?.height ?? 620
  return {
    x: snap((width / 2 - tx.value) / scale.value),
    y: snap((height / 2 - ty.value) / scale.value)
  }
}

watch(
  () => [props.page.id, props.page.paper],
  () => resetView()
)
watch(
  () => props.tool,
  (next) => {
    if (next === 'select') setPending(null)
  }
)
watch(
  () => props.page.nodes,
  (nodes) => {
    if (pending.value && !nodes.some((node) => node.id === pending.value?.nodeId)) setPending(null)
  },
  { deep: false }
)

onMounted(() => {
  window.addEventListener('pointermove', onPointerMove)
  window.addEventListener('pointerup', onPointerUp)
  window.addEventListener('pointercancel', onPointerUp)
  window.addEventListener('keydown', onKeyDown)
  fit()
})

onBeforeUnmount(() => {
  window.removeEventListener('pointermove', onPointerMove)
  window.removeEventListener('pointerup', onPointerUp)
  window.removeEventListener('pointercancel', onPointerUp)
  window.removeEventListener('keydown', onKeyDown)
  if (wheelRaf) {
    cancelAnimationFrame(wheelRaf)
    wheelRaf = 0
    wheelPending = null
  }
})

defineExpose({ resetView, fit, viewportCenter, cancelPending })
</script>

<template>
  <div ref="wrap" class="ed-canvas" @contextmenu.prevent="cancelPending" @dragover.prevent @drop="onDrop">
    <svg class="ed-svg" @wheel.prevent="onWheel" @pointerdown="onBackgroundDown">
      <defs>
        <pattern id="ed-grid" :width="gridSize" :height="gridSize" patternUnits="userSpaceOnUse">
          <path :d="`M ${gridSize} 0 L 0 0 0 ${gridSize}`" fill="none" stroke="#e5e7eb" stroke-width="1" />
        </pattern>
        <marker id="ed-arrow" markerWidth="6" markerHeight="6" refX="5" refY="3" orient="auto">
          <path d="M0,0 L6,3 L0,6 z" fill="#3b6ea5" />
        </marker>
      </defs>
      <g ref="worldRef">
        <rect x="0" y="0" :width="size.width" :height="size.height" fill="#ffffff" stroke="#9ca3af" stroke-width="1.2" />
        <rect x="0" y="0" :width="size.width" :height="size.height" fill="url(#ed-grid)" pointer-events="none" />
        <rect x="5" y="5" :width="size.width - 10" :height="size.height - 10" fill="none" stroke="#6b7280" stroke-width="0.7" pointer-events="none" />

        <g v-for="wire in page.wires" :key="wire.id" data-wire>
          <polyline
            :points="toPoints(wirePolyline(page, wire))"
            fill="none"
            stroke="transparent"
            stroke-width="6"
            pointer-events="stroke"
            @pointerdown.stop="onWireDown($event, wire.id)"
          />
          <polyline
            :points="toPoints(wirePolyline(page, wire))"
            fill="none"
            :stroke="selected?.kind === 'wire' && selected.id === wire.id ? '#3b6ea5' : '#1f2937'"
            :stroke-width="selected?.kind === 'wire' && selected.id === wire.id ? 2.4 : 1.6"
            stroke-linecap="round"
            stroke-linejoin="round"
            pointer-events="none"
          />
        </g>

        <g v-for="label in page.netLabels" :key="label.id" pointer-events="none">
          <template v-for="wire in [page.wires.find((item) => item.id === label.wireId)]" :key="label.id + wire?.id">
            <g v-if="wire" :transform="`translate(${polylineMidpoint(wirePolyline(page, wire)).x} ${polylineMidpoint(wirePolyline(page, wire)).y})`">
              <rect :x="-(Math.max(22, label.text.length * 12) / 2)" y="-16" :width="Math.max(22, label.text.length * 12)" height="28" rx="5" fill="#eef4fb" stroke="#3b6ea5" stroke-width="1" />
              <text x="0" y="2" text-anchor="middle" font-size="14" font-weight="700" fill="#3b6ea5">{{ label.text }}</text>
            </g>
          </template>
        </g>

        <circle
          v-for="junction in page.junctions"
          :key="junction.id"
          data-junction
          :cx="junction.x"
          :cy="junction.y"
          :r="selected?.kind === 'junction' && selected.id === junction.id ? 9 : 7"
          :fill="selected?.kind === 'junction' && selected.id === junction.id ? '#3b6ea5' : '#1f2937'"
          @pointerdown.stop="onJunctionDown($event, junction.id)"
        />

        <g
          v-for="node in page.nodes"
          :key="node.id"
          data-node
          :transform="`translate(${node.x} ${node.y})`"
          class="ed-node"
          @pointerdown.stop="onNodeDown($event, node)"
        >
          <g :transform="`rotate(${node.rotation}) scale(${node.mirror ? -1 : 1} 1)`">
            <rect
              :x="-NODE_WIDTH / 2"
              :y="-NODE_HEIGHT / 2"
              :width="NODE_WIDTH"
              :height="NODE_HEIGHT"
              rx="4"
              :fill="selected?.kind === 'node' && selected.id === node.id ? '#eef4fb' : '#ffffff'"
              :stroke="selected?.kind === 'node' && selected.id === node.id ? '#3b6ea5' : '#1f2937'"
              :stroke-width="selected?.kind === 'node' && selected.id === node.id ? 2.4 : 1.4"
            />
            <g
              :transform="`translate(${-NODE_WIDTH * 0.42} ${-NODE_HEIGHT * 0.36}) scale(${(NODE_WIDTH * 0.36) / 24})`"
              fill="none"
              stroke="#1f2937"
              stroke-width="1.35"
              stroke-linecap="round"
              stroke-linejoin="round"
              pointer-events="none"
              v-html="symbolMarkup(symbolMap.get(node.symbolId))"
            ></g>
            <template v-for="pin in node.pins" :key="pin">
              <circle
                v-if="pinAnchorLocal(node, pin)"
                data-pin
                :cx="pinAnchorLocal(node, pin)?.x"
                :cy="pinAnchorLocal(node, pin)?.y"
                r="3.4"
                :fill="pending?.nodeId === node.id && pending.pinId === pin ? '#e08a2e' : '#3b6ea5'"
                stroke="#ffffff"
                stroke-width="1"
                @pointerdown.stop="onPinDown($event, node, pin)"
              />
              <text
                v-if="pinAnchorLocal(node, pin)"
                :x="(pinAnchorLocal(node, pin)?.x ?? 0) + ((pinAnchorLocal(node, pin)?.x ?? 0) < 0 ? 5 : -5)"
                :y="(pinAnchorLocal(node, pin)?.y ?? 0) + 2.2"
                :text-anchor="(pinAnchorLocal(node, pin)?.x ?? 0) < 0 ? 'start' : 'end'"
                font-size="5.2"
                fill="#6b7280"
                pointer-events="none"
              >{{ pin }}</text>
            </template>
          </g>
          <text :x="0" :y="-NODE_HEIGHT / 2 - 5" text-anchor="middle" font-size="9.5" font-weight="700" fill="#1f2937" pointer-events="none">{{ node.ref || node.id }}</text>
          <text :x="0" :y="NODE_HEIGHT / 2 + 11" text-anchor="middle" font-size="7.5" fill="#6b7280" pointer-events="none">{{ node.name }}</text>
        </g>

        <polyline
          v-if="pendingPolyline"
          :points="pendingPolyline"
          fill="none"
          stroke="#3b6ea5"
          stroke-width="1.8"
          stroke-dasharray="6 4"
          pointer-events="none"
        />
        <circle v-if="pending && pending.points.length" :cx="cursor.x" :cy="cursor.y" r="2.6" fill="#e08a2e" pointer-events="none" />
      </g>
    </svg>
    <div class="ed-zoom">
      <button type="button" title="放大" @click="zoomBy(1.2)">＋</button>
      <button type="button" title="缩小" @click="zoomBy(1 / 1.2)">－</button>
      <button type="button" title="适应纸张" @click="fit">适应</button>
    </div>
  </div>
</template>

<style scoped>
.ed-canvas {
  position: relative;
  flex: 1 1 auto;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  background: #e8edf3;
  touch-action: none;
  user-select: none;
}
.ed-svg {
  display: block;
  width: 100%;
  height: 100%;
  touch-action: none;
}
.ed-node {
  cursor: move;
}
.ed-zoom {
  position: absolute;
  right: 12px;
  bottom: 12px;
  display: flex;
  gap: 6px;
  padding: 5px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 10px;
  background: rgba(255, 255, 255, 0.92);
  box-shadow: 0 4px 14px rgba(15, 23, 42, 0.12);
}
.ed-zoom button {
  min-width: 34px;
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--border, #d6dce6);
  border-radius: 7px;
  background: #fff;
  color: var(--text, #1f2937);
  font: inherit;
  cursor: pointer;
}
.ed-zoom button:hover {
  border-color: var(--accent, #3b6ea5);
  color: var(--accent, #3b6ea5);
}
</style>