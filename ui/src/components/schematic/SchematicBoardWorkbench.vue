<script setup lang="ts">
/**
 * 整束电气原理图工作台：
 * - A3 图纸：标准横向 / 四区模块布局预设（电源保护 / 主接插件 / 并接分配 / 负载）；
 * - 泳道：按系统分层的整束视图，内部可切「泳道 / 网络优先」；
 * - 接线图在 `SchematicView` 里单独保留。
 *
 * 所有视图共用同一份只读模型、检查器与拖拽逻辑；位置表按视图分开保存。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'

import type { SchematicBoardLayout } from '../../api/schematic'
import { harnessProject } from '../../api/harness'
import type { BoardModel, BoardView, SheetLayoutPreset } from '../../ui/schematicBoard'
import { resolveDrawingMeta, type DrawingMeta } from '../../ui/drawingSheet'
import { useBoardDrag } from '../../composables/useBoardDrag'
import { useBoardLocks } from '../../composables/useBoardLocks'
import { useBoardLayoutTemplates } from '../../composables/useBoardLayoutTemplates'
import { useBoardMarquee } from '../../composables/useBoardMarquee'
import { useBoardTemplateActions } from '../../composables/useBoardTemplateActions'
import { useBoardViewport } from '../../composables/useBoardViewport'
import { useSchematicBoardExport } from '../../composables/useSchematicBoardExport'
import {
  alignRects,
  distributeRects,
  type AlignMode,
  type BoardRect,
  type DistributeAxis
} from '../../ui/boardArrange'
import type { BoardSearchHit } from '../../ui/boardSearch'
import { blankMenuItems, nodeMenuItems } from '../../ui/boardMenu'
import type { ContextMenuRow } from '../../ui/contextMenu'
import { copyText, isEditableTarget } from '../../ui/clipboard'
import { boardShortcut } from '../../ui/boardShortcuts'
import { panToCenter } from '../../ui/boardMinimap'
import { clonePositions, edgeCenterPoint, nodeCenterPoint, selectedNodeRects } from '../../ui/boardGeometry'
import { traceWireChain } from '../../ui/schematicBoardNets'
import { autoBoardLayout, buildBoardGeometry, mergeBoardLayout, type BoardPoint, type BoardPositions, type RenderedBoardEdge } from '../../ui/schematicBoardLayout'
import { boardExportStem } from '../../ui/schematicBoardCopy'
import { pageMetaFor } from '../../ui/schematicPaging'
import { buildNetTableLayout } from '../../ui/schematicBoardNetTable'
import type { BoardSelection } from '../../ui/schematicBoardPick'
import { schematicPalette } from '../../ui/schematicStyle'
import ContextMenu from '../common/ContextMenu.vue'
import SchematicBoardArrangeBar from './SchematicBoardArrangeBar.vue'
import SchematicBoardLeft from './SchematicBoardLeft.vue'
import SchematicBoardMinimap from './SchematicBoardMinimap.vue'
import SchematicBoardRight from './SchematicBoardRight.vue'
import SchematicBoardRulers from './SchematicBoardRulers.vue'
import SchematicBoardSearch from './SchematicBoardSearch.vue'
import SchematicBoardTemplateDialog from './SchematicBoardTemplateDialog.vue'
import SchematicBoardToolbar from './SchematicBoardToolbar.vue'
import SchematicBoardViewport from './SchematicBoardViewport.vue'

type LanesMode = 'lanes' | 'nets'

interface BoardNavigate {
  tab: 'wires' | 'pins' | 'connectors'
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
}>()

const emit = defineEmits<{
  (e: 'save-layout', layout: SchematicBoardLayout): void
  (e: 'navigate', target: BoardNavigate): void
  (e: 'open-meta'): void
  (e: 'dirty-change', value: boolean): void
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
const sheetLayout = ref<SheetLayoutPreset>(props.initialSheetPreset ?? 'standard')
/** A3 视图内部切到 blocks 时，沿用旧「模块」视图的版面、锁定与导出规则。 */
const activeView = computed<BoardView>(() =>
  props.view === 'sheet' && sheetLayout.value === 'blocks' ? 'blocks' : props.view
)
const lanesMode = ref<LanesMode>('lanes')
const dirty = ref(false)
const selection = ref<BoardSelection>(null)
const selectedNodeKeys = ref<string[]>([])
const focusNet = ref('')
const stageRef = ref<HTMLElement | null>(null)
const marqueeBoxRef = ref<HTMLElement | null>(null)
const svgRef = ref<SVGSVGElement | null>(null)
const showGrid = ref(false)
const showRulers = ref(true)
const showMinimap = ref(true)
const templatesOpen = ref(false)
const searchRef = ref<InstanceType<typeof SchematicBoardSearch> | null>(null)
const contextMenu = ref<{ x: number; y: number; nodeKey: string } | null>(null)
const layoutBackups = ref<Record<string, BoardPositions>>({})
const gridPatternId = `board-grid-${Math.random().toString(36).slice(2, 8)}`
let stageObserver: ResizeObserver | null = null
let suppressClick = false
let suppressBlankClick = false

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

