<script setup lang="ts">
/**
 * 整束电气原理图工作台：
 * - A3 图纸：标准横向 / 四区模块布局预设（电源保护 / 主接插件 / 并接分配 / 负载）；
 * - 泳道：按系统分层的整束视图，内部可切「泳道 / 网络优先」；
 * - 接线图在 `SchematicView` 的「接线图」板块里单独呈现。
 *
 * 所有视图共用同一份只读模型与检查器；版面、选中、定位、指针、右键菜单与导出各自成 composable。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type { SchematicBoardLayout } from '../../api/schematic'
import { harnessProject } from '../../api/harness'
import type { BoardModel, BoardView, SheetLayoutPreset } from '../../ui/schematicBoard'
import { resolveDrawingMeta, type DrawingMeta } from '../../ui/drawingSheet'
import { useBoardContextMenu } from '../../composables/useBoardContextMenu'
import { useBoardLocks } from '../../composables/useBoardLocks'
import { useBoardLayoutTemplates } from '../../composables/useBoardLayoutTemplates'
import { useBoardNavigation } from '../../composables/useBoardNavigation'
import { useBoardPointer } from '../../composables/useBoardPointer'
import { useBoardSelection } from '../../composables/useBoardSelection'
import { useBoardTemplateActions } from '../../composables/useBoardTemplateActions'
import { useBoardViewport } from '../../composables/useBoardViewport'
import { usePinchZoom } from '../../composables/usePinchZoom'
import { useSchematicBoardExport } from '../../composables/useSchematicBoardExport'
import { useSchematicBoardLayout } from '../../composables/useSchematicBoardLayout'
import { alignRects, distributeRects, type AlignMode, type BoardRect, type DistributeAxis } from '../../ui/boardArrange'
import { isEditableTarget } from '../../ui/clipboard'
import { boardShortcut } from '../../ui/boardShortcuts'
import { selectedNodeRects } from '../../ui/boardGeometry'
import type { BoardPoint } from '../../ui/schematicBoardLayout'
import { pageMetaFor } from '../../ui/schematicPaging'
import { isAndroidClient } from '../../ui/platform'
import { schematicPalette } from '../../ui/schematicStyle'
import ContextMenu from '../common/ContextMenu.vue'
import DrawerPinButton from '../common/DrawerPinButton.vue'
import HigIcon from '../common/HigIcon.vue'
import SchematicBoardLeft from './SchematicBoardLeft.vue'
import SchematicBoardRight from './SchematicBoardRight.vue'
import SchematicBoardStage from './SchematicBoardStage.vue'
import SchematicBoardTemplateDialog from './SchematicBoardTemplateDialog.vue'
import SchematicBoardToolbar from './SchematicBoardToolbar.vue'

interface BoardNavigate {
  tab: 'wires' | 'pins' | 'connectors' | 'logical'
  connectorId: string
  wireId: string
}

const props = defineProps<{
  model: BoardModel
  view: BoardView
  /** A3 视图启动时的布局预设；旧版「模块」入口回落到 blocks 预设。 */
  initialSheetPreset?: SheetLayoutPreset
  savedLayout: SchematicBoardLayout
  saving?: boolean
  /** 图纸属性 / 修订记录（1.1 / 1.2）：不传时按线束号/名称+默认值回退（单测/旧入口兼容）。 */
  meta?: DrawingMeta
  /** 画板全屏（平板端）：隐藏左侧元件 / 网络列表，把整块宽度让给画布。 */
  fullscreen?: boolean
}>()

const emit = defineEmits<{
  (e: 'save-layout', layout: SchematicBoardLayout): void
  (e: 'navigate', target: BoardNavigate): void
  (e: 'open-meta'): void
  (e: 'dirty-change', value: boolean): void
  (e: 'toggle-full'): void
}>()

