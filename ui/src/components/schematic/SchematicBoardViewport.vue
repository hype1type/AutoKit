<script setup lang="ts">
/**
 * 画板世界坐标层：图框 / 分区 / 泳道底图、网络表、导线、元件、对齐参考线和框选选框。
 * 只负责按 props 渲染并向上抛事件，不持有版面状态。
 */
import { computed, ref } from 'vue'

import type { BoardGuides } from '../../ui/boardArrange'
import type { DrawingMeta } from '../../ui/drawingSheet'
import type { BoardModel, BoardNode, BoardView } from '../../ui/schematicBoard'
import type { BoardGeometry, BoardPositions, RenderedBoardEdge } from '../../ui/schematicBoardLayout'
import type { NetTableLayout } from '../../ui/schematicBoardNetTable'
import type { BoardSelection } from '../../ui/schematicBoardPick'
import type { SchematicPalette } from '../../ui/schematicStyle'
import { wireColor } from '../../ui/schematicStyle'
import SchematicBoardEdge from './SchematicBoardEdge.vue'
import SchematicBoardNetTable from './SchematicBoardNetTable.vue'
import SchematicBoardNode from './SchematicBoardNode.vue'
import SchematicBoardSheetChrome from './SchematicBoardSheetChrome.vue'

const props = defineProps<{
  model: BoardModel
  view: BoardView
  geometry: BoardGeometry
  bounds: { width: number; height: number }
  positions: BoardPositions
  visibleNodes: BoardNode[]
  visibleWires: RenderedBoardEdge[]
  netLayout: NetTableLayout
  isNetTable: boolean
  exporting: boolean
  focusNet: string
  palette: SchematicPalette
  sheetMeta: DrawingMeta
  showGrid: boolean
  gridPatternId: string
  selection: BoardSelection
  selectedNodeKeys: string[]
  lockedKeys: string[]
  selectedWireId: string
  activeWireIds: string[]
  tracedSpliceKeys: string[]
  tracedWireIds: Set<string>
  tracedLogicalIds: Set<string>
  issueWireIds: Set<string>
  focusWireIds: Set<string>
  focusNodeIds: Set<string>
  hasActiveNet: boolean
  wireTagsByEnd: Record<string, { id: string; no: string }[]>
  guides: BoardGuides
}>()

const emit = defineEmits<{
  (e: 'pick', sel: BoardSelection): void
  (e: 'focus-net', id: string): void
  (e: 'pick-wire', id: string): void
  (e: 'pick-logical', id: string): void
  (e: 'pick-pin', key: string, pin: string): void
  (e: 'select-node', key: string, event: MouseEvent): void
  (e: 'start-node-drag', event: PointerEvent, key: string): void
  (e: 'node-context', event: MouseEvent, key: string): void
}>()

const wireMap = computed(() => new Map(props.model.wires.map((wire) => [wire.id, wire])))
const lockedSet = computed(() => new Set(props.lockedKeys))
const root = ref<SVGGElement | null>(null)
defineExpose({ root })

function edgeColor(wireId: string): string {
  const wire = wireMap.value.get(wireId)
  return wire ? wireColor(wire.color, props.palette.dark) : ''
}

function edgeDimmed(kind: string, wireId: string): boolean {
  if (props.hasActiveNet) {
    if (kind !== 'wire') return true
    return !props.focusWireIds.has(wireId)
  }
  if (props.selection?.kind === 'logical') {
    // 逻辑导线点选后只高亮追踪到的那条逻辑链，其它逻辑线置淡。
    if (kind !== 'logical') return false
    return !props.tracedLogicalIds.has(wireId)
  }
  // 追踪物理导线时逻辑线保留但置淡，避免抢主通路。
  if (props.selectedWireId && kind === 'logical') return true
  return false
}

function isEdgeSelected(edge: RenderedBoardEdge): boolean {
  if (props.exporting) return false
  if (edge.kind === 'wire') return props.selection?.kind === 'wire' && props.selection.id === edge.wireId
  if (edge.kind === 'logical') return props.selection?.kind === 'logical' && props.selection.id === edge.wireId
  return false
}