function positionsFromSaved(): Record<BoardView, BoardPositions> {
  return {
    sheet: mergeBoardLayout(props.model, 'sheet', props.savedLayout?.sheet ?? {}),
    blocks: mergeBoardLayout(props.model, 'blocks', props.savedLayout?.blocks ?? {}),
    lanes: mergeBoardLayout(props.model, 'lanes', props.savedLayout?.lanes ?? {})
  }
}

function initLayouts(): void {
  cancelNodeDrag()
  positionsByView.value = positionsFromSaved()
  dirty.value = false
  selection.value = null
  selectedNodeKeys.value = []
  focusNet.value = ''
  activePage.value = ''
  layoutBackups.value = {}
  contextMenu.value = null
  templatesOpen.value = false
  void loadLocks(locksStorageKey())
  void nextTick(fitView)
}

const currentPositions = computed<BoardPositions>(() => positionsByView.value[activeView.value])
const geometry = computed(() => buildBoardGeometry(props.model, currentPositions.value, activeView.value))
const netLayout = computed(() => buildNetTableLayout(props.model))
const isNetTable = computed(() => activeView.value === 'lanes' && lanesMode.value === 'nets')
const activeBounds = computed(() =>
  isNetTable.value
    ? { width: netLayout.value.width, height: netLayout.value.height }
    : geometry.value.bounds
)
const bounds = computed(() => geometry.value.bounds)
const exportStem = computed(() =>
  boardExportStem(props.model.harnessCode, activeView.value, lanesMode.value)
)
const { exporting, exportFile, exportPages } = useSchematicBoardExport({
  svg: () => svgRef.value,
  bounds: () => activeBounds.value,
  view: () => activeView.value,
  pageIndex: () => props.model.pageIndex,
  activePage: () => activePage.value,
  setPage: (key) => {
    activePage.value = key
  },
  baseMeta: () => baseSheetMeta.value,
  stem: () => exportStem.value
})
const { zoom, pan, panning, stageSize, viewportTransform, measureStage, fitView, zoomBy, onWheel, startPan, cancelPan } =
  useBoardViewport({
    stage: () => stageRef.value,
    bounds: () => activeBounds.value,
    isNetTable: () => isNetTable.value,
    exporting: () => exporting.value,
    onPanMoved: () => markBlankGesture()
  })
function markBlankGesture(): void {
  suppressBlankClick = true
  window.setTimeout(() => {
    suppressBlankClick = false
  }, 0)
}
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
const activeNet = computed(() => props.model.nets.find((net) => net.id === focusNet.value) ?? null)
const pageNodes = computed<Set<string> | null>(() => {
  if (!activePage.value) return null
  const page = props.model.pageIndex.pages.find((item) => item.key === activePage.value)
  return page ? new Set(page.nodes) : null
})
const visibleNodes = computed(() =>
  pageNodes.value === null ? props.model.nodes : props.model.nodes.filter((node) => pageNodes.value!.has(node.key))
)
/**
 * 拖动期间冻结与拖动节点无关的边和标签：
 * 路由器每次都会全图重排通道/标签，拖一个并接点不该让其他连线跟着抖；
 * 只有与拖动节点直接相连的边实时重算，松手后再全图重排一次。
 */