const activePage = ref('')
/** 安卓平板（方案 B）：左侧元件 / 网络列表默认收起为边缘窄轨抽屉；桌面端保持默认展开。 */
const android = isAndroidClient()
const leftOpen = ref(!android)
const rightOpen = ref(false)
/** 安卓抽屉置顶：置顶后点画布/遮罩不再自动收起，仍可用关闭按钮收起。 */
const leftPinned = ref(false)
const rightPinned = ref(false)
function toggleLeft(): void {
  if (android) {
    rightOpen.value = false
    rightPinned.value = false
  }
  leftOpen.value = !leftOpen.value
  if (!leftOpen.value) leftPinned.value = false
  void nextTick(fitView)
}
function toggleRight(): void {
  rightOpen.value = !rightOpen.value
  if (rightOpen.value) {
    leftOpen.value = false
    leftPinned.value = false
  } else {
    rightPinned.value = false
  }
}
function closeLeftDrawer(force = false): void {
  if (!leftOpen.value) return
  if (!force && leftPinned.value) return
  leftOpen.value = false
  leftPinned.value = false
  void nextTick(fitView)
}
function closeRightDrawer(): void {
  rightOpen.value = false
  rightPinned.value = false
}
const baseSheetMeta = computed<DrawingMeta>(
  () =>
    props.meta ??
    resolveDrawingMeta({ code: props.model.harnessCode, name: props.model.harnessName }, '线束电气原理图')
)
const sheetMeta = computed(() => ({
  ...baseSheetMeta.value,
  ...pageMetaFor(props.model.pageIndex, activePage.value)
}))
const pageNodes = computed<Set<string> | null>(() => {
  if (!activePage.value) return null
  const page = props.model.pageIndex.pages.find((item) => item.key === activePage.value)
  return page ? new Set(page.nodes) : null
})
const visibleNodes = computed(() =>
  pageNodes.value === null ? props.model.nodes : props.model.nodes.filter((node) => pageNodes.value!.has(node.key))
)

const dark = ref(false)
const palette = computed(() => schematicPalette(dark.value && !exporting.value))

const stageComp = ref<InstanceType<typeof SchematicBoardStage> | null>(null)
const showGrid = ref(false)
const showRulers = ref(true)
const showMinimap = ref(true)
const templatesOpen = ref(false)
const gridPatternId = `board-grid-${Math.random().toString(36).slice(2, 8)}`
let stageObserver: ResizeObserver | null = null

let cancelDragFn: () => void = () => {}
let fitViewFn: () => void = () => {}

const {
  selection,
  selectedNodeKeys,
  focusNet,
  activeNet,
  focusWireIds,
  focusNodeIds,
  selectedWireId,
  tracedWireIds,
  tracedSpliceKeys,
  tracedLogicalIds,
  setSuppressClick,
  markBlankGesture,
  setNodeSelection,
  selectNode,
  selectWire,
  selectLogical,
  selectPin,
  clearNodeSelection,
  clearSelectionOnBlank,
  onPick,
  onSidePickNode,
  selectAll,
  selectByKind,
  clearSelection
} = useBoardSelection({
  model: () => props.model,
  exporting: () => exporting.value,
  visibleNodes: () => visibleNodes.value
})

const {
  positionsByView,
  sheetLayout,
  activeView,
  lanesMode,
  dirty,
  currentPositions,
  geometry,
  netLayout,
  isNetTable,
  activeBounds,
  bounds,
  exportStem,
  hasAutoBackup,
  reloadPositions,
  applyDragPositions,
  buildLayoutPayload,
  resetLayout,
  restoreAutoBackup,
  restoreSavedLayout
} = useSchematicBoardLayout({
  model: () => props.model, view: () => props.view,
  initialSheetPreset: () => props.initialSheetPreset, savedLayout: () => props.savedLayout,
  cancelDrag: () => cancelDragFn(),
  onClearSelection: () => clearNodeSelection(),
  onResetSelection: () => { clearNodeSelection(); focusNet.value = '' },
  fit: () => fitViewFn()
})

const { lockedByView, load: loadLocks, toggle: toggleLockKeys, unlockAll: unlockAllLocks } = useBoardLocks()
const lockedSet = computed(() => new Set(lockedByView.value[activeView.value]))
const lockedCount = computed(() => lockedByView.value[activeView.value].length)
const {
  templates: layoutTemplates,
  load: loadLayoutTemplates,
  saveFromBoard: saveLayoutTemplate,
  remove: removeLayoutTemplate,
  importTemplates: importLayoutTemplates
} = useBoardLayoutTemplates()

function locksStorageKey(): string {
  return `schematicBoardLocks:${harnessProject()}:${props.model.harnessId}`
}
function templatesStorageKey(): string {
  return `schematicBoardLayoutTemplates:${harnessProject()}`
}

