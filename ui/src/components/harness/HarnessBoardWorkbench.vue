<script setup lang="ts">
/**
 * 线束图画板：同一张线束图下有「线束图 / 走向 / 拓扑图」三个并列页签。
 *
 * - 线束图：旧线束图风格（护套块、端子引线着色、黑色主干 / 吊线、分支环、并接点），
 *   由 `HarnessTopologyView` 按 `buildBoard` + `drawBoard` 画；
 * - 走向：结构数据编辑（节点增删、拖节点改上级、段长 / 来源 / 方向），共用同一份草稿；
 * - 拓扑图：复用公共画板的卡片式节点 / 折线场景，支持拖版面、走线追踪与导出。
 *
 * 三个视图共用 `useTreeDraft`，结构改完保存后三个视图一起更新。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import {
  harnessPower,
  harnessProject,
  harnessTree,
  harnessWires,
  loadHarness,
  seedHarnessTree,
  saveHarnessTree,
  saveHarnessExtras,
  type ConnectorRow,
  type FuseRow,
  type GroundRow,
  type HarnessDoc,
  type PinSetRow,
  type SpliceRow,
  type TreeDoc,
  type TreeNodeRow,
  type WireRow
} from '../../api/harness'
import { openBoardWindow } from '../../api/boardWindow'
import { listElectric, type PartRow } from '../../api/electric'
import { uiExtraGet, uiExtraSet } from '../../api/uiExtra'
import { useTreeDraft } from '../../composables/useTreeDraft'
import { useBoardViewport } from '../../composables/useBoardViewport'
import { useBoardDrag } from '../../composables/useBoardDrag'
import { useBoardMarquee } from '../../composables/useBoardMarquee'
import { boardDrawingKind, resolveDrawingMeta, type DrawingMetaSource } from '../../ui/drawingSheet'
import type { BoardMenuItem } from '../../ui/boardMenu'
import { checkHarness, type CheckIssue } from '../../ui/harnessCheck'
import { attachIssue, parentOf, TREE_KINDS } from '../../ui/harnessTree'
import { branchOptionsOf, featureOptionsOf } from '../../ui/harnessBoard/boardCanvasInfo'
import { buildBoard, type Board, type BoardScope } from '../../ui/harnessBoard/boardModel'
import {
  hitBranch,
  hitHouse,
  hitRun,
  hitSideBranch,
  hitSplice
} from '../../ui/harnessBoard/boardHit'
import { chromeExportBounds } from '../../ui/harnessBoard/boardChrome'
import { exportBoardPngFile, exportBoardSvgFile, type BoardExportState } from '../../ui/harnessBoard/boardExport'
import { wireTraceOfWire } from '../../ui/harnessBoard/wireTrace'
import {
  buildHarnessScene,
  cleanPositions,
  type HarnessSceneEdge,
  type HarnessSceneNode,
  type HarnessSceneInput,
  type HarnessScope
} from '../../ui/harnessBoard/scene'
import { errorText } from '../../api/ipc'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { schematicPalette } from '../../ui/schematicStyle'
import { wireColorHex } from '../../ui/domainColors'
import {
  exportSchematicPng,
  exportSchematicSvg,
  schematicSvgMarkup
} from '../../ui/schematicExport'
import DrawingMetaDialog from '../common/DrawingMetaDialog.vue'
import HarnessSceneNodeCard from './HarnessSceneNode.vue'
import HarnessTopologyView from './HarnessTopologyView.vue'
import TreeCanvas from './TreeCanvas.vue'
import SchematicBoardContextMenu from '../schematic/SchematicBoardContextMenu.vue'
import SchematicBoardEdge from '../schematic/SchematicBoardEdge.vue'
import SchematicBoardMinimap from '../schematic/SchematicBoardMinimap.vue'
import SchematicBoardRulers from '../schematic/SchematicBoardRulers.vue'

const props = defineProps<{
  harnessId: string
  title?: string
  standalone?: boolean
  readonly?: boolean
  reloadKey?: number
}>()

const emit = defineEmits<{
  pick: [id: string]
  split: [payload: { segmentId: string; atMm: number }]
}>()

const stageRef = ref<HTMLElement | null>(null)
const sceneSvgRef = ref<SVGSVGElement | null>(null)
const marqueeBoxRef = ref<HTMLDivElement | null>(null)

const loading = ref(false)
const saving = ref(false)
const exporting = ref(false)
const dark = ref(false)
const full = ref(false)
const metaOpen = ref(false)
const viewMode = ref<'harness' | 'route' | 'topology'>('harness')
const linkStyle = ref<'elbow' | 'diagonal'>('elbow')

const connectors = ref<ConnectorRow[]>([])
const pinRows = ref<PinSetRow[]>([])
const wireRows = ref<WireRow[]>([])
const spliceRows = ref<SpliceRow[]>([])
const terminals = ref<PartRow[]>([])
const grounds = ref<GroundRow[]>([])
const fuses = ref<FuseRow[]>([])
const drawingSource = ref<DrawingMetaSource>({})

const {
  nodes,
  segments,
  fixedPoints,
  protections,
  attachments,
  problems: backendProblems,
  picked,
  dirty,
  canUndo,
  canRedo,
  issues: draftIssues,
  load,
  clear,
  undo,
  redo,
  move,
  unparent,
  add,
  remove,
  split,
  patchNode,
  patchSegment
} = useTreeDraft(() => connectors.value)

const treeDoc = computed<TreeDoc>(() => ({
  nodes: nodes.value,
  segments: segments.value,
  problems: backendProblems.value,
  fixedPoints: fixedPoints.value,
  protections: protections.value,
  attachments: attachments.value
}))

const kind = ref<'all' | 'branch' | 'feature'>('all')
const branchId = ref('')
const featureValue = ref('')
const onlyPath = ref(false)
const branchOptions = computed(() => branchOptionsOf(treeDoc.value))
const featureOptions = computed(() => featureOptionsOf(pinRows.value))
const scope = computed<HarnessScope>(() => {
  if (kind.value === 'branch' && branchId.value) return { kind: 'branch', segment: branchId.value }
  if (kind.value === 'feature' && featureValue.value) {
    return { kind: 'feature', value: featureValue.value, only: onlyPath.value }
  }
  return { kind: 'all' }
})

/** 节点版面坐标单独存 ui_extra；拖动中的预览也进场景，所以连线跟着实时重算。 */
const positionOverrides = ref<Record<string, { x: number; y: number }>>({})
const dragPositions = ref<Record<string, { x: number; y: number }>>({})
const layoutKey = computed(() => `harness-board-layout:${props.harnessId}`)

const mergedPositions = computed(() => ({
  ...positionOverrides.value,
  ...dragPositions.value
}))

const sceneInput = computed<HarnessSceneInput>(() => ({
  connectors: connectors.value,
  pins: pinRows.value,
  wires: wireRows.value,
  splices: spliceRows.value,
  tree: treeDoc.value
}))

const scene = computed(() =>
  buildHarnessScene(sceneInput.value, { positions: mergedPositions.value, scope: scope.value })
)
const positions = computed(() => scene.value.positions)

const palette = computed(() => schematicPalette(dark.value && !exporting.value))

const selection = ref<{ kind: 'node' | 'edge' | 'pin'; key?: string; id?: string; pin?: string } | null>(null)
const selectedNodeKeys = ref<string[]>([])
const selectedEdgeId = ref('')
const selectedPinKey = ref('')
const selectedWireId = ref('')
/** 拓扑图（旧线束图）当前选中的对象：护套 / 分支环 / 并接点 / 分支段。 */
type TopoPick = { kind: 'house' | 'branch' | 'splice' | 'edge'; id: string }
const topoPick = ref<TopoPick | null>(null)
const lockedKeys = ref<string[]>([])
const selectedNodeKey = computed(() => selectedNodeKeys.value[selectedNodeKeys.value.length - 1] ?? '')
const nodeByKey = computed(() => new Map(scene.value.nodes.map((node) => [node.key, node])))

const selectedNode = computed<HarnessSceneNode | null>(
  () => (selectedNodeKey.value ? nodeByKey.value.get(selectedNodeKey.value) ?? null : null)
)
const selectedEdge = computed<HarnessSceneEdge | null>(
  () => (selectedEdgeId.value ? scene.value.edges.find((edge) => edge.segmentId === selectedEdgeId.value) ?? null : null)
)

const selectedTreeNode = computed<TreeNodeRow | null>(() => {
  const node = selectedNode.value
  if (!node || !node.nodeId || node.kind === 'splice') return null
  return nodes.value.find((item) => item.id === node.nodeId) ?? null
})

const selectedTreeSegment = computed(() => {
  const edge = selectedEdge.value
  if (!edge) return null
  return segments.value.find((item) => item.id === edge.segmentId) ?? null
})

const tracedWire = computed(() => wireRows.value.find((wire) => wire.id === selectedWireId.value) ?? null)
const tracing = computed(() => tracedWire.value !== null)
const activeTrace = computed(() => {
  const wire = tracedWire.value
  if (!wire) return null
  return wireTraceOfWire(wire, {
    wires: wireRows.value,
    pinSets: pinRows.value,
    connectors: connectors.value,
    splices: spliceRows.value,
    tree: treeDoc.value
  })
})
const traceSegmentIds = computed<Set<string>>(() => activeTrace.value?.focus.segments ?? new Set<string>())
const traceNodeKeys = computed<Set<string> | null>(() => {
  const trace = activeTrace.value
  if (!trace) return null
  const keys = new Set<string>()
  for (const edge of scene.value.edges) {
    if (traceSegmentIds.value.has(edge.segmentId)) {
      keys.add(edge.fromKey)
      keys.add(edge.toKey)
    }
  }
  for (const node of scene.value.nodes) {
    if (node.connectorId && trace.focus.pins.has(node.connectorId)) keys.add(node.key)
    if (node.kind === 'splice' && node.nodeId && trace.splices.has(node.nodeId)) keys.add(node.key)
  }
  return keys
})
function edgeColor(edge: HarnessSceneEdge): string {
  const trace = activeTrace.value
  if (trace && traceSegmentIds.value.has(edge.segmentId) && trace.color) {
    return wireColorHex(trace.color, palette.value.dark) || palette.value.accent
  }
  return ''
}
function edgeLabelVisible(edge: HarnessSceneEdge): boolean {
  if (!tracing.value) return true
  return traceSegmentIds.value.has(edge.segmentId)
}
function nodeDimmed(node: HarnessSceneNode): boolean {
  const keys = traceNodeKeys.value
  if (!keys) return false
  return !keys.has(node.key)
}
function edgeFocused(edge: HarnessSceneEdge): boolean {
  return selectedEdgeId.value === edge.segmentId || traceSegmentIds.value.has(edge.segmentId)
}
function edgeDimmed(edge: HarnessSceneEdge): boolean {
  return tracing.value && !traceSegmentIds.value.has(edge.segmentId)
}
const activeWireIds = computed(() => activeTrace.value?.wireIds ?? [])
const sceneViewBox = computed(() =>
  exporting.value
    ? `0 0 ${bounds.value.width} ${bounds.value.height}`
    : `0 0 ${Math.max(1, stageSize.value.w)} ${Math.max(1, stageSize.value.h)}`
)
const allIssues = computed(() =>
  dirty.value
    ? [...new Set(draftIssues.value)]
    : [...new Set([...backendProblems.value, ...draftIssues.value])]
)
const drawingMeta = computed(() =>
  resolveDrawingMeta(
    drawingSource.value,
    boardDrawingKind(
      kind.value === 'feature' ? featureValue.value : null,
      kind.value === 'branch' ? branchId.value : null
    )
  )
)
const checkIssues = computed<CheckIssue[]>(() => {
  if (!connectors.value.length && !nodes.value.length) return []
  return checkHarness({
    connectors: connectors.value,
    pins: pinRows.value,
    wires: wireRows.value,
    splices: spliceRows.value,
    tree: treeDoc.value,
    terminals: terminals.value,
    grounds: grounds.value,
    fuses: fuses.value
  })
})

