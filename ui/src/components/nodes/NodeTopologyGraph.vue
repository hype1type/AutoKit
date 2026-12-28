<script setup lang="ts">
import { computed } from 'vue'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../../api/harness'
import {
  buildTopologyGraph,
  formatTopologyLengthCompact,
  layoutTopologyTree,
  topologyKindClass,
  topologyPathIds,
  truncateLabel
} from '../../ui/nodeTopologyViews'

const props = defineProps<{
  mode: 'tree' | 'ortho'
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  connectors: ConnectorRow[]
  selectedId: string
}>()

const emit = defineEmits<{ (event: 'select', id: string): void }>()

const graph = computed(() => buildTopologyGraph(props.nodes, props.segments, props.connectors))
const layout = computed(() =>
  layoutTopologyTree(
    graph.value,
    props.mode === 'ortho'
      ? { nodeWidth: 142, nodeHeight: 48, gapX: 54, rowHeight: 74 }
      : { nodeWidth: 136, nodeHeight: 46, gapX: 44, rowHeight: 68 }
  )
)
const pathIds = computed(() => topologyPathIds(graph.value, props.selectedId))

interface EdgeView {
  id: string
  d: string
  label: string
  labelX: number
  labelY: number
  active: boolean
  headX: number
  headY: number
}

const edgeViews = computed<EdgeView[]>(() => {
  const positions = new Map(layout.value.nodes.map((node) => [node.id, node]))
  const result: EdgeView[] = []
  for (const point of layout.value.nodes) {
    const node = graph.value.byId.get(point.id)
    const parent = point.parentId ? positions.get(point.parentId) : undefined
    if (!node || !parent) continue
    const x1 = parent.x + layout.value.nodeWidth
    const y1 = parent.y + layout.value.nodeHeight / 2
    const x2 = point.x
    const y2 = point.y + layout.value.nodeHeight / 2
    const active = pathIds.value.has(point.id) && pathIds.value.has(point.parentId)
    const label = formatTopologyLengthCompact(node.lengthMm)
    let d: string
    let labelX: number
    let labelY: number
    if (props.mode === 'ortho') {
      const midX = x1 + Math.max(24, (x2 - x1) * 0.5)
      d = `M ${x1} ${y1} H ${midX} V ${y2} H ${x2}`
      labelX = (x1 + midX) / 2
      labelY = y1 - 7
    } else {
      const dx = Math.max(26, (x2 - x1) * 0.52)
      d = `M ${x1} ${y1} C ${x1 + dx} ${y1}, ${x2 - dx} ${y2}, ${x2} ${y2}`
      labelX = (x1 + x2) / 2
      labelY = (y1 + y2) / 2 - 6
    }
    result.push({ id: node.id, d, label, labelX, labelY, active, headX: x1, headY: y1 })
  }
  return result
})

const canvasHeight = computed(() => layout.value.height + (props.mode === 'ortho' ? 14 : 0))
</script>

