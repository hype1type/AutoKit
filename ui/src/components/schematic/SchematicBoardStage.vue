<script setup lang="ts">
/**
 * 原理图画板的画布舞台：SVG 视口、标尺、框选浮层、搜索、小地图与对齐条。
 * 只渲染 props 并向上转发指针 / 选择事件，不持有版面与选中状态。
 */
import { computed, onMounted, ref, watch, type Ref } from 'vue'

import type { AlignMode, BoardGuides, DistributeAxis } from '../../ui/boardArrange'
import type { BoardSearchHit } from '../../ui/boardSearch'
import type { BoardModel, BoardNode, BoardView } from '../../ui/schematicBoard'
import type { BoardGeometry, BoardPoint, BoardPositions, RenderedBoardEdge } from '../../ui/schematicBoardLayout'
import type { NetTableLayout } from '../../ui/schematicBoardNetTable'
import type { BoardSelection } from '../../ui/schematicBoardPick'
import type { SchematicPalette } from '../../ui/schematicStyle'
import type { DrawingMeta } from '../../ui/drawingSheet'
import { isAndroidClient } from '../../ui/platform'
import SchematicBoardArrangeBar from './SchematicBoardArrangeBar.vue'
import SchematicBoardMinimap from './SchematicBoardMinimap.vue'
import SchematicBoardRulers from './SchematicBoardRulers.vue'
import SchematicBoardSearch from './SchematicBoardSearch.vue'
import SchematicBoardViewport from './SchematicBoardViewport.vue'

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
  /** 视口状态用稳定对象传入：缩放 / 平移时只让本舞台与标尺小地图更新，不让整棵图纸节点重渲染。 */
  viewportBox: {
    zoom: Readonly<Ref<number>>
    pan: Readonly<Ref<BoardPoint>>
    panning: Readonly<Ref<boolean>>
  }
  stageSize: { w: number; h: number }
  showRulers: boolean
  showMinimap: boolean
  dirty: boolean
  svgViewBox: string
  bgSize: { width: number; height: number }
}>()

const emit = defineEmits<{
  (e: 'wheel', event: WheelEvent): void
  (e: 'contextmenu', event: MouseEvent): void
  (e: 'pointer-down', event: PointerEvent): void
  (e: 'blank-click'): void
  (e: 'pick', sel: BoardSelection): void
  (e: 'focus-net', id: string): void
  (e: 'pick-wire', id: string): void
  (e: 'pick-logical', id: string): void
  (e: 'pick-pin', key: string, pin: string): void
  (e: 'select-node', key: string, event: MouseEvent): void
  (e: 'start-node-drag', event: PointerEvent, key: string): void
  (e: 'node-context', event: MouseEvent, key: string): void
  (e: 'search-pick', hit: BoardSearchHit): void
  (e: 'minimap-center', point: BoardPoint): void
  (e: 'arrange-align', mode: AlignMode): void
  (e: 'arrange-distribute', axis: DistributeAxis): void
  (e: 'arrange-clear'): void
}>()

const stage = ref<HTMLElement | null>(null)
const android = isAndroidClient()
const svg = ref<SVGSVGElement | null>(null)
const marqueeBox = ref<HTMLElement | null>(null)
const searchRef = ref<InstanceType<typeof SchematicBoardSearch> | null>(null)
const viewportRef = ref<InstanceType<typeof SchematicBoardViewport> | null>(null)

const zoom = computed(() => props.viewportBox.zoom.value)
const pan = computed(() => props.viewportBox.pan.value)
const panning = computed(() => props.viewportBox.panning.value)

/**
 * 直接改 `<g class="viewport">` 的 SVG transform 属性，而不是把它绑在 Vue 模板里：
 * 原来 viewportTransform 每次滚轮 / 拖动都变，会带着整棵节点 / 导线模板重新渲染，
 * 标准横向图纸尤其卡。这里用独立的 watch 旁路写 DOM，保持矢量按屏幕像素重绘不糊。
 */
function applyViewportTransform(): void {
  const el = viewportRef.value?.root ?? null
  if (!el) return
  if (props.exporting) {
    el.removeAttribute('transform')
    return
  }
  el.setAttribute('transform', `translate(${pan.value.x} ${pan.value.y}) scale(${zoom.value})`)
}

watch([zoom, pan, () => props.exporting, () => viewportRef.value?.root ?? null], applyViewportTransform, {
  immediate: true,
  flush: 'post'
})
onMounted(applyViewportTransform)

function focusSearch(): void {
  searchRef.value?.focus()
}

defineExpose({ stage, svg, marqueeBox, focusSearch })
</script>

