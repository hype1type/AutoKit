<script setup lang="ts">
/**
 * 整束电气原理图工作台：
 * - 图纸：A3 传统电气原理图（自动排布 + 可拖拽 + 打印导出）；
 * - 模块：四区模块化图纸（电源保护 / 主接插件 / 并接分配 / 负载）；
 * - 泳道：按系统分层的整束视图，内部可切「泳道 / 网络优先」；
 * - 接线图在 `SchematicView` 里单独保留。
 *
 * 所有视图共用同一份只读模型、检查器与拖拽逻辑；位置表按视图分开保存。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type { SchematicBoardLayout } from '../../api/schematic'
import type { BoardModel, BoardView } from '../../ui/schematicBoard'
import { resolveDrawingMeta, type DrawingMeta } from '../../ui/drawingSheet'
import { useSchematicBoardExport } from '../../composables/useSchematicBoardExport'
import { autoBoardLayout, buildBoardGeometry, mergeBoardLayout, type BoardPoint, type BoardPositions } from '../../ui/schematicBoardLayout'
import { boardExportStem, boardViewTitle } from '../../ui/schematicBoardCopy'
import { pageMetaFor } from '../../ui/schematicPaging'
import { buildNetTableLayout } from '../../ui/schematicBoardNetTable'
import type { BoardSelection } from '../../ui/schematicBoardPick'
import { selectedNodeKey } from '../../ui/schematicBoardPick'
import { schematicPalette, wireColor } from '../../ui/schematicStyle'
import SchematicBoardEdge from './SchematicBoardEdge.vue'
import SchematicBoardLeft from './SchematicBoardLeft.vue'
import SchematicBoardNetTable from './SchematicBoardNetTable.vue'
import SchematicBoardNode from './SchematicBoardNode.vue'
import SchematicBoardPages from './SchematicBoardPages.vue'
import SchematicBoardRight from './SchematicBoardRight.vue'
import SchematicBoardSheetChrome from './SchematicBoardSheetChrome.vue'

type LanesMode = 'lanes' | 'nets'

interface BoardNavigate {
  tab: 'wires' | 'pins' | 'connectors'
  connectorId: string
  wireId: string
}

const props = defineProps<{
  model: BoardModel
  view: BoardView
  savedLayout: SchematicBoardLayout
  saving?: boolean
  /** 图纸属性 / 修订记录（1.1 / 1.2）：不传时按线束号/名称+默认值回退（单测/旧入口兼容）。 */
  meta?: DrawingMeta
}>()

const emit = defineEmits<{
  (e: 'save-layout', layout: SchematicBoardLayout): void
  (e: 'navigate', target: BoardNavigate): void
  (e: 'open-meta'): void
}>()

const activePage = ref('')
const baseSheetMeta = computed<DrawingMeta>(
  () =>
    props.meta ??
    resolveDrawingMeta({ code: props.model.harnessCode, name: props.model.harnessName }, '线束电气原理图')
)
const sheetMeta = computed(() => ({
  ...baseSheetMeta.value,
  ...pageMetaFor(props.model.pageIndex, activePage.value)
}))

const dark = ref(false)
const palette = computed(() => schematicPalette(dark.value && !exporting.value))

const positionsByView = ref<Record<BoardView, BoardPositions>>({ sheet: {}, lanes: {}, blocks: {} })
const lanesMode = ref<LanesMode>('lanes')
const dirty = ref(false)
const selection = ref<BoardSelection>(null)
const focusNet = ref('')
const zoom = ref(1)
const pan = ref<BoardPoint>({ x: 0, y: 0 })
const stageRef = ref<HTMLElement | null>(null)
const svgRef = ref<SVGSVGElement | null>(null)
const stageSize = ref({ w: 960, h: 640 })
let stageObserver: ResizeObserver | null = null

function initLayouts(): void {
  positionsByView.value = {
    sheet: mergeBoardLayout(props.model, 'sheet', props.savedLayout?.sheet ?? {}),
    blocks: mergeBoardLayout(props.model, 'blocks', props.savedLayout?.blocks ?? {}),
    lanes: mergeBoardLayout(props.model, 'lanes', props.savedLayout?.lanes ?? {})
  }
  dirty.value = false
  selection.value = null
  focusNet.value = ''
  activePage.value = ''
  void nextTick(fitView)
}