<template>
  <div class="tg-root">
    <div class="tg-scroll">
      <svg
        class="tg-svg"
        :width="layout.width"
        :height="canvasHeight"
        :viewBox="`0 0 ${layout.width} ${canvasHeight}`"
        role="img"
        :aria-label="mode === 'ortho' ? '拓扑节点正交拓扑图' : '拓扑节点树形图'"
      >
        <defs v-if="mode === 'ortho'">
          <pattern id="nt-ortho-grid" width="20" height="20" patternUnits="userSpaceOnUse">
            <path d="M 20 0 L 0 0 0 20" fill="none" stroke="var(--color-border-lighter)" stroke-width="1" />
          </pattern>
        </defs>
        <rect
          v-if="mode === 'ortho'"
          x="0"
          y="0"
          :width="layout.width"
          :height="canvasHeight"
          fill="url(#nt-ortho-grid)"
        />
        <g>
          <template v-for="edge in edgeViews" :key="`e-${edge.id}`">
            <path class="tg-edge" :class="{ active: edge.active }" :d="edge.d" stroke-linejoin="round" />
            <circle
              v-if="mode === 'ortho'"
              :cx="edge.headX"
              :cy="edge.headY"
              :r="edge.active ? 3 : 2.3"
              class="tg-joint"
              :class="{ active: edge.active }"
            />
            <text class="tg-edge-label" :x="edge.labelX" :y="edge.labelY" text-anchor="middle">
              {{ edge.label }}
            </text>
          </template>
        </g>
        <g>
          <g
            v-for="point in layout.nodes"
            :key="point.id"
            class="tg-node"
            :class="[
              topologyKindClass(graph.byId.get(point.id)?.kind ?? ''),
              { selected: selectedId === point.id }
            ]"
            :transform="`translate(${point.x} ${point.y})`"
            role="button"
            tabindex="0"
            :aria-label="`${graph.byId.get(point.id)?.kind ?? ''} ${graph.byId.get(point.id)?.label ?? ''}`"
            :aria-pressed="selectedId === point.id"
            @click="emit('select', point.id)"
            @keydown.enter="emit('select', point.id)"
            @keydown.space.prevent="emit('select', point.id)"
          >
            <title>
              {{ graph.byId.get(point.id)?.kind }} · {{ graph.byId.get(point.id)?.label }}
              {{ graph.byId.get(point.id)?.parentId ? `｜上级：${graph.byId.get(point.id)?.parentLabel}` : '｜起点' }}
            </title>
            <rect
              v-if="selectedId === point.id"
              class="tg-halo"
              x="-4"
              y="-4"
              :width="layout.nodeWidth + 8"
              :height="layout.nodeHeight + 8"
              rx="9"
            />
            <rect
              class="tg-card"
              x="0"
              y="0"
              :width="layout.nodeWidth"
              :height="layout.nodeHeight"
              :rx="mode === 'ortho' ? 6 : 8"
              :stroke-width="selectedId === point.id ? 2 : 1.2"
              :stroke-dasharray="graph.byId.get(point.id)?.isConnector ? '4 3' : undefined"
            />
            <template v-if="mode === 'ortho'">
              <g class="tg-icon" transform="translate(10 12)">
                <template v-if="graph.byId.get(point.id)?.kind === '接插件'">
                  <rect x="0" y="0" width="17" height="20" rx="3" fill="var(--color-surface)" stroke="var(--color-text-muted)" stroke-width="1.3" stroke-dasharray="3 2" />
                  <circle cx="5" cy="6" r="1.2" fill="var(--color-text-muted)" />
                  <circle cx="12" cy="6" r="1.2" fill="var(--color-text-muted)" />
                  <circle cx="5" cy="13" r="1.2" fill="var(--color-text-muted)" />
                  <circle cx="12" cy="13" r="1.2" fill="var(--color-text-muted)" />
                </template>
                <template v-else-if="graph.byId.get(point.id)?.kind === '分支点'">
                  <circle cx="9" cy="9" r="8" fill="var(--color-warning-soft)" stroke="var(--color-warning)" stroke-width="2.4" />
                  <circle cx="9" cy="9" r="2.6" fill="var(--color-warning)" />
                </template>
                <template v-else-if="graph.byId.get(point.id)?.kind === '过孔'">
                  <circle cx="9" cy="9" r="8" fill="var(--color-success-soft)" stroke="var(--color-success)" stroke-width="1.8" />
                  <circle cx="9" cy="9" r="3.6" fill="var(--color-surface)" stroke="var(--color-success)" stroke-width="1.5" />
                </template>
                <template v-else>
                  <rect x="2" y="2" width="14" height="14" rx="2" transform="rotate(45 9 9)" fill="var(--color-surface-muted)" stroke="var(--color-text-muted)" stroke-width="1.7" />
                </template>
              </g>
              <text class="tg-kicker" x="36" y="17">{{ graph.byId.get(point.id)?.kind }}</text>
              <text
                class="tg-name"
                :class="{ readonly: graph.byId.get(point.id)?.isConnector }"
                x="36"
                y="34"
              >
                {{ truncateLabel(graph.byId.get(point.id)?.label ?? '', 7) }}
              </text>
            </template>
            <template v-else>
              <text class="tg-kicker" x="11" y="15">{{ graph.byId.get(point.id)?.kind }}</text>
              <text
                class="tg-name"
                :class="{ readonly: graph.byId.get(point.id)?.isConnector }"
                x="11"
                y="33"
              >
                {{ truncateLabel(graph.byId.get(point.id)?.label ?? '', 8) }}
              </text>
            </template>
          </g>
        </g>
      </svg>
    </div>
    <div class="tg-hint">
      <template v-if="mode === 'ortho'">
        折线拐弯表示分支走向；连线旁数字为分支段长度（mm）。拖动画布查看整张拓扑。
      </template>
      <template v-else>
        按走向层级从左到右展开；连线旁数字为分支段长度（mm）。点击任意节点选中，右侧检查器同步。
      </template>
    </div>
  </div>
</template>

<style scoped>
.tg-root { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.tg-scroll { flex: 1; min-height: 0; overflow: auto; padding: var(--space-3); -webkit-overflow-scrolling: touch; touch-action: pan-x pan-y; }
.tg-svg { display: block; user-select: none; }
.tg-edge { fill: none; stroke: var(--color-border); stroke-width: 1.7; }
.tg-edge.active { stroke: var(--color-accent); stroke-width: 2.8; }
.tg-joint { fill: var(--color-border-strong); }
.tg-joint.active { fill: var(--color-accent); }
.tg-edge-label { fill: var(--color-text-muted); font-size: var(--font-size-2xs); paint-order: stroke; stroke: var(--color-surface); stroke-width: 3.5px; stroke-linejoin: round; font-variant-numeric: tabular-nums; }
.tg-node { cursor: pointer; outline: none; }
.tg-node:focus-visible .tg-halo { stroke: var(--color-accent); stroke-width: 2; }
.tg-halo { fill: none; stroke: var(--color-accent); stroke-opacity: 0.24; stroke-width: 4; }
.tg-card { fill: var(--color-surface); stroke: var(--color-border); transition: stroke 120ms ease; }
.tg-node:hover .tg-card { stroke: var(--color-border-strong); }
.tg-node.branch .tg-card { fill: var(--color-warning-soft); stroke: var(--color-warning); stroke-opacity: 0.55; }
.tg-node.grommet .tg-card { fill: var(--color-success-soft); stroke: var(--color-success); stroke-opacity: 0.55; }
.tg-node.fixed .tg-card { fill: var(--color-surface-subtle); stroke: var(--color-text-faint); }
.tg-node.connector .tg-card { fill: var(--color-surface-muted); stroke: var(--color-border); }
.tg-node.selected .tg-card { stroke: var(--color-accent) !important; stroke-opacity: 1; }
.tg-kicker { fill: var(--color-text-faint); font-size: 10px; }
.tg-name { fill: var(--color-text); font-size: 12.5px; font-weight: var(--font-weight-semibold); }
.tg-name.readonly { fill: var(--color-text-muted); font-weight: var(--font-weight-medium); }
.tg-node.selected .tg-name { fill: var(--color-accent-deep); }
.tg-hint { flex: 0 0 auto; padding: var(--space-2) var(--space-4) var(--space-4); color: var(--color-text-muted); font-size: var(--font-size-xs); line-height: var(--line-height-ui); border-top: 1px solid var(--color-border-subtle); }
</style>