<template>
  <section ref="stage" class="board-stage" :class="{ panning }" @wheel.prevent="emit('wheel', $event)" @contextmenu="emit('contextmenu', $event)">
    <svg
      ref="svg"
      :viewBox="svgViewBox"
      preserveAspectRatio="xMidYMid meet"
      class="board-svg"
      :data-view="view"
    >
      <defs>
        <pattern :id="gridPatternId" width="20" height="20" patternUnits="userSpaceOnUse">
          <path d="M 20 0 L 0 0 0 20" fill="none" :stroke="palette.border" stroke-width="0.7" opacity="0.55" />
        </pattern>
      </defs>
      <rect
        x="0"
        y="0"
        :width="bgSize.width"
        :height="bgSize.height"
        :fill="exporting ? palette.paper : palette.canvas"
        class="stage-bg"
        @pointerdown="emit('pointer-down', $event)"
        @click="emit('blank-click')"
      />

      <SchematicBoardViewport
        ref="viewportRef"
        :model="model"
        :view="view"
        :geometry="geometry"
        :bounds="bounds"
        :positions="positions"
        :visible-nodes="visibleNodes"
        :visible-wires="visibleWires"
        :net-layout="netLayout"
        :is-net-table="isNetTable"
        :exporting="exporting"
        :focus-net="focusNet"
        :palette="palette"
        :sheet-meta="sheetMeta"
        :show-grid="showGrid"
        :grid-pattern-id="gridPatternId"
        :selection="selection"
        :selected-node-keys="selectedNodeKeys"
        :locked-keys="lockedKeys"
        :selected-wire-id="selectedWireId"
        :active-wire-ids="activeWireIds"
        :traced-splice-keys="tracedSpliceKeys"
        :traced-wire-ids="tracedWireIds"
        :traced-logical-ids="tracedLogicalIds"
        :issue-wire-ids="issueWireIds"
        :focus-wire-ids="focusWireIds"
        :focus-node-ids="focusNodeIds"
        :has-active-net="hasActiveNet"
        :wire-tags-by-end="wireTagsByEnd"
        :guides="guides"
        @pick="emit('pick', $event)"
        @focus-net="emit('focus-net', $event)"
        @pick-wire="emit('pick-wire', $event)"
        @pick-logical="emit('pick-logical', $event)"
        @pick-pin="(key, pin) => emit('pick-pin', key, pin)"
        @select-node="(key, event) => emit('select-node', key, event)"
        @start-node-drag="(event, key) => emit('start-node-drag', event, key)"
        @node-context="(event, key) => emit('node-context', event, key)"
      />

      <!-- 标尺：屏幕坐标，不随画布缩放，只作位置参考 -->
      <SchematicBoardRulers
        v-if="!exporting && showRulers"
        :width="stageSize.w"
        :height="stageSize.h"
        :viewport-box="viewportBox"
        :palette="palette"
      />
    </svg>

    <!-- 框选选框：屏幕坐标 HTML 浮层，拖动时由 useBoardMarquee 直接更新样式 -->
    <div
      ref="marqueeBox"
      class="marquee-box"
      aria-hidden="true"
      :style="{ color: palette.accent }"
    ></div>

    <SchematicBoardSearch ref="searchRef" :model="model" @pick="emit('search-pick', $event)" />

    <SchematicBoardMinimap
      v-if="!exporting && showMinimap && !isNetTable"
      :model="model"
      :positions="positions"
      :bounds="bounds"
      :viewport-box="viewportBox"
      :stage-size="stageSize"
      :palette="palette"
      :selected-keys="selectedNodeKeys"
      @center="emit('minimap-center', $event)"
    />

    <SchematicBoardArrangeBar
      v-if="!exporting && !isNetTable && selectedNodeKeys.length >= 2"
      :count="selectedNodeKeys.length"
      @align="emit('arrange-align', $event)"
      @distribute="emit('arrange-distribute', $event)"
      @clear="emit('arrange-clear')"
    />

    <div class="stage-hint">
      <!-- 平板端没有 Alt / Shift / 滚轮 / 方向键 / 右键，提示换成触屏说法 -->
      <template v-if="android">
        <template v-if="isNetTable">
          <span>点网络定位并高亮</span>
          <span>点导线 / 端点看详情</span>
          <span>拖动空白平移</span>
          <span>双指缩放</span>
        </template>
        <template v-else>
          <span>拖动元件调整位置</span>
          <span>拖动空白平移</span>
          <span>双指缩放</span>
          <span>长按更多操作</span>
          <span v-if="dirty" class="dirty-dot">版面有改动，记得保存</span>
        </template>
      </template>
      <template v-else-if="isNetTable">
        <span>点网络定位并高亮</span>
        <span>点导线 / 端点看详情</span>
        <span>拖动空白平移</span>
        <span>滚轮缩放</span>
      </template>
      <template v-else>
        <span>拖动元件调整位置</span>
        <span>Alt 自由移动</span>
        <span>Shift+拖空白框选</span>
        <span>拖动空白平移</span>
        <span>滚轮缩放 / 方向键微调</span>
        <span>右键更多操作</span>
        <span v-if="dirty" class="dirty-dot">版面有改动，记得保存</span>
      </template>
    </div>
  </section>
</template>