const currentPositions = computed<BoardPositions>(() => positionsByView.value[props.view])
const geometry = computed(() => buildBoardGeometry(props.model, currentPositions.value, props.view))
const netLayout = computed(() => buildNetTableLayout(props.model))
const isNetTable = computed(() => props.view === 'lanes' && lanesMode.value === 'nets')
const activeBounds = computed(() =>
  isNetTable.value
    ? { width: netLayout.value.width, height: netLayout.value.height }
    : geometry.value.bounds
)
const bounds = computed(() => geometry.value.bounds)
const wireMap = computed(() => new Map(props.model.wires.map((wire) => [wire.id, wire])))
const wireLabelByEnd = computed(() => {
  const listed = new Map<string, string[]>()
  for (const wire of props.model.wires) {
    for (const end of [wire.from, wire.to]) {
      if (!end.pin) continue
      const key = `${end.nodeKey}#${end.pin}`
      const list = listed.get(key) ?? []
      list.push(wire.no || '—')
      listed.set(key, list)
    }
  }
  return Object.fromEntries([...listed.entries()].map(([key, labels]) => [key, labels.join(' / ')]))
})
const issueWireIds = computed(
  () => new Set(props.model.issues.filter((item) => item.targetKind === 'wire').map((item) => item.target))
)
const activeNet = computed(() => props.model.nets.find((net) => net.id === focusNet.value) ?? null)
const pageNodes = computed<Set<string> | null>(() => {
  if (!activePage.value) return null
  const page = props.model.pageIndex.pages.find((item) => item.key === activePage.value)
  return page ? new Set(page.nodes) : null
})
const visibleNodes = computed(() =>
  pageNodes.value === null ? props.model.nodes : props.model.nodes.filter((node) => pageNodes.value!.has(node.key))
)
const visibleWires = computed(() =>
  pageNodes.value === null
    ? geometry.value.wires
    : geometry.value.wires.filter((edge) => pageNodes.value!.has(edge.fromKey) && pageNodes.value!.has(edge.toKey))
)
function pageNodeLabel(key: string, pin: string): string {
  const node = nodeMap.value.get(key)
  const name = node?.code || key
  return pin ? `${name}.${pin}` : name
}
function pickPage(key: string): void {
  activePage.value = key
  selection.value = null
  focusNet.value = ''
  void nextTick(fitView)
}
const focusWireIds = computed(() => new Set(activeNet.value?.wires ?? []))
const focusNodeIds = computed(() => new Set(activeNet.value?.nodes ?? []))
const nodeMap = computed(() => new Map(props.model.nodes.map((node) => [node.key, node])))

function edgeColor(wireId: string): string {
  const wire = wireMap.value.get(wireId)
  return wire ? wireColor(wire.color, palette.value.dark) : ''
}

function edgeDimmed(kind: string, wireId: string): boolean {
  if (!activeNet.value) return false
  if (kind !== 'wire') return true
  return !focusWireIds.value.has(wireId)
}

function nodeOpacity(key: string): number {
  if (!activeNet.value) return 1
  return focusNodeIds.value.has(key) ? 1 : 0.32
}

const viewportTransform = computed(() => {
  if (exporting.value) return 'translate(0 0) scale(1)'
  return `translate(${pan.value.x} ${pan.value.y}) scale(${zoom.value})`
})

function measureStage(): void {
  const stage = stageRef.value
  if (!stage) return
  const w = stage.clientWidth || 960
  const h = stage.clientHeight || 640
  if (w !== stageSize.value.w || h !== stageSize.value.h) stageSize.value = { w, h }
}