const { exporting, exportFile, exportPages } = useSchematicBoardExport({
  svg: () => stageComp.value?.svg ?? null, bounds: () => activeBounds.value,
  view: () => activeView.value, pageIndex: () => props.model.pageIndex,
  activePage: () => activePage.value, setPage: (key) => { activePage.value = key },
  baseMeta: () => baseSheetMeta.value, stem: () => exportStem.value
})
const { zoom, pan, panning, stageSize, measureStage, fitView, zoomBy, zoomAtPoint, setViewport, panBy, onWheel, startPan, cancelPan } =
  useBoardViewport({
    stage: () => stageComp.value?.stage ?? null, bounds: () => activeBounds.value,
    isNetTable: () => isNetTable.value, exporting: () => exporting.value,
    onPanMoved: () => markBlankGesture()
  })
fitViewFn = fitView
// 稳定的视口状态盒：传给工具栏 / 舞台后，缩放和平移不会让工作台主模板重渲染整棵图纸节点。
const viewportBox = { zoom, pan, panning }

const {
  guides,
  marqueeMode,
  pageWires,
  onStagePointerDown,
  startNodeDrag,
  cancelNodeDrag,
  cancelMarquee
} = useBoardPointer({
  stage: () => stageComp.value?.stage ?? null, marqueeBox: () => stageComp.value?.marqueeBox ?? null,
  zoom, pan, setPan: (next) => { pan.value = next },
  geometry: () => geometry.value, pageNodes: () => pageNodes.value,
  visibleNodes: () => visibleNodes.value, currentPositions: () => currentPositions.value,
  selection, selectedNodeKeys, lockedSet: () => lockedSet.value,
  setNodeSelection, setSuppressClick, markBlankGesture, applyDragPositions,
  tracedWireIds: () => tracedWireIds.value,
  tracedLogicalIds: () => tracedLogicalIds.value,
  isNetTable: () => isNetTable.value, startPan
})
cancelDragFn = cancelNodeDrag

const wireTagsByEnd = computed(() => {
  const listed = new Map<string, { id: string; no: string }[]>()
  for (const wire of props.model.wires) {
    for (const end of [wire.from, wire.to]) {
      if (!end.pin) continue
      const key = `${end.nodeKey}#${end.pin}`
      const list = listed.get(key) ?? []
      list.push({ id: wire.id, no: wire.no || '—' })
      listed.set(key, list)
    }
  }
  return Object.fromEntries(listed.entries())
})
const issueWireIds = computed(
  () => new Set(props.model.issues.filter((item) => item.targetKind === 'wire').map((item) => item.target))
)
const nodeMap = computed(() => new Map(props.model.nodes.map((node) => [node.key, node])))

const { centerOnPoint, nodeCenter, pickNet, locateSearchHit } = useBoardNavigation({
  model: () => props.model, isNetTable: () => isNetTable.value,
  lanesMode, activePage, pageNodes: () => pageNodes.value,
  selection, selectedNodeKeys, focusNet, setNodeSelection,
  geometry: () => geometry.value, netLayout: () => netLayout.value,
  activeBounds: () => activeBounds.value, zoom, pan, stageSize, measureStage,
  nodeMap: () => nodeMap.value, currentPositions: () => currentPositions.value
})

function pageNodeLabel(key: string, pin: string): string {
  const node = nodeMap.value.get(key)
  const name = node?.code || key
  return pin ? `${name}.${pin}` : name
}
function pickPage(key: string): void {
  activePage.value = key
  selection.value = null
  selectedNodeKeys.value = []
  focusNet.value = ''
  void nextTick(fitView)
}
/**
 * 当前显示哪些导线：
 * - 物理导线默认隐藏，只有追踪通路 / 网络聚焦 / 导出时才展开；
 * - 显式逻辑导线没有节点行线号标签，始终绘制（紫色虚线 + 编号），才能直接点选追踪；
 *   追踪物理线或聚焦网络时逻辑线保留但置淡，不干扰主通路。
 */
const visibleWires = computed(() => {
  const logicals = pageWires.value.filter((edge) => edge.kind === 'logical')
  if (exporting.value) return logicals
  if (activeNet.value) {
    return [
      ...pageWires.value.filter((edge) => edge.kind === 'wire' && focusWireIds.value.has(edge.wireId)),
      ...logicals
    ]
  }
  if (selectedWireId.value) {
    return [
      ...pageWires.value.filter((edge) => edge.kind === 'wire' && tracedWireIds.value.has(edge.wireId)),
      ...logicals
    ]
  }
  return logicals
})
/** 通路上所有线号标签浅色高亮，起始标签用深色。 */
const activeWireIds = computed(() => {
  if (exporting.value) return []
  if (selectedWireId.value) return [...tracedWireIds.value]
  if (activeNet.value) return [...focusWireIds.value]
  return []
})