// ───────────────────────────── 拓扑图（旧线束图模型） ─────────────────────────────
const boardScope = computed<BoardScope>(() => {
  if (kind.value === 'branch' && branchId.value) return { kind: 'branch', segment: branchId.value }
  if (kind.value === 'feature' && featureValue.value) {
    return { kind: 'feature', value: featureValue.value, only: onlyPath.value }
  }
  return { kind: 'all' }
})

const topoBoard = computed<Board>(() =>
  buildBoard(
    {
      connectors: connectors.value,
      pins: pinRows.value,
      tree: treeDoc.value,
      wires: wireRows.value,
      splices: spliceRows.value
    },
    boardScope.value
  )
)
const topoFrame = computed(() => chromeExportBounds(topoBoard.value.bounds, drawingMeta.value))
const topoBounds = computed(() => ({
  width: Math.max(1, topoFrame.value.x2 - topoFrame.value.x1),
  height: Math.max(1, topoFrame.value.y2 - topoFrame.value.y1)
}))
const bounds = computed(() => (viewMode.value === 'harness' ? topoBounds.value : scene.value.bounds))

const topoSelectedHouseId = computed(() => (topoPick.value?.kind === 'house' ? topoPick.value.id : ''))
const topoBranchFocus = computed(() => (topoPick.value?.kind === 'branch' ? topoPick.value.id : ''))
const topoSpliceFocus = computed(() => (topoPick.value?.kind === 'splice' ? topoPick.value.id : ''))

const topoFlagged = computed<Set<string>>(() => {
  const set = new Set<string>()
  for (const issue of checkIssues.value) {
    if (issue.level !== 'error') continue
    for (const id of issue.connectors) set.add(id)
  }
  return set
})

const topoTrace = computed(() => {
  const wire = tracedWire.value
  if (!wire || viewMode.value !== 'harness') return undefined
  const trace = wireTraceOfWire(wire, {
    wires: wireRows.value,
    pinSets: pinRows.value,
    connectors: connectors.value,
    splices: spliceRows.value,
    tree: treeDoc.value
  })
  return { focus: trace.focus, color: trace.color, splices: trace.splices }
})

/** 小地图用：护套 + 分支环 + 并接点，坐标统一换成相对图纸框左上角。 */
const topoMinimapNodes = computed(() => {
  const nodes: { key: string; kind: string; width: number; height: number }[] = []
  for (const house of topoBoard.value.houses) {
    nodes.push({ key: `house:${house.id}`, kind: 'connector', width: house.w, height: house.h })
  }
  for (const branch of topoBoard.value.branches) {
    nodes.push({ key: `branch:${branch.id}`, kind: 'branch', width: 10, height: 10 })
  }
  for (const splice of topoBoard.value.splices) {
    if (splice.placed) nodes.push({ key: `splice:${splice.id}`, kind: 'splice', width: 10, height: 10 })
  }
  return nodes
})
const topoMinimapPositions = computed<Record<string, { x: number; y: number }>>(() => {
  const { x1, y1 } = topoFrame.value
  const out: Record<string, { x: number; y: number }> = {}
  for (const house of topoBoard.value.houses) {
    out[`house:${house.id}`] = { x: house.x - x1, y: house.y - y1 }
  }
  for (const branch of topoBoard.value.branches) {
    out[`branch:${branch.id}`] = { x: branch.x - x1 - 5, y: branch.y - y1 - 5 }
  }
  for (const splice of topoBoard.value.splices) {
    if (splice.placed) out[`splice:${splice.id}`] = { x: splice.x - x1 - 5, y: splice.y - y1 - 5 }
  }
  return out
})
const topoMinimapSelected = computed(() => {
  const pick = topoPick.value
  return pick && pick.kind !== 'edge' ? [`${pick.kind}:${pick.id}`] : []
})
const sceneMinimapNodes = computed(() =>
  scene.value.nodes.map((node) => ({ key: node.key, kind: node.kind, width: node.width, height: node.height }))
)
const emptyChecked = new Set<string>()
const topoSelectedHouse = computed(() =>
  topoPick.value?.kind === 'house' ? topoBoard.value.houses.find((item) => item.id === topoPick.value?.id) ?? null : null
)
const topoSelectedBranch = computed(() =>
  topoPick.value?.kind === 'branch' ? topoBoard.value.branches.find((item) => item.id === topoPick.value?.id) ?? null : null
)
const topoSelectedSplice = computed(() =>
  topoPick.value?.kind === 'splice' ? topoBoard.value.splices.find((item) => item.id === topoPick.value?.id) ?? null : null
)
const topoSelectedRun = computed(() =>
  topoPick.value?.kind === 'edge' ? topoBoard.value.runs.find((item) => item.id === topoPick.value?.id) ?? null : null
)

const topoMarqueeNodes = computed(() =>
  topoBoard.value.houses.map((house) => ({ key: `house:${house.id}`, width: house.w, height: house.h }))
)
const topoMarqueePositions = computed<Record<string, { x: number; y: number }>>(() => {
  const { x1, y1 } = topoFrame.value
  const out: Record<string, { x: number; y: number }> = {}
  for (const house of topoBoard.value.houses) {
    out[`house:${house.id}`] = { x: house.x - x1, y: house.y - y1 }
  }
  return out
})

const summaryText = computed(() => {
  const s = scene.value.summary
  const parts = [
    `${s.connectors} 台接插件`,
    `${s.pins} 根已用端子`,
    `${s.branches} 个分支点`,
    `${s.splices} 处并接`,
    `${s.segments} 段`
  ]
  if (checkIssues.value.length > 0) parts.push(`校验 ${checkIssues.value.length}`)
  if (dirty.value) parts.push('结构有改动')
  return parts.join(' · ')
})

// ───────────────────────────── 视口 / 拖动 / 框选 ─────────────────────────────
const {
  zoom,
  pan,
  panning,
  stageSize,
  measureStage,
  fitView,
  zoomBy,
  onWheel,
  startPan,
  cancelPan,
  viewportTransform
} = useBoardViewport({
  stage: () => stageRef.value,
  bounds: () => bounds.value,
  isNetTable: () => false,
  exporting: () => exporting.value,
  onPanMoved: () => clearSelection(false)
})

const {
  marqueeMode,
  start: startMarquee,
  cancel: cancelMarquee
} = useBoardMarquee({
  stage: () => stageRef.value,
  marqueeBox: () => marqueeBoxRef.value,
  zoom: () => zoom.value,
  pan: () => pan.value,
  nodes: () => (viewMode.value === 'harness' ? topoMarqueeNodes.value : scene.value.nodes),
  positions: () => (viewMode.value === 'harness' ? topoMarqueePositions.value : positions.value),
  selectedKeys: () => (viewMode.value === 'harness' ? topoMinimapSelected.value : selectedNodeKeys.value),
  setSelection: (keys, primary) => {
    if (viewMode.value === 'harness') {
      selectTopoHouses(keys, primary)
      return
    }
    selectedNodeKeys.value = keys
    selectedEdgeId.value = ''
    selectedPinKey.value = ''
    selectedWireId.value = ''
    if (primary) selection.value = { kind: 'node', key: primary }
  },
  onBlankGesture: () => {
    topoPick.value = null
    selectedEdgeId.value = ''
    selectedPinKey.value = ''
    selectedWireId.value = ''
  }
})

const { begin: beginNodeDrag, cancel: cancelNodeDrag } = useBoardDrag({
  zoom: () => zoom.value,
  pan: () => pan.value,
  setPan: (next) => {
    pan.value = next
  },
  stage: () => stageRef.value,
  nodes: () => scene.value.nodes.map((node) => ({ key: node.key, width: node.width, height: node.height })),
  positions: () => positions.value,
  onBegin: () => {
    contextMenu.value = null
    suppressBlankClick = true
  },
  onPreview: (updates) => {
    dragPositions.value = updates
  },
  onFinish: (updates) => {
    const next = { ...positionOverrides.value }
    for (const [key, point] of Object.entries(updates)) next[key] = point
    positionOverrides.value = next
    dragPositions.value = {}
    void persistPositions()
    window.setTimeout(() => {
      suppressBlankClick = false
    }, 0)
  }
})

const showRulers = ref(true)
const showMinimap = ref(true)

function persistPositions(): Promise<void> {
  if (!props.harnessId) return Promise.resolve()
  return uiExtraSet(layoutKey.value, positionOverrides.value).then(
    () => undefined,
    () => undefined
  )
}

function syncTheme(): void {
  dark.value = document.documentElement.dataset.theme === 'dark'
}

function measureAndFit(): void {
  measureStage()
  if (viewMode.value !== 'route' || scope.value.kind === 'all') {
    fitView()
    return
  }
  const w = stageSize.value.w
  const h = stageSize.value.h
  const visible = scene.value.nodes
  if (visible.length === 0) {
    fitView()
    return
  }
  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity
  for (const node of visible) {
    minX = Math.min(minX, node.x)
    minY = Math.min(minY, node.y)
    maxX = Math.max(maxX, node.x + node.width)
    maxY = Math.max(maxY, node.y + node.height)
  }
  const bw = Math.max(1, maxX - minX)
  const bh = Math.max(1, maxY - minY)
  const z = Math.min(1, Math.max(0.22, Math.min((w - 40) / bw, (h - 40) / bh)))
  zoom.value = Math.round(z * 100) / 100
  pan.value = {
    x: (w - bw * zoom.value) / 2 - minX * zoom.value,
    y: (h - bh * zoom.value) / 2 - minY * zoom.value
  }
}

function onResize(): void {
  measureStage()
}

