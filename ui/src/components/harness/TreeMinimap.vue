<script setup lang="ts">
/**
 * 走向画布浮层小地图。
 *
 * 二维等比缩绘：主干 / 侧枝、节点类型、当前视口框都在图里。
 * 点一下把小地图中心挪过去；按住视口框拖动则平移主画布，拖动时保留抓取偏移不跳。
 * 整棵树已经在一屏内时自动收起，只留「小地图」按钮；任何时候都能手动关。
 */
import { computed, ref, watch } from 'vue'

import type { TreeNodeRow } from '../../api/harness'
import type { FlowLayout } from '../../ui/harnessTree'
import {
  clampViewportTopLeft,
  contentFitsViewport,
  miniToWorld,
  miniTransform,
  viewportMiniRect,
  worldToMini,
  type MiniPoint,
  type WorldViewport
} from '../../ui/treeMinimap'

const props = defineProps<{
  layout: FlowLayout
  nodes: TreeNodeRow[]
  selectedId?: string
  focusId?: string
  /** 主画布当前可见的内容区域（世界坐标）。 */
  view: WorldViewport
  /** 主画布缩放倍数。 */
  zoom: number
  /** 切换线束 / 重读时恢复自动模式。 */
  resetKey?: string
}>()

const emit = defineEmits<{
  pan: [payload: { tx: number; ty: number }]
}>()

const MAP_W = 188
const MAP_H = 104

const svg = ref<SVGSVGElement | null>(null)
const mode = ref<'auto' | 'open' | 'closed'>('auto')
const dragging = ref(false)

const transform = computed(() =>
  miniTransform(props.layout.width, props.layout.height, MAP_W, MAP_H)
)
const points = computed(() => new Map(props.layout.nodes.map((node) => [node.id, node])))
const kindById = computed(() => new Map(props.nodes.map((node) => [node.id, node.kind])))
const trunkSet = computed(() => new Set(props.layout.trunkOrder))
const fits = computed(() =>
  contentFitsViewport(props.view, props.layout.width, props.layout.height)
)
const open = computed(
  () => mode.value === 'open' || dragging.value || (mode.value === 'auto' && !fits.value)
)

const edges = computed(() =>
  props.layout.edges.flatMap((edge) => {
    const from = points.value.get(edge.from)
    const to = points.value.get(edge.to)
    if (!from || !to) return []
    const a = worldToMini(from.x, from.y, transform.value)
    const b = worldToMini(to.x, to.y, transform.value)
    return [
      {
        id: edge.id,
        x1: a.x,
        y1: a.y,
        x2: b.x,
        y2: b.y,
        trunk: edge.trunk,
        on: props.selectedId === edge.id
      }
    ]
  })
)

const markers = computed(() =>
  props.layout.nodes.map((node) => {
    const p = worldToMini(node.x, node.y, transform.value)
    return {
      id: node.id,
      x: p.x,
      y: p.y,
      kind: kindById.value.get(node.id) ?? '分支点',
      plug: kindById.value.get(node.id) === '接插件',
      grom: kindById.value.get(node.id) === '过孔',
      fix: kindById.value.get(node.id) === '固定点',
      trunk: trunkSet.value.has(node.id),
      focus: node.id === props.focusId,
      selected: node.id === props.selectedId
    }
  })
)

const viewRect = computed(() =>
  viewportMiniRect(props.view, props.layout.width, props.layout.height, transform.value)
)
const rawViewport = computed(() => {
  const t = transform.value
  return {
    x: t.offsetX + props.view.x * t.scale,
    y: t.offsetY + props.view.y * t.scale,
    width: props.view.width * t.scale,
    height: props.view.height * t.scale
  }
})

watch(
  () => props.resetKey,
  () => {
    mode.value = 'auto'
    drag = null
    dragging.value = false
  }
)

// ───────────────────────────── 指针：点跳 + 拖视口 ─────────────────────────────

interface DragState {
  pointerId: number
  grabX: number
  grabY: number
}
let drag: DragState | null = null

function localPoint(event: PointerEvent): MiniPoint {
  const el = svg.value
  if (!el) return { x: 0, y: 0 }
  const rect = el.getBoundingClientRect()
  if (rect.width <= 0 || rect.height <= 0) return { x: 0, y: 0 }
  return {
    x: ((event.clientX - rect.left) / rect.width) * MAP_W,
    y: ((event.clientY - rect.top) / rect.height) * MAP_H
  }
}

function panToWorld(left: number, top: number): void {
  const next = clampViewportTopLeft(
    left,
    top,
    props.view.width,
    props.view.height,
    props.layout.width,
    props.layout.height
  )
  emit('pan', { tx: -next.x * props.zoom, ty: -next.y * props.zoom })
}

function onDown(event: PointerEvent): void {
  if (event.pointerType === 'mouse' && event.button !== 0) return
  event.stopPropagation()
  event.preventDefault()
  const p = localPoint(event)
  const world = miniToWorld(p.x, p.y, transform.value)
  const raw = rawViewport.value
  const inside =
    p.x >= raw.x && p.x <= raw.x + raw.width && p.y >= raw.y && p.y <= raw.y + raw.height
  if (inside) {
    drag = {
      pointerId: event.pointerId,
      grabX: world.x - props.view.x,
      grabY: world.y - props.view.y
    }
  } else {
    drag = {
      pointerId: event.pointerId,
      grabX: props.view.width / 2,
      grabY: props.view.height / 2
    }
    panToWorld(world.x - drag.grabX, world.y - drag.grabY)
  }
  dragging.value = true
  svg.value?.setPointerCapture(event.pointerId)
}