const dragFrozenEdges = ref<Map<string, RenderedBoardEdge> | null>(null)
const { draggingKeys, guides, begin: beginNodeDrag, cancel: cancelNodeDrag } = useBoardDrag({
  zoom: () => zoom.value,
  pan: () => pan.value,
  setPan: (next) => {
    pan.value = next
  },
  stage: () => stageRef.value,
  nodes: () => visibleNodes.value,
  positions: () => currentPositions.value,
  onBegin: () => beginDragSnapshot(),
  onPreview: (updates: Record<string, BoardPoint>) => applyDragPositions(updates),
  onFinish: (updates: Record<string, BoardPoint>) => finishDrag(updates)
})
const dragKeySet = computed(() => new Set(draggingKeys.value))
const pageWires = computed(() => {
  const frozen = dragFrozenEdges.value
  const keys = dragKeySet.value
  const routed = geometry.value.wires.map((edge) => {
    // 选中线号时，整条追踪通路都要实时重算：即使拖的是路径中间/旁侧的接插件，
    // 也不能用拖动快照冻结，否则线会停在旧路径上直到松手。
    const live = keys.has(edge.fromKey) || keys.has(edge.toKey) || tracedWireIds.value.has(edge.wireId)
    if (!frozen || keys.size === 0 || live) return edge
    return frozen.get(edge.key) ?? edge
  })
  return pageNodes.value === null
    ? routed
    : routed.filter((edge) => pageNodes.value!.has(edge.fromKey) && pageNodes.value!.has(edge.toKey))
})

function applyDragPositions(updates: Record<string, BoardPoint>): void {
  const target = positionsByView.value[activeView.value]
  let changed = false
  for (const [key, point] of Object.entries(updates)) {
    const x = Math.max(8, point.x)
    const y = Math.max(8, point.y)
    const prev = target[key]
    if (!prev || Math.abs(prev.x - x) > 1e-6 || Math.abs(prev.y - y) > 1e-6) {
      target[key] = { x, y }
      changed = true
    }
  }
  if (changed) dirty.value = true
}

function beginDragSnapshot(): void {
  dragFrozenEdges.value = new Map(geometry.value.wires.map((edge) => [edge.key, edge]))
  suppressClick = true
}