function selectedRects(): BoardRect[] {
  return selectedNodeRects(props.model.nodes, currentPositions.value, selectedNodeKeys.value, lockedSet.value)
}
function arrangeSelection(mode: AlignMode): void {
  const rects = selectedRects()
  if (rects.length < 2) return
  applyDragPositions(alignRects(rects, mode))
}
function distributeSelection(axis: DistributeAxis): void {
  const rects = selectedRects()
  if (rects.length < 3) return
  applyDragPositions(distributeRects(rects, axis))
}

function nudgeSelection(dx: number, dy: number): void {
  const positions = currentPositions.value
  const updates: Record<string, BoardPoint> = {}
  for (const key of selectedNodeKeys.value) {
    if (lockedSet.value.has(key)) continue
    const pos = positions[key]
    if (!pos) continue
    updates[key] = { x: pos.x + dx, y: pos.y + dy }
  }
  if (Object.keys(updates).length > 0) applyDragPositions(updates)
}

function toggleLockSelection(keys = selectedNodeKeys.value): void {
  if (isNetTable.value || keys.length === 0) return
  toggleLockKeys(activeView.value, keys)
}

const { contextMenu, contextItems, openNodeContextMenu, openBlankContextMenu, onContextPick } = useBoardContextMenu({
  nodeMap: () => nodeMap.value, isNetTable: () => isNetTable.value,
  selectedNodeKeys: () => selectedNodeKeys.value, lockedSet: () => lockedSet.value,
  showMinimap: () => showMinimap.value, onSetNodeSelection: (keys, primary) => setNodeSelection(keys, primary),
  onToggleLock: (keys) => toggleLockSelection(keys), onSelectAll: selectAll, onClearSelection: clearSelection,
  nodeCenter: (key) => nodeCenter(key), onCenterPoint: (point) => centerOnPoint(point),
  onFit: () => fitView(), onToggleMinimap: () => { showMinimap.value = !showMinimap.value },
  onOpenTemplates: () => openTemplates()
})

// 平板触摸：没有滚轮，双指捏合缩放 / 平移。捏合一开始就取消单指的平移 / 拖节点 / 框选。
usePinchZoom({
  target: () => stageComp.value?.stage ?? null,
  enabled: () => !exporting.value,
  getZoom: () => zoom.value,
  getPan: () => pan.value,
  zoomAtPoint,
  panBy,
  setViewport,
  previewEl: () => stageComp.value?.stage?.querySelector('.viewport') ?? null,
  onPinchStart: () => {
    cancelPan()
    cancelNodeDrag()
    cancelMarquee()
    contextMenu.value = null
  }
})

function openTemplates(): void {
  contextMenu.value = null
  templatesOpen.value = true
}

function initLayouts(): void {
  cancelDragFn()
  reloadPositions()
  selection.value = null
  selectedNodeKeys.value = []
  focusNet.value = ''
  activePage.value = ''
  contextMenu.value = null
  templatesOpen.value = false
  void loadLocks(locksStorageKey())
  void nextTick(fitView)
}

const { onSaveTemplate, onApplyTemplate, onRemoveTemplate, onImportTemplates } = useBoardTemplateActions({
  model: () => props.model,
  view: () => activeView.value,
  lanesMode: () => lanesMode.value,
  positions: () => currentPositions.value,
  positionsByView,
  dirty,
  templatesOpen,
  templates: layoutTemplates,
  saveFromBoard: saveLayoutTemplate,
  remove: removeLayoutTemplate,
  importTemplates: importLayoutTemplates,
  cancelNodeDrag,
  clearSelection,
  fitView
})

function onKeyDown(event: KeyboardEvent): void {
  if (exporting.value || isEditableTarget(event.target)) return
  const shortcut = boardShortcut(event, {
    isNetTable: isNetTable.value,
    hasSelection: selectedNodeKeys.value.length > 0
  })
  if (!shortcut) return
  event.preventDefault()
  if (shortcut.kind === 'select-all') selectAll()
  else if (shortcut.kind === 'search') stageComp.value?.focusSearch()
  else if (shortcut.kind === 'toggle-lock') toggleLockSelection()
  else if (shortcut.kind === 'save') {
    if (dirty.value && !props.saving) saveLayout()
  } else if (shortcut.kind === 'nudge') nudgeSelection(shortcut.dx, shortcut.dy)
  else if (shortcut.kind === 'fit') fitView()
  else if (shortcut.kind === 'zoom') zoomBy(shortcut.factor)
  else {
    contextMenu.value = null
    cancelMarquee()
    clearSelection()
  }
}