function fitView(): void {
  measureStage()
  const { w, h } = stageSize.value
  const box = activeBounds.value
  if (!box || !Number.isFinite(box.width) || !Number.isFinite(box.height)) return
  if (isNetTable.value) {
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

function onWheel(event: WheelEvent): void {
  const stage = stageRef.value
  if (!stage) return
  const rect = stage.getBoundingClientRect()
  const px = event.clientX - rect.left
  const py = event.clientY - rect.top
  const nextZoom = Math.min(2.6, Math.max(0.2, zoom.value * (event.deltaY < 0 ? 1.1 : 1 / 1.1)))
  const worldX = (px - pan.value.x) / zoom.value
  const worldY = (py - pan.value.y) / zoom.value
  pan.value = { x: px - worldX * nextZoom, y: py - worldY * nextZoom }
  zoom.value = Math.round(nextZoom * 100) / 100
}

// 空白拖动平移
let panState: { startX: number; startY: number; origX: number; origY: number; moved: boolean } | null = null
function startPan(event: PointerEvent): void {
  if (event.button !== 0) return
  panState = { startX: event.clientX, startY: event.clientY, origX: pan.value.x, origY: pan.value.y, moved: false }
  window.addEventListener('pointermove', onPanMove)
  window.addEventListener('pointerup', onPanEnd)
}
function onPanMove(event: PointerEvent): void {
  if (!panState) return
  const dx = event.clientX - panState.startX
  const dy = event.clientY - panState.startY
  if (Math.abs(dx) + Math.abs(dy) > 3) panState.moved = true
  pan.value = { x: panState.origX + dx, y: panState.origY + dy }
}
function onPanEnd(): void {
  panState = null
  window.removeEventListener('pointermove', onPanMove)
  window.removeEventListener('pointerup', onPanEnd)
}

// 节点拖动：10px 吸附，只更新当前视图的位置表
let dragState: { key: string; startX: number; startY: number; orig: BoardPoint } | null = null
let suppressClick = false
function startDrag(event: PointerEvent, key: string): void {
  if (event.button !== 0) return
  const pos = currentPositions.value[key]
  if (!pos) return
  dragState = { key, startX: event.clientX, startY: event.clientY, orig: { ...pos } }
  suppressClick = false
  window.addEventListener('pointermove', onDragMove)
  window.addEventListener('pointerup', onDragEnd)
}
function onDragMove(event: PointerEvent): void {
  if (!dragState) return
  const dx = (event.clientX - dragState.startX) / zoom.value
  const dy = (event.clientY - dragState.startY) / zoom.value
  if (!suppressClick && Math.abs(dx) + Math.abs(dy) < 3) return
  suppressClick = true
  const node = nodeMap.value.get(dragState.key)
  if (!node) return
  const x = Math.max(24, Math.round((dragState.orig.x + dx) / 10) * 10)
  const y = Math.max(24, Math.round((dragState.orig.y + dy) / 10) * 10)
  positionsByView.value[props.view][dragState.key] = { x, y }
  dirty.value = true
}
function onDragEnd(): void {
  if (suppressClick) {
    window.setTimeout(() => {
      suppressClick = false
    }, 0)
  }
  dragState = null
  window.removeEventListener('pointermove', onDragMove)
  window.removeEventListener('pointerup', onDragEnd)
}

function selectNode(key: string): void {
  if (suppressClick) {
    suppressClick = false
    return
  }
  selection.value = { kind: 'node', key }
}
function selectWire(id: string): void {
  selection.value = { kind: 'wire', id }
}
function selectPin(key: string, pin: string): void {
  selection.value = { kind: 'pin', key, pin }
}
function onPick(sel: BoardSelection): void {
  selection.value = sel
}
function centerNetRow(id: string): void {
  if (!isNetTable.value) return
  const row = netLayout.value.rows.find((item) => item.net.id === id)
  if (!row) return
  measureStage()
  const { w, h } = stageSize.value
  const z = zoom.value
  const box = activeBounds.value
  const rowH = row.height * z
  const y = rowH < h - 44 ? (h - rowH) / 2 - row.y * z : 14 - row.y * z
  pan.value = { x: (w - box.width * z) / 2, y }
}

function pickNet(id: string): void {
  focusNet.value = focusNet.value === id ? '' : id
  if (focusNet.value) {
    selection.value = null
    if (isNetTable.value) void nextTick(() => centerNetRow(focusNet.value))
  }
}

function resetLayout(): void {
  if (isNetTable.value) return
  positionsByView.value[props.view] = autoBoardLayout(props.model, props.view)
  dirty.value = true
  void nextTick(fitView)
}

function saveLayout(): void {
  const layout: SchematicBoardLayout = {
    sheet: { ...positionsByView.value.sheet },
    blocks: { ...positionsByView.value.blocks },
    lanes: { ...positionsByView.value.lanes }
  }
  emit('save-layout', layout)
}

const exportStem = computed(() =>
  boardExportStem(props.model.harnessCode, props.view, lanesMode.value)
)
const { exporting, exportFile, exportPages } = useSchematicBoardExport({
  svg: () => svgRef.value,
  bounds: () => activeBounds.value,
  view: () => props.view,
  pageIndex: () => props.model.pageIndex,
  activePage: () => activePage.value,
  setPage: (key) => {
    activePage.value = key
  },
  baseMeta: () => baseSheetMeta.value,
  stem: () => exportStem.value
})

function syncTheme(): void {
  dark.value = document.documentElement.getAttribute('data-theme') === 'dark'
}
let themeObserver: MutationObserver | null = null
const svgViewBox = computed(() =>
  exporting.value
    ? `0 0 ${activeBounds.value.width} ${activeBounds.value.height}`
    : `0 0 ${stageSize.value.w} ${stageSize.value.h}`
)
const bgSize = computed(() =>
  exporting.value
    ? { width: activeBounds.value.width, height: activeBounds.value.height }
    : { width: stageSize.value.w, height: stageSize.value.h }
)
watch(() => props.model, initLayouts)
watch(() => props.savedLayout, (next) => {
  if (!dirty.value) return
  const same = (['sheet', 'blocks', 'lanes'] as BoardView[]).every((view) => {
    const cur = positionsByView.value[view]
    const saved = next[view] ?? {}
    const keys = Object.keys(cur)
    return keys.length > 0 && keys.every((key) => saved[key] && Math.abs(saved[key].x - cur[key].x) < 0.2 && Math.abs(saved[key].y - cur[key].y) < 0.2)
  })
  if (same) dirty.value = false
})
watch(() => props.view, () => void nextTick(fitView))
watch(lanesMode, () => void nextTick(fitView))
onMounted(() => {
  initLayouts()
  syncTheme()
  themeObserver = new MutationObserver(syncTheme)
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
  if (typeof ResizeObserver !== 'undefined' && stageRef.value) {
    stageObserver = new ResizeObserver(() => {
      const stage = stageRef.value
      if (!stage) return
      const w = stage.clientWidth || 960
      const h = stage.clientHeight || 640
      if (w !== stageSize.value.w || h !== stageSize.value.h) {
        stageSize.value = { w, h }
        fitView()
      }
    })
    stageObserver.observe(stageRef.value)
  }
})
onBeforeUnmount(() => {
  themeObserver?.disconnect()
  stageObserver?.disconnect()
  onPanEnd()
  onDragEnd()
})

const viewTitle = computed(() => boardViewTitle(props.view, lanesMode.value))
</script>

<template>
  <div class="board-workbench">
    <div class="board-toolbar">
      <div class="view-title">
        <strong>{{ viewTitle.strong }}</strong>
        <span>{{ viewTitle.text }}</span>
      </div>
      <div v-if="view === 'lanes'" class="sub-switch" role="group" aria-label="泳道视图模式">
        <button
          type="button"
          title="按系统分层的整束泳道视图"
          :class="{ active: lanesMode === 'lanes' }"
          :aria-pressed="lanesMode === 'lanes'"
          @click="lanesMode = 'lanes'"
        >泳道</button>
        <button
          type="button"
          title="按网络画轨道图，主干在左、分支在右"
          :class="{ active: lanesMode === 'nets' }"
          :aria-pressed="lanesMode === 'nets'"
          @click="lanesMode = 'nets'"
        >网络优先</button>
      </div>
      <SchematicBoardPages
        :index="model.pageIndex"
        :active="activePage"
        :node-label="pageNodeLabel"
        @pick="pickPage"
      />
      <span class="fill" />
      <button type="button" class="tb-btn" title="图号、图幅、版本、签署与修订记录" @click="emit('open-meta')">图纸属性</button>
      <button v-if="!isNetTable" type="button" class="tb-btn" title="按当前视图重新自动排布" @click="resetLayout">自动排布</button>
      <button v-if="!isNetTable" type="button" class="tb-btn primary" :disabled="!dirty || saving" @click="saveLayout">
        {{ saving ? '保存中…' : dirty ? '保存版面' : '版面已保存' }}
      </button>
      <span v-if="!isNetTable" class="tb-sep" />
      <button type="button" class="tb-btn" title="缩小" @click="zoomBy(1 / 1.15)">−</button>
      <span class="zoom-text mono">{{ Math.round(zoom * 100) }}%</span>
      <button type="button" class="tb-btn" title="放大" @click="zoomBy(1.15)">+</button>
      <button type="button" class="tb-btn" title="适应窗口" @click="fitView">适应</button>
      <button type="button" class="tb-btn" @click="exportFile('svg')">导出 SVG</button>
      <button type="button" class="tb-btn" @click="exportFile('png')">导出 PNG</button>
      <template v-if="model.pageIndex.pages.length > 1">
        <button type="button" class="tb-btn" title="按图页逐张导出 SVG 到一个文件夹" @click="exportPages('svg')">
          分页 SVG
        </button>
        <button type="button" class="tb-btn" title="按图页逐张导出 PNG 到一个文件夹" @click="exportPages('png')">
          分页 PNG
        </button>
      </template>
    </div>

    <div class="board-body">
      <SchematicBoardLeft
        :model="model"
        :view="view"
        :selection="selection"
        :focus-net="focusNet"
        @pick-node="(key) => (selection = { kind: 'node', key })"
        @pick-wire="selectWire"
        @focus-net="pickNet"
      />

      <section ref="stageRef" class="board-stage" @wheel.prevent="onWheel">
        <svg
          ref="svgRef"
          :viewBox="svgViewBox"
          preserveAspectRatio="xMidYMid meet"
          class="board-svg"
          :data-view="view"
        >
          <rect
            x="0"
            y="0"
            :width="bgSize.width"
            :height="bgSize.height"
            :fill="exporting ? palette.paper : palette.canvas"
            class="stage-bg"
            @pointerdown="startPan"
          />

          <g :transform="viewportTransform" class="viewport">
            <!-- 图纸：传统电气原理图底图 -->
            <SchematicBoardSheetChrome
              v-if="view === 'sheet'"
              :model="model"
              :bounds="activeBounds"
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

            <!-- 泳道 / 网络优先：网络表 -->
            <SchematicBoardNetTable
              v-if="isNetTable"
              :model="model"
              :layout="netLayout"
              :palette="palette"
              :selection="selection"
              :focus-net="focusNet"
              @pick="onPick"
              @focus-net="pickNet"
            />

            <template v-else>
              <!-- 导线与归属线 -->
              <SchematicBoardEdge
                v-for="edge in visibleWires"
                :key="edge.key"
                :edge="edge"
                :color="edge.kind === 'wire' ? edgeColor(edge.wireId) : ''"
                :label-visible="(view === 'sheet' || view === 'blocks') && model.wires.length <= 44"
                :selected="!exporting && selection?.kind === 'wire' && selection.id === edge.wireId"
                :focused="edge.kind === 'wire' && focusWireIds.has(edge.wireId)"
                :dimmed="edgeDimmed(edge.kind, edge.wireId)"
                :issue="edge.kind === 'wire' && issueWireIds.has(edge.wireId)"
                :palette="palette"
                @pick="selectWire"
              />

              <!-- 元件符号 -->
              <g
                v-for="node in visibleNodes"
                :key="node.key"
                :opacity="exporting ? 1 : nodeOpacity(node.key)"
              >
                <SchematicBoardNode
                  :node="node"
                  :x="currentPositions[node.key]?.x ?? 0"
                  :y="currentPositions[node.key]?.y ?? 0"
                  :selected="!exporting && selectedNodeKey(selection) === node.key"
                  :selected-pin="!exporting && selection?.kind === 'pin' && selection.key === node.key ? selection.pin : ''"
                  :palette="palette"
                  :variant="view === 'blocks' ? 'block' : 'default'"
                  :wire-labels="wireLabelByEnd"
                  @pick-pin="selectPin"
                  @pointerdown.stop="startDrag($event, node.key)"
                  @click="selectNode(node.key)"
                />
              </g>

              <text
                v-if="model.nodes.length === 0"
                :x="bounds.width / 2"
                :y="bounds.height / 2"
                text-anchor="middle"
                :fill="palette.muted"
                font-size="14"
              >这条线束还没有接插件与导线，先去线束页录入数据</text>
            </template>
          </g>
        </svg>

        <div class="stage-hint">
          <template v-if="isNetTable">
            <span>点网络定位并高亮</span>
            <span>点导线 / 端点看详情</span>
            <span>拖动空白平移</span>
            <span>滚轮缩放</span>
          </template>
          <template v-else>
            <span>拖动元件调整位置</span>
            <span>拖动空白平移</span>
            <span>滚轮缩放</span>
            <span v-if="dirty" class="dirty-dot">版面有改动，记得保存</span>
          </template>
        </div>
      </section>

      <SchematicBoardRight
        :model="model"
        :view="view"
        :net-mode="isNetTable"
        :selection="selection"
        :focus-net="focusNet"
        @pick="onPick"
        @pick-net="pickNet"
        @navigate="(target) => emit('navigate', target)"
      />
    </div>
  </div>
</template>

<style scoped src="./SchematicBoardWorkbench.css"></style>