function onMove(event: PointerEvent): void {
  if (!drag || drag.pointerId !== event.pointerId) return
  event.stopPropagation()
  event.preventDefault()
  const p = localPoint(event)
  const world = miniToWorld(p.x, p.y, transform.value)
  panToWorld(world.x - drag.grabX, world.y - drag.grabY)
}

function onUp(event: PointerEvent): void {
  if (!drag || drag.pointerId !== event.pointerId) return
  event.stopPropagation()
  drag = null
  dragging.value = false
  if (svg.value?.hasPointerCapture(event.pointerId)) {
    svg.value.releasePointerCapture(event.pointerId)
  }
}
</script>

<template>
  <div class="minimap-wrap">
    <button
      v-if="!open"
      type="button"
      class="mini-toggle"
      title="展开小地图"
      @pointerdown.stop
      @click="mode = 'open'"
    >
      小地图
    </button>

    <section v-else class="minimap" aria-label="走向小地图">
      <header class="m-head">
        <span>小地图</span>
        <button
          type="button"
          class="m-close"
          title="收起小地图"
          aria-label="收起小地图"
          @pointerdown.stop
          @click="mode = 'closed'"
        >
          ×
        </button>
      </header>
      <svg
        ref="svg"
        class="m-svg"
        :viewBox="`0 0 ${MAP_W} ${MAP_H}`"
        preserveAspectRatio="xMidYMid meet"
        @pointerdown="onDown"
        @pointermove="onMove"
        @pointerup="onUp"
        @pointercancel="onUp"
      >
        <line
          v-for="edge in edges"
          :key="edge.id"
          class="m-edge"
          :class="{ trunk: edge.trunk, on: edge.on }"
          :x1="edge.x1"
          :y1="edge.y1"
          :x2="edge.x2"
          :y2="edge.y2"
        />

        <template v-for="marker in markers" :key="marker.id">
          <rect
            v-if="marker.plug"
            class="m-mark plug"
            :class="{ on: marker.selected, focus: marker.focus }"
            :x="marker.x - 2.6"
            :y="marker.y - 2.6"
            width="5.2"
            height="5.2"
            rx="0.9"
          />
          <rect
            v-else-if="marker.fix"
            class="m-mark fix"
            :class="{ on: marker.selected, focus: marker.focus }"
            :x="marker.x - 2"
            :y="marker.y - 2"
            width="4"
            height="4"
            rx="0.6"
          />
          <circle
            v-else-if="marker.grom"
            class="m-mark grom"
            :class="{ on: marker.selected, focus: marker.focus }"
            :cx="marker.x"
            :cy="marker.y"
            r="2.8"
          />
          <circle
            v-else
            class="m-mark junc"
            :class="{ on: marker.selected, focus: marker.focus, trunk: marker.trunk }"
            :cx="marker.x"
            :cy="marker.y"
            r="2.8"
          />
        </template>

        <rect
          v-if="viewRect.width > 0 && viewRect.height > 0"
          class="mvp"
          :x="viewRect.x"
          :y="viewRect.y"
          :width="viewRect.width"
          :height="viewRect.height"
        />
      </svg>
    </section>
  </div>
</template>

<style scoped>
.minimap-wrap {
  position: absolute;
  left: 12px;
  bottom: 12px;
  z-index: 3;
  pointer-events: none;
}

.mini-toggle {
  pointer-events: auto;
  height: calc(var(--control-h-xl) - 4px);
  padding: 0 var(--space-3);
  border: 1px solid var(--border);
  border-radius: var(--radius-pill);
  background: rgba(255, 255, 255, 0.94);
  color: var(--muted);
  font: inherit;
  font-size: var(--font-size-xs);
  box-shadow: var(--shadow-md);
  cursor: pointer;
}

.mini-toggle:hover {
  color: var(--accent-deep);
  background: var(--panel);
}

.minimap {
  pointer-events: auto;
  width: 188px;
  overflow: hidden;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: rgba(255, 255, 255, 0.96);
  box-shadow: var(--shadow-md);
}

.m-head {
  display: flex;
  align-items: center;
  height: 22px;
  padding: 0 4px 0 8px;
  border-bottom: 1px solid var(--border);
  color: var(--hint-text);
  font-size: var(--font-size-2xs);
}

.m-head span {
  flex: 1;
  min-width: 0;
}

.m-close {
  width: 20px;
  height: 20px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: var(--radius-pill);
  background: transparent;
  color: var(--muted);
  font: inherit;
  font-size: var(--font-size-md);
  line-height: 1;
  cursor: pointer;
}

.m-close:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.m-svg {
  display: block;
  width: 100%;
  aspect-ratio: 188 / 104;
  touch-action: none;
  cursor: crosshair;
}

.m-edge {
  stroke: var(--border-strong, #cbd3df);
  stroke-width: 1;
  stroke-linecap: round;
  fill: none;
}

.m-edge.trunk {
  stroke-width: 1.7;
}

.m-edge.on {
  stroke: var(--accent);
  stroke-width: 2;
}

.m-mark {
  fill: var(--panel);
  stroke: var(--muted);
  stroke-width: 1;
}

.m-mark.plug {
  fill: var(--accent-soft);
  stroke: var(--accent);
}

.m-mark.junc.trunk {
  fill: var(--muted);
  stroke: var(--muted);
}

.m-mark.grom {
  fill: var(--panel);
  stroke: var(--muted);
}

.m-mark.on {
  fill: var(--accent-deep);
  stroke: var(--accent-deep);
}

.m-mark.focus {
  stroke: var(--accent-deep);
  stroke-width: 1.4;
}

.mvp {
  fill: var(--accent);
  fill-opacity: 0.1;
  stroke: var(--accent);
  stroke-width: 1;
  pointer-events: none;
}

@media (max-width: 480px) {
  .minimap {
    width: 164px;
  }
}
</style>