function saveLayout(): void {
  emit('save-layout', buildLayoutPayload())
}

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
    return Object.keys(cur).length > 0 && Object.keys(cur).every((key) =>
      saved[key] && Math.abs(saved[key].x - cur[key].x) < 0.2 && Math.abs(saved[key].y - cur[key].y) < 0.2
    )
  })
  if (same) dirty.value = false
})
watch(dirty, (value) => emit('dirty-change', value), { immediate: true })
watch(activeView, () => {
  contextMenu.value = null
  selection.value = null
  selectedNodeKeys.value = []
  void nextTick(fitView)
})
watch(lanesMode, () => void nextTick(fitView))
onMounted(() => {
  initLayouts()
  void loadLayoutTemplates(templatesStorageKey())
  syncTheme()
  window.addEventListener('keydown', onKeyDown)
  themeObserver = new MutationObserver(syncTheme)
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
  if (typeof ResizeObserver !== 'undefined' && stageComp.value?.stage) {
    stageObserver = new ResizeObserver(() => {
      const beforeW = stageSize.value.w
      const beforeH = stageSize.value.h
      measureStage()
      // 统一用 measureStage 的小数尺寸比较：以前这里直接写 clientWidth 整数，
      // 紧接着 fitView 再改回小数，stageSize / viewBox 会来回抖一下。
      if (Math.abs(stageSize.value.w - beforeW) > 0.01 || Math.abs(stageSize.value.h - beforeH) > 0.01) {
        fitView()
      }
    })
    stageObserver.observe(stageComp.value.stage)
  }
})
onBeforeUnmount(() => {
  themeObserver?.disconnect()
  stageObserver?.disconnect()
  window.removeEventListener('keydown', onKeyDown)
  cancelMarquee()
  cancelPan()
  cancelNodeDrag()
})
</script>