function finishDrag(updates: Record<string, BoardPoint>): void {
  applyDragPositions(updates)
  dragFrozenEdges.value = null
  window.setTimeout(() => {
    suppressClick = false
  }, 0)
}
const { marqueeMode, start: startMarquee, cancel: cancelMarquee } = useBoardMarquee({
  stage: () => stageRef.value,
  marqueeBox: () => marqueeBoxRef.value,
  zoom: () => zoom.value,
  pan: () => pan.value,
  nodes: () => visibleNodes.value,
  positions: () => currentPositions.value,
  selectedKeys: () => selectedNodeKeys.value,
  setSelection: (keys, primary) => setNodeSelection(keys, primary),
  onBlankGesture: () => markBlankGesture()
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
const focusWireIds = computed(() => new Set(activeNet.value?.wires ?? []))
const focusNodeIds = computed(() => new Set(activeNet.value?.nodes ?? []))
const selectedWireId = computed(() =>
  !exporting.value && selection.value?.kind === 'wire' ? selection.value.id : ''
)
/** 选中线号后沿并接点追踪到最终孔位；导出时忽略临时选中，保持纸面只显示逻辑标签。 */
const tracedChain = computed(() => {
  if (!selectedWireId.value) return null
  return traceWireChain(props.model.wires, selectedWireId.value)
})
const tracedWireIds = computed(() => new Set(tracedChain.value?.wireIds ?? []))
const tracedSpliceKeys = computed(() => new Set(tracedChain.value?.spliceKeys ?? []))
/** 当前显示哪些导线：默认全部隐藏，只有追踪通路 / 网络聚焦 / 导出时才展开。 */
const visibleWires = computed(() => {
  if (exporting.value) return []
  if (activeNet.value) {
    return pageWires.value.filter((edge) => edge.kind === 'wire' && focusWireIds.value.has(edge.wireId))
  }
  if (selectedWireId.value) {
    return pageWires.value.filter((edge) => edge.kind === 'wire' && tracedWireIds.value.has(edge.wireId))
  }
  return []
})
/** 通路上所有线号标签浅色高亮，起始标签用深色。 */
const activeWireIds = computed(() => {
  if (exporting.value) return []
  if (selectedWireId.value) return [...tracedWireIds.value]
  if (activeNet.value) return [...focusWireIds.value]
  return []
})
const nodeMap = computed(() => new Map(props.model.nodes.map((node) => [node.key, node])))

// 空白拖动平移 / Shift 或框选模式下拖出选框
function onStagePointerDown(event: PointerEvent): void {
  if (event.button === 1) {
    startPan(event)
    return
  }
  if (event.button !== 0) return
  if (!isNetTable.value && (marqueeMode.value || event.shiftKey)) startMarquee(event)
  else startPan(event)
}

function startNodeDrag(event: PointerEvent, key: string): void {
  if (event.button !== 0) return
  let keys: string[]
  if (event.shiftKey) {
    keys = selectedNodeKeys.value.includes(key) ? [...selectedNodeKeys.value] : [key]
  } else if (selectedNodeKeys.value.includes(key)) {
    keys = [...selectedNodeKeys.value]
  } else if (selection.value?.kind === 'wire') {
    // 选中线号后拖动接插件时保留线号追踪：只把被拖节点记入选择，不覆盖 wire 选中态，
    // 这样连接线不会在 pointerdown 时被 nodes 选择顶掉，路径随节点位置实时重算。
    selectedNodeKeys.value = [key]
    keys = [key]
  } else {
    setNodeSelection([key], key)
    keys = [key]
  }
  suppressClick = false
  const movable = keys.filter((key) => !lockedSet.value.has(key))
  if (movable.length === 0) return
  beginNodeDrag(event, movable)
}

function setNodeSelection(keys: string[], primary?: string): void {
  const unique = [...new Set(keys)]
  selectedNodeKeys.value = unique
  if (unique.length === 0) {
    if (selection.value?.kind === 'node') selection.value = null
    return
  }
  const key = primary && unique.includes(primary) ? primary : unique[unique.length - 1]
  selection.value = { kind: 'node', key }
}
function selectNode(key: string, event?: MouseEvent): void {
  if (suppressClick) {
    suppressClick = false
    return
  }
  if (event?.shiftKey) {
    const next = selectedNodeKeys.value.includes(key)
      ? selectedNodeKeys.value.filter((item) => item !== key)
      : [...selectedNodeKeys.value, key]
    setNodeSelection(next, key)
    return
  }
  setNodeSelection([key], key)
}
function selectWire(id: string): void {
  if (selection.value?.kind === 'wire' && selection.value.id === id) {
    selection.value = null
    return
  }
  focusNet.value = ''
  selectedNodeKeys.value = []
  selection.value = { kind: 'wire', id }
}
function selectPin(key: string, pin: string): void {
  selectedNodeKeys.value = []
  selection.value = { kind: 'pin', key, pin }
}
function clearSelectionOnBlank(): void {
  if (suppressBlankClick) {
    suppressBlankClick = false
    return
  }
  selection.value = null
  selectedNodeKeys.value = []
  focusNet.value = ''
}
function onPick(sel: BoardSelection): void {
  selection.value = sel
  if (sel?.kind === 'node') selectedNodeKeys.value = [sel.key]
  else selectedNodeKeys.value = []
}
function onSidePickNode(key: string): void {
  setNodeSelection([key], key)
}
function selectAll(): void {
  const keys = visibleNodes.value.map((node) => node.key)
  setNodeSelection(keys, keys[keys.length - 1])
}
function selectByKind(kind: string): void {
  if (!kind) return
  const keys = visibleNodes.value.filter((node) => node.kind === kind).map((node) => node.key)
  setNodeSelection(keys, keys[keys.length - 1])
}
function clearSelection(): void {
  selection.value = null
  selectedNodeKeys.value = []
  focusNet.value = ''
}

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

function centerOnPoint(point: BoardPoint): void {
  if (isNetTable.value) return
  measureStage()
  pan.value = panToCenter(point, zoom.value, stageSize.value)
}

function nodeCenter(key: string): BoardPoint | null {
  return nodeCenterPoint(nodeMap.value.get(key), currentPositions.value[key])
}

async function locateSearchHit(hit: BoardSearchHit): Promise<void> {
  if (isNetTable.value) {
    lanesMode.value = 'lanes'
    await nextTick()
  }
  focusNet.value = ''
  if (hit.kind === 'node' || hit.kind === 'pin') {
    if (activePage.value && pageNodes.value && !pageNodes.value.has(hit.id)) activePage.value = ''
    if (hit.kind === 'pin') {
      selectedNodeKeys.value = []
      selection.value = { kind: 'pin', key: hit.id, pin: hit.pin ?? '' }
    } else {
      setNodeSelection([hit.id], hit.id)
    }
    await nextTick()
    const center = nodeCenter(hit.id)
    if (center) centerOnPoint(center)
    return
  }
  if (hit.kind === 'wire') {
    const edge = geometry.value.wires.find((item) => item.kind === 'wire' && item.wireId === hit.id)
    if (edge && activePage.value && pageNodes.value) {
      if (!pageNodes.value.has(edge.fromKey) || !pageNodes.value.has(edge.toKey)) activePage.value = ''
    }
    selectedNodeKeys.value = []
    selection.value = { kind: 'wire', id: hit.id }
    await nextTick()
    const routed = geometry.value.wires.find((item) => item.kind === 'wire' && item.wireId === hit.id) ?? edge
    if (routed) centerOnPoint(edgeCenterPoint(routed))
    return
  }
  const net = props.model.nets.find((item) => item.id === hit.id)
  if (!net) return
  if (isNetTable.value) {
    selection.value = null
    selectedNodeKeys.value = []
    focusNet.value = hit.id
    await nextTick()
    centerNetRow(hit.id)
    return
  }
  if (activePage.value && pageNodes.value && net.nodes.some((key) => !pageNodes.value!.has(key))) activePage.value = ''
  selection.value = null
  selectedNodeKeys.value = []
  focusNet.value = hit.id
  await nextTick()
  const points = net.nodes.map(nodeCenter).filter((point): point is BoardPoint => point !== null)
  if (points.length > 0) {
    const xs = points.map((point) => point.x)
    const ys = points.map((point) => point.y)
    centerOnPoint({
      x: (Math.min(...xs) + Math.max(...xs)) / 2,
      y: (Math.min(...ys) + Math.max(...ys)) / 2
    })
  }
}

function openNodeContextMenu(event: MouseEvent, key: string): void {
  if (isNetTable.value) return
  event.preventDefault()
  event.stopPropagation()
  if (!selectedNodeKeys.value.includes(key)) setNodeSelection([key], key)
  contextMenu.value = { x: event.clientX, y: event.clientY, nodeKey: key }
}

function openBlankContextMenu(event: MouseEvent): void {
  if (isNetTable.value) return
  event.preventDefault()
  contextMenu.value = { x: event.clientX, y: event.clientY, nodeKey: '' }
}

const contextItems = computed<ContextMenuRow[]>(() => {
  const menu = contextMenu.value
  if (!menu) return []
  if (menu.nodeKey) {
    const keys = selectedNodeKeys.value.includes(menu.nodeKey) ? selectedNodeKeys.value : [menu.nodeKey]
    const allLocked = keys.length > 0 && keys.every((key) => lockedSet.value.has(key))
    return nodeMenuItems(keys.length, allLocked)
  }
  return blankMenuItems(showMinimap.value)
})

function onContextPick(id: string): void {
  const menu = contextMenu.value
  contextMenu.value = null
  if (!menu) return
  if (id === 'toggle-lock') {
    const keys = selectedNodeKeys.value.includes(menu.nodeKey) ? selectedNodeKeys.value : [menu.nodeKey]
    toggleLockSelection(keys)
    return
  }
  if (id === 'center' && menu.nodeKey) {
    const center = nodeCenter(menu.nodeKey)
    if (center) centerOnPoint(center)
    return
  }
  if (id === 'copy-code' && menu.nodeKey) {
    const node = nodeMap.value.get(menu.nodeKey)
    const text = node ? [node.code, node.name].filter(Boolean).join(' ') : menu.nodeKey
    void copyText(text).then((ok) => {
      if (ok) ElMessage.success(`已复制：${text}`)
      else ElMessage.warning('复制失败，请手动复制编号')
    })
    return
  }
  if (id === 'select-all') selectAll()
  else if (id === 'open-templates') templatesOpen.value = true
  else if (id === 'fit') fitView()
  else if (id === 'toggle-minimap') showMinimap.value = !showMinimap.value
  else if (id === 'clear-selection') clearSelection()
}

function openTemplates(): void {
  contextMenu.value = null
  templatesOpen.value = true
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
  else if (shortcut.kind === 'search') searchRef.value?.focus()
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
    selectedNodeKeys.value = []
    if (isNetTable.value) void nextTick(() => centerNetRow(focusNet.value))
  }
}

const hasAutoBackup = computed(() => Boolean(layoutBackups.value[activeView.value]))
async function resetLayout(): Promise<void> {
  if (isNetTable.value) return
  try {
    await ElMessageBox.confirm(
      '将按当前视图重新自动排布，当前手工版面会被替换。排布后可用「撤销排布」恢复这次改动。',
      '自动排布',
      { confirmButtonText: '重新排布', cancelButtonText: '取消', type: 'warning' }
    )
  } catch {
    return
  }
  cancelNodeDrag()
  layoutBackups.value = { ...layoutBackups.value, [activeView.value]: clonePositions(currentPositions.value) }
  positionsByView.value[activeView.value] = autoBoardLayout(props.model, activeView.value)
  dirty.value = true
  selection.value = null
  selectedNodeKeys.value = []
  void nextTick(fitView)
}
function restoreAutoBackup(): void {
  const backup = layoutBackups.value[activeView.value]
  if (!backup) return
  cancelNodeDrag()
  positionsByView.value[activeView.value] = clonePositions(backup)
  const next = { ...layoutBackups.value }
  delete next[activeView.value]
  layoutBackups.value = next
  dirty.value = true
  selection.value = null
  selectedNodeKeys.value = []
  void nextTick(fitView)
}
function restoreSavedLayout(): void {
  cancelNodeDrag()
  positionsByView.value = positionsFromSaved()
  dirty.value = false
  selection.value = null
  selectedNodeKeys.value = []
  focusNet.value = ''
  layoutBackups.value = {}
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
      :zoom="zoom"
      :marquee-mode="marqueeMode"
      :show-grid="showGrid"
      :show-rulers="showRulers"
      :show-minimap="showMinimap"
      :selected-count="selectedNodeKeys.length"
      :locked-count="lockedCount"
      :has-auto-backup="hasAutoBackup"
      @update:lanes-mode="lanesMode = $event"
      @update:sheet-layout="sheetLayout = $event"
      @pick-page="pickPage"
      @open-meta="emit('open-meta')"
      @select-all="selectAll"
      @select-kind="selectByKind"
      @toggle-lock="toggleLockSelection()"
      @unlock-all="unlockAllLocks(activeView)"
      @focus-search="searchRef?.focus()"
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
    />

    <div class="board-body">
      <SchematicBoardLeft
        :model="model"
        :view="activeView"
        :selection="selection"
        :focus-net="focusNet"
        @pick-node="onSidePickNode"
        @pick-wire="selectWire"
        @focus-net="pickNet"
      />

      <section ref="stageRef" class="board-stage" :class="{ panning }" @wheel.prevent="onWheel" @contextmenu="openBlankContextMenu">
        <svg
          ref="svgRef"
          :viewBox="svgViewBox"
          preserveAspectRatio="xMidYMid meet"
          class="board-svg"
          :data-view="activeView"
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
            @pointerdown="onStagePointerDown"
            @click="clearSelectionOnBlank"
          />

          <SchematicBoardViewport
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
            :viewport-transform="viewportTransform"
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
            :issue-wire-ids="issueWireIds"
            :focus-wire-ids="focusWireIds"
            :focus-node-ids="focusNodeIds"
            :has-active-net="Boolean(activeNet)"
            :wire-tags-by-end="wireTagsByEnd"
            :guides="guides"
            @pick="onPick"
            @focus-net="pickNet"
            @pick-wire="selectWire"
            @pick-pin="selectPin"
            @select-node="selectNode"
            @start-node-drag="startNodeDrag"
            @node-context="openNodeContextMenu"
          />

          <!-- 标尺：屏幕坐标，不随画布缩放，只作位置参考 -->
          <SchematicBoardRulers
            v-if="!exporting && showRulers"
            :width="stageSize.w"
            :height="stageSize.h"
            :pan="pan"
            :zoom="zoom"
            :palette="palette"
          />
        </svg>

        <!-- 框选选框：屏幕坐标 HTML 浮层，拖动时由 useBoardMarquee 直接更新样式 -->
        <div
          ref="marqueeBoxRef"
          class="marquee-box"
          aria-hidden="true"
          :style="{ color: palette.accent }"
        ></div>

        <SchematicBoardSearch ref="searchRef" :model="model" @pick="locateSearchHit" />

        <SchematicBoardMinimap
          v-if="!exporting && showMinimap && !isNetTable"
          :model="model"
          :positions="currentPositions"
          :bounds="bounds"
          :pan="pan"
          :zoom="zoom"
          :stage-size="stageSize"
          :palette="palette"
          :selected-keys="selectedNodeKeys"
          @center="centerOnPoint"
        />

        <SchematicBoardArrangeBar
          v-if="!exporting && !isNetTable && selectedNodeKeys.length >= 2"
          :count="selectedNodeKeys.length"
          @align="arrangeSelection"
          @distribute="distributeSelection"
          @clear="clearSelection"
        />

        <div class="stage-hint">
          <template v-if="isNetTable">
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

      <SchematicBoardRight
        :model="model"
        :view="activeView"
        :net-mode="isNetTable"
        :selection="selection"
        :focus-net="focusNet"
        @pick="onPick"
        @pick-net="pickNet"
        @navigate="(target) => emit('navigate', target)"
      />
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