watch(
  () => [props.harnessId, props.reloadKey],
  () => void loadData()
)

let themeObserver: MutationObserver | null = null
let resizeObserver: ResizeObserver | null = null

onMounted(() => {
  syncTheme()
  themeObserver = new MutationObserver(syncTheme)
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
  if (stageRef.value) {
    resizeObserver = new ResizeObserver(onResize)
    resizeObserver.observe(stageRef.value)
  }
  window.addEventListener('keydown', onKeyDown)
  void loadData()
})

onBeforeUnmount(() => {
  themeObserver?.disconnect()
  resizeObserver?.disconnect()
  window.removeEventListener('keydown', onKeyDown)
  cancelMarquee()
  cancelPan()
  cancelNodeDrag()
})

let loadSeq = 0
async function loadData(): Promise<void> {
  const seq = ++loadSeq
  if (!props.harnessId) {
    clear()
    connectors.value = []
    pinRows.value = []
    wireRows.value = []
    spliceRows.value = []
    positionOverrides.value = {}
    sceneReset()
    return
  }
  loading.value = true
  try {
    const [doc, tree, wireDoc, terminalList, power, stored] = await Promise.all([
      loadHarness(props.harnessId),
      harnessTree(props.harnessId),
      harnessWires(props.harnessId),
      listElectric('', '端子').catch(() => []),
      harnessPower().catch(() => null),
      uiExtraGet<unknown>(layoutKey.value).catch(() => null)
    ])
    if (seq !== loadSeq) return
    connectors.value = doc.connectors
    pinRows.value = doc.pins
    wireRows.value = wireDoc.wires
    spliceRows.value = wireDoc.splices
    terminals.value = terminalList
    grounds.value = power?.grounds.map((item) => ({ ...item.ground })) ?? []
    fuses.value = power?.fuses.map((item) => ({ ...item.fuse })) ?? []
    drawingSource.value = {
      code: doc.code,
      name: doc.name,
      drawings: doc.drawings,
      drawingProps: doc.drawingProps,
      revisions: doc.revisions
    }
    positionOverrides.value = cleanPositions(stored)
    dragPositions.value = {}
    load(tree)
    // 数据换了：之前选中的节点 / 段可能不在了
    sceneReset()
    const lostBranch = kind.value === 'branch' && branchId.value && !tree.segments.some((item) => item.id === branchId.value)
    const lostFeature = kind.value === 'feature' && featureValue.value && !featureOptions.value.includes(featureValue.value)
    if (lostBranch || lostFeature) {
      kind.value = 'all'
      branchId.value = ''
      featureValue.value = ''
    }
    await nextTick()
    measureAndFit()
  } catch (err) {
    if (seq !== loadSeq) return
    clear()
    toastError(err, '读线束图')
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

function sceneReset(): void {
  selection.value = null
  topoPick.value = null
  selectedNodeKeys.value = []
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  selectedWireId.value = ''
  contextMenu.value = null
}

// ───────────────────────────── 选中 / 定位 ─────────────────────────────
function clearSelection(clearWire = true): void {
  selection.value = null
  topoPick.value = null
  selectedNodeKeys.value = []
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  if (clearWire) selectedWireId.value = ''
}

function selectNode(key: string): void {
  if (!nodeByKey.value.has(key)) return
  if (!selectedNodeKeys.value.includes(key)) setNodeSelection([key], key)
  selection.value = { kind: 'node', key }
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  topoPick.value = null
}

function onScenePin(key: string, pin: string): void {
  selectNode(key)
  selectedPinKey.value = `${key}#${pin}`
}

function onNodePointerDown(event: PointerEvent, key: string): void {
  if (viewMode.value !== 'topology' || exporting.value || panning.value || event.button !== 0) return
  if (marqueeMode.value || event.shiftKey) return
  event.stopPropagation()
  contextMenu.value = null
  let keys = selectedNodeKeys.value
  if (!keys.includes(key)) {
    setNodeSelection([key], key)
    keys = [key]
  } else {
    selection.value = { kind: 'node', key }
  }
  const movable = keys.filter((item) => !lockedKeys.value.includes(item))
  if (movable.length === 0) return
  beginNodeDrag(event, movable)
}

function openNodeContextMenu(event: MouseEvent, key: string): void {
  if (viewMode.value !== 'topology' || exporting.value) return
  event.preventDefault()
  event.stopPropagation()
  if (!selectedNodeKeys.value.includes(key)) setNodeSelection([key], key)
  contextMenu.value = { x: event.clientX, y: event.clientY, nodeKey: key, edgeId: '' }
}

function openSceneBlankContextMenu(event: MouseEvent): void {
  if (exporting.value) return
  openBlankContextMenu(event)
}

function openEdgeContextMenu(event: MouseEvent, id: string): void {
  if (viewMode.value !== 'topology' || exporting.value) return
  event.preventDefault()
  event.stopPropagation()
  pickEdge(id)
  contextMenu.value = { x: event.clientX, y: event.clientY, nodeKey: '', edgeId: id }
}

function setNodeSelection(keys: string[], primary?: string): void {
  const unique = [...new Set(keys)].filter((key) => nodeByKey.value.has(key))
  topoPick.value = null
  selectedNodeKeys.value = unique
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  if (unique.length === 0) {
    if (selection.value?.kind === 'node') selection.value = null
    return
  }
  const key = primary && unique.includes(primary) ? primary : unique[unique.length - 1]
  selection.value = { kind: 'node', key }
}

/** 拓扑图选中对象 → 同步到公共的 scene 选中态（右侧信息、走向页签共用）。 */
function selectTopoPick(pick: TopoPick): void {
  if (pick.kind === 'edge') {
    topoPick.value = pick
    selectedNodeKeys.value = []
    selectedEdgeId.value = pick.id
    selectedPinKey.value = ''
    selectedWireId.value = ''
    selection.value = { kind: 'edge', id: pick.id }
    return
  }
  const house = pick.kind === 'house' ? topoBoard.value.houses.find((item) => item.id === pick.id) : null
  const connectorId = house?.id ?? ''
  const node = scene.value.nodes.find((item) => {
    if (pick.kind === 'house') return item.connectorId === pick.id
    if (pick.kind === 'splice') return item.kind === 'splice' && item.nodeId === pick.id
    return item.nodeId === pick.id
  })
  selection.value = node ? { kind: 'node', key: node.key } : null
  selectedNodeKeys.value = node ? [node.key] : []
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  selectedWireId.value = ''
  topoPick.value = pick
  if (connectorId) emit('pick', connectorId)
}

/** Shift 框选接插件：把 `house:xxx` 键转成拓扑选中 + scene 选中。 */
function selectTopoHouses(keys: string[], primary?: string): void {
  const ids = keys
    .filter((key) => key.startsWith('house:'))
    .map((key) => key.slice('house:'.length))
  const sceneKeys = ids
    .map((id) => scene.value.nodes.find((node) => node.connectorId === id)?.key ?? '')
    .filter((key) => key !== '')
  selectedNodeKeys.value = sceneKeys
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  selectedWireId.value = ''
  if (ids.length === 0) {
    topoPick.value = null
    selection.value = null
    return
  }
  const primaryId = primary?.startsWith('house:') ? primary.slice('house:'.length) : ids[ids.length - 1]
  topoPick.value = { kind: 'house', id: primaryId }
  const key = sceneKeys[sceneKeys.length - 1]
  selection.value = key ? { kind: 'node', key } : null
  const house = topoBoard.value.houses.find((item) => item.id === primaryId)
  if (house) emit('pick', house.id)
}

function pickEdge(id: string): void {
  if (!id) return
  const edge = scene.value.edges.find((item) => item.segmentId === id)
  if (!edge) return
  topoPick.value = null
  selectedNodeKeys.value = []
  selectedPinKey.value = ''
  selectedEdgeId.value = id
  selectedWireId.value = ''
  selection.value = { kind: 'edge', id }
}

function traceWireId(id: string): void {
  if (!id) return
  const wire = wireRows.value.find((item) => item.id === id)
  if (!wire) return
  selectedWireId.value = selectedWireId.value === id ? '' : id
  if (!selectedWireId.value) return
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  if (viewMode.value === 'harness') {
    const house =
      topoBoard.value.houses.find((item) => item.id === wire.fromConnector) ??
      topoBoard.value.houses.find((item) => item.id === wire.toConnector)
    if (house) {
      selectTopoPick({ kind: 'house', id: house.id })
      centerOnPoint(topoLocal(house.x + house.w / 2, house.y + house.h / 2))
    }
    return
  }
  // 定位到起点接插件
  const node = scene.value.nodes.find((item) => item.connectorId === wire.fromConnector || item.connectorId === wire.toConnector)
  if (node) {
    selectedNodeKeys.value = [node.key]
    selection.value = { kind: 'node', key: node.key }
    centerOnPoint({ x: node.x + node.width / 2, y: node.y + node.height / 2 })
  }
}

/** 把世界坐标（图纸 / 场景坐标）搬到视口中央；拓扑图的坐标原点在图纸框左上角。 */
/** 把视图坐标（原点 0 的局部坐标）搬到视口中央。 */
function centerOnPoint(point: { x: number; y: number }): void {
  measureStage()
  const w = stageSize.value.w
  const h = stageSize.value.h
  pan.value = { x: w / 2 - point.x * zoom.value, y: h / 2 - point.y * zoom.value }
}

/** 图纸世界坐标 → 拓扑视图局部坐标（减去图框左上角）。 */
function topoLocal(x: number, y: number): { x: number; y: number } {
  return { x: x - topoFrame.value.x1, y: y - topoFrame.value.y1 }
}

function centerOnEdge(edge: HarnessSceneEdge): void {
  const pts = edge.points
  if (pts.length === 0) return
  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity
  for (const pt of pts) {
    minX = Math.min(minX, pt.x)
    maxX = Math.max(maxX, pt.x)
    minY = Math.min(minY, pt.y)
    maxY = Math.max(maxY, pt.y)
  }
  centerOnPoint({ x: (minX + maxX) / 2, y: (minY + maxY) / 2 })
}

function focusEdge(id: string): void {
  const edge = scene.value.edges.find((item) => item.segmentId === id)
  if (!edge) return
  if (viewMode.value === 'harness') {
    selectTopoPick({ kind: 'edge', id })
    const run = topoBoard.value.runs.find((item) => item.id === id)
    if (zoom.value < 0.7) zoom.value = 0.7
    if (run) centerOnPoint(topoLocal((run.x1 + run.x2) / 2, run.y))
    else centerOnEdge(edge)
    return
  }
  pickEdge(id)
  if (zoom.value < 0.7) zoom.value = 0.7
  centerOnEdge(edge)
}

function selectAll(): void {
  const keys = scene.value.nodes.map((node) => node.key)
  setNodeSelection(keys, keys[keys.length - 1])
}

function clearSelectionOnBlank(): void {
  if (suppressBlankClick) {
    suppressBlankClick = false
    return
  }
  clearSelection()
}

let suppressBlankClick = false

async function resetLayout(): Promise<void> {
  positionOverrides.value = {}
  dragPositions.value = {}
  await persistPositions()
  await nextTick()
  measureAndFit()
}

function toggleLockSelection(): void {
  if (selectedNodeKeys.value.length === 0) return
  const set = new Set(lockedKeys.value)
  const allLocked = selectedNodeKeys.value.every((key) => set.has(key))
  for (const key of selectedNodeKeys.value) {
    if (allLocked) set.delete(key)
    else set.add(key)
  }
  lockedKeys.value = [...set]
}

// ───────────────────────────── 范围 / 搜索 ─────────────────────────────
function onKindChange(): void {
  branchId.value = ''
  featureValue.value = ''
  onlyPath.value = false
  clearSelection()
  void nextTick(() => measureAndFit())
}

function onKindSelect(event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  kind.value = value === 'branch' || value === 'feature' ? value : 'all'
  onKindChange()
}

/** 勾「只看此回路」时保留已选功能，不能走 onKindChange 把 featureValue 清掉。 */
function onOnlyPathChange(): void {
  clearSelection()
  void nextTick(() => measureAndFit())
}

function pickBranch(id: string): void {
  branchId.value = id
  clearSelection()
  void nextTick(() => measureAndFit())
}

function pickFeature(value: string): void {
  featureValue.value = value
  clearSelection()
  void nextTick(() => measureAndFit())
}

const searchQuery = ref('')
const searchResults = computed(() => {
  const query = searchQuery.value.trim().toLowerCase()
  if (!query) return []
  const out: { key: string; label: string; sub: string; nodeKey?: string; edgeId?: string; wireId?: string }[] = []
  for (const node of scene.value.nodes) {
    const text = `${node.code} ${node.name} ${node.sub}`.toLowerCase()
    if (!text.includes(query)) continue
    out.push({ key: `node:${node.key}`, label: `${node.code} · ${node.name}`, sub: node.kind === 'connector' ? '接插件' : node.kind === 'branch' ? '分支点' : node.kind === 'splice' ? '并接点' : '走向节点', nodeKey: node.key })
  }
  for (const option of branchOptions.value) {
    if (!option.label.toLowerCase().includes(query)) continue
    out.push({ key: `edge:${option.id}`, label: option.label, sub: '分支段', edgeId: option.id })
  }
  for (const wire of wireRows.value) {
    if (!`${wire.no} ${wire.color} ${wire.remark}`.toLowerCase().includes(query)) continue
    out.push({ key: `wire:${wire.id}`, label: wire.no || '（缺线号）', sub: '导线', wireId: wire.id })
    if (out.length > 60) break
  }
  return out.slice(0, 40)
})

function locateSearchResult(hit: { nodeKey?: string; edgeId?: string; wireId?: string }): void {
  if (hit.nodeKey) {
    const node = nodeByKey.value.get(hit.nodeKey)
    if (!node) return
    setNodeSelection([node.key], node.key)
    centerOnPoint({ x: node.x + node.width / 2, y: node.y + node.height / 2 })
    return
  }
  if (hit.edgeId) {
    focusEdge(hit.edgeId)
    return
  }
  if (hit.wireId) traceWireId(hit.wireId)
}

// ───────────────────────────── 结构编辑 ─────────────────────────────
function addNode(nodeKind: string): void {
  if (props.readonly) return
  const parentId = selectedTreeNode.value?.id ?? null
  const id = add(nodeKind, parentId)
  selectedEdgeId.value = ''
  selectedNodeKeys.value = [id]
  selection.value = { kind: 'node', key: id }
}

function addChildNode(nodeKind: string): void {
  if (props.readonly) return
  const parentId = selectedTreeNode.value?.id ?? null
  if (!parentId) return
  addNode(nodeKind)
}

async function deleteSelectedNode(): Promise<void> {
  const treeNode = selectedTreeNode.value
  if (props.readonly || !treeNode) return
  const name = treeNode.name || treeNode.id
  const ok = await confirmAction(
    `删除节点「${name}」？\n下级会挂到它的上级，段长相加；撤销可以恢复。`,
    { title: '删除节点', danger: true, preformatted: true, confirmText: '删除' }
  )
  if (!ok) return
  remove(treeNode.id)
  clearSelection()
}

async function deleteSelectedEdge(): Promise<void> {
  const edge = selectedEdge.value
  if (props.readonly || !edge) return
  const ok = await confirmAction('断开这条分支段？终点节点会保留并变成新的起点，撤销可以恢复。', {
    title: '断开分支段',
    danger: true,
    confirmText: '断开'
  })
  if (!ok) return
  unparent(edge.toKey)
  clearSelection()
}

function splitSelectedEdge(): void {
  const edge = selectedEdge.value
  if (props.readonly || !edge) return
  const at = Math.max(1, Math.round((edge.lengthMm ?? 300) / 2))
  const issue = split(edge.segmentId, at)
  if (issue) {
    toastError(issue, '插入分支点')
    return
  }
  const newId = picked.value?.kind === 'node' ? picked.value.id : ''
  if (newId) {
    selectedNodeKeys.value = [newId]
    selection.value = { kind: 'node', key: newId }
  }
  selectedEdgeId.value = ''
}

function onParentChange(nodeId: string, event: Event): void {
  const parentId = (event.target as HTMLSelectElement).value
  if (!parentId) {
    unparent(nodeId)
    return
  }
  const issue = move(nodeId, parentId)
  if (issue) toastError(issue, '改上级')
}

const parentOptions = computed(() => {
  const treeNode = selectedTreeNode.value
  if (!treeNode) return []
  const current = parentOf(segments.value, treeNode.id)
  return nodes.value.filter(
    (candidate) =>
      candidate.kind !== '并接点' &&
      candidate.kind !== 'splice' &&
      candidate.id !== treeNode.id &&
      (candidate.id === current || attachIssue(nodes.value, segments.value, treeNode.id, candidate.id) === null)
  )
})

function updateNodeField(field: 'name' | 'remark' | 'connector', value: string): void {
  const treeNode = selectedTreeNode.value
  if (!treeNode || props.readonly) return
  patchNode(treeNode.id, { [field]: value })
}

function updateNodeKind(value: string): void {
  const treeNode = selectedTreeNode.value
  if (!treeNode || props.readonly) return
  patchNode(treeNode.id, { kind: value })
}

function onNodeKindChange(event: Event): void {
  updateNodeKind((event.target as HTMLSelectElement).value)
}

function onNodeFieldChange(field: 'name' | 'remark' | 'connector', event: Event): void {
  updateNodeField(field, (event.target as HTMLInputElement | HTMLSelectElement).value)
}

function onEdgeLengthChange(event: Event): void {
  const seg = selectedTreeSegment.value
  if (!seg || props.readonly) return
  const raw = (event.target as HTMLInputElement).value.trim()
  const parsed = raw === '' ? null : Number(raw)
  if (parsed !== null && (!Number.isFinite(parsed) || parsed < 0)) {
    toastError('段长要填非负整数（mm）', '改段长')
    return
  }
  patchSegment(seg.id, parsed === null ? null : Math.round(parsed), seg.lengthSrc)
}

function onEdgeSrcChange(event: Event): void {
  const seg = selectedTreeSegment.value
  if (!seg || props.readonly) return
  patchSegment(seg.id, seg.lengthMm ?? null, (event.target as HTMLSelectElement).value, seg.dir ?? '')
}

function onEdgeDirChange(event: Event): void {
  const seg = selectedTreeSegment.value
  if (!seg || props.readonly) return
  patchSegment(seg.id, seg.lengthMm ?? null, seg.lengthSrc, (event.target as HTMLSelectElement).value)
}

async function saveTree(): Promise<void> {
  if (!props.harnessId || saving.value || !dirty.value) return
  saving.value = true
  try {
    const doc = await saveHarnessTree(props.harnessId, nodes.value, segments.value)
    const extras = await saveHarnessExtras(props.harnessId, fixedPoints.value, protections.value, attachments.value)
    load({
      ...doc,
      fixedPoints: extras.fixedPoints,
      protections: extras.protections,
      attachments: extras.attachments
    })
    clearSelection()
    toastOk('走向已保存，线束图已按新结构重算')
    await nextTick()
    measureAndFit()
  } catch (err) {
    toastError(err, '保存走向')
  } finally {
    saving.value = false
  }
}

// ───────────────────────────── 走线 / 校验联动 ─────────────────────────────
function focusConnector(connectorId: string): void {
  if (viewMode.value === 'harness') {
    const house = topoBoard.value.houses.find((item) => item.id === connectorId)
    if (!house) return
    selectTopoPick({ kind: 'house', id: house.id })
    if (zoom.value < 0.7) zoom.value = 0.7
    centerOnPoint(topoLocal(house.x + house.w / 2, house.y + house.h / 2))
    return
  }
  const node = scene.value.nodes.find((item) => item.connectorId === connectorId)
  if (!node) return
  setNodeSelection([node.key], node.key)
  centerOnPoint({ x: node.x + node.width / 2, y: node.y + node.height / 2 })
}


// ───────────────────────────── 舞台手势 / 页签切换 / 走向编辑 ─────────────────────────────
async function onStagePointerDown(event: PointerEvent): Promise<void> {
  if (event.button !== 0) return
  if (viewMode.value === 'route') return
  if (event.shiftKey || marqueeMode.value) {
    suppressBlankClick = true
    startMarquee(event)
    return
  }
  startPan(event)
}

function topoWorldPoint(event: MouseEvent): { x: number; y: number } | null {
  const rect = stageRef.value?.getBoundingClientRect()
  if (!rect) return null
  return {
    x: topoFrame.value.x1 + (event.clientX - rect.left - pan.value.x) / zoom.value,
    y: topoFrame.value.y1 + (event.clientY - rect.top - pan.value.y) / zoom.value
  }
}

function topoHitAt(point: { x: number; y: number }):
  | { kind: 'house'; id: string }
  | { kind: 'branch'; id: string }
  | { kind: 'splice'; id: string }
  | { kind: 'edge'; id: string }
  | null {
  const board = topoBoard.value
  const tol = 8 / Math.max(zoom.value, 0.2)
  const splice = hitSplice(board, point.x, point.y, tol)
  if (splice) return { kind: 'splice', id: splice.id }
  const branch = hitBranch(board, point.x, point.y, tol)
  if (branch) return { kind: 'branch', id: branch.id }
  const side = hitSideBranch(board, point.x, point.y, tol)
  if (side) {
    const owner = board.branches.find((item) => Math.abs(item.x - side.x) <= 1 && Math.abs(item.y - side.y) <= 1)
    if (owner) return { kind: 'branch', id: owner.id }
  }
  const house = hitHouse(board, point.x, point.y)
  if (house) return { kind: 'house', id: house.id }
  const run = hitRun(board, point.x, point.y, 4 / Math.max(zoom.value, 0.2))
  if (run) return { kind: 'edge', id: run.run.id }
  return null
}

function onTopoClick(event: MouseEvent): void {
  if (exporting.value || panning.value) return
  if (suppressBlankClick) {
    suppressBlankClick = false
    return
  }
  const point = topoWorldPoint(event)
  if (!point) return
  const hit = topoHitAt(point)
  if (!hit) {
    clearSelectionOnBlank()
    return
  }
  selectTopoPick(hit)
}

function onTopoContextMenu(event: MouseEvent): void {
  event.preventDefault()
  event.stopPropagation()
  if (exporting.value) return
  const point = topoWorldPoint(event)
  if (!point) return
  const hit = topoHitAt(point)
  if (!hit) {
    openBlankContextMenu(event)
    return
  }
  selectTopoPick(hit)
  contextMenu.value = {
    x: event.clientX,
    y: event.clientY,
    nodeKey: hit.kind === 'edge' ? '' : selectedNodeKeys.value[0] ?? 'topo',
    edgeId: hit.kind === 'edge' ? hit.id : ''
  }
}

function setViewMode(mode: 'harness' | 'route' | 'topology'): void {
  if (viewMode.value === mode) return
  contextMenu.value = null
  cancelMarquee()
  viewMode.value = mode
  if (mode !== 'route') void nextTick(() => measureAndFit())
}

/** 走向视图与拓扑视图共用同一份草稿：选中映射到同一节点 / 分支段。 */
const routeSelectedId = computed(() => {
  if (selectedEdgeId.value) return selectedEdgeId.value
  return selectedTreeNode.value?.id ?? ''
})

function routeKeyOfNode(nodeId: string): string {
  return scene.value.nodes.find((node) => node.nodeId === nodeId)?.key ?? ''
}

function onRoutePick(payload: { kind: 'node' | 'edge'; id: string } | null): void {
  if (!payload) {
    clearSelection()
    return
  }
  if (payload.kind === 'edge') {
    pickEdge(payload.id)
    return
  }
  const key = routeKeyOfNode(payload.id)
  if (!key) {
    selectedNodeKeys.value = []
    selectedEdgeId.value = ''
    selection.value = null
    return
  }
  setNodeSelection([key], key)
  selectedWireId.value = ''
}

function onRouteMove(payload: { id: string; parentId: string }): void {
  if (props.readonly) return
  const issue = move(payload.id, payload.parentId)
  if (issue) toastError(issue, '换上级')
}

/** 按接插件铺一版走向：只在走向视图里做，写完直接刷新共享草稿。 */
async function seedRoute(): Promise<void> {
  if (props.readonly || !props.harnessId || saving.value) return
  const count = nodes.value.filter((node) => node.kind !== '并接点' && node.kind !== 'splice').length
  if (connectors.value.some((item) => !item.id)) {
    toastError('先点「保存结构」（接插件编号与 id 由后端分配），再铺走向', '铺走向')
    return
  }
  const confirmReseed = (): Promise<boolean> =>
    confirmAction(
      [
        `现有 ${count} 个走向节点、${segments.value.length} 段会被清掉。`,
        '',
        '· 分支点、过孔、固定点（要重新加）',
        '· 每段的长度和方向（要重新填）',
        '',
        '保住的：接插件节点（id 不变，导线还指着它）、导线、并接点。'
      ].join('\n'),
      { title: '按接插件重铺走向', danger: true, preformatted: true, confirmText: '重铺' }
    )
  if (count > 0 && !(await confirmReseed())) return
  saving.value = true
  try {
    let doc: TreeDoc
    try {
      doc = await seedHarnessTree(props.harnessId, count > 0)
    } catch (err) {
      if (!errorText(err).includes('已经有走向')) throw err
      doc = await seedHarnessTree(props.harnessId, true)
    }
    load(doc)
    clearSelection()
    toastOk('已按接插件铺好走向：接着拖节点改上级、填段长')
  } catch (err) {
    toastError(err, '铺走向')
  } finally {
    saving.value = false
  }
}

// ───────────────────────────── 图纸属性 / 独立窗口 / 全屏 ─────────────────────────────
function onMetaSaved(doc: HarnessDoc): void {
  drawingSource.value = {
    code: doc.code,
    name: doc.name,
    drawings: doc.drawings,
    drawingProps: doc.drawingProps,
    revisions: doc.revisions
  }
}

async function openInWindow(): Promise<void> {
  if (props.standalone) return
  const project = harnessProject()
  if (!project) {
    toastError('还没有选中项目：先在标题栏选一个项目', '打开线束图窗口')
    return
  }
  try {
    await openBoardWindow(project, props.harnessId, props.title ?? '')
  } catch (err) {
    toastError(err, '打开线束图窗口')
  }
}

async function toggleFull(): Promise<void> {
  full.value = !full.value
  await nextTick()
  measureAndFit()
}

async function exportFile(kindOut: 'svg' | 'png'): Promise<void> {
  exporting.value = true
  contextMenu.value = null
  await nextTick()
  try {
    if (viewMode.value === 'harness') {
      const state: BoardExportState = {
        kind: kind.value,
        meta: drawingMeta.value,
        branchId: branchId.value,
        featureValue: featureValue.value,
        checked: new Set<string>(),
        sideFocus: '',
        spliceFocus: topoSpliceFocus.value,
        flagged: topoFlagged.value,
        hoverBranch: topoBranchFocus.value,
        linkStyle: linkStyle.value
      }
      if (kindOut === 'svg') await exportBoardSvgFile(topoBoard.value, state)
      else await exportBoardPngFile(topoBoard.value, state)
      return
    }
    if (viewMode.value === 'topology') {
      const svg = sceneSvgRef.value
      const width = Math.max(1, bounds.value.width)
      const height = Math.max(1, bounds.value.height)
      if (!svg) throw new Error('拓扑图还没渲染完成')
      if (kindOut === 'svg') await exportSchematicSvg(schematicSvgMarkup(svg, width, height), drawingMeta.value.name || props.title || '拓扑图')
      else await exportSchematicPng(schematicSvgMarkup(svg, width, height), drawingMeta.value.name || props.title || '拓扑图', width, height)
      return
    }
    toastError('当前视图没有可导出的图纸，请切到「线束图」或「拓扑图」', '导出线束图')
  } catch (err) {
    toastError(err, '导出线束图')
  } finally {
    exporting.value = false
    await nextTick()
    measureAndFit()
  }
}

// ───────────────────────────── 右键菜单 / 键盘 ─────────────────────────────
const contextMenu = ref<{ x: number; y: number; nodeKey: string; edgeId: string } | null>(null)

function openBlankContextMenu(event: MouseEvent): void {
  event.preventDefault()
  contextMenu.value = { x: event.clientX, y: event.clientY, nodeKey: '', edgeId: '' }
}

const contextItems = computed<BoardMenuItem[]>(() => {
  const menu = contextMenu.value
  if (!menu) return []
  if (viewMode.value !== 'route') {
    if (menu.nodeKey) {
      return [
        { id: 'center', label: '居中显示' },
        { id: 'node-sep', label: '', separator: true },
        { id: 'clear-selection', label: '取消选择', shortcut: 'Esc' }
      ]
    }
    if (menu.edgeId) {
      return [
        { id: 'center-edge', label: '居中显示' },
        { id: 'edge-sep', label: '', separator: true },
        { id: 'clear-selection', label: '取消选择', shortcut: 'Esc' }
      ]
    }
    return [
      { id: 'fit', label: '适应窗口', shortcut: '0' },
      { id: 'toggle-minimap', label: showMinimap.value ? '隐藏小地图' : '显示小地图' },
      { id: 'blank-sep', label: '', separator: true },
      { id: 'clear-selection', label: '取消选择', shortcut: 'Esc' }
    ]
  }
  return []
})

function onContextPick(id: string): void {
  const menu = contextMenu.value
  contextMenu.value = null
  if (!menu) return
  if (id === 'add-branch') {
    addNode('分支点')
    return
  }
  if (id === 'add-child') {
    addNode('接插件')
    return
  }
  if (id === 'toggle-lock') {
    toggleLockSelection()
    return
  }
  if (id === 'center' && menu.nodeKey) {
    const pick = topoPick.value
    if (viewMode.value === 'harness' && pick) {
      if (pick.kind === 'house') {
        const house = topoBoard.value.houses.find((item) => item.id === pick.id)
        if (house) centerOnPoint(topoLocal(house.x + house.w / 2, house.y + house.h / 2))
        return
      }
      if (pick.kind === 'branch') {
        const branch = topoBoard.value.branches.find((item) => item.id === pick.id)
        if (branch) centerOnPoint(topoLocal(branch.x, branch.y))
        return
      }
      if (pick.kind === 'splice') {
        const splice = topoBoard.value.splices.find((item) => item.id === pick.id)
        if (splice) centerOnPoint(topoLocal(splice.x, splice.y))
        return
      }
    }
    const node = nodeByKey.value.get(menu.nodeKey)
    if (node) centerOnPoint({ x: node.x + node.width / 2, y: node.y + node.height / 2 })
    return
  }
  if (id === 'delete-node') {
    void deleteSelectedNode()
    return
  }
  if (id === 'center-edge' && menu.edgeId) {
    if (viewMode.value === 'harness') {
      const run = topoBoard.value.runs.find((item) => item.id === menu.edgeId)
      if (run) {
        centerOnPoint(topoLocal((run.x1 + run.x2) / 2, run.y))
        return
      }
    }
    const edge = scene.value.edges.find((item) => item.segmentId === menu.edgeId)
    if (edge) centerOnEdge(edge)
    return
  }
  if (id === 'split-edge') {
    splitSelectedEdge()
    return
  }
  if (id === 'delete-edge') {
    void deleteSelectedEdge()
    return
  }
  if (id === 'select-all') selectAll()
  else if (id === 'fit') measureAndFit()
  else if (id === 'reset-layout') void resetLayout()
  else if (id === 'toggle-minimap') showMinimap.value = !showMinimap.value
  else if (id === 'clear-selection') clearSelection()
}

function isEditableTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (!el) return false
  const tag = el.tagName.toLowerCase()
  return tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable === true
}

function onKeyDown(event: KeyboardEvent): void {
  if (exporting.value || isEditableTarget(event.target)) return
  const key = event.key.toLowerCase()
  if (key === 'escape') {
    clearSelection()
    contextMenu.value = null
    return
  }
  if (key === '0' && viewMode.value !== 'route') {
    event.preventDefault()
    measureAndFit()
    return
  }
  if (viewMode.value !== 'route') {
    if ((event.ctrlKey || event.metaKey) && key === 'a') {
      event.preventDefault()
      selectAll()
    }
    return
  }
  if (viewMode.value === 'route') {
    if ((event.ctrlKey || event.metaKey) && (key === 'z' || key === 'y')) {
      if (props.readonly) return
      event.preventDefault()
      if (key === 'y' || event.shiftKey) redo()
      else undo()
      clearSelection()
      return
    }
    if (key === 'delete' || key === 'backspace') {
      if (props.readonly) return
      if (selectedTreeNode.value) {
        event.preventDefault()
        void deleteSelectedNode()
      } else if (selectedEdge.value) {
        event.preventDefault()
        void deleteSelectedEdge()
      }
    }
  }
}

</script>

<template>
  <div class="board-workbench hb-workbench" :class="{ 'hb-full': full }">
    <div class="board-toolbar">
      <div class="view-title">
        <strong>{{ title || drawingSource.name || '线束图' }}</strong>
        <span>{{ summaryText }}</span>
      </div>
      <div class="sub-switch">
        <button type="button" :class="{ active: viewMode === 'harness' }" @click="setViewMode('harness')">线束图</button>
        <button type="button" :class="{ active: viewMode === 'route' }" @click="setViewMode('route')">走向</button>
        <button type="button" :class="{ active: viewMode === 'topology' }" @click="setViewMode('topology')">拓扑图</button>
      </div>

      <template v-if="viewMode !== 'route'">
        <select class="tb-select" :value="kind" title="画图范围" @change="onKindSelect">
          <option value="all">总图</option>
          <option value="branch">分支</option>
          <option value="feature">功能</option>
        </select>
        <select
          v-if="kind === 'branch'"
          class="tb-select"
          :value="branchId"
          title="选一段分支"
          @change="pickBranch(($event.target as HTMLSelectElement).value)"
        >
          <option value="" disabled>选一段分支</option>
          <option v-for="item in branchOptions" :key="item.id" :value="item.id">{{ item.label }}</option>
        </select>
        <template v-if="kind === 'feature' && featureValue !== ''">
          <select
            class="tb-select"
            :value="featureValue"
            title="选一个功能 / 信号"
            @change="pickFeature(($event.target as HTMLSelectElement).value)"
          >
            <option value="" disabled>选一个功能 / 信号</option>
            <option v-for="item in featureOptions" :key="item" :value="item">{{ item }}</option>
          </select>
          <label class="hb-check" title="只留这条回路走到的接插件和束段，其余整块隐藏">
            <input v-model="onlyPath" type="checkbox" @change="onOnlyPathChange()" />
            只看此回路
          </label>
        </template>
        <select
          v-else-if="kind === 'feature'"
          class="tb-select"
          :value="featureValue"
          title="选一个功能 / 信号"
          @change="pickFeature(($event.target as HTMLSelectElement).value)"
        >
          <option value="" disabled>选一个功能 / 信号</option>
          <option v-for="item in featureOptions" :key="item" :value="item">{{ item }}</option>
        </select>
        <span class="tb-sep" />
        <button class="tb-btn" title="框选模式：开着时拖空白就能框选" :class="{ active: marqueeMode }" @click="marqueeMode = !marqueeMode">框选</button>
        <button class="tb-btn" title="显示 / 隐藏标尺" :class="{ active: showRulers }" @click="showRulers = !showRulers">标尺</button>
        <button class="tb-btn" title="显示 / 隐藏小地图" :class="{ active: showMinimap }" @click="showMinimap = !showMinimap">小地图</button>
        <span class="tb-sep" />
        <button class="tb-btn" title="缩小" @click="zoomBy(1 / 1.15)">−</button>
        <span class="zoom-text">{{ Math.round(zoom * 100) }}%</span>
        <button class="tb-btn" title="放大" @click="zoomBy(1.15)">＋</button>
        <button class="tb-btn" title="适应窗口（0）" @click="measureAndFit">适应</button>
        <span class="tb-sep" />
        <button class="tb-btn primary" title="结构编辑（加节点 / 改上级 / 改段长）在「走向」页签" @click="setViewMode('route')">去走向编辑</button>
        <span class="tb-sep" />
        <button class="tb-btn" @click="metaOpen = true">图纸属性</button>
        <button class="tb-btn" :disabled="exporting" @click="exportFile('svg')">导出 SVG</button>
        <button class="tb-btn" :disabled="exporting" @click="exportFile('png')">导出 PNG</button>
        <button v-if="!standalone" class="tb-btn" @click="openInWindow">独立窗口</button>
        <button class="tb-btn" @click="toggleFull">{{ full ? '退出全屏' : '全屏' }}</button>
      </template>

      <template v-else>
        <span class="tb-sep" />
        <button class="tb-btn" :disabled="readonly" title="在当前选中节点下加一个分支点；没选中就加在根上" @click="addNode('分支点')">加节点</button>
        <button class="tb-btn" :disabled="readonly || !canUndo" title="撤销（Ctrl+Z）" @click="undo(); clearSelection()">撤销</button>
        <button class="tb-btn" :disabled="readonly || !canRedo" title="重做（Ctrl+Shift+Z）" @click="redo(); clearSelection()">重做</button>
        <button class="tb-btn primary" :disabled="readonly || !dirty || saving" @click="saveTree">
          {{ saving ? '保存中…' : dirty ? '保存结构' : '结构已保存' }}
        </button>
        <span class="tb-sep" />
        <span class="zoom-text">拖节点＝挂到它下面 · 拖空白平移 · 滚轮缩放</span>
      </template>
    </div>

    <div class="board-body">
      <aside class="hb-side hb-left">
        <div class="hb-side-head">
          <strong>结构 / 搜索</strong>
          <span class="hb-count">{{ connectors.length }} 台 · {{ segments.length }} 段</span>
        </div>
        <div class="hb-search">
          <input v-model="searchQuery" type="search" placeholder="搜索接插件 / 导线 / 分支段…" />
        </div>
        <div v-if="searchResults.length > 0" class="hb-list hb-search-list">
          <button
            v-for="hit in searchResults"
            :key="hit.key"
            type="button"
            class="hb-row"
            @click="locateSearchResult(hit)"
          >
            <span class="hb-row-main">{{ hit.label }}</span>
            <span class="hb-row-sub">{{ hit.sub }}</span>
          </button>
        </div>

        <div class="hb-section">
          <div class="hb-section-title">接插件 <em>{{ connectors.length }}</em></div>
          <div class="hb-list">
            <button
              v-for="item in connectors"
              :key="item.id || item.code"
              type="button"
              class="hb-row"
              :class="{ active: (viewMode === 'harness' ? topoSelectedHouse?.id : selectedNode?.connectorId) === item.id }"
              @click="focusConnector(item.id)"
            >
              <span class="hb-row-main">{{ item.code || '（未编号）' }} · {{ item.name }}</span>
              <span class="hb-row-sub">{{ item.model || '未填型号' }}</span>
            </button>
            <p v-if="connectors.length === 0" class="hb-empty">这条线束还没有接插件。</p>
          </div>
        </div>

        <div class="hb-section">
          <div class="hb-section-title">分支段 <em>{{ branchOptions.length }}</em></div>
          <div class="hb-list">
            <button
              v-for="item in branchOptions"
              :key="item.id"
              type="button"
              class="hb-row"
              :class="{ active: item.id === selectedEdgeId }"
              @click="focusEdge(item.id)"
            >
              <span class="hb-row-main">{{ item.label }}</span>
            </button>
            <p v-if="branchOptions.length === 0" class="hb-empty">还没有走向段，切到「走向」开始。</p>
          </div>
        </div>

        <div v-if="allIssues.length > 0" class="hb-section">
          <div class="hb-section-title hb-warn">走向问题 <em>{{ allIssues.length }}</em></div>
          <div class="hb-list">
            <div v-for="(issue, idx) in allIssues" :key="idx" class="hb-row hb-issue-row">{{ issue }}</div>
          </div>
        </div>

        <div class="hb-section">
          <div class="hb-section-title">导线走线 <em>{{ wireRows.length }}</em></div>
          <div class="hb-list">
            <button
              v-for="wire in wireRows"
              :key="wire.id"
              type="button"
              class="hb-row"
              :class="{ active: wire.id === selectedWireId }"
              @click="traceWireId(wire.id)"
            >
              <span class="hb-row-main">{{ wire.no || '（缺线号）' }}</span>
              <span class="hb-row-sub">
                {{ connectors.find((c) => c.id === wire.fromConnector)?.code || wire.fromConnector || '—' }}
                →
                {{ connectors.find((c) => c.id === wire.toConnector)?.code || wire.toConnector || '—' }}
                <template v-if="wire.remark"> · {{ wire.remark }}</template>
              </span>
            </button>
            <p v-if="wireRows.length === 0" class="hb-empty">还没有导线。</p>
          </div>
        </div>
      </aside>

      <section
        v-show="viewMode === 'harness' || viewMode === 'topology'"
        ref="stageRef"
        class="board-stage hb-topo-stage"
        :class="{ panning, 'hb-scene-stage': viewMode === 'topology' }"
        @pointerdown="onStagePointerDown"
        @wheel.prevent="onWheel"
        @contextmenu="viewMode === 'harness' ? onTopoContextMenu($event) : openSceneBlankContextMenu($event)"
      >
        <template v-if="viewMode === 'harness'">
          <div v-if="loading" class="hb-mask">正在读线束…</div>
          <div v-else-if="topoBoard.houses.length === 0" class="hb-mask">
            {{ kind === 'branch' || kind === 'feature' ? '这个范围里没有可画的接插件' : '这条线束还没有接插件或走向节点' }}
          </div>
          <HarnessTopologyView
            v-else
            :board="topoBoard"
            :frame="topoFrame"
            :zoom="zoom"
            :pan="pan"
            :stage-size="stageSize"
            :dark="dark"
            :exporting="exporting"
            :drawing-meta="drawingMeta"
            :selected-house-id="topoSelectedHouseId"
            :branch-focus="topoBranchFocus"
            :splice-focus="topoSpliceFocus"
            :checked="emptyChecked"
            :flagged="topoFlagged"
            :trace="topoTrace"
            :link-style="linkStyle"
            @click="onTopoClick"
          />
        </template>

        <template v-else>
          <div v-if="loading" class="hb-mask">正在读线束…</div>
          <div v-else-if="scene.nodes.length === 0" class="hb-mask">
            {{ kind === 'branch' || kind === 'feature' ? '这个范围里没有可画的接插件' : '这条线束还没有接插件或走向节点' }}
          </div>
          <svg
            v-else
            ref="sceneSvgRef"
            class="board-svg hb-scene-svg"
            :viewBox="sceneViewBox"
            preserveAspectRatio="xMidYMid meet"
            data-view="topology"
          >
            <defs>
              <pattern id="hb-scene-grid" width="24" height="24" patternUnits="userSpaceOnUse">
                <path d="M 24 0 L 0 0 0 24" fill="none" :stroke="palette.border" stroke-width="0.5" opacity="0.35" />
              </pattern>
            </defs>
            <rect
              :width="exporting ? bounds.width : stageSize.w"
              :height="exporting ? bounds.height : stageSize.h"
              :fill="palette.canvas"
              @click="clearSelectionOnBlank()"
            />
            <g :transform="exporting ? undefined : viewportTransform">
              <rect x="0" y="0" :width="bounds.width" :height="bounds.height" :fill="palette.paper" :stroke="palette.borderStrong" stroke-width="1.2" />
              <rect
                v-if="!exporting"
                x="0"
                y="0"
                :width="bounds.width"
                :height="bounds.height"
                fill="url(#hb-scene-grid)"
                pointer-events="none"
              />
              <g class="hb-scene-title" pointer-events="none">
                <text x="18" y="28" :fill="palette.text" font-size="14" font-weight="700">
                  {{ drawingSource.code || '线束图' }} · {{ drawingSource.name || title || '拓扑图' }}
                </text>
                <text x="18" y="46" :fill="palette.muted" font-size="10">
                  {{ drawingMeta.kind }} · {{ drawingMeta.sheetSize }} · {{ drawingMeta.scale }} · 单位 {{ drawingMeta.unit }}
                </text>
              </g>
              <g class="hb-scene-titleblock" pointer-events="none">
                <rect
                  :x="Math.max(12, bounds.width - 250)"
                  :y="Math.max(12, bounds.height - 54)"
                  width="238"
                  height="42"
                  rx="4"
                  :fill="palette.panel"
                  :stroke="palette.border"
                  stroke-width="0.9"
                />
                <text
                  :x="Math.max(12, bounds.width - 250) + 10"
                  :y="Math.max(12, bounds.height - 54) + 17"
                  :fill="palette.text"
                  font-size="10.5"
                  font-weight="700"
                >
                  {{ drawingMeta.number || drawingMeta.code || '—' }}
                </text>
                <text
                  :x="Math.max(12, bounds.width - 250) + 10"
                  :y="Math.max(12, bounds.height - 54) + 33"
                  :fill="palette.muted"
                  font-size="9"
                >
                  {{ drawingMeta.title || drawingMeta.name }} · {{ drawingMeta.version || '—' }} · {{ drawingMeta.date || '' }}
                </text>
              </g>

              <g v-for="edge in scene.edges" :key="`${edge.key}:halo`" @contextmenu.stop="openEdgeContextMenu($event, edge.segmentId)">
                <SchematicBoardEdge
                  :edge="edge"
                  :color="edgeColor(edge)"
                  :label-visible="edgeLabelVisible(edge)"
                  :selected="selectedEdgeId === edge.segmentId"
                  :focused="edgeFocused(edge)"
                  :dimmed="edgeDimmed(edge)"
                  :issue="false"
                  :palette="palette"
                  phase="halo"
                />
              </g>
              <g v-for="edge in scene.edges" :key="edge.key" @contextmenu.stop="openEdgeContextMenu($event, edge.segmentId)">
                <SchematicBoardEdge
                  :edge="edge"
                  :color="edgeColor(edge)"
                  :label-visible="edgeLabelVisible(edge)"
                  :selected="selectedEdgeId === edge.segmentId"
                  :focused="edgeFocused(edge)"
                  :dimmed="edgeDimmed(edge)"
                  :issue="false"
                  :palette="palette"
                  phase="line"
                  @pick="pickEdge"
                />
              </g>
              <SchematicBoardEdge
                v-for="edge in scene.edges"
                :key="`${edge.key}:label`"
                :edge="edge"
                :color="edgeColor(edge)"
                :label-visible="edgeLabelVisible(edge)"
                :selected="selectedEdgeId === edge.segmentId"
                :focused="edgeFocused(edge)"
                :dimmed="edgeDimmed(edge)"
                :issue="false"
                :palette="palette"
                phase="label"
              />

              <HarnessSceneNodeCard
                v-for="node in scene.nodes"
                :key="node.key"
                :node="node"
                :selected="selectedNodeKeys.includes(node.key)"
                :locked="lockedKeys.includes(node.key)"
                :selected-pin="selectedPinKey"
                :selected-wire-id="selectedWireId"
                :active-wire-ids="activeWireIds"
                :palette="palette"
                :dimmed="nodeDimmed(node)"
                @click.stop="selectNode(node.key)"
                @dblclick.stop="setViewMode('route')"
                @contextmenu.stop="openNodeContextMenu($event, node.key)"
                @pointerdown.stop="onNodePointerDown($event, node.key)"
                @pick-pin="onScenePin"
                @pick-wire="traceWireId"
              />
            </g>
          </svg>
        </template>

        <svg
          v-if="!exporting && showRulers"
          class="hb-rulers-svg"
          :width="stageSize.w"
          :height="stageSize.h"
          :viewBox="`0 0 ${stageSize.w} ${stageSize.h}`"
          aria-hidden="true"
        >
          <SchematicBoardRulers
            :width="stageSize.w"
            :height="stageSize.h"
            :pan="pan"
            :zoom="zoom"
            :palette="palette"
          />
        </svg>

        <div ref="marqueeBoxRef" class="marquee-box" aria-hidden="true" :style="{ color: palette.accent }"></div>

        <SchematicBoardMinimap
          v-if="!exporting && showMinimap && (viewMode === 'harness' ? topoBoard.houses.length > 0 : scene.nodes.length > 0)"
          :nodes="viewMode === 'harness' ? topoMinimapNodes : sceneMinimapNodes"
          :positions="viewMode === 'harness' ? topoMinimapPositions : positions"
          :bounds="viewMode === 'harness' ? topoBounds : scene.bounds"
          :pan="pan"
          :zoom="zoom"
          :stage-size="stageSize"
          :palette="palette"
          :selected-keys="viewMode === 'harness' ? topoMinimapSelected : selectedNodeKeys"
          @center="centerOnPoint"
        />

        <div class="stage-hint">
          <template v-if="viewMode === 'harness'">
            <span>拖动平移</span>
            <span>滚轮缩放</span>
            <span>Shift+拖空白框选接插件</span>
            <span>点护套 / 分支环 / 并接点看信息</span>
          </template>
          <template v-else>
            <span>拖动平移</span>
            <span>滚轮缩放</span>
            <span>拖节点调整版面（自动吸附对齐）</span>
            <span>Shift+拖空白框选节点</span>
            <span>双击节点去走向编辑</span>
          </template>
          <span v-if="dirty" class="dirty-dot">结构有改动，记得去「走向」查看</span>
        </div>
      </section>

      <section v-if="viewMode === 'route'" class="hb-route">
        <TreeCanvas
          :nodes="nodes"
          :segments="segments"
          :problems="allIssues"
          :connectors="connectors"
          :busy="saving || loading"
          :editable="!readonly"
          :selected-id="routeSelectedId"
          @seed="seedRoute"
          @pick="onRoutePick"
          @move="onRouteMove"
        />
      </section>

      <aside class="hb-side hb-right">
        <div class="hb-side-head">
          <strong>检查器</strong>
          <span v-if="dirty" class="hb-dirty">未保存</span>
        </div>
        <div class="hb-inspector">
          <template v-if="viewMode === 'harness'">
            <div v-if="topoSelectedHouse" class="hb-card">
              <div class="hb-card-kicker">接插件护套</div>
              <div class="hb-card-title">{{ topoSelectedHouse.code }} · {{ topoSelectedHouse.name }}</div>
              <div class="hb-card-sub">{{ topoSelectedHouse.model || '未填型号' }} · {{ topoSelectedHouse.pins.length }} 孔</div>
            </div>
            <div v-else-if="topoSelectedBranch" class="hb-card">
              <div class="hb-card-kicker">分支点</div>
              <div class="hb-card-title">{{ topoSelectedBranch.short }} · {{ topoSelectedBranch.name }}</div>
              <div class="hb-card-sub">分 {{ topoSelectedBranch.own }} · 过 {{ topoSelectedBranch.along }} · 上 {{ topoSelectedBranch.pass }} 根</div>
            </div>
            <div v-else-if="topoSelectedSplice" class="hb-card">
              <div class="hb-card-kicker">并接点</div>
              <div class="hb-card-title">{{ topoSelectedSplice.name }}</div>
              <div class="hb-card-sub">进 {{ topoSelectedSplice.incoming }} 根 · 出 {{ topoSelectedSplice.outgoing }} 根 · 位于 {{ topoSelectedSplice.at }}</div>
            </div>
            <div v-else-if="topoSelectedRun" class="hb-card">
              <div class="hb-card-kicker">主干分支段</div>
              <div class="hb-card-title">{{ topoSelectedRun.id }}</div>
              <div class="hb-card-sub">
                {{ topoSelectedRun.wires }} 根 ·
                {{ topoSelectedRun.lenMm !== null ? `${topoSelectedRun.lenMm} mm` : '长度未填' }}
                <template v-if="topoSelectedRun.diaMm !== null"> · Ø{{ topoSelectedRun.diaMm }} mm</template>
              </div>
            </div>
            <div v-else class="hb-card">
              <div class="hb-card-kicker">线束图</div>
              <div class="hb-card-title">点护套、分支环或并接点查看信息</div>
              <div class="hb-card-sub">线束图只读展示物理接线与版面；结构编辑（加删节点、改上级、段长 / 来源 / 方向、插分支点）请到「走向」页签。</div>
            </div>
            <div v-if="topoSelectedHouse" class="hb-form">
              <div class="hb-kv"><span>孔位</span><b>{{ topoSelectedHouse.pins.length }}</b></div>
              <div class="hb-kv"><span>公母</span><b>{{ topoSelectedHouse.gender === 'male' ? '插头' : topoSelectedHouse.gender === 'female' ? '插座' : '—' }}</b></div>
              <div class="hb-kv"><span>位置</span><b class="mono">{{ Math.round(topoSelectedHouse.x) }}, {{ Math.round(topoSelectedHouse.y) }}</b></div>
            </div>
            <p class="hb-note">需要修改结构时切到「走向」，所有改动共用同一份草稿，保存后线束图与拓扑图一起更新。</p>
            <button type="button" class="tb-btn" @click="setViewMode('route')">去走向编辑结构</button>
          </template>

          <template v-else-if="viewMode === 'topology'">
            <template v-if="selectedNode">
              <div class="hb-card">
                <div class="hb-card-kicker">
                  {{ selectedNode.kind === 'connector' ? '接插件节点' : selectedNode.kind === 'branch' ? '分支点' : selectedNode.kind === 'splice' ? '并接点' : selectedNode.kind === 'fixed' ? '固定点' : '过孔 / 走向节点' }}
                </div>
                <div class="hb-card-title">{{ selectedNode.code }} · {{ selectedNode.name }}</div>
                <div class="hb-card-sub">{{ selectedNode.detail || selectedNode.sub }}</div>
              </div>
              <div v-if="selectedNode.kind === 'splice'" class="hb-form">
                <div class="hb-kv"><span>导线数</span><b>{{ selectedNode.splice?.count ?? 0 }}</b></div>
                <div class="hb-kv"><span>线号</span><b class="mono">{{ selectedNode.splice?.wires.join(' / ') || '—' }}</b></div>
              </div>
              <div v-else class="hb-form">
                <div class="hb-kv"><span>节点 ID</span><b class="mono">{{ selectedNode.nodeId || '—' }}</b></div>
                <div class="hb-kv"><span>版面位置</span><b class="mono">{{ Math.round(selectedNode.x) }}, {{ Math.round(selectedNode.y) }}</b></div>
                <div v-if="selectedNode.kind === 'connector'" class="hb-kv"><span>可见孔位</span><b>{{ selectedNode.pins.length }} <template v-if="selectedNode.hiddenPins > 0">（另有 {{ selectedNode.hiddenPins }}）</template></b></div>
              </div>
            </template>
            <template v-else-if="selectedEdge && selectedTreeSegment">
              <div class="hb-card">
                <div class="hb-card-kicker">分支段</div>
                <div class="hb-card-title">{{ selectedTreeSegment.id }}</div>
                <div class="hb-card-sub">{{ selectedTreeSegment.from }} → {{ selectedTreeSegment.to }}</div>
              </div>
              <div class="hb-form">
                <div class="hb-kv"><span>段长</span><b>{{ selectedTreeSegment.lengthMm !== null ? `${selectedTreeSegment.lengthMm} mm` : '未填' }}</b></div>
                <div class="hb-kv"><span>长度来源</span><b>{{ selectedTreeSegment.lengthSrc || '未填' }}</b></div>
                <div class="hb-kv"><span>方向</span><b>{{ selectedTreeSegment.dir || '自动' }}</b></div>
              </div>
            </template>
            <div v-else class="hb-card">
              <div class="hb-card-kicker">拓扑图</div>
              <div class="hb-card-title">点卡片节点或分支段查看信息</div>
              <div class="hb-card-sub">拓扑图按公共画板展示卡片节点和折线连接；拖节点可调整版面并自动保存，双击节点去「走向」改结构。</div>
            </div>
            <div v-if="!selectedNode && !selectedEdge" class="hb-form">
              <div class="hb-kv"><span>接插件</span><b>{{ scene.summary.connectors }}</b></div>
              <div class="hb-kv"><span>分支点</span><b>{{ scene.summary.branches }}</b></div>
              <div class="hb-kv"><span>并接点</span><b>{{ scene.summary.splices }}</b></div>
              <div class="hb-kv"><span>分支段</span><b>{{ scene.summary.segments }}</b></div>
              <div class="hb-kv"><span>总长</span><b>{{ scene.summary.lengthMm }} mm</b></div>
            </div>
            <div class="hb-actions">
              <button type="button" class="tb-btn" @click="setViewMode('route')">去走向编辑结构</button>
              <button type="button" class="tb-btn" title="清掉手动拖动的位置，回到自动排版" @click="resetLayout">重置版面</button>
            </div>
            <p class="hb-note">拓扑图版面位置单独保存在本机；结构改动保存后会同步重算连线和节点。</p>
          </template>

          <template v-else>
            <template v-if="selectedNode">
              <div class="hb-card">
                <div class="hb-card-kicker">
                  {{ selectedNode.kind === 'connector' ? '接插件节点' : selectedNode.kind === 'branch' ? '分支点' : selectedNode.kind === 'splice' ? '并接点' : selectedNode.kind === 'fixed' ? '固定点' : '过孔 / 走向节点' }}
                </div>
                <div class="hb-card-title">{{ selectedNode.code }} · {{ selectedNode.name }}</div>
                <div class="hb-card-sub">{{ selectedNode.detail || selectedNode.sub }}</div>
              </div>

              <template v-if="selectedNode.kind === 'splice'">
                <div class="hb-form">
                  <div class="hb-kv"><span>导线数</span><b>{{ selectedNode.splice?.count ?? 0 }}</b></div>
                  <div class="hb-kv"><span>线号</span><b class="mono">{{ selectedNode.splice?.wires.join(' / ') || '—' }}</b></div>
                </div>
                <p class="hb-note">并接点在导线页维护；这里只显示它连了哪些导线。</p>
              </template>

              <template v-else-if="selectedTreeNode">
                <div class="hb-form">
                  <label class="hb-field">
                    <span>名称</span>
                    <input
                      type="text"
                      :value="selectedTreeNode.name"
                      :disabled="readonly"
                      placeholder="如 分支点 A / 顶灯 1"
                      @change="onNodeFieldChange('name', $event)"
                    />
                  </label>
                  <label
                    v-if="selectedTreeNode.kind === '接插件' || selectedTreeNode.kind === '分支点' || selectedTreeNode.kind === '过孔' || selectedTreeNode.kind === '固定点'"
                    class="hb-field"
                  >
                    <span>节点类型</span>
                    <select :value="selectedTreeNode.kind" :disabled="readonly" @change="onNodeKindChange">
                      <option v-for="item in TREE_KINDS" :key="item" :value="item">{{ item }}</option>
                    </select>
                  </label>
                  <label v-if="selectedTreeNode.kind === '接插件'" class="hb-field">
                    <span>接插件</span>
                    <select
                      :value="selectedTreeNode.connector"
                      :disabled="readonly"
                      @change="onNodeFieldChange('connector', $event)"
                    >
                      <option value="">（未选）</option>
                      <option v-for="item in connectors" :key="item.id" :value="item.id">{{ item.code }} {{ item.name }}</option>
                    </select>
                  </label>
                  <label class="hb-field">
                    <span>上级节点</span>
                    <select
                      :value="parentOf(segments, selectedTreeNode.id) ?? ''"
                      :disabled="readonly || parentOptions.length === 0"
                      @change="onParentChange(selectedTreeNode.id, $event)"
                    >
                      <option value="">（作为起点）</option>
                      <option v-for="item in parentOptions" :key="item.id" :value="item.id">{{ item.name || item.id }}</option>
                    </select>
                  </label>
                  <label class="hb-field">
                    <span>备注</span>
                    <input
                      type="text"
                      :value="selectedTreeNode.remark ?? ''"
                      :disabled="readonly"
                      @change="onNodeFieldChange('remark', $event)"
                    />
                  </label>
                </div>
                <div v-if="!readonly" class="hb-actions">
                  <button type="button" class="tb-btn" @click="addChildNode('分支点')">加下级分支点</button>
                  <button type="button" class="tb-btn" @click="addChildNode('接插件')">加下级接插件</button>
                  <button type="button" class="tb-btn hb-danger" @click="deleteSelectedNode">删除节点</button>
                </div>
              </template>
            </template>

            <template v-else-if="selectedEdge && selectedTreeSegment">
              <div class="hb-card">
                <div class="hb-card-kicker">分支段</div>
                <div class="hb-card-title">{{ selectedTreeSegment.id }}</div>
                <div class="hb-card-sub">
                  {{ selectedTreeSegment.from }} → {{ selectedTreeSegment.to }}
                </div>
              </div>
              <div class="hb-form">
                <label class="hb-field">
                  <span>段长（mm）</span>
                  <input
                    type="number"
                    min="0"
                    :value="selectedTreeSegment.lengthMm ?? ''"
                    :disabled="readonly"
                    placeholder="未填"
                    @change="onEdgeLengthChange"
                  />
                </label>
                <label class="hb-field">
                  <span>长度来源</span>
                  <select :value="selectedTreeSegment.lengthSrc || ''" :disabled="readonly" @change="onEdgeSrcChange">
                    <option value="">未填</option>
                    <option value="图纸">图纸</option>
                    <option value="实测">实测</option>
                    <option value="估算">估算</option>
                  </select>
                </label>
                <label class="hb-field">
                  <span>走向方向</span>
                  <select :value="selectedTreeSegment.dir ?? ''" :disabled="readonly" @change="onEdgeDirChange">
                    <option value="">自动</option>
                    <option value="上">上</option>
                    <option value="下">下</option>
                    <option value="右">右</option>
                  </select>
                </label>
              </div>
              <div v-if="!readonly" class="hb-actions">
                <button
                  type="button"
                  class="tb-btn"
                  :disabled="selectedTreeSegment.lengthMm === null"
                  title="按段长的一半插入分支点"
                  @click="splitSelectedEdge"
                >段中插分支点</button>
                <button type="button" class="tb-btn hb-danger" @click="deleteSelectedEdge">断开此段</button>
              </div>
            </template>

            <template v-else>
              <div class="hb-card">
                <div class="hb-card-kicker">未选中</div>
                <div class="hb-card-title">点节点改结构，点分支段改段长</div>
                <div class="hb-card-sub">走向页签里拖节点改上级，改的是走向树；保存后线束图按新结构重算。</div>
              </div>
              <div class="hb-form">
                <div class="hb-kv"><span>接插件</span><b>{{ scene.summary.connectors }}</b></div>
                <div class="hb-kv"><span>分支点</span><b>{{ scene.summary.branches }}</b></div>
                <div class="hb-kv"><span>并接点</span><b>{{ scene.summary.splices }}</b></div>
                <div class="hb-kv"><span>分支段</span><b>{{ scene.summary.segments }}</b></div>
                <div class="hb-kv"><span>总长</span><b>{{ scene.summary.lengthMm }} mm</b></div>
              </div>
              <p class="hb-note">
                当前分支 / 功能范围只筛显示；改结构、改段长会影响所有视图与出图。未保存前可按 Ctrl+Z 撤销。
              </p>
            </template>
          </template>
        </div>
      </aside>
    </div>

    <SchematicBoardContextMenu
      :open="Boolean(contextMenu)"
      :x="contextMenu?.x ?? 0"
      :y="contextMenu?.y ?? 0"
      :items="contextItems"
      @pick="onContextPick"
      @close="contextMenu = null"
    />

    <DrawingMetaDialog
      :open="metaOpen"
      :harness-id="harnessId"
      :code="drawingSource.code ?? ''"
      :name="drawingSource.name ?? ''"
      :drawings="drawingSource.drawings ?? []"
      :drawing-props="drawingSource.drawingProps"
      :revisions="drawingSource.revisions ?? []"
      @close="metaOpen = false"
      @saved="onMetaSaved"
    />
  </div>
</template>

<style scoped src="../schematic/SchematicBoardWorkbench.css"></style>
<style scoped src="./HarnessBoardWorkbench.css"></style>