<template>
  <div class="board-workbench">
    <SchematicBoardToolbar
      :model="model"
      :view="activeView"
      :lanes-mode="lanesMode"
      :sheet-layout="view === 'sheet' ? sheetLayout : null"
      :active-page="activePage"
      :node-label="pageNodeLabel"
      :is-net-table="isNetTable"
      :dirty="dirty"
      :saving="Boolean(saving)"
      :zoom-box="viewportBox"
      :marquee-mode="marqueeMode"
      :show-grid="showGrid"
      :show-rulers="showRulers"
      :show-minimap="showMinimap"
      :selected-count="selectedNodeKeys.length"
      :locked-count="lockedCount"
      :has-auto-backup="hasAutoBackup"
      :fullscreen="Boolean(fullscreen)"
      :left-open="leftOpen"
      @toggle-left="toggleLeft"
      @update:lanes-mode="lanesMode = $event"
      @update:sheet-layout="sheetLayout = $event"
      @pick-page="pickPage"
      @open-meta="emit('open-meta')"
      @select-all="selectAll"
      @select-kind="selectByKind"
      @toggle-lock="toggleLockSelection()"
      @unlock-all="unlockAllLocks(activeView)"
      @focus-search="stageComp?.focusSearch()"
      @open-templates="openTemplates"
      @toggle-marquee="marqueeMode = !marqueeMode"
      @toggle-grid="showGrid = !showGrid"
      @toggle-rulers="showRulers = !showRulers"
      @toggle-minimap="showMinimap = !showMinimap"
      @restore-auto="restoreAutoBackup"
      @restore-saved="restoreSavedLayout"
      @reset="resetLayout"
      @save="saveLayout"
      @zoom-out="zoomBy(1 / 1.15)"
      @zoom-in="zoomBy(1.15)"
      @fit="fitView"
      @export-svg="exportFile('svg')"
      @export-png="exportFile('png')"
      @export-pages="exportPages"
      @toggle-full="emit('toggle-full')"
    />

    <div class="board-body" :class="{ 'is-full': fullscreen, 'is-left-off': !fullscreen && !leftOpen, 'is-android-body': android, 'is-left-drawer-open': android && !fullscreen && leftOpen }">
      <div
        v-if="android && !fullscreen && leftOpen && !leftPinned"
        class="android-board-backdrop"
        @click="closeLeftDrawer()"
      ></div>
      <div
        v-if="android && !fullscreen && leftOpen"
        class="android-board-head"
      >
        <strong>图纸工作台</strong>
        <span class="android-board-tag">{{ activeView === 'lanes' ? '网络' : '页面' }}</span>
        <span class="android-board-head-actions">
          <DrawerPinButton :pinned="leftPinned" @toggle="leftPinned = !leftPinned" />
          <button type="button" class="android-board-close" title="关闭工作台" aria-label="关闭工作台" @click="closeLeftDrawer(true)"><HigIcon name="close" :size="18" /></button>
        </span>
      </div>
      <SchematicBoardLeft
        v-if="!fullscreen && leftOpen"
        :model="model"
        :view="activeView"
        :selection="selection"
        :focus-net="focusNet"
        @pick-node="(key) => { onSidePickNode(key); if (android) closeLeftDrawer() }"
        @pick-wire="(id) => { selectWire(id); if (android) closeLeftDrawer() }"
        @focus-net="(id) => { pickNet(id); if (android) closeLeftDrawer() }"
      />

      <SchematicBoardStage
        ref="stageComp"
        :model="model"
        :view="activeView"
        :geometry="geometry"
        :bounds="bounds"
        :positions="currentPositions"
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
        :locked-keys="lockedByView[activeView]"
        :selected-wire-id="selectedWireId"
        :active-wire-ids="activeWireIds"
        :traced-splice-keys="[...tracedSpliceKeys]"
        :traced-wire-ids="tracedWireIds"
        :traced-logical-ids="tracedLogicalIds"
        :issue-wire-ids="issueWireIds"
        :focus-wire-ids="focusWireIds"
        :focus-node-ids="focusNodeIds"
        :has-active-net="Boolean(activeNet)"
        :wire-tags-by-end="wireTagsByEnd"
        :guides="guides"
        :viewport-box="viewportBox"
        :stage-size="stageSize"
        :show-rulers="showRulers"
        :show-minimap="showMinimap"
        :dirty="dirty"
        :svg-view-box="svgViewBox"
        :bg-size="bgSize"
        @wheel="onWheel"
        @contextmenu="openBlankContextMenu"
        @pointer-down="onStagePointerDown"
        @blank-click="clearSelectionOnBlank"
        @pick="onPick"
        @focus-net="pickNet"
        @pick-wire="selectWire"
        @pick-logical="selectLogical"
        @pick-pin="selectPin"
        @select-node="selectNode"
        @start-node-drag="startNodeDrag"
        @node-context="openNodeContextMenu"
        @search-pick="locateSearchHit"
        @minimap-center="centerOnPoint"
        @arrange-align="arrangeSelection"
        @arrange-distribute="distributeSelection"
        @arrange-clear="clearSelection"
      />

      <SchematicBoardRight
        :model="model"
        :view="activeView"
        :net-mode="isNetTable"
        :selection="selection"
        :focus-net="focusNet"
        :android="android"
        :open="rightOpen"
        :pinned="rightPinned"
        @toggle-pin="rightPinned = !rightPinned"
        @close="closeRightDrawer"
        @pick="onPick"
        @pick-net="pickNet"
        @navigate="(target) => emit('navigate', target)"
      />

      <Teleport v-if="android && !fullscreen" to="#drawing-topbar-actions">
        <button
          type="button"
          class="tp-btn"
          :class="{ on: leftOpen }"
          title="打开或关闭图纸工作台"
          :aria-pressed="leftOpen"
          @click="toggleLeft"
        >
          <HigIcon name="sidebar" :size="19" />
          <span>工作台</span>
        </button>
        <button
          type="button"
          class="tp-btn"
          :class="{ on: rightOpen }"
          title="打开或关闭属性检查器"
          :aria-pressed="rightOpen"
          @click="toggleRight"
        >
          <HigIcon name="info" :size="19" />
          <span>属性</span>
        </button>
      </Teleport>
    </div>

    <ContextMenu
      :open="Boolean(contextMenu)"
      :x="contextMenu?.x ?? 0"
      :y="contextMenu?.y ?? 0"
      :items="contextItems"
      :width="214"
      @pick="onContextPick"
      @close="contextMenu = null"
    />
    <SchematicBoardTemplateDialog
      :open="templatesOpen"
      :view="activeView"
      :templates="layoutTemplates"
      @close="templatesOpen = false"
      @save="onSaveTemplate"
      @apply="onApplyTemplate"
      @remove="onRemoveTemplate"
      @import="onImportTemplates"
    />
  </div>
</template>

<style scoped src="./SchematicBoardWorkbench.css"></style>