function isEdgeFocused(edge: RenderedBoardEdge): boolean {
  if (edge.kind === 'wire') return props.focusWireIds.has(edge.wireId) || props.tracedWireIds.has(edge.wireId)
  if (edge.kind === 'logical') return props.tracedLogicalIds.has(edge.wireId)
  return false
}

function pickEdge(edge: RenderedBoardEdge, id: string): void {
  if (edge.kind === 'logical') emit('pick-logical', id)
  else emit('pick-wire', id)
}

function nodeOpacity(key: string): number {
  if (!props.hasActiveNet) return 1
  return props.focusNodeIds.has(key) ? 1 : 0.32
}

function isNodeSelected(key: string): boolean {
  if (props.selectedNodeKeys.includes(key)) return true
  const sel = props.selection
  return (sel?.kind === 'node' || sel?.kind === 'pin') && sel.key === key
}
</script>

<template>
  <g ref="root" class="viewport">
    <!-- 图纸：传统电气原理图底图 -->
    <SchematicBoardSheetChrome
      v-if="view === 'sheet'"
      :model="model"
      :width="bounds.width"
      :height="bounds.height"
      :palette="palette"
      :meta="sheetMeta"
    />

    <!-- 模块化图纸：四区模块底图 -->
    <template v-else-if="view === 'blocks'">
      <g v-for="zone in geometry.blocks" :key="zone.key" :data-zone="zone.key" pointer-events="none">
        <rect
          :x="zone.x"
          :y="zone.y"
          :width="zone.width"
          :height="zone.height"
          rx="14"
          :fill="palette.panel"
          :stroke="palette.border"
          stroke-width="1.1"
        />
        <rect :x="zone.x + 16" :y="zone.y + 15" width="3" height="34" rx="1.5" :fill="palette.accent" />
        <text :x="zone.x + 27" :y="zone.y + 25" :fill="palette.text" font-size="12.5" font-weight="700">
          {{ zone.no }}　{{ zone.label }}
        </text>
        <text :x="zone.x + 27" :y="zone.y + 41" :fill="palette.muted" font-size="9.5">{{ zone.sub }}</text>
        <line :x1="zone.x + 16" :y1="zone.y + 50" :x2="zone.x + zone.width - 16" :y2="zone.y + 50" :stroke="palette.border" stroke-width="0.8" />
      </g>
    </template>

    <!-- 泳道底图（网络优先模式是表，不画泳道） -->
    <template v-else-if="!isNetTable">
      <g v-for="lane in geometry.lanes" :key="lane.key" pointer-events="none">
        <rect
          x="24"
          :y="lane.y"
          :width="Math.max(200, bounds.width - 48)"
          :height="Math.max(60, lane.height)"
          rx="12"
          :fill="palette.panel"
          :stroke="palette.border"
          stroke-width="1"
          opacity="0.7"
        />
        <text x="42" :y="lane.y + 21" :fill="palette.muted" font-size="11" font-weight="700">{{ lane.label }}</text>
      </g>
    </template>

    <!-- 网格底纹：在分区 / 图框之上、导线与元件之下，只在工作界面显示 -->
    <rect
      v-if="!exporting && showGrid && !isNetTable"
      class="board-grid"
      x="0"
      y="0"
      :width="bounds.width"
      :height="bounds.height"
      :fill="`url(#${gridPatternId})`"
      pointer-events="none"
    />

    <!-- 泳道 / 网络优先：网络表 -->
    <SchematicBoardNetTable
      v-if="isNetTable"
      :model="model"
      :layout="netLayout"
      :palette="palette"
      :selection="selection"
      :focus-net="focusNet"
      @pick="emit('pick', $event)"
      @focus-net="emit('focus-net', $event)"
    />

    <template v-else>
      <!-- 导线底衬：整层先画，交叉处不会把先画的线盖断 -->
      <SchematicBoardEdge
        v-for="edge in visibleWires"
        :key="'halo-' + edge.key"
        phase="halo"
        :edge="edge"
        :color="edge.kind === 'wire' ? edgeColor(edge.wireId) : ''"
        :label-visible="true"
        :selected="isEdgeSelected(edge)"
        :focused="isEdgeFocused(edge)"
        :dimmed="edgeDimmed(edge.kind, edge.wireId)"
        :issue="edge.kind === 'wire' && issueWireIds.has(edge.wireId)"
        :palette="palette"
        @pick="pickEdge(edge, $event)"
      />
      <!-- 导线本体：只画可点击的线，标签统一放到最上层 -->
      <SchematicBoardEdge
        v-for="edge in visibleWires"
        :key="edge.key"
        phase="line"
        :edge="edge"
        :color="edge.kind === 'wire' ? edgeColor(edge.wireId) : ''"
        :label-visible="true"
        :selected="isEdgeSelected(edge)"
        :focused="isEdgeFocused(edge)"
        :dimmed="edgeDimmed(edge.kind, edge.wireId)"
        :issue="edge.kind === 'wire' && issueWireIds.has(edge.wireId)"
        :palette="palette"
        @pick="pickEdge(edge, $event)"
      />

      <!-- 元件符号 -->
      <g
        v-for="node in visibleNodes"
        :key="node.key"
        :opacity="exporting ? 1 : nodeOpacity(node.key)"
      >
        <SchematicBoardNode
          :node="node"
          :x="positions[node.key]?.x ?? 0"
          :y="positions[node.key]?.y ?? 0"
          :selected="!exporting && isNodeSelected(node.key)"
          :locked="!exporting && lockedSet.has(node.key)"
          :selected-pin="!exporting && selection?.kind === 'pin' && selection.key === node.key ? selection.pin : ''"
          :palette="palette"
          :variant="view === 'blocks' ? 'block' : 'default'"
          :wire-tags="wireTagsByEnd"
          :selected-wire-id="selectedWireId"
          :active-wire-ids="activeWireIds"
          :chain-active="tracedSpliceKeys.includes(node.key)"
          :splice-plan="geometry.splicePlans[node.key]"
          @pick-pin="(key, pin) => emit('pick-pin', key, pin)"
          @pick-wire="emit('pick-wire', $event)"
          @pointerdown.stop="emit('start-node-drag', $event, node.key)"
          @click="emit('select-node', node.key, $event)"
          @contextmenu.stop="emit('node-context', $event, node.key)"
        />
      </g>

      <!-- 线号标签：压在所有导线和节点之上，避免多条线汇合处被后画的线盖住 -->
      <SchematicBoardEdge
        v-for="edge in visibleWires"
        :key="'label-' + edge.key"
        phase="label"
        :edge="edge"
        :color="edge.kind === 'wire' ? edgeColor(edge.wireId) : ''"
        :label-visible="true"
        :selected="isEdgeSelected(edge)"
        :focused="isEdgeFocused(edge)"
        :dimmed="edgeDimmed(edge.kind, edge.wireId)"
        :issue="edge.kind === 'wire' && issueWireIds.has(edge.wireId)"
        :palette="palette"
        @pick="pickEdge(edge, $event)"
      />

      <text
        v-if="model.nodes.length === 0"
        :x="bounds.width / 2"
        :y="bounds.height / 2"
        text-anchor="middle"
        :fill="palette.muted"
        font-size="14"
      >这条线束还没有接插件与导线，先去线束页录入数据</text>
    </template>

    <!-- 拖动时的对齐参考线 -->
    <g v-if="!exporting && (guides.x.length || guides.y.length)" class="snap-guides" pointer-events="none">
      <line
        v-for="(x, i) in guides.x"
        :key="'guide-x-' + i"
        :x1="x"
        :y1="-40"
        :x2="x"
        :y2="bounds.height + 40"
        :stroke="palette.accent"
        stroke-width="1"
        stroke-dasharray="5 4"
        opacity="0.9"
      />
      <line
        v-for="(y, i) in guides.y"
        :key="'guide-y-' + i"
        :x1="-40"
        :y1="y"
        :x2="bounds.width + 40"
        :y2="y"
        :stroke="palette.accent"
        stroke-width="1"
        stroke-dasharray="5 4"
        opacity="0.9"
      />
    </g>

      </g>
</template>