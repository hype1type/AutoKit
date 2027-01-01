<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/**
 * 线束图画板（现代线束图 · 单一 SVG 画板引擎）：
 *
 * - 唯一主视图「端子接线」：护套正视图孔位 → 彩色端子引线 → 汇总线 → 黑色主干 / 吊线 /
 *   分支环 / 并接点；主干粗细按断面变化，走线用 SVG 直接绘制，不再使用旧 Canvas 渲染；
 * - 孔位标注是端子接线上的显示层：孔号 / 线号 / 信号可一键显隐，选中护套时检查器给出完整孔位表；
 * - 结构编辑并入本视图：拖接插件 / 分支点到另一个节点上改上级，改段长 / 来源 / 方向，
 *   段中插分支点、增删节点；保存后按新结构重算整张线束图。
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
  saveHarnessSplices,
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
import { listConnectorParts, type PartRow } from '../../api/connectorLibrary'
import { uiExtraGet, uiExtraSet } from '../../api/uiExtra'
import { getHarnessBoardLayout, saveHarnessBoardLayout } from '../../api/schematic'
import { useTreeDraft } from '../../composables/useTreeDraft'
import { isAndroidClient } from '../../ui/platform'
import { useBoardViewport } from '../../composables/useBoardViewport'
import { usePinchZoom } from '../../composables/usePinchZoom'
import { useBoardMarquee } from '../../composables/useBoardMarquee'
import { useFloatingInspector } from '../../composables/useFloatingInspector'
import { boardDrawingKind, resolveDrawingMeta, type DrawingMetaSource } from '../../ui/drawingSheet'
import type { ContextMenuRow } from '../../ui/contextMenu'
import { checkHarness, type CheckIssue } from '../../ui/harnessCheck'
import { attachIssue, parentOf, TREE_KINDS } from '../../ui/harnessTree'
import { buildTreeMindmap } from '../../ui/harnessMindmap'
import { branchOptionsOf, featureOptionsOf } from '../../ui/harnessBoard/boardCanvasInfo'
import { diagramFrameOf } from '../../ui/harnessBoard/diagramDocument'
import { BOARD_GRID_STEP, computeGuideSnap, emptyGuides, gridSnapDelta, type BoardGuides, type BoardRect } from '../../ui/boardArrange'
import {
  addBundlePortRow,
  removeBundlePortRow,
  suggestBundlePortPlacement,
  upsertBundlePortRow,
  type BundlePortPatch,
  type BundlePortRow
} from '../../ui/harnessBoard/bundlePorts'
import {
  harnessViewLabel,
  readHarnessViewMode,
  saveHarnessViewMode,
  type HarnessViewMode
} from '../../ui/harnessBoard/harnessViewMode'
import {
  BRANCH_SIZE,
  buildHarnessSchematicBoard,
  harnessBoardLayoutKey,
  normalizeHarnessBoardLayout,
  type HarnessBoardLayout,
  type HarnessSchematicBoard,
  type SchematicExitSide,
  type SchematicNodeSummary,
  type SchematicPoint
} from '../../ui/harnessBoard/schematicModel'
import { placeNewChildNear } from '../../ui/harnessBoard/newChildPlacement'
import {
  buildHarnessScene,
  type HarnessSceneInput,
  type HarnessScope
} from '../../ui/harnessBoard/scene'
import { pinViewRows, pinsOfSet, type PinViewRow } from '../../ui/harnessBoard/pinTable'
import { errorText } from '../../api/ipc'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { schematicPalette } from '../../ui/schematicStyle'
import { wireColorHex } from '../../ui/domainColors'
import { exportSchematicPng, exportSchematicSvg, schematicSvgMarkup } from '../../ui/schematicExport'
import ContextMenu from '../common/ContextMenu.vue'
import DrawerPinButton from '../common/DrawerPinButton.vue'
import HigIcon from '../common/HigIcon.vue'
import DrawingMetaDialog from '../common/DrawingMetaDialog.vue'
import HarnessSchematicLayer from './HarnessSchematicLayer.vue'
import HarnessMindmapNode from './HarnessMindmapNode.vue'
import HarnessBoardToolbar from './HarnessBoardToolbar.vue'
import BundlePortEditor from './BundlePortEditor.vue'
import { useAppStore } from '../../stores/app'
import SchematicBoardMinimap from '../schematic/SchematicBoardMinimap.vue'
import SchematicBoardRulers from '../schematic/SchematicBoardRulers.vue'

const props = withDefaults(defineProps<{
  harnessId: string
  title?: string
  standalone?: boolean
  readonly?: boolean
  reloadKey?: number
  /** 是否允许「独立窗口」入口（Android 单窗口传 false）。 */
  allowMultiWindow?: boolean
}>(), { allowMultiWindow: true })

const emit = defineEmits<{
  pick: [id: string]
  split: [payload: { segmentId: string; atMm: number }]
}>()

const stageRef = ref<HTMLElement | null>(null)
const sceneSvgRef = ref<SVGSVGElement | null>(null)
const marqueeBoxRef = ref<HTMLDivElement | null>(null)

const loading = ref(false)
const app = useAppStore()
/** Android 平板：舞台底部提示换成触屏说法（没有滚轮 / 右键 / Esc）。 */
const android = isAndroidClient()
const saving = ref(false)
const exporting = ref(false)
const dark = ref(false)
/** 线束图全屏：同时收起外壳（侧栏 / 标题栏）与图纸页页头，退出按钮留在工具栏上。 */
const full = ref(false)
const metaOpen = ref(false)
const showRulers = ref(true)
const showGrid = ref(true)
const showMinimap = ref(true)
/** 拖动节点时的对齐参考线（画板世界坐标，由拖动逻辑实时更新）。 */
const guides = ref<BoardGuides>(emptyGuides())
const editStructure = ref(false)
/** 连线模式：点选源节点 → 目标上级，复用走向树草稿的 move（改上级），不建立图纸专用连线数据。 */
const connectMode = ref(false)
const connectSourceKey = ref('')
/** 左侧结构/搜索栏可折叠（全屏仍由 full 状态控制）；安卓平板（方案 B）默认收起为边缘窄轨抽屉。 */
const leftHidden = ref(android)
/** 安卓抽屉置顶：置顶后点画布遮罩不再收起，仍可用关闭按钮收起。 */
const leftPinned = ref(false)
const inspectorPinned = ref(false)
/** 孔位标注：控制孔号 / 线号 / 端子代号文字，关闭只保留孔格、线色和端子线。 */
const showPinLabels = ref(true)
const linkStyle = ref<'elbow' | 'diagonal'>('elbow')
/** 视图模式：原理图（全孔位表 + 端子线）/ 束线图（接插件简图 + 束线），只保存为界面偏好。 */
const viewMode = ref<HarnessViewMode>(readHarnessViewMode())
/** 单线追踪时其它元素的处理方式：极浅淡显 / 隐藏其余 / 只留端点。 */
const wireMode = ref<'faint' | 'hide' | 'solo'>('faint')
/** 锁定当前单线显示：移动 / 选中节点时不清掉追踪，避免隐藏状态被反复打断。 */
const displayLocked = ref(false)

const inspectorHostRef = ref<HTMLElement | null>(null)
const inspectorPanelRef = ref<HTMLElement | null>(null)
const {
  hidden: inspectorHidden,
  dragging: inspectorDragging,
  resizing: inspectorResizing,
  panelStyle: inspectorPanelStyle,
  startDrag: startInspectorDrag,
  startResize: startInspectorResize,
  hide: hideInspector,
  show: showInspector
} = useFloatingInspector({ hostRef: inspectorHostRef, panelRef: inspectorPanelRef }, { minWidth: 280, maxWidth: 760 })

/** 安卓平板（方案 B）：检查器默认收起，由右侧边缘「属性」窄轨按钮呼出。 */
function toggleInspectorDrawer(): void {
  if (android) {
    if (inspectorHidden.value) {
      leftHidden.value = true
      leftPinned.value = false
      inspectorPinned.value = false
      showInspector()
    } else {
      inspectorPinned.value = false
      hideInspector()
    }
    return
  }
  if (inspectorHidden.value) showInspector()
  else hideInspector()
}

function toggleLeftDrawer(): void {
  leftHidden.value = !leftHidden.value
  if (leftHidden.value) {
    leftPinned.value = false
  } else if (android) {
    inspectorPinned.value = false
    hideInspector()
  }
}

function closeLeftDrawer(force = false): void {
  if (!leftHidden.value && !force && leftPinned.value) return
  leftHidden.value = true
  leftPinned.value = false
}

function closeInspectorDrawer(force = false): void {
  if (android && !force && inspectorPinned.value) return
  inspectorPinned.value = false
  hideInspector()
}

const connectors = ref<ConnectorRow[]>([])
const pinRows = ref<PinSetRow[]>([])
const wireRows = ref<WireRow[]>([])
const spliceRows = ref<SpliceRow[]>([])
const terminals = ref<PartRow[]>([])
const grounds = ref<GroundRow[]>([])
const fuses = ref<FuseRow[]>([])
const drawingSource = ref<DrawingMetaSource>({})

/** 人工拖动后的节点位置与并接点锚点（按线束持久化在 ui_extra）。 */
const layoutPositions = ref<Record<string, SchematicPoint>>({})
const spliceAnchors = ref<Record<string, string>>({})
/** 人工覆盖的接插件出线方向（缺省为自动四向判定）。 */
const exitOverrides = ref<Record<string, SchematicExitSide>>({})
/** 图纸层出线口：默认口自动生成，这里只存改过名 / 连线 / 额外新增的口。 */
const bundlePorts = ref<BundlePortRow[]>([])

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

/** 公共 scene 仍用于顶部摘要统计，不再参与画布拾取（拾取统一用新模型节点 key）。 */
const sceneInput = computed<HarnessSceneInput>(() => ({
  connectors: connectors.value,
  pins: pinRows.value,
  wires: wireRows.value,
  splices: spliceRows.value,
  tree: treeDoc.value
}))
const scene = computed(() => buildHarnessScene(sceneInput.value, { scope: scope.value }))

/** 原理图式线束图模型：自动布局 + 人工位置覆盖 + 并接锚点覆盖，统一由新画板引擎绘制。 */
const topoBoard = computed<HarnessSchematicBoard>(() =>
  buildHarnessSchematicBoard(
    {
      connectors: connectors.value,
      pins: pinRows.value,
      tree: treeDoc.value,
      wires: wireRows.value,
      splices: spliceRows.value
    },
    {
      scope: scope.value,
      positions: layoutPositions.value,
      spliceAnchors: spliceAnchors.value,
      exits: exitOverrides.value,
      bundlePorts: bundlePorts.value,
      grounds: grounds.value,
      linkStyle: linkStyle.value,
      viewMode: viewMode.value
    }
  )
)
/** 左侧「特征栏」里的分支点 / 并接点定位清单。 */
const branchPointList = computed(() => topoBoard.value.branches.filter((item) => item.kind === '分支点'))
const splicePointList = computed(() => topoBoard.value.splices)
const liveFrame = computed(() => diagramFrameOf(topoBoard.value.bounds))
/** 拖动期间锁住图纸框，避免节点移动导致画幅伸缩时整张图在屏幕上来回跳。 */
const dragFrame = ref<{ x1: number; y1: number; x2: number; y2: number } | null>(null)
const topoFrame = computed(() => dragFrame.value ?? liveFrame.value)
const topoBounds = computed(() => ({
  width: Math.max(1, topoFrame.value.x2 - topoFrame.value.x1),
  height: Math.max(1, topoFrame.value.y2 - topoFrame.value.y1)
}))
const bounds = computed(() => topoBounds.value)
const palette = computed(() => schematicPalette(dark.value && !exporting.value))

/** 画布选中对象统一从节点 key / 边 id 派生：检查器 / 结构编辑 / 高亮共用同一份状态。 */
type TopoPick = { kind: 'house' | 'branch' | 'splice' | 'edge' | 'ground' | 'float'; id: string }

const selection = ref<{ kind: 'node' | 'edge' | 'pin'; key?: string; id?: string; pin?: string } | null>(null)
const selectedNodeKeys = ref<string[]>([])
const selectedEdgeId = ref('')
const selectedPinKey = ref('')
const selectedWireId = ref('')
const selectedNodeKey = computed(() => selectedNodeKeys.value[selectedNodeKeys.value.length - 1] ?? '')
const nodeByKey = computed(() => new Map(topoBoard.value.nodes.map((node) => [node.key, node])))

const selectedNode = computed<SchematicNodeSummary | null>(
  () => (selectedNodeKey.value ? nodeByKey.value.get(selectedNodeKey.value) ?? null : null)
)

const topoPick = computed<TopoPick | null>(() => {
  if (selectedEdgeId.value) return { kind: 'edge', id: selectedEdgeId.value }
  const node = selectedNode.value
  if (!node) return null
  if (node.kind === 'connector') return { kind: 'house', id: node.id }
  if (node.kind === 'branch') return { kind: 'branch', id: node.id }
  if (node.kind === 'splice') return { kind: 'splice', id: node.id }
  if (node.kind === 'ground') return { kind: 'ground', id: node.id }
  return { kind: 'float', id: node.id }
})

const selectedTreeNode = computed<TreeNodeRow | null>(() => {
  const node = selectedNode.value
  if (!node) return null
  const treeId = node.kind === 'connector' ? node.treeNodeId : node.kind === 'branch' ? node.id : ''
  if (treeId === '') return null
  return nodes.value.find((item) => item.id === treeId) ?? null
})

const selectedTreeSegment = computed(() => {
  if (!selectedEdgeId.value) return null
  return segments.value.find((item) => item.id === selectedEdgeId.value) ?? null
})

interface SegmentEndpointInfo {
  type: string
  name: string
}

/** 分支段两端节点：类型 + 准确名称（接插件同时带编号 / 名称，避免只看到内部 id）。 */
function segmentEndpointInfo(treeId: string): SegmentEndpointInfo {
  const node = nodes.value.find((item) => item.id === treeId)
  if (!node) return { type: '未知节点', name: treeId || '—' }
  if (node.kind !== '接插件') {
    return { type: node.kind || '节点', name: node.name?.trim() || node.id }
  }
  const connector = node.connector ? connectors.value.find((item) => item.id === node.connector) : undefined
  const code = connector?.code?.trim() ?? ''
  const connectorName = connector?.name?.trim() ?? ''
  const nodeName = node.name?.trim() ?? ''
  const parts: string[] = []
  if (code !== '') parts.push(code)
  if (nodeName !== '' && !parts.includes(nodeName)) parts.push(nodeName)
  if (connectorName !== '' && !parts.includes(connectorName)) parts.push(connectorName)
  return { type: '接插件', name: parts.join(' · ') || node.id }
}

const selectedTreeSegmentEndpoints = computed(() => {
  const segment = selectedTreeSegment.value
  if (!segment) return null
  return {
    from: segmentEndpointInfo(segment.from),
    to: segmentEndpointInfo(segment.to)
  }
})

const connectSourceTreeId = computed(() =>
  connectMode.value && connectSourceKey.value ? treeIdOfNodeKey(connectSourceKey.value) : ''
)
/** 连线模式下可点击的目标：接插件 / 分支点，且挂过去不会成环或重复。 */
const connectTargetKeys = computed<string[]>(() => {
  const sourceId = connectSourceTreeId.value
  if (!sourceId) return []
  return topoBoard.value.nodes
    .filter(
      (node) =>
        (node.kind === 'connector' || node.kind === 'branch') &&
        node.treeNodeId !== '' &&
        node.treeNodeId !== sourceId &&
        attachIssue(nodes.value, segments.value, sourceId, node.treeNodeId) === null
    )
    .map((node) => node.key)
})
const connectSourceLabel = computed(() => {
  if (!connectSourceKey.value) return ''
  const node = nodeByKey.value.get(connectSourceKey.value)
  if (!node) return ''
  const treeId = treeIdOfNodeKey(connectSourceKey.value)
  return treeId ? nodeDisplayName(treeId) : node.label
})

/** 结构与相关信息只在结构编辑态可改；查看态一律只读。 */
const editingStructure = computed(() => !props.readonly && editStructure.value)

/** 节点属性（名称 / 类型 / 上级 / 备注）在属性侧边栏内单独用「编辑」按钮切换只读 / 编辑。 */
const nodeEditMode = ref(false)
const nodePropsEditable = computed(() => !props.readonly && nodeEditMode.value)
watch(
  () => selectedTreeNode.value?.id ?? '',
  () => {
    nodeEditMode.value = false
  }
)

/** 当前选中树节点的上下级思维导图（上级链 → 当前节点 → 下级子树）。 */
const selectedTreeMindmap = computed(() => {
  const treeNode = selectedTreeNode.value
  if (!treeNode) return null
  return buildTreeMindmap(treeNode.id, nodes.value, segments.value, (item) => nodeDisplayName(item.id))
})

/** 查看态用的节点摘要文案（不渲染一堆禁用控件，避免挤占检查器）。 */
const selectedConnectorText = computed(() => {
  const treeNode = selectedTreeNode.value
  if (!treeNode || treeNode.kind !== '接插件') return ''
  if (!treeNode.connector) return '（未选）'
  const connector = connectors.value.find((item) => item.id === treeNode.connector)
  if (!connector) return treeNode.connector
  return `${connector.code || ''} ${connector.name || ''}`.trim() || treeNode.connector
})
const selectedParentText = computed(() => {
  const treeNode = selectedTreeNode.value
  if (!treeNode) return '—'
  const parentId = parentOf(segments.value, treeNode.id)
  return parentId ? nodeDisplayName(parentId) : '（作为起点）'
})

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

const topoSelectedHouseId = computed(() => (topoPick.value?.kind === 'house' ? topoPick.value.id : ''))
const topoSelectedHouse = computed(() =>
  topoPick.value?.kind === 'house' ? topoBoard.value.houses.find((item) => item.id === topoPick.value?.id) ?? null : null
)
const topoSelectedBranch = computed(() =>
  topoPick.value?.kind === 'branch' ? topoBoard.value.branches.find((item) => item.id === topoPick.value?.id) ?? null : null
)
const topoSelectedSplice = computed(() =>
  topoPick.value?.kind === 'splice' ? topoBoard.value.splices.find((item) => item.id === topoPick.value?.id) ?? null : null
)
const topoSelectedGround = computed(() =>
  topoPick.value?.kind === 'ground' ? topoBoard.value.grounds.find((item) => item.id === topoPick.value?.id) ?? null : null
)
const topoSelectedFloat = computed(() =>
  topoPick.value?.kind === 'float' ? topoBoard.value.floats.find((item) => item.id === topoPick.value?.id) ?? null : null
)
const topoSelectedRun = computed(() =>
  topoPick.value?.kind === 'edge' ? topoBoard.value.runs.find((item) => item.id === topoPick.value?.id) ?? null : null
)
/** 选中护套的只读孔位表：在检查器里保留线号 / 线色 / 端子代号，不占一个独立模式。 */
const selectedHousePinRows = computed<PinViewRow[]>(() => {
  const house = topoSelectedHouse.value
  if (!house) return []
  const connector = connectors.value.find((item) => item.id === house.id)
  if (!connector) return []
  const pins = pinsOfSet(pinRows.value.find((set) => set.connector === connector.id))
  return pinViewRows(connector, pins, wireRows.value, connectors.value, spliceRows.value, pinRows.value)
})

const topoFlagged = computed<Set<string>>(() => {
  const set = new Set<string>()
  for (const issue of checkIssues.value) {
    if (issue.level !== 'error') continue
    for (const id of issue.connectors) set.add(id)
  }
  return set
})

/** 小地图 / 框选直接用新模型节点。 */
const topoMinimapNodes = computed(() =>
  topoBoard.value.nodes.map((node) => ({
    key: node.key,
    kind: node.kind,
    width: node.w,
    height: node.h
  }))
)
const topoMinimapPositions = computed<Record<string, { x: number; y: number }>>(() => {
  const { x1, y1 } = topoFrame.value
  const out: Record<string, { x: number; y: number }> = {}
  for (const node of topoBoard.value.nodes) {
    out[node.key] = { x: node.x - x1, y: node.y - y1 }
  }
  return out
})
const topoMinimapSelected = computed(() => selectedNodeKeys.value)
const topoMarqueeNodes = computed(() =>
  topoBoard.value.nodes.map((node) => ({ key: node.key, width: node.w, height: node.h }))
)
const topoMarqueePositions = computed<Record<string, { x: number; y: number }>>(() => topoMinimapPositions.value)

const sceneViewBox = computed(() =>
  exporting.value
    ? `0 0 ${bounds.value.width} ${bounds.value.height}`
    : `0 0 ${Math.max(1, stageSize.value.w)} ${Math.max(1, stageSize.value.h)}`
)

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

function nodeKindLabel(node: SchematicNodeSummary): string {
  if (node.kind === 'connector') return '接插件节点'
  if (node.kind === 'branch') return '分支点'
  if (node.kind === 'splice') return '并接点'
  if (node.kind === 'ground') return '搭铁'
  return '悬空 / 未接端'
}
function wireColor(wire: WireRow): string {
  return wireColorHex(wire.color, palette.value.dark) || palette.value.wireFallback || palette.value.borderStrong
}

// ───────────────────────────── 视口 / 拖动 / 框选 ─────────────────────────────
const {
  zoom,
  pan,
  panning,
  stageSize,
  measureStage,
  fitView,
  zoomBy,
  zoomAtPoint,
  setViewport,
  panBy,
  onWheel,
  startPan,
  cancelPan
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
  nodes: () => topoMarqueeNodes.value,
  positions: () => topoMarqueePositions.value,
  selectedKeys: () => topoMinimapSelected.value,
  setSelection: (keys, primary) => selectNodeKeys(keys, primary),
  onBlankGesture: () => {
    clearSelection()
  }
})

// 稳定视口盒 + DOM 旁路写 transform：缩放 / 平移不再触发整棵线束图模板重渲染。
const viewportBox = { zoom, pan, panning }
const hbViewportEl = ref<SVGGElement | null>(null)
function applyHarnessTransform(): void {
  const el = hbViewportEl.value
  if (!el) return
  if (exporting.value) {
    el.style.removeProperty('transform')
    return
  }
  el.style.transform = `translate(${pan.value.x}px, ${pan.value.y}px) scale(${zoom.value})`
}
watch([zoom, pan, exporting, hbViewportEl], applyHarnessTransform, { immediate: true, flush: 'post' })

function toggleEditStructure(): void {
  if (props.readonly) return
  editStructure.value = !editStructure.value
  if (!editStructure.value) {
    connectMode.value = false
    connectSourceKey.value = ''
  }
  contextMenu.value = null
  cancelReparentDrag()
}

function toggleConnectMode(): void {
  if (props.readonly) return
  connectMode.value = !connectMode.value
  connectSourceKey.value = ''
  contextMenu.value = null
  cancelReparentDrag()
  if (connectMode.value) {
    // 连线模式独立按钮：从查看态直接点也能用，自动进入结构编辑
    editStructure.value = true
    clearSelection()
  }
}

/** 安卓框选模式：点击画板上的取消按钮随时退出，按钮本身随 marqueeMode 消失。 */
function cancelMarqueeMode(): void {
  marqueeMode.value = false
  cancelMarquee()
}

function syncTheme(): void {
  dark.value = document.documentElement.dataset.theme === 'dark'
}

function measureAndFit(): void {
  measureStage()
  fitView()
}

function onResize(): void {
  measureStage()
}

watch(
  () => [props.harnessId, props.reloadKey],
  () => void loadData()
)
watch(viewMode, (mode) => {
  saveHarnessViewMode(mode)
  if (mode === 'bundle') {
    cancelWireTrace()
    selectedPinKey.value = ''
  }
  void nextTick(() => measureAndFit())
})

let themeObserver: MutationObserver | null = null
let resizeObserver: ResizeObserver | null = null

onMounted(() => {
  if (android) {
    leftHidden.value = true
    leftPinned.value = false
    inspectorPinned.value = false
    hideInspector()
  }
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
  if (full.value) app.setBoardFullscreen(false)
  themeObserver?.disconnect()
  resizeObserver?.disconnect()
  window.removeEventListener('keydown', onKeyDown)
  cancelMarquee()
  cancelPan()
  cancelReparentDrag()
  cancelNodeMove()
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
    layoutPositions.value = {}
    spliceAnchors.value = {}
    exitOverrides.value = {}
    bundlePorts.value = []
    sceneReset()
    return
  }
  loading.value = true
  try {
    const layoutKey = harnessBoardLayoutKey(props.harnessId)
    const [doc, tree, wireDoc, terminalList, power, savedBoardLayout] = await Promise.all([
      loadHarness(props.harnessId),
      harnessTree(props.harnessId),
      harnessWires(props.harnessId),
      listConnectorParts('', '端子').catch(() => []),
      harnessPower().catch(() => null),
      getHarnessBoardLayout(props.harnessId).catch(() => null)
    ])
    if (seq !== loadSeq) return
    let rawLayout = savedBoardLayout
    if (rawLayout === null || rawLayout === undefined) {
      // 老数据兼容：此前线束图版面存在 ui_extra；首次读到时迁移进 harness_layout 并清理旧键。
      const legacy = await uiExtraGet<HarnessBoardLayout>(layoutKey).catch(() => null)
      if (legacy) {
        rawLayout = legacy
        // 只有后端写入成功才清理旧键；只读模式保存被拦截时保留旧数据，避免版面丢失。
        try {
          await saveHarnessBoardLayout(props.harnessId, legacy)
          await uiExtraSet(layoutKey, null)
        } catch {
          /* 保留 ui_extra 旧版面，下次可继续读取 */
        }
      }
    }
    if (seq !== loadSeq) return
    connectors.value = doc.connectors
    pinRows.value = doc.pins
    wireRows.value = wireDoc.wires
    spliceRows.value = wireDoc.splices
    terminals.value = terminalList
    grounds.value = power?.grounds.map((item) => ({ ...item.ground })) ?? []
    fuses.value = power?.fuses.map((item) => ({ ...item.fuse })) ?? []
    const loadedLayout = normalizeHarnessBoardLayout(rawLayout ?? null)
    layoutPositions.value = loadedLayout.positions ?? {}
    spliceAnchors.value = loadedLayout.spliceAnchors ?? {}
    exitOverrides.value = loadedLayout.exits ?? {}
    bundlePorts.value = loadedLayout.bundlePorts ?? []
    drawingSource.value = {
      code: doc.code,
      name: doc.name,
      drawings: doc.drawings,
      drawingProps: doc.drawingProps,
      revisions: doc.revisions
    }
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
  selectedNodeKeys.value = []
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  selectedWireId.value = ''
  displayLocked.value = false
  connectMode.value = false
  connectSourceKey.value = ''
  contextMenu.value = null
  cancelReparentDrag()
  cancelNodeMove()
}

// ───────────────────────────── 选中 / 定位 ─────────────────────────────
function clearSelection(clearWire = true): void {
  connectSourceKey.value = ''
  selection.value = null
  selectedNodeKeys.value = []
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  if (clearWire && !displayLocked.value) selectedWireId.value = ''
}

/** 隐式选中变化时清追踪：锁定显示期间保持当前单线状态不动。 */
function clearTraceUnlessLocked(): void {
  if (!displayLocked.value) selectedWireId.value = ''
}

function cancelWireTrace(): void {
  selectedWireId.value = ''
  displayLocked.value = false
}

function toggleDisplayLock(): void {
  if (!selectedWireId.value) {
    displayLocked.value = false
    return
  }
  displayLocked.value = !displayLocked.value
}

/** 新画板拾取 → 统一选中态（检查器 / 结构编辑 / 高亮共用）。 */
function selectTopoPick(pick: TopoPick): void {
  if (pick.kind === 'edge') {
    pickEdge(pick.id)
    return
  }
  const key =
    pick.kind === 'house'
      ? `house:${pick.id}`
      : pick.kind === 'splice'
        ? `splice:${pick.id}`
        : pick.kind === 'ground'
          ? topoBoard.value.grounds.find((item) => item.id === pick.id)?.key ?? ''
          : pick.kind === 'float'
            ? topoBoard.value.floats.find((item) => item.id === pick.id)?.key ?? ''
            : `branch:${pick.id}`
  if (key === '' || !nodeByKey.value.has(key)) {
    selection.value = null
    selectedNodeKeys.value = []
    selectedEdgeId.value = ''
    selectedPinKey.value = ''
    clearTraceUnlessLocked()
    return
  }
  selectNodeByKey(key, true)
}

function selectNodeByKey(key: string, notify = true): void {
  const node = nodeByKey.value.get(key)
  if (!node) return
  selectedNodeKeys.value = [key]
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  clearTraceUnlessLocked()
  selection.value = { kind: 'node', key }
  if (notify && node.kind === 'connector') emit('pick', node.id)
}

/** 框选 / 多选：统一收进节点 key 列表。 */
function selectNodeKeys(keys: string[], primary?: string): void {
  const unique = [...new Set(keys)].filter((key) => nodeByKey.value.has(key))
  selectedNodeKeys.value = unique
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  clearTraceUnlessLocked()
  if (unique.length === 0) {
    selection.value = null
    return
  }
  const key = primary && unique.includes(primary) ? primary : unique[unique.length - 1]
  selection.value = { kind: 'node', key }
  const node = nodeByKey.value.get(key)
  if (node?.kind === 'connector') emit('pick', node.id)
}

function pickEdge(id: string): void {
  if (!id) return
  const edge = topoBoard.value.edges.find((item) => item.id === id)
  if (!edge) return
  connectSourceKey.value = ''
  selectedNodeKeys.value = []
  selectedPinKey.value = ''
  selectedEdgeId.value = id
  clearTraceUnlessLocked()
  selection.value = { kind: 'edge', id }
}

function traceWireId(id: string, center = true): void {
  if (!id || viewMode.value === 'bundle') return
  // 锁定显示期间不切换追踪对象，保证移动节点 / 浏览时当前显示状态不变。
  if (displayLocked.value && selectedWireId.value !== '') return
  const wire = wireRows.value.find((item) => item.id === id)
  if (!wire) return
  // 重复点击同一根线 = 取消追踪（Esc / 空白同理）。
  if (selectedWireId.value === id) {
    cancelWireTrace()
    return
  }
  selectedWireId.value = id
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  const path = topoBoard.value.wireById.get(id)
  const connectorId =
    wire.fromConnector ||
    wire.toConnector ||
    path?.from.connectorId ||
    path?.to.connectorId ||
    ''
  const house = connectorId !== '' ? topoBoard.value.houses.find((item) => item.id === connectorId) : undefined
  if (house) {
    selectedNodeKeys.value = [house.key]
    selection.value = { kind: 'node', key: house.key }
    emit('pick', house.id)
  } else {
    selectedNodeKeys.value = []
    selection.value = null
  }
  if (center && path) {
    if (zoom.value < 0.7) zoom.value = 0.7
    centerOnPoint(topoLocal(path.labelAt.x, path.labelAt.y))
  }
}

function centerOnPoint(point: { x: number; y: number }): void {
  measureStage()
  const w = stageSize.value.w
  const h = stageSize.value.h
  pan.value = { x: w / 2 - point.x * zoom.value, y: h / 2 - point.y * zoom.value }
}

/** 图纸世界坐标 → 画板纸面局部坐标（减去图框左上角）。 */
function topoLocal(x: number, y: number): { x: number; y: number } {
  return { x: x - topoFrame.value.x1, y: y - topoFrame.value.y1 }
}

function focusEdge(id: string): void {
  if (!segments.value.some((item) => item.id === id)) return
  selectTopoPick({ kind: 'edge', id })
  const edge = topoBoard.value.edges.find((item) => item.id === id)
  if (!edge) return
  if (zoom.value < 0.7) zoom.value = 0.7
  centerOnPoint(topoLocal(edge.mid.x, edge.mid.y))
}

function focusConnector(connectorId: string): void {
  const house = topoBoard.value.houses.find((item) => item.id === connectorId)
  if (!house) return
  selectTopoPick({ kind: 'house', id: house.id })
  if (zoom.value < 0.7) zoom.value = 0.7
  centerOnPoint(topoLocal(house.cx, house.cy))
  emit('pick', connectorId)
}

/** 侧栏分支点 / 并接点定位：选中并把画布中心移到它上面。 */
function focusBoardPoint(key: string): void {
  const node = nodeByKey.value.get(key)
  if (!node) return
  if (node.kind === 'branch') {
    selectTopoPick({ kind: 'branch', id: node.id })
  } else if (node.kind === 'splice') {
    selectTopoPick({ kind: 'splice', id: node.id })
  } else {
    return
  }
  if (zoom.value < 0.7) zoom.value = 0.7
  centerOnPoint(topoLocal(node.cx, node.cy))
}

function focusBranchPoint(id: string): void {
  focusBoardPoint(`branch:${id}`)
}

function focusSplicePoint(id: string): void {
  focusBoardPoint(`splice:${id}`)
}

function selectAll(): void {
  const keys = topoBoard.value.houses.map((house) => house.key)
  selectNodeKeys(keys, keys[keys.length - 1])
}

function clearSelectionOnBlank(): void {
  if (suppressBlankClick) {
    suppressBlankClick = false
    return
  }
  clearSelection()
}

let suppressBlankClick = false
let suppressNodeClick = false

// ───────────────────────────── 版面持久化 / 重置 ─────────────────────────────
async function persistLayout(): Promise<void> {
  if (!props.harnessId) return
  const payload: HarnessBoardLayout = {}
  if (Object.keys(layoutPositions.value).length > 0) payload.positions = { ...layoutPositions.value }
  if (Object.keys(spliceAnchors.value).length > 0) payload.spliceAnchors = { ...spliceAnchors.value }
  if (Object.keys(exitOverrides.value).length > 0) payload.exits = { ...exitOverrides.value }
  if (bundlePorts.value.length > 0) payload.bundlePorts = bundlePorts.value.map((row) => ({ ...row, links: [...row.links] }))
  const value =
    payload.positions || payload.spliceAnchors || payload.exits || payload.bundlePorts ? payload : null
  try {
    await saveHarnessBoardLayout(props.harnessId, value)
  } catch (err) {
    toastError(err, '保存版面')
  }
}

const hasLayoutOverride = computed(
  () =>
    Object.keys(layoutPositions.value).length > 0 ||
    Object.keys(spliceAnchors.value).length > 0 ||
    Object.keys(exitOverrides.value).length > 0 ||
    bundlePorts.value.length > 0
)

async function resetLayout(): Promise<void> {
  if (!hasLayoutOverride.value) return
  const ok = await confirmAction('恢复自动排版？\n人工拖动的节点位置、并接锚点、出线口定制会清空，可再手动拖回。', {
    title: '重置版面',
    confirmText: '恢复自动排版'
  })
  if (!ok) return
  layoutPositions.value = {}
  spliceAnchors.value = {}
  exitOverrides.value = {}
  bundlePorts.value = []
  dragFrame.value = null
  await persistLayout()
  clearSelection()
  await nextTick()
  measureAndFit()
  toastOk('已恢复自动排版')
}

async function resetNodePosition(key: string): Promise<void> {
  if (!(key in layoutPositions.value)) return
  const next = { ...layoutPositions.value }
  delete next[key]
  layoutPositions.value = next
  await persistLayout()
}

const EXIT_LABELS: Record<SchematicExitSide, string> = {
  left: '向左',
  right: '向右',
  up: '向上',
  down: '向下'
}

function exitDirectionLabel(side: SchematicExitSide): string {
  return EXIT_LABELS[side] ?? side
}

async function setHouseExit(houseKey: string, value: string): Promise<void> {
  if (!houseKey || !editingStructure.value) return
  const next = { ...exitOverrides.value }
  if (value === 'left' || value === 'right' || value === 'up' || value === 'down') {
    next[houseKey] = value
  } else {
    delete next[houseKey]
  }
  exitOverrides.value = next
  await persistLayout()
}

const bundlePortTargets = computed<{ key: string; label: string; kind: 'branch' | 'splice' }[]>(() => [
  ...topoBoard.value.branches.map((item) => ({
    key: item.key,
    label: `分支点 · ${item.short}${item.name ? ` ${item.name}` : ''}`,
    kind: 'branch' as const
  })),
  ...topoBoard.value.splices.map((item) => ({
    key: item.key,
    label: `并接点 · ${item.name || item.id}`,
    kind: 'splice' as const
  }))
])
const selectedHouseBundlePorts = computed(() => {
  const house = topoSelectedHouse.value
  if (!house) return []
  return topoBoard.value.bundlePorts.filter((port) => port.connectorId === house.id)
})

async function updateBundlePort(payload: { id: string; patch: BundlePortPatch }): Promise<void> {
  const house = topoSelectedHouse.value
  if (!house || !editingStructure.value) return
  bundlePorts.value = upsertBundlePortRow(bundlePorts.value, payload.id, house.id, payload.patch)
  await persistLayout()
}

async function addBundlePort(): Promise<void> {
  const house = topoSelectedHouse.value
  if (!house || !editingStructure.value) return
  const placement = suggestBundlePortPlacement(bundlePorts.value, house.id, house.exitSide)
  const result = addBundlePortRow(bundlePorts.value, house.id, placement.side, placement.offset)
  bundlePorts.value = result.rows
  await persistLayout()
}

async function removeBundlePort(id: string): Promise<void> {
  const house = topoSelectedHouse.value
  if (!house || !editingStructure.value) return
  bundlePorts.value = removeBundlePortRow(bundlePorts.value, id, house.id)
  await persistLayout()
}

// ───────────────────────────── 普通拖动：移动节点（连线自动跟随重排） ─────────────────────────────
interface MoveDragItem {
  key: string
  origin: SchematicPoint
  width: number
  height: number
}
interface MoveDragState {
  items: MoveDragItem[]
  /** 拖动前各节点的人工位置快照；长按菜单 / 双指捏合中断拖动时原样还回去。 */
  previous: Record<string, SchematicPoint | null>
  startX: number
  startY: number
  active: boolean
}
let moveState: MoveDragState | null = null

/** 节点中心的最终落点换算成画板世界坐标里的节点矩形（含对齐吸附修正量）。 */
function dragRectOf(key: string, center: SchematicPoint, width: number, height: number): BoardRect {
  return { key, x: center.x - width / 2, y: center.y - height / 2, width, height }
}

function onNodeMove(event: PointerEvent): void {
  const state = moveState
  if (!state) return
  const dist = Math.abs(event.clientX - state.startX) + Math.abs(event.clientY - state.startY)
  if (!state.active && dist < 4) return
  state.active = true
  suppressNodeClick = true
  suppressBlankClick = true
  const dx = (event.clientX - state.startX) / zoom.value
  const dy = (event.clientY - state.startY) / zoom.value
  const rawUpdates: Record<string, SchematicPoint> = {}
  const movingRects: BoardRect[] = []
  for (const item of state.items) {
    const raw: SchematicPoint = { x: item.origin.x + dx, y: item.origin.y + dy }
    rawUpdates[item.key] = raw
    movingRects.push(dragRectOf(item.key, raw, item.width, item.height))
  }
  // 与原理图画板同一套行为：拖动中靠近其它节点的左/中/右、顶/中/底时吸附加对齐参考线；Alt 绕过。
  if (event.altKey) {
    guides.value = emptyGuides()
    layoutPositions.value = { ...layoutPositions.value, ...rawUpdates }
    return
  }
  const movingKeys = new Set(state.items.map((item) => item.key))
  const stationary = topoBoard.value.nodes
    .filter((node) => !movingKeys.has(node.key))
    .map((node) => ({ key: node.key, x: node.x, y: node.y, width: node.w, height: node.h }))
  const snap = computeGuideSnap(movingRects, stationary, 6 / Math.max(0.01, zoom.value))
  guides.value = snap.guides
  const nextPositions: Record<string, SchematicPoint> = { ...layoutPositions.value }
  for (const item of state.items) {
    const raw = rawUpdates[item.key]
    nextPositions[item.key] = { x: raw.x + snap.dx, y: raw.y + snap.dy }
  }
  layoutPositions.value = nextPositions
}

function onNodeMoveUp(event: PointerEvent): void {
  const state = moveState
  window.removeEventListener('pointermove', onNodeMove)
  window.removeEventListener('pointerup', onNodeMoveUp)
  window.removeEventListener('pointercancel', onNodeMoveUp)
  moveState = null
  if (state?.active) {
    const finalRects: BoardRect[] = []
    const finalPoints = new Map<string, SchematicPoint>()
    for (const item of state.items) {
      const point = layoutPositions.value[item.key] ?? item.origin
      finalPoints.set(item.key, point)
      finalRects.push(dragRectOf(item.key, point, item.width, item.height))
    }
    if (finalRects.length > 0 && !event.altKey) {
      // 松手按 5px 网格吸附（已经有对齐参考线的轴跳过，避免把刚对齐好的位置拽走）。
      // 多选整组只算一次修正量，相对间距保持不变。
      const adjust = gridSnapDelta(finalRects, BOARD_GRID_STEP, guides.value.x.length > 0, guides.value.y.length > 0)
      if (adjust.dx !== 0 || adjust.dy !== 0) {
        const nextPositions: Record<string, SchematicPoint> = { ...layoutPositions.value }
        for (const item of state.items) {
          const point = finalPoints.get(item.key) ?? item.origin
          nextPositions[item.key] = { x: point.x + adjust.dx, y: point.y + adjust.dy }
        }
        layoutPositions.value = nextPositions
      }
    }
    guides.value = emptyGuides()
    const frozen = dragFrame.value
    dragFrame.value = null
    if (frozen) {
      // 图层坐标系原点随图框左上角移动：用平移量抵消，松手后图不变位置、图框再自然生长。
      const next = liveFrame.value
      pan.value = {
        x: pan.value.x - (next.x1 - frozen.x1) * zoom.value,
        y: pan.value.y - (next.y1 - frozen.y1) * zoom.value
      }
    }
    void persistLayout()
  } else {
    guides.value = emptyGuides()
    dragFrame.value = null
  }
  window.setTimeout(() => {
    suppressBlankClick = false
  }, 0)
  if (state?.active) {
    // 拖动松手后浏览器还会补一个 click：留一小段时间窗吃掉它，避免把刚拖过的节点当成单击。
    window.setTimeout(() => {
      suppressNodeClick = false
    }, 140)
  }
  if (state?.active) event.preventDefault()
}

function cancelNodeMove(): void {
  const state = moveState
  if (!state) return
  window.removeEventListener('pointermove', onNodeMove)
  window.removeEventListener('pointerup', onNodeMoveUp)
  window.removeEventListener('pointercancel', onNodeMoveUp)
  moveState = null
  if (state.active) {
    // 取消拖动（长按菜单 / 双指捏合）必须还原拖动前的位置，不能把中途位移留在版面里。
    const next = { ...layoutPositions.value }
    for (const item of state.items) {
      const prev = state.previous[item.key]
      if (prev) next[item.key] = prev
      else delete next[item.key]
    }
    layoutPositions.value = next
  }
  dragFrame.value = null
  guides.value = emptyGuides()
  suppressBlankClick = false
  suppressNodeClick = false
}

function startMoveNode(key: string, event: PointerEvent): void {
  const keys = selectedNodeKeys.value.includes(key) ? selectedNodeKeys.value : [key]
  const items: MoveDragItem[] = []
  const previous: Record<string, SchematicPoint | null> = {}
  for (const itemKey of keys) {
    const node = nodeByKey.value.get(itemKey)
    if (!node) continue
    const saved = layoutPositions.value[itemKey]
    previous[itemKey] = saved ? { ...saved } : null
    items.push({
      key: itemKey,
      origin: { x: node.cx, y: node.cy },
      width: node.w,
      height: node.h
    })
  }
  if (items.length === 0) return
  suppressBlankClick = true
  dragFrame.value = liveFrame.value
  guides.value = emptyGuides()
  moveState = {
    items,
    previous,
    startX: event.clientX,
    startY: event.clientY,
    active: false
  }
  window.addEventListener('pointermove', onNodeMove)
  window.addEventListener('pointerup', onNodeMoveUp)
  window.addEventListener('pointercancel', onNodeMoveUp)
}

function treeIdOfNodeKey(key: string): string {
  const node = nodeByKey.value.get(key)
  if (!node) return ''
  if (node.kind === 'connector') return node.treeNodeId
  if (node.kind === 'branch') return node.id
  return ''
}

// ───────────────────────────── 结构编辑：拖到另一个节点上改上级 ─────────────────────────────
interface ReparentDragState {
  key: string
  nodeId: string
  startX: number
  startY: number
  active: boolean
  targetKey: string
  targetNodeId: string
}
let reparentState: ReparentDragState | null = null
const reparent = ref<{ key: string; targetKey: string } | null>(null)
/** 拖动中的光标位置（图层世界坐标），给新画板图层画十字反馈。 */
const diagramGhost = ref<SchematicPoint | null>(null)
const reparentTargetKey = computed(() => reparent.value?.targetKey ?? '')

function worldPoint(event: MouseEvent): { x: number; y: number } {
  const rect = stageRef.value?.getBoundingClientRect()
  if (!rect) return { x: 0, y: 0 }
  return {
    x: (event.clientX - rect.left - pan.value.x) / zoom.value,
    y: (event.clientY - rect.top - pan.value.y) / zoom.value
  }
}

/** 指针换算到图层世界坐标（纸面坐标 + 图框左上角偏移）。 */
function layerPoint(event: MouseEvent): SchematicPoint {
  const point = worldPoint(event)
  return { x: point.x + topoFrame.value.x1, y: point.y + topoFrame.value.y1 }
}

function reparentTargetAtDiagram(
  point: SchematicPoint,
  sourceNodeId: string
): { key: string; treeNodeId: string } | null {
  const pad = 8
  for (const node of topoBoard.value.nodes) {
    if (node.kind !== 'connector' && node.kind !== 'branch') continue
    if (node.treeNodeId === '' || node.treeNodeId === sourceNodeId) continue
    if (
      point.x < node.x - pad ||
      point.x > node.x + node.w + pad ||
      point.y < node.y - pad ||
      point.y > node.y + node.h + pad
    ) {
      continue
    }
    if (attachIssue(nodes.value, segments.value, sourceNodeId, node.treeNodeId) !== null) continue
    return { key: node.key, treeNodeId: node.treeNodeId }
  }
  return null
}

function onReparentMove(event: PointerEvent): void {
  const state = reparentState
  if (!state) return
  const dist = Math.abs(event.clientX - state.startX) + Math.abs(event.clientY - state.startY)
  if (!state.active && dist < 4) return
  state.active = true
  suppressBlankClick = true
  const point = layerPoint(event)
  const hit = reparentTargetAtDiagram(point, state.nodeId)
  state.targetKey = hit?.key ?? ''
  state.targetNodeId = hit?.treeNodeId ?? ''
  reparent.value = { key: state.key, targetKey: state.targetKey }
  diagramGhost.value = point
}

function onReparentUp(event: PointerEvent): void {
  const state = reparentState
  window.removeEventListener('pointermove', onReparentMove)
  window.removeEventListener('pointerup', onReparentUp)
  window.removeEventListener('pointercancel', onReparentUp)
  reparentState = null
  reparent.value = null
  diagramGhost.value = null
  window.setTimeout(() => {
    suppressBlankClick = false
  }, 0)
  if (state?.active) {
    window.setTimeout(() => {
      suppressNodeClick = false
    }, 140)
  }
  if (!state || !state.active) {
    suppressNodeClick = false
    return
  }
  if (event.type === 'pointercancel' || state.targetNodeId === '') return
  const issue = move(state.nodeId, state.targetNodeId)
  if (issue) toastError(issue, '改上级')
}

function cancelReparentDrag(): void {
  if (!reparentState) return
  window.removeEventListener('pointermove', onReparentMove)
  window.removeEventListener('pointerup', onReparentUp)
  window.removeEventListener('pointercancel', onReparentUp)
  reparentState = null
  reparent.value = null
  diagramGhost.value = null
  suppressBlankClick = false
  suppressNodeClick = false
}

function startDiagramReparent(key: string, event: PointerEvent): void {
  if (!editStructure.value || props.readonly || exporting.value || panning.value) return
  if (event.button !== 0 || marqueeMode.value || event.shiftKey) return
  event.stopPropagation()
  event.preventDefault()
  contextMenu.value = null
  const nodeId = treeIdOfNodeKey(key)
  if (nodeId === '') return
  suppressBlankClick = true
  suppressNodeClick = true
  reparentState = {
    key,
    nodeId,
    startX: event.clientX,
    startY: event.clientY,
    active: false,
    targetKey: '',
    targetNodeId: ''
  }
  window.addEventListener('pointermove', onReparentMove)
  window.addEventListener('pointerup', onReparentUp)
  window.addEventListener('pointercancel', onReparentUp)
}

// ───────────────────────────── 图层次数回调 ─────────────────────────────
function connectPickNode(key: string): void {
  const treeId = treeIdOfNodeKey(key)
  if (!treeId) {
    toastError('连线模式只能连接接插件或分支点节点', '连线模式')
    return
  }
  if (!connectSourceKey.value) {
    connectSourceKey.value = key
    selectNodeByKey(key, true)
    return
  }
  if (connectSourceKey.value === key) {
    connectSourceKey.value = ''
    clearSelection()
    return
  }
  const sourceId = treeIdOfNodeKey(connectSourceKey.value)
  if (!sourceId) {
    connectSourceKey.value = ''
    return
  }
  const issue = attachIssue(nodes.value, segments.value, sourceId, treeId)
  if (issue) {
    toastError(issue, '连线模式')
    return
  }
  const problem = move(sourceId, treeId)
  if (problem) {
    toastError(problem, '连线模式')
    return
  }
  const sourceLabel = nodeDisplayName(sourceId)
  const targetLabel = nodeDisplayName(treeId)
  connectSourceKey.value = ''
  clearSelection()
  toastOk(`已把「${sourceLabel}」连到「${targetLabel}」下面`)
}

function onLayerPickNode(key: string): void {
  if (suppressNodeClick) {
    suppressNodeClick = false
    return
  }
  if (connectMode.value && editingStructure.value) {
    connectPickNode(key)
    return
  }
  selectNodeByKey(key, true)
}

function onLayerPin(connectorId: string, pinNo: string): void {
  if (connectMode.value && editingStructure.value) return
  const house = topoBoard.value.houses.find((item) => item.id === connectorId)
  if (!house) return
  selectedNodeKeys.value = [house.key]
  selectedEdgeId.value = ''
  clearTraceUnlessLocked()
  selectedPinKey.value = `${house.key}#${pinNo}`
  selection.value = { kind: 'pin', key: house.key, pin: pinNo }
  emit('pick', connectorId)
}

function onLayerEdge(id: string): void {
  if (connectMode.value && editingStructure.value) return
  selectTopoPick({ kind: 'edge', id })
}

function onLayerWire(wireId: string): void {
  if (!wireId || (connectMode.value && editingStructure.value)) return
  traceWireId(wireId, false)
}

function onLayerNodePointerDown(payload: { key: string; event: PointerEvent }): void {
  const { key, event } = payload
  if (event.button !== 0 || exporting.value || panning.value) return
  if (event.shiftKey || marqueeMode.value) return
  if (connectMode.value && editingStructure.value) return
  event.preventDefault()
  contextMenu.value = null
  const node = nodeByKey.value.get(key)
  const keepMulti = selectedNodeKeys.value.length > 1 && selectedNodeKeys.value.includes(key)
  if (keepMulti) {
    // 按住多选里的任一节点拖动：保留整个选区，只把按下的节点作为主选中给检查器。
    selectedNodeKeys.value = [...selectedNodeKeys.value.filter((item) => item !== key), key]
    selectedEdgeId.value = ''
    selectedPinKey.value = ''
    clearTraceUnlessLocked()
    selection.value = { kind: 'node', key }
    if (node?.kind === 'connector') emit('pick', node.id)
  } else {
    selectNodeByKey(key, true)
  }
  if (editStructure.value && !props.readonly && treeIdOfNodeKey(key) !== '') {
    startDiagramReparent(key, event)
    return
  }
  if (!props.readonly) startMoveNode(key, event)
}

function onLayerNodeDblClick(key: string): void {
  if (connectMode.value && editingStructure.value) return
  const node = nodeByKey.value.get(key)
  if (node?.kind === 'connector') focusConnector(node.id)
}

/** 长按/右键菜单弹出前收掉未完成的手势，避免菜单打开后手指微动把节点拖走。 */
function settleCanvasGesturesForMenu(): void {
  cancelPan()
  cancelNodeMove()
  cancelReparentDrag()
}

/**
 * 属性侧栏的「操作」按钮：和右键 / 长按节点共用同一份节点菜单，
 * 给不方便右键（Windows）或找不到长按入口（安卓）的场景一个显式入口。
 */
function openNodeActionMenu(event: MouseEvent): void {
  const key = selectedNodeKey.value
  if (!key) return
  event.preventDefault()
  event.stopPropagation()
  settleCanvasGesturesForMenu()
  const rect = (event.currentTarget as HTMLElement | null)?.getBoundingClientRect()
  contextMenu.value = {
    x: Math.round(rect?.left ?? event.clientX),
    y: Math.round(rect?.bottom ?? event.clientY) + 4,
    nodeKey: key,
    edgeId: '',
    wireId: ''
  }
}

/** 菜单「编辑节点属性…」：选中该节点、打开属性侧栏并切到编辑态。 */
function editNodePropsFromMenu(key: string): void {
  if (!treeIdOfNodeKey(key)) return
  selectNodeByKey(key, true)
  nodeEditMode.value = true
  if (android) {
    leftHidden.value = true
    leftPinned.value = false
    inspectorPinned.value = false
  }
  showInspector()
}

function onLayerContextNode(payload: { key: string; event: MouseEvent }): void {
  const { key, event } = payload
  if (exporting.value || (connectMode.value && editingStructure.value)) return
  settleCanvasGesturesForMenu()
  selectNodeByKey(key, true)
  contextMenu.value = {
    x: event.clientX,
    y: event.clientY,
    nodeKey: key,
    edgeId: '',
    wireId: ''
  }
}

function onLayerContextEdge(payload: { id: string; event: MouseEvent }): void {
  const { id, event } = payload
  if (exporting.value || (connectMode.value && editingStructure.value)) return
  settleCanvasGesturesForMenu()
  selectTopoPick({ kind: 'edge', id })
  contextMenu.value = {
    x: event.clientX,
    y: event.clientY,
    nodeKey: '',
    edgeId: id,
    wireId: ''
  }
}

function onLayerContextWire(payload: { wireId: string; event: MouseEvent }): void {
  const { wireId, event } = payload
  if (exporting.value || viewMode.value === 'bundle' || (connectMode.value && editingStructure.value)) return
  settleCanvasGesturesForMenu()
  if (selectedWireId.value !== wireId) traceWireId(wireId, false)
  contextMenu.value = {
    x: event.clientX,
    y: event.clientY,
    nodeKey: '',
    edgeId: '',
    wireId
  }
}

// ───────────────────────────── 右键菜单 / 舞台手势 ─────────────────────────────
const contextMenu = ref<{ x: number; y: number; nodeKey: string; edgeId: string; wireId: string } | null>(null)

function openBlankContextMenu(event: MouseEvent): void {
  if (exporting.value) return
  event.preventDefault()
  settleCanvasGesturesForMenu()
  contextMenu.value = { x: event.clientX, y: event.clientY, nodeKey: '', edgeId: '', wireId: '' }
}

function onStageContextMenu(event: MouseEvent): void {
  if (exporting.value) return
  openBlankContextMenu(event)
}

function nodeDisplayName(treeId: string): string {
  const node = nodes.value.find((item) => item.id === treeId)
  if (!node) return treeId
  const connector = node.connector ? connectors.value.find((item) => item.id === node.connector) : undefined
  return node.name || connector?.code || connector?.name || node.id
}

const contextItems = computed<ContextMenuRow[]>(() => {
  const menu = contextMenu.value
  if (!menu) return []
  if (menu.nodeKey) {
    const node = nodeByKey.value.get(menu.nodeKey)
    const items: ContextMenuRow[] = []
    if (!props.readonly && treeIdOfNodeKey(menu.nodeKey) !== '') {
      items.push(
        { kind: 'edit-node-props', label: '编辑节点属性…' },
        { separator: true }
      )
    }
    items.push({ kind: 'center', label: '居中显示' })
    if (menu.nodeKey in layoutPositions.value) {
      items.push({ kind: 'reset-node-pos', label: '恢复自动位置' })
    }
    if (editingStructure.value && node?.kind === 'connector') {
      const currentExit = exitOverrides.value[menu.nodeKey]
      const house = topoBoard.value.houses.find((item) => item.key === menu.nodeKey)
      const exitOptions: ContextMenuRow[] = [
        {
          kind: `exit:${menu.nodeKey}:auto`,
          label: '自动判定',
          hint: house ? `当前 ${exitDirectionLabel(house.exitSide)}` : '',
          checked: currentExit === undefined
        },
        ...(['left', 'right', 'up', 'down'] as SchematicExitSide[]).map((dir) => ({
          kind: `exit:${menu.nodeKey}:${dir}`,
          label: exitDirectionLabel(dir),
          checked: currentExit === dir
        }))
      ]
      items.push({ separator: true }, { kind: 'exit-menu', label: '出线方向', children: exitOptions })
    }
    if (editingStructure.value && node?.kind === 'splice') {
      const splice = topoBoard.value.splices.find((item) => item.id === node.id)
      const anchorOptions: ContextMenuRow[] = topoBoard.value.nodes
        .filter((item) => item.kind === 'branch' || (item.kind === 'connector' && item.treeNodeId !== ''))
        .map((item) => ({
          kind: `reanchor:${node.id}:${item.treeNodeId}`,
          label: item.label || item.treeNodeId,
          hint: item.kind === 'connector' ? '接插件' : '分支点',
          checked: splice?.anchorNodeId === item.treeNodeId
        }))
      if (anchorOptions.length > 0) {
        items.push(
          { separator: true },
          { kind: 'reanchor-menu', label: '改并接锚点…', children: anchorOptions }
        )
      }
      items.push(
        { separator: true },
        { kind: `delete-splice:${node.id}`, label: '删除并接点', danger: true }
      )
    }
    if (editingStructure.value && node && (node.kind === 'connector' || node.kind === 'branch')) {
      const treeId = node.kind === 'connector' ? node.treeNodeId : node.id
      if (treeId !== '') {
        const currentParent = parentOf(segments.value, treeId)
        const candidates = nodes.value.filter(
          (item) => item.id !== treeId && attachIssue(nodes.value, segments.value, treeId, item.id) === null
        )
        const reparentOptions: ContextMenuRow[] = [
          {
            kind: `reparent:${treeId}:`,
            label: '作为起点（无上级）',
            checked: currentParent === null
          }
        ]
        // 按节点类型分组：改上级 → 接插件 / 分支点 / 过孔 / 固定点 → 具体节点
        const grouped = new Map<string, TreeNodeRow[]>()
        for (const item of candidates) {
          const list = grouped.get(item.kind) ?? []
          list.push(item)
          grouped.set(item.kind, list)
        }
        const kindOrder: string[] = [...TREE_KINDS]
        const kindRows: ContextMenuRow[] = [...grouped.entries()]
          .sort((a, b) => {
            const ai = kindOrder.indexOf(a[0])
            const bi = kindOrder.indexOf(b[0])
            return (ai < 0 ? kindOrder.length : ai) - (bi < 0 ? kindOrder.length : bi)
          })
          .map(([kind, list]) => ({
            kind: `reparent-kind:${treeId}:${kind}`,
            label: kind,
            hint: String(list.length),
            children: list.map((item) => ({
              kind: `reparent:${treeId}:${item.id}`,
              label: nodeDisplayName(item.id),
              hint: item.id,
              checked: currentParent === item.id
            }))
          }))
        if (kindRows.length > 0) reparentOptions.push({ separator: true }, ...kindRows)
        items.push(
          { separator: true },
          { kind: 'reparent-menu', label: '改上级…', children: reparentOptions }
        )
      }
    }
    if (editingStructure.value && node && (node.kind === 'connector' || node.kind === 'branch')) {
      items.push(
        { separator: true },
        { kind: 'add-branch', label: '加下级分支点' },
        { kind: 'delete-node', label: '删除节点', danger: true }
      )
    }
    items.push({ separator: true }, { kind: 'clear-selection', label: '取消选择', hint: 'Esc' })
    return items
  }
  if (menu.edgeId) {
    const items: ContextMenuRow[] = [{ kind: 'center-edge', label: '居中显示' }]
    if (editingStructure.value) {
      items.push(
        { separator: true },
        { kind: 'split-edge', label: '段中插分支点' },
        { kind: 'delete-edge', label: '断开此段', danger: true }
      )
    }
    items.push({ separator: true }, { kind: 'clear-selection', label: '取消选择', hint: 'Esc' })
    return items
  }
  if (menu.wireId) {
    return [
      { kind: 'cancel-wire-trace', label: '取消单线追踪', hint: 'Esc' },
      { separator: true },
      { kind: 'clear-selection', label: '取消选择', hint: 'Esc' }
    ]
  }
  const blankItems: ContextMenuRow[] = [
    { kind: 'fit', label: '适应窗口', hint: '0' },
    { kind: 'toggle-grid', label: showGrid.value ? '隐藏网格' : '显示网格' },
    { kind: 'toggle-minimap', label: showMinimap.value ? '隐藏小地图' : '显示小地图' }
  ]
  if (editingStructure.value) {
    blankItems.push(
      { separator: true },
      { kind: 'add-branch', label: '加分支点' },
      { kind: 'seed-route', label: nodes.value.length === 0 ? '按接插件铺一版' : '重铺一版走向', disabled: saving.value },
      { kind: 'undo', label: '撤销', hint: 'Ctrl+Z', disabled: !canUndo.value },
      { kind: 'redo', label: '重做', hint: 'Ctrl+Shift+Z', disabled: !canRedo.value }
    )
    if (dirty.value) {
      blankItems.push({ kind: 'save-tree', label: '保存结构', disabled: saving.value })
    }
  }
  if (hasLayoutOverride.value && !props.readonly) {
    blankItems.push({ separator: true }, { kind: 'reset-layout', label: '重置版面（恢复自动排版）' })
  }
  blankItems.push(
    { separator: true },
    { kind: 'select-all', label: '全选', hint: 'Ctrl+A' },
    { kind: 'clear-selection', label: '取消选择', hint: 'Esc' }
  )
  return blankItems
})

function parseScopedId(id: string, prefix: string): [string, string] {
  const rest = id.slice(prefix.length)
  const sep = rest.indexOf(':')
  if (sep < 0) return [rest, '']
  return [rest.slice(0, sep), rest.slice(sep + 1)]
}

function onContextPick(id: string): void {
  const menu = contextMenu.value
  contextMenu.value = null
  if (!menu) return
  if (id === 'edit-node-props' && menu.nodeKey) {
    editNodePropsFromMenu(menu.nodeKey)
    return
  }
  if (id.startsWith('reparent:')) {
    if (!editingStructure.value) return
    const [sourceId, targetId] = parseScopedId(id, 'reparent:')
    if (!sourceId) return
    const issue = targetId === '' ? unparent(sourceId) : move(sourceId, targetId)
    if (issue) toastError(issue, '改上级')
    return
  }
  if (id.startsWith('delete-splice:')) {
    if (!editingStructure.value) return
    void deleteSplice(id.slice('delete-splice:'.length))
    return
  }
  if (id.startsWith('reanchor:')) {
    if (!editingStructure.value) return
    const [spliceId, treeId] = parseScopedId(id, 'reanchor:')
    if (!spliceId || !treeId) return
    spliceAnchors.value = { ...spliceAnchors.value, [spliceId]: treeId }
    void persistLayout()
    return
  }
  if (id === 'reset-node-pos' && menu.nodeKey) {
    void resetNodePosition(menu.nodeKey)
    return
  }
  if (id.startsWith('exit:')) {
    if (!editingStructure.value) return
    const rest = id.slice('exit:'.length)
    const split = rest.lastIndexOf(':')
    if (split > 0) void setHouseExit(rest.slice(0, split), rest.slice(split + 1))
    return
  }
  if (id === 'reset-layout') {
    void resetLayout()
    return
  }
  if (id === 'add-branch') {
    addNode('分支点')
    return
  }
  if (id === 'seed-route') {
    void seedRoute()
    return
  }
  if (id === 'undo') {
    if (props.readonly) return
    undo()
    cancelReparentDrag()
    clearSelection()
    return
  }
  if (id === 'redo') {
    if (props.readonly) return
    redo()
    cancelReparentDrag()
    clearSelection()
    return
  }
  if (id === 'save-tree') {
    void saveTree()
    return
  }
  if (id === 'center' && menu.nodeKey) {
    const node = nodeByKey.value.get(menu.nodeKey)
    if (node) centerOnPoint(topoLocal(node.cx, node.cy))
    return
  }
  if (id === 'delete-node') {
    void deleteSelectedNode()
    return
  }
  if (id === 'center-edge' && menu.edgeId) {
    const edge = topoBoard.value.edges.find((item) => item.id === menu.edgeId)
    if (edge) centerOnPoint(topoLocal(edge.mid.x, edge.mid.y))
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
  if (id === 'cancel-wire-trace') {
    cancelWireTrace()
    return
  }
  if (id === 'select-all') selectAll()
  else if (id === 'fit') measureAndFit()
  else if (id === 'toggle-grid') showGrid.value = !showGrid.value
  else if (id === 'toggle-minimap') showMinimap.value = !showMinimap.value
  else if (id === 'clear-selection') clearSelection()
}

function onStagePointerDown(event: PointerEvent): void {
  if (event.button !== 0 || exporting.value) return
  if (event.shiftKey || marqueeMode.value) {
    suppressBlankClick = true
    startMarquee(event)
    return
  }
  startPan(event)
}

// 平板触摸：没有滚轮，双指捏合缩放 / 平移。捏合开始时取消单指平移 / 框选 / 拖节点。
usePinchZoom({
  target: () => stageRef.value,
  enabled: () => !exporting.value,
  getZoom: () => zoom.value,
  getPan: () => pan.value,
  zoomAtPoint,
  panBy,
  setViewport,
  previewEl: () => stageRef.value?.querySelector('.hb-viewport') ?? null,
  previewStyle: true,
  onPinchStart: () => {
    cancelPan()
    cancelMarquee()
    cancelNodeMove()
    cancelReparentDrag()
    contextMenu.value = null
  }
})

// ───────────────────────────── 范围 / 搜索 ─────────────────────────────
function onKindChange(): void {
  branchId.value = ''
  featureValue.value = ''
  onlyPath.value = false
  clearSelection()
  void nextTick(() => measureAndFit())
}

function onKindSelect(input: Event | string): void {
  const value = typeof input === 'string' ? input : (input.target as HTMLSelectElement).value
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
  for (const node of topoBoard.value.nodes) {
    const text = `${node.label} ${node.sub} ${nodeKindLabel(node)}`.toLowerCase()
    if (!text.includes(query)) continue
    out.push({
      key: `node:${node.key}`,
      label: node.label,
      sub: nodeKindLabel(node),
      nodeKey: node.key
    })
  }
  for (const option of branchOptions.value) {
    if (!String(option.label ?? '').toLowerCase().includes(query)) continue
    out.push({ key: `edge:${option.id}`, label: option.label, sub: '分支段', edgeId: option.id })
  }
  if (viewMode.value === 'schematic') {
    for (const wire of wireRows.value) {
      if (!`${wire.no} ${wire.color} ${wire.remark}`.toLowerCase().includes(query)) continue
      out.push({ key: `wire:${wire.id}`, label: wire.no || '（缺线号）', sub: '导线', wireId: wire.id })
      if (out.length > 60) break
    }
  }
  return out.slice(0, 40)
})

function locateTreeNode(id: string): void {
  const splice = topoBoard.value.splices.find((item) => item.id === id)
  if (splice) {
    selectTopoPick({ kind: 'splice', id: splice.id })
    centerOnPoint(topoLocal(splice.x, splice.y))
    return
  }
  const boardNode = topoBoard.value.nodes.find(
    (item) => item.treeNodeId === id || (item.kind === 'branch' && item.id === id)
  )
  if (!boardNode) return
  selectNodeByKey(boardNode.key, true)
  if (zoom.value < 0.7) zoom.value = 0.7
  centerOnPoint(topoLocal(boardNode.cx, boardNode.cy))
}

function locateSearchResult(hit: { nodeKey?: string; edgeId?: string; wireId?: string }): void {
  if (hit.nodeKey) {
    const node = nodeByKey.value.get(hit.nodeKey)
    if (!node) return
    selectNodeByKey(node.key, true)
    if (zoom.value < 0.7) zoom.value = 0.7
    centerOnPoint(topoLocal(node.cx, node.cy))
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
  if (nodeKind === '接插件') {
    toastError('接插件节点由线束清单统一生成：先在线束清单加接插件，走向里会自动补上对应节点', '加节点')
    return
  }
  const parentTreeId = selectedTreeNode.value?.id ?? null
  // 先量上级在当前画板上的位置：新增出来的分支点直接落在它旁边，而不是等自动布局把它甩远。
  const parentNode =
    selectedNode.value && (selectedNode.value.kind === 'connector' || selectedNode.value.kind === 'branch')
      ? selectedNode.value
      : null
  const id = add(nodeKind, parentTreeId)
  // 只有确实挂到了上级树下才按上级位置落点：未进走向树的孤立接插件（selectedTreeNode 为空）不能拿来当上级。
  if (parentNode && parentTreeId) {
    const point = placeNewChildNear(
      {
        key: parentNode.key,
        kind: parentNode.kind,
        cx: parentNode.cx,
        cy: parentNode.cy,
        w: parentNode.w,
        h: parentNode.h
      },
      topoBoard.value.nodes
        .filter((node) => node.key !== `branch:${id}`)
        .map((node) => ({
          key: node.key,
          x: node.x,
          y: node.y,
          w: node.w,
          h: node.h
        })),
      BRANCH_SIZE
    )
    layoutPositions.value = { ...layoutPositions.value, [`branch:${id}`]: point }
    void persistLayout()
  }
  selectedEdgeId.value = ''
  selectedPinKey.value = ''
  clearTraceUnlessLocked()
  editStructure.value = true
  void nextTick(() => {
    locateTreeNode(id)
    const boardNode = topoBoard.value.nodes.find(
      (item) => item.treeNodeId === id || (item.kind === 'branch' && item.id === id)
    )
    if (boardNode) {
      selectNodeByKey(boardNode.key, true)
    } else {
      selectedNodeKeys.value = []
      selection.value = null
    }
  })
}

function addChildNode(nodeKind: string): void {
  if (!editingStructure.value) return
  const parentId = selectedTreeNode.value?.id ?? null
  if (!parentId) return
  addNode(nodeKind)
}

async function deleteSelectedNode(): Promise<void> {
  const treeNode = selectedTreeNode.value
  if (!editingStructure.value || !treeNode) return
  if (treeNode.kind === '接插件') {
    toastError('接插件节点由线束清单统一维护：要删除它请在「线束清单」里删对应接插件', '删除节点')
    return
  }
  const name = treeNode.name || treeNode.id
  const ok = await confirmAction(
    `删除节点「${name}」？\n下级会挂到它的上级，段长相加；撤销可以恢复。`,
    { title: '删除节点', danger: true, preformatted: true, confirmText: '删除' }
  )
  if (!ok) return
  remove(treeNode.id)
  clearSelection()
}

async function deleteSplice(spliceId: string): Promise<void> {
  if (!editingStructure.value || !props.harnessId || !spliceId || saving.value) return
  const row = spliceRows.value.find((item) => item.id === spliceId)
  if (!row) return
  const name = row.name || row.id
  const attached = wireRows.value.filter(
    (wire) => wire.fromNode === spliceId || wire.toNode === spliceId
  ).length
  const message =
    attached > 0
      ? `删除并接点「${name}」？\n它上面还接着 ${attached} 根线，保存时会拦住：要先把这些线的端点改到别处。`
      : `删除并接点「${name}」？`
  const ok = await confirmAction(message, {
    title: '删除并接点',
    danger: true,
    preformatted: true,
    confirmText: '删除'
  })
  if (!ok) return
  saving.value = true
  try {
    const doc = await saveHarnessSplices(
      props.harnessId,
      spliceRows.value.filter((item) => item.id !== spliceId)
    )
    spliceRows.value = doc.splices
    wireRows.value = doc.wires
    let layoutChanged = false
    if (spliceId in spliceAnchors.value) {
      const nextAnchors = { ...spliceAnchors.value }
      delete nextAnchors[spliceId]
      spliceAnchors.value = nextAnchors
      layoutChanged = true
    }
    const positionKey = `splice:${spliceId}`
    if (positionKey in layoutPositions.value || spliceId in layoutPositions.value) {
      const nextPositions = { ...layoutPositions.value }
      delete nextPositions[positionKey]
      delete nextPositions[spliceId]
      layoutPositions.value = nextPositions
      layoutChanged = true
    }
    if (layoutChanged) await persistLayout()
    clearSelection()
    toastOk(`已删除并接点「${name}」`)
  } catch (err) {
    toastError(err, '删除并接点')
  } finally {
    saving.value = false
  }
}

async function deleteSelectedEdge(): Promise<void> {
  const seg = selectedTreeSegment.value
  if (!editingStructure.value || !seg) return
  const ok = await confirmAction('断开这条分支段？终点节点会保留并变成新的起点，撤销可以恢复。', {
    title: '断开分支段',
    danger: true,
    confirmText: '断开'
  })
  if (!ok) return
  unparent(seg.to)
  clearSelection()
}

function splitSelectedEdge(): void {
  const seg = selectedTreeSegment.value
  if (!editingStructure.value || !seg) return
  const at = Math.max(1, Math.round((seg.lengthMm ?? 300) / 2))
  const issue = split(seg.id, at)
  if (issue) {
    toastError(issue, '插入分支点')
    return
  }
  const newId = picked.value?.kind === 'node' ? picked.value.id : ''
  if (newId) {
    void nextTick(() => locateTreeNode(newId))
  }
  selectedEdgeId.value = ''
}

function onParentChange(nodeId: string, event: Event): void {
  if (!nodePropsEditable.value) return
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
  if (!treeNode || !nodePropsEditable.value) return
  patchNode(treeNode.id, { [field]: value })
}

function updateNodeKind(value: string): void {
  const treeNode = selectedTreeNode.value
  if (!treeNode || !nodePropsEditable.value) return
  if (treeNode.kind === '接插件') {
    toastError('接插件节点由线束清单统一维护，不能在走向里改类型', '改类型')
    return
  }
  if (value === '接插件') {
    toastError('接插件节点由线束清单统一生成，不能在走向里新建', '改类型')
    return
  }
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
  if (!seg || !editingStructure.value) return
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
  if (!seg || !editingStructure.value) return
  patchSegment(seg.id, seg.lengthMm ?? null, (event.target as HTMLSelectElement).value, seg.dir ?? '')
}

function onEdgeDirChange(event: Event): void {
  const seg = selectedTreeSegment.value
  if (!seg || !editingStructure.value) return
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

/** 按接插件铺一版走向：写完直接刷新共享草稿。 */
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
    toastOk('已按接插件铺好走向：拖节点挂到目标节点下＝改上级，点分支段填段长')
    await nextTick()
    measureAndFit()
  } catch (err) {
    toastError(err, '铺走向')
  } finally {
    saving.value = false
  }
}

// ───────────────────────────── 图纸属性 / 独立窗口 / 全屏 / 导出 ─────────────────────────────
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
  if (props.standalone || props.allowMultiWindow === false) return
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
  app.setBoardFullscreen(full.value)
  await nextTick()
  measureAndFit()
}

async function exportFile(kindOut: 'svg' | 'png'): Promise<void> {
  exporting.value = true
  contextMenu.value = null
  await nextTick()
  try {
    if (topoBoard.value.houses.length === 0) {
      throw new Error('当前范围没有可导出的接插件')
    }
    const svg = sceneSvgRef.value
    const width = Math.max(1, bounds.value.width)
    const height = Math.max(1, bounds.value.height)
    if (!svg) throw new Error('线束图还没渲染完成')
    let name = drawingMeta.value.name || props.title || '线束图'
    if (kind.value === 'branch' && branchId.value) name = `线束图-分支-${branchId.value}`
    else if (kind.value === 'feature' && featureValue.value) name = `线束图-功能-${featureValue.value}`
    if (kindOut === 'svg') await exportSchematicSvg(schematicSvgMarkup(svg, width, height), name)
    else await exportSchematicPng(schematicSvgMarkup(svg, width, height), name, width, height)
  } catch (err) {
    toastError(err, '导出线束图')
  } finally {
    exporting.value = false
    await nextTick()
    measureAndFit()
  }
}

// ───────────────────────────── 键盘 ─────────────────────────────
function isEditableTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (!el) return false
  const tag = String(el.tagName ?? '').toLowerCase()
  return tag === 'input' || tag === 'textarea' || tag === 'select' || el.isContentEditable === true
}

function onKeyDown(event: KeyboardEvent): void {
  if (exporting.value || isEditableTarget(event.target)) return
  const key = String(event.key ?? '').toLowerCase()
  if (key === 'escape') {
    if (connectMode.value) {
      connectMode.value = false
      connectSourceKey.value = ''
      clearSelection()
      contextMenu.value = null
      return
    }
    if (reparentState) {
      cancelReparentDrag()
      return
    }
    if (moveState) {
      cancelNodeMove()
      return
    }
    if (displayLocked.value) {
      // 锁定显示时先 Esc 解锁（保持当前追踪），再按一次 Esc / 点空白才取消追踪。
      displayLocked.value = false
      clearSelection(false)
      contextMenu.value = null
      return
    }
    clearSelection()
    contextMenu.value = null
    return
  }
  if (key === '0') {
    event.preventDefault()
    measureAndFit()
    return
  }
  if ((event.ctrlKey || event.metaKey) && key === 'a') {
    event.preventDefault()
    selectAll()
    return
  }
  if (!editStructure.value) return
  if ((event.ctrlKey || event.metaKey) && (key === 'z' || key === 'y')) {
    if (props.readonly) return
    event.preventDefault()
    if (key === 'y' || event.shiftKey) redo()
    else undo()
    cancelReparentDrag()
    clearSelection()
    return
  }
  if (key === 'delete' || key === 'backspace') {
    if (props.readonly) return
    if (selectedTreeNode.value) {
      event.preventDefault()
      void deleteSelectedNode()
    } else if (selectedTreeSegment.value) {
      event.preventDefault()
      void deleteSelectedEdge()
    }
  }
}
</script>

<template>
  <div class="board-workbench hb-workbench" :class="{ 'hb-full': full }">
    <HarnessBoardToolbar
      :title="title || drawingSource.name || '线束图'"
      :summary-text="summaryText"
      :selected-wire-id="selectedWireId"
      :display-locked="displayLocked"
      :edit-structure="editStructure"
      :connect-mode="connectMode"
      :readonly="Boolean(readonly)"
      :dirty="dirty"
      :saving="saving"
      :kind="kind"
      :branch-id="branchId"
      :branch-options="branchOptions"
      :feature-value="featureValue"
      :feature-options="featureOptions"
      :zoom-box="viewportBox"
      :exporting="exporting"
      :standalone="Boolean(standalone)"
      :allow-multi-window="allowMultiWindow"
      :full="full"
      v-model:wireMode="wireMode"
      v-model:showPinLabels="showPinLabels"
      v-model:linkStyle="linkStyle"
      v-model:viewMode="viewMode"
      v-model:onlyPath="onlyPath"
      v-model:marqueeMode="marqueeMode"
      v-model:showRulers="showRulers"
      v-model:showGrid="showGrid"
      v-model:showMinimap="showMinimap"
      @toggle-display-lock="toggleDisplayLock"
      @cancel-wire-trace="cancelWireTrace"
      @toggle-edit-structure="toggleEditStructure"
      @toggle-connect="toggleConnectMode"
      @save-tree="saveTree"
      @kind-change="onKindSelect"
      @pick-branch="pickBranch"
      @feature-change="pickFeature"
      @only-path-change="onOnlyPathChange"
      @zoom-out="zoomBy(1 / 1.15)"
      @zoom-in="zoomBy(1.15)"
      @fit="measureAndFit"
      @open-meta="metaOpen = true"
      @export-svg="exportFile('svg')"
      @export-png="exportFile('png')"
      @open-window="openInWindow"
      @toggle-full="toggleFull"
    />
    <!-- 结构编辑功能收进节点 / 画板右键菜单；这里只保留连线模式的状态条 -->
    <div v-if="connectMode" class="hb-editbar hb-connectbar">
      <span class="hb-edit-tag">连线模式</span>
      <span class="hb-edit-tag hb-connect-tag">
        {{ connectSourceKey ? `起点：${connectSourceLabel} → 点目标上级` : '请点要移动的节点' }}
      </span>
      <span class="hb-edit-hint">
        {{ connectSourceKey ? '再点一个目标上级节点完成连线；点起点或空白取消' : '先点要移动的节点，再点它的新上级（接插件 / 分支点）' }} · Esc 退出
      </span>
    </div>

    <div class="board-body" :class="{ 'left-collapsed': leftHidden, 'is-left-drawer-open': android && !leftHidden && !full }">
      <div
        v-if="android && !leftHidden && !full && !leftPinned"
        class="hb-drawer-backdrop"
        @click="closeLeftDrawer()"
      ></div>
      <aside v-show="!leftHidden" class="hb-side hb-left">
        <div class="hb-side-head">
          <strong>结构 / 搜索</strong>
          <span class="hb-side-head-actions">
            <DrawerPinButton
              v-if="android"
              :pinned="leftPinned"
              @toggle="leftPinned = !leftPinned"
            />
            <span class="hb-count">{{ connectors.length }} 台 · {{ segments.length }} 段</span>
            <button type="button" class="hb-left-collapse" :title="android ? '关闭左侧结构栏' : '收起左侧结构栏'" :aria-label="android ? '关闭左侧结构栏' : '收起左侧结构栏'" @click="closeLeftDrawer(true)">
              <HigIcon v-if="android" name="close" :size="18" />
              <template v-else>收起</template>
            </button>
          </span>
        </div>
        <div class="hb-search">
          <input
            v-model="searchQuery"
            type="search"
            :placeholder="viewMode === 'bundle' ? '搜索接插件 / 分支点 / 并接点 / 分支段…' : '搜索接插件 / 分支点 / 并接点 / 分支段 / 导线…'"
          />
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
              :class="{ active: topoSelectedHouseId === item.id }"
              @click="focusConnector(item.id)"
            >
              <span class="hb-row-main">{{ item.code || '（未编号）' }} · {{ item.name }}</span>
              <span class="hb-row-sub">{{ item.model || '未填型号' }}</span>
            </button>
            <p v-if="connectors.length === 0" class="hb-empty">这条线束还没有接插件。</p>
          </div>
        </div>

        <div class="hb-section">
          <div class="hb-section-title">分支点 <em>{{ branchPointList.length }}</em></div>
          <div class="hb-list">
            <button
              v-for="item in branchPointList"
              :key="item.id"
              type="button"
              class="hb-row"
              :class="{ active: topoSelectedBranch?.id === item.id }"
              @click="focusBranchPoint(item.id)"
            >
              <span class="hb-row-main">{{ item.name || item.id }}</span>
              <span class="hb-row-sub">分 {{ item.own }} · 过 {{ item.along }} · 上 {{ item.pass }} 根</span>
            </button>
            <p v-if="branchPointList.length === 0" class="hb-empty">这条线束还没有分支点。</p>
          </div>
        </div>

        <div class="hb-section">
          <div class="hb-section-title">并接点 <em>{{ splicePointList.length }}</em></div>
          <div class="hb-list">
            <button
              v-for="item in splicePointList"
              :key="item.id"
              type="button"
              class="hb-row"
              :class="{ active: topoSelectedSplice?.id === item.id }"
              @click="focusSplicePoint(item.id)"
            >
              <span class="hb-row-main">{{ item.name || item.id }}</span>
              <span class="hb-row-sub">
                {{ item.at || '并接点' }} · 进 {{ item.incoming }} / 出 {{ item.outgoing }}
              </span>
            </button>
            <p v-if="splicePointList.length === 0" class="hb-empty">这条线束还没有并接点。</p>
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
              :class="{ active: topoPick?.kind === 'edge' && topoPick.id === item.id }"
              @click="focusEdge(item.id)"
            >
              <span class="hb-row-main">{{ item.label }}</span>
            </button>
            <p v-if="branchOptions.length === 0" class="hb-empty">还没有走向段，点「结构编辑 → 按接插件铺一版」。</p>
          </div>
        </div>

        <div v-if="allIssues.length > 0" class="hb-section">
          <div class="hb-section-title hb-warn">走向问题 <em>{{ allIssues.length }}</em></div>
          <div class="hb-list">
            <div v-for="(issue, idx) in allIssues" :key="idx" class="hb-row hb-issue-row">{{ issue }}</div>
          </div>
        </div>

        <div v-if="viewMode === 'schematic'" class="hb-section">
          <div class="hb-section-title">导线走线 <em>{{ wireRows.length }}</em></div>
          <div class="hb-list hb-wire-list">
            <button
              v-for="wire in wireRows"
              :key="wire.id"
              type="button"
              class="hb-row hb-wire-row"
              :class="{ active: selectedWireId === wire.id }"
              @click="traceWireId(wire.id)"
            >
              <span class="hb-wire-dot" :style="{ background: wireColor(wire) }" />
              <span class="hb-row-main">{{ wire.no || '（缺线号）' }}</span>
              <span class="hb-row-sub">{{ wire.color || '—' }}</span>
            </button>
            <p v-if="wireRows.length === 0" class="hb-empty">这条线束还没有导线。</p>
          </div>
        </div>
      </aside>

      <section
        ref="stageRef"
        class="hb-stage"
        :class="{ 'is-edit': editStructure, panning }"
        @pointerdown="onStagePointerDown"
        @wheel.prevent="onWheel"
        @contextmenu="onStageContextMenu($event)"
      >
        <button
          v-if="leftHidden && !full && !exporting && !android"
          type="button"
          class="hb-side-restore hb-left-restore"
          title="展开左侧结构栏"
          @pointerdown.stop
          @click.stop="leftHidden = false"
        >
          <span class="hb-restore-grip" aria-hidden="true">⋮⋮</span>
          结构栏
        </button>
        <template v-if="!exporting">
          <div v-if="loading" class="hb-mask">正在读线束…</div>
          <div
            v-else-if="topoBoard.houses.length === 0"
            class="hb-mask hb-mask-card"
          >
            <strong>这张线束图还没有可画的节点</strong>
            <span>{{ kind === 'branch' || kind === 'feature' ? '这个范围里没有可画的接插件' : '先按接插件铺一版走向，再拖节点 / 填段长' }}</span>
            <button
              v-if="!readonly && kind === 'all'"
              type="button"
              class="tb-btn primary"
              :disabled="saving"
              @click="seedRoute"
            >
              按接插件铺一版
            </button>
            <button
              v-if="!readonly && kind === 'all'"
              type="button"
              class="tb-btn"
              @click="addNode('分支点')"
            >
              手动加分支点
            </button>
          </div>
        </template>

        <!-- 统一 SVG 画板舞台：原理图式线束图（新画板引擎，唯一主视图） -->
        <svg
          v-if="exporting || (!loading && topoBoard.houses.length > 0)"
          ref="sceneSvgRef"
          class="board-svg hb-scene-svg view-schematic-harness"
          :viewBox="sceneViewBox"
          preserveAspectRatio="xMidYMid meet"
          data-view="schematic-harness"
        >
          <defs>
            <pattern id="hb-board-grid" width="20" height="20" patternUnits="userSpaceOnUse">
              <path d="M 20 0 L 0 0 0 20" fill="none" :stroke="palette.border" stroke-width="0.7" opacity="0.55" />
            </pattern>
          </defs>
          <rect
            :width="exporting ? bounds.width : Math.max(1, stageSize.w)"
            :height="exporting ? bounds.height : Math.max(1, stageSize.h)"
            :fill="palette.canvas"
            @click="clearSelectionOnBlank()"
          />
          <g ref="hbViewportEl" class="hb-viewport">
            <!-- 图纸纸面 -->
            <rect
              x="0"
              y="0"
              :width="bounds.width"
              :height="bounds.height"
              rx="2"
              :fill="palette.paper"
              :stroke="palette.borderStrong"
              stroke-width="1.2"
              pointer-events="none"
            />
            <!-- 网格底纹：只在工作界面显示，导出不画 -->
            <rect
              v-if="!exporting && showGrid"
              class="hb-paper-grid"
              x="0"
              y="0"
              :width="bounds.width"
              :height="bounds.height"
              fill="url(#hb-board-grid)"
              pointer-events="none"
            />
            <g class="hb-scene-title" pointer-events="none">
              <text x="20" y="25" :fill="palette.text" font-size="14" font-weight="700">
                {{ drawingSource.code || '线束图' }} · {{ drawingSource.name || title || '线束图' }}
              </text>
              <text x="20" y="42" :fill="palette.muted" font-size="10">
                {{ drawingMeta.kind }} · {{ drawingMeta.sheetSize }} · {{ drawingMeta.scale }} · 单位 {{ drawingMeta.unit }} · {{ harnessViewLabel(viewMode) }}
              </text>
            </g>

            <g class="hb-scene-titleblock" pointer-events="none">
              <rect
                :x="Math.max(16, bounds.width - 250)"
                :y="Math.max(16, bounds.height - 54)"
                width="234"
                height="38"
                rx="5"
                :fill="palette.panel"
                :stroke="palette.border"
                stroke-width="0.9"
              />
              <text
                :x="Math.max(16, bounds.width - 250) + 10"
                :y="Math.max(16, bounds.height - 54) + 16"
                :fill="palette.text"
                font-size="10.5"
                font-weight="700"
              >
                {{ drawingMeta.number || drawingMeta.code || '—' }}
              </text>
              <text
                :x="Math.max(16, bounds.width - 250) + 10"
                :y="Math.max(16, bounds.height - 54) + 30"
                :fill="palette.muted"
                font-size="9"
              >
                {{ drawingMeta.title || drawingMeta.name }} · {{ drawingMeta.version || '—' }} · {{ drawingMeta.date || '' }}
              </text>
            </g>

            <!-- 原理图式线束图（新画板 SVG 图层）：全孔位接插件 + 整束端子线 / 单线追踪 + 可拖动节点 -->
            <g class="hb-diagram-wrap" :transform="`translate(${-topoFrame.x1} ${-topoFrame.y1})`">
              <HarnessSchematicLayer
                :board="topoBoard"
                :frame="topoFrame"
                :dark="dark && !exporting"
                :selected-node-key="exporting ? '' : selectedNodeKey"
                :selected-keys="exporting ? [] : selectedNodeKeys"
                :selected-edge-id="exporting ? '' : selectedEdgeId"
                :selected-pin-key="exporting ? '' : selectedPinKey"
                :selected-wire-id="exporting ? '' : selectedWireId"
                :wire-mode="wireMode"
                :view-mode="viewMode"
                :show-pin-labels="exporting ? true : showPinLabels"
                :edit-structure="editStructure && !readonly && !exporting"
                :connect-mode="connectMode && editStructure && !readonly && !exporting"
                :connect-source-key="exporting ? '' : connectSourceKey"
                :connect-target-keys="exporting ? [] : connectTargetKeys"
                :reparent-target-key="reparentTargetKey"
                :drag-ghost="diagramGhost"
                :flagged="[...topoFlagged]"
                @pick-node="onLayerPickNode"
                @pick-pin="onLayerPin"
                @pick-edge="onLayerEdge"
                @pick-wire="onLayerWire"
                @node-pointerdown="onLayerNodePointerDown"
                @node-dblclick="onLayerNodeDblClick"
                @context-node="onLayerContextNode"
                @context-edge="onLayerContextEdge"
                @context-wire="onLayerContextWire"
              />
              <!-- 拖动时的对齐参考线（与原理图画板一致） -->
              <g v-if="!exporting && (guides.x.length || guides.y.length)" class="snap-guides" pointer-events="none">
                <line
                  v-for="(x, i) in guides.x"
                  :key="'hb-guide-x-' + i"
                  :x1="x"
                  :y1="topoFrame.y1 - 40"
                  :x2="x"
                  :y2="topoFrame.y2 + 40"
                  :stroke="palette.accent"
                  stroke-width="1"
                  stroke-dasharray="5 4"
                  opacity="0.9"
                />
                <line
                  v-for="(y, i) in guides.y"
                  :key="'hb-guide-y-' + i"
                  :x1="topoFrame.x1 - 40"
                  :y1="y"
                  :x2="topoFrame.x2 + 40"
                  :y2="y"
                  :stroke="palette.accent"
                  stroke-width="1"
                  stroke-dasharray="5 4"
                  opacity="0.9"
                />
              </g>
            </g>
          </g>
        </svg>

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
            :viewport-box="viewportBox"
            :palette="palette"
          />
        </svg>

        <div ref="marqueeBoxRef" class="marquee-box" aria-hidden="true" :style="{ color: palette.accent }"></div>

        <SchematicBoardMinimap
          v-if="!exporting && showMinimap && topoBoard.houses.length > 0"
          :nodes="topoMinimapNodes"
          :positions="topoMinimapPositions"
          :bounds="topoBounds"
          :viewport-box="viewportBox"
          :stage-size="stageSize"
          :palette="palette"
          :selected-keys="topoMinimapSelected"
          @center="centerOnPoint"
        />

        <!-- 安卓框选：从「更多」点框选后，画板上常驻取消按钮；取消即退出框选并隐藏按钮 -->
        <button
          v-if="android && marqueeMode && !exporting"
          type="button"
          class="hb-marquee-cancel"
          title="退出框选模式"
          @pointerdown.stop
          @click.stop="cancelMarqueeMode"
        >
          <HigIcon name="close" :size="16" />
          <span>取消框选</span>
        </button>

        <div class="stage-hint">
          <template v-if="android">
            <span v-if="viewMode === 'bundle'">束线图 · 点接插件看详情 / 出线口</span>
            <span v-else>原理图式线束图 · 点导线看单线走向</span>
            <span v-if="displayLocked" class="dirty-dot">显示已锁定：移动节点不改变当前单线显示</span>
            <span v-if="editStructure">长按节点 / 空白处打开结构操作菜单</span>
            <span v-else>长按节点打开菜单 · 结构编辑后可改上级 / 删并接点</span>
            <span>拖空白平移 · 双指缩放</span>
            <span v-if="dirty" class="dirty-dot">结构有改动，记得保存结构</span>
          </template>
          <template v-else>
            <span v-if="viewMode === 'bundle'">束线图 · 接插件简图与束线主干 / 分支，点接插件看详情 / 出线口</span>
            <span v-else>原理图式线束图 · 默认整束端子线，点导线看单线走向</span>
            <span v-if="displayLocked" class="dirty-dot">显示已锁定：移动节点不改变当前单线显示（Esc 解锁）</span>
            <template v-if="editStructure">
              <span>拖节点到另一节点上＝改上级 / 改并接锚点</span>
              <span>右键节点 / 空白处打开结构操作菜单</span>
              <span>拖空白平移 · 滚轮缩放</span>
              <span>空白 / Esc / 再点同线取消追踪</span>
            </template>
            <template v-else>
              <span>拖节点自由排版 · 连线自动重排</span>
              <span>拖空白平移 · 滚轮缩放</span>
              <span>右键节点居中 / 恢复位置 · 进入结构编辑后可改上级</span>
            </template>
            <span v-if="dirty" class="dirty-dot">结构有改动，记得保存结构</span>
          </template>
        </div>
      </section>

      <Teleport v-if="android && !full && !exporting" to="#drawing-topbar-actions">
        <button
          type="button"
          class="tp-btn"
          :class="{ on: !leftHidden }"
          title="打开或关闭结构 / 搜索栏"
          :aria-pressed="!leftHidden"
          @pointerdown.stop
          @click.stop="toggleLeftDrawer"
        >
          <HigIcon name="network" :size="19" />
          <span>结构</span>
        </button>
        <button
          type="button"
          class="tp-btn"
          :class="{ on: !inspectorHidden }"
          title="打开或关闭属性检查器"
          :aria-pressed="!inspectorHidden"
          @pointerdown.stop
          @click.stop="toggleInspectorDrawer"
        >
          <HigIcon name="info" :size="19" />
          <span>属性</span>
        </button>
      </Teleport>

      <div ref="inspectorHostRef" class="hb-inspector-host" :class="{ 'is-android-open': android && !inspectorHidden }">
        <div
          v-if="android && !inspectorHidden && !inspectorPinned"
          class="hb-drawer-backdrop hb-inspector-backdrop"
          @click="closeInspectorDrawer()"
        ></div>
        <aside
          v-show="!inspectorHidden"
          ref="inspectorPanelRef"
          class="hb-side hb-right hb-inspector-panel"
          :class="{ dragging: inspectorDragging, resizing: inspectorResizing, 'is-android-drawer': android }"
          :style="android ? undefined : inspectorPanelStyle"
        >
          <div
            v-if="!android"
            class="hb-inspector-resize hb-inspector-resize-left"
            title="左右拖动调整检查器宽度"
            @pointerdown="startInspectorResize($event, 'left')"
          ></div>
          <div class="hb-side-head" :title="android ? '属性' : '按住标题栏拖动检查器'" @pointerdown="!android && startInspectorDrag($event)">
            <strong>{{ android ? '属性' : '检查器' }}</strong>
            <div class="hb-side-head-actions">
              <DrawerPinButton
                v-if="android"
                :pinned="inspectorPinned"
                @toggle="inspectorPinned = !inspectorPinned"
              />
              <span v-if="dirty" class="hb-dirty">未保存</span>
              <button
                type="button"
                class="hb-hide-btn"
                :title="android ? '关闭属性面板' : '隐藏检查器'"
                :aria-label="android ? '关闭属性面板' : '隐藏检查器'"
                @click="closeInspectorDrawer(true)"
              >
                <HigIcon v-if="android" name="close" :size="18" />
                <template v-else>隐藏</template>
              </button>
            </div>
          </div>
<div class="hb-inspector">
          <template v-if="topoSelectedHouse">
            <div class="hb-card">
              <div class="hb-card-kicker">接插件护套</div>
              <div class="hb-card-title">{{ topoSelectedHouse.code }} · {{ topoSelectedHouse.name }}</div>
              <div class="hb-card-sub">{{ topoSelectedHouse.model || '未填型号' }} · {{ topoSelectedHouse.pins.length }} 孔</div>
            </div>
            <div class="hb-form">
              <div class="hb-kv"><span>孔位</span><b>{{ topoSelectedHouse.pins.length }}</b></div>
              <div class="hb-kv"><span>公母</span><b>{{ topoSelectedHouse.gender === 'male' ? '插头' : topoSelectedHouse.gender === 'female' ? '插座' : '—' }}</b></div>
              <div class="hb-kv"><span>位置</span><b class="mono">{{ Math.round(topoSelectedHouse.cx) }}, {{ Math.round(topoSelectedHouse.cy) }}</b></div>
              <div class="hb-kv">
                <span>出线方向</span>
                <b>
                  <AppSelect
                    class="hb-exit-select"
                    :value="exitOverrides[topoSelectedHouse.key] ?? 'auto'"
                    :disabled="!editingStructure"
                    :title="editingStructure ? '改接插件出线方向' : '进入结构编辑后可修改'"
                    @change="setHouseExit(topoSelectedHouse.key, ($event.target as HTMLSelectElement).value)"
                  >
                    <option value="auto">自动（{{ exitDirectionLabel(topoSelectedHouse.exitSide) }}）</option>
                    <option value="left">向左</option>
                    <option value="right">向右</option>
                    <option value="up">向上</option>
                    <option value="down">向下</option>
                  </AppSelect>
                </b>
              </div>
            </div>
            <BundlePortEditor
              :ports="selectedHouseBundlePorts"
              :targets="bundlePortTargets"
              :readonly="!editingStructure"
              @update="updateBundlePort"
              @add="addBundlePort"
              @remove="removeBundlePort"
            />
            <div v-if="selectedHousePinRows.length > 0" class="hb-pin-block">
              <div class="hb-pin-title">孔位表 <em>{{ selectedHousePinRows.length }}</em></div>
              <div class="hb-pin-table-wrap">
                <table class="hb-pin-table">
                  <thead>
                    <tr>
                      <th>孔</th>
                      <th>线号</th>
                      <th>端子代号</th>
                      <th>线色 / 线径</th>
                      <th>去向</th>
                    </tr>
                  </thead>
                  <tbody>
                    <tr v-for="row in selectedHousePinRows" :key="row.no">
                      <td class="mono">{{ row.no || '—' }}</td>
                      <td class="mono">{{ row.wireNo || '—' }}</td>
                      <td :title="row.signal">{{ row.signal || '—' }}</td>
                      <td>
                        <template v-if="row.wireNo">
                          <span
                            class="hb-pin-color"
                            :style="{ background: wireColor({ color: row.color, color2: row.color2 } as WireRow) }"
                          />
                          {{ row.color || '—' }}
                          <template v-if="row.wire !== null"> {{ (row.wire / 100).toFixed(2) }} mm²</template>
                        </template>
                        <template v-else>—</template>
                      </td>
                      <td :title="row.depart">{{ row.depart || '—' }}</td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </div>
            <p v-else class="hb-note">这台接插件还没有孔位表。</p>
          </template>

          <template v-else-if="topoSelectedBranch">
            <div class="hb-card">
              <div class="hb-card-kicker">分支点</div>
              <div class="hb-card-title">{{ topoSelectedBranch.short }} · {{ topoSelectedBranch.name }}</div>
              <div class="hb-card-sub">
                分 {{ topoSelectedBranch.own }} · 过 {{ topoSelectedBranch.along }} · 上 {{ topoSelectedBranch.pass }} 根
              </div>
            </div>
          </template>

          <template v-else-if="topoSelectedSplice">
            <div class="hb-card">
              <div class="hb-card-kicker">并接点</div>
              <div class="hb-card-title">{{ topoSelectedSplice.name }}</div>
              <div class="hb-card-sub">
                进 {{ topoSelectedSplice.incoming }} 根 · 出 {{ topoSelectedSplice.outgoing }} 根 · 位于 {{ topoSelectedSplice.at }}
              </div>
            </div>
            <div v-if="editingStructure" class="hb-actions">
              <button
                type="button"
                class="tb-btn hb-danger"
                :disabled="saving"
                @click="deleteSplice(topoSelectedSplice.id)"
              >
                删除并接点
              </button>
            </div>
            <p class="hb-note">拖动可移动并接点位置；{{ editingStructure ? '右键可改并接锚点或删除并接点，' : '' }}改锚点后从新锚点沿束中心线重排。进入「结构编辑」后可删除并接点；其余信息在「节点」模块的并接点页维护。</p>
          </template>

          <template v-else-if="topoSelectedGround">
            <div class="hb-card">
              <div class="hb-card-kicker">搭铁点</div>
              <div class="hb-card-title">{{ topoSelectedGround.code || topoSelectedGround.ref }}</div>
              <div class="hb-card-sub">
                {{ topoSelectedGround.name || '搭铁' }} · {{ topoSelectedGround.place || '未填位置' }}
              </div>
            </div>
            <div class="hb-form">
              <div class="hb-kv"><span>编号</span><b class="mono">{{ topoSelectedGround.code || topoSelectedGround.ref }}</b></div>
              <div class="hb-kv"><span>搭铁方式</span><b>{{ topoSelectedGround.kind || '—' }}</b></div>
              <div class="hb-kv"><span>位置</span><b class="mono">{{ Math.round(topoSelectedGround.x + topoSelectedGround.w / 2) }}, {{ Math.round(topoSelectedGround.y + topoSelectedGround.h / 2) }}</b></div>
            </div>
            <p class="hb-note">拖动可移动搭铁符号位置并保存；搭铁点信息在配电页维护。</p>
          </template>

          <template v-else-if="topoSelectedFloat">
            <div class="hb-card">
              <div class="hb-card-kicker">悬空 / 未接端</div>
              <div class="hb-card-title">{{ topoSelectedFloat.label }}</div>
              <div class="hb-card-sub">线端未接终端，保留悬空端点</div>
            </div>
            <div class="hb-form">
              <div class="hb-kv"><span>线号</span><b class="mono">{{ topoSelectedFloat.label }}</b></div>
              <div class="hb-kv"><span>端侧</span><b>{{ topoSelectedFloat.side === 'from' ? '起点端' : '终点端' }}</b></div>
              <div class="hb-kv"><span>位置</span><b class="mono">{{ Math.round(topoSelectedFloat.x + topoSelectedFloat.w / 2) }}, {{ Math.round(topoSelectedFloat.y + topoSelectedFloat.h / 2) }}</b></div>
            </div>
            <p class="hb-note">拖动可移动悬空端点位置并保存；端点关系在「导线」模块的物理导线页维护。</p>
          </template>

          <template v-else-if="topoSelectedRun">
            <div class="hb-card">
              <div class="hb-card-kicker">主干分支段</div>
              <div class="hb-card-title">{{ topoSelectedRun.id }}</div>
              <div class="hb-card-sub">
                {{ topoSelectedRun.wires }} 根 ·
                {{ topoSelectedRun.lenMm !== null ? `${topoSelectedRun.lenMm} mm` : '长度未填' }}
                <template v-if="topoSelectedRun.diaMm !== null"> · Ø{{ topoSelectedRun.diaMm }} mm</template>
              </div>
            </div>
            <div class="hb-form">
              <div class="hb-kv"><span>根数</span><b>{{ topoSelectedRun.wires }}</b></div>
              <div class="hb-kv"><span>段长</span><b>{{ topoSelectedRun.lenMm !== null ? `${topoSelectedRun.lenMm} mm` : '未填' }}</b></div>
              <div class="hb-kv"><span>线径</span><b>{{ topoSelectedRun.diaMm !== null ? `Ø${topoSelectedRun.diaMm} mm` : '未填' }}</b></div>
            </div>
            <div v-if="selectedTreeSegmentEndpoints" class="hb-form">
              <div class="hb-kv">
                <span>起点</span>
                <b :title="`${selectedTreeSegmentEndpoints.from.type} · ${selectedTreeSegmentEndpoints.from.name}`">
                  {{ selectedTreeSegmentEndpoints.from.type }} · {{ selectedTreeSegmentEndpoints.from.name }}
                </b>
              </div>
              <div class="hb-kv">
                <span>终点</span>
                <b :title="`${selectedTreeSegmentEndpoints.to.type} · ${selectedTreeSegmentEndpoints.to.name}`">
                  {{ selectedTreeSegmentEndpoints.to.type }} · {{ selectedTreeSegmentEndpoints.to.name }}
                </b>
              </div>
            </div>
            <template v-if="selectedTreeSegment">
              <div class="hb-form">
                <label class="hb-field">
                  <span>段长（mm）</span>
                  <input
                    type="number"
                    min="0"
                    :value="selectedTreeSegment.lengthMm ?? ''"
                    :disabled="!editingStructure"
                    placeholder="未填"
                    @change="onEdgeLengthChange"
                  />
                </label>
                <label class="hb-field">
                  <span>长度来源</span>
                  <AppSelect :value="selectedTreeSegment.lengthSrc || ''" :disabled="!editingStructure" @change="onEdgeSrcChange">
                    <option value="">未填</option>
                    <option value="图纸">图纸</option>
                    <option value="实测">实测</option>
                    <option value="估算">估算</option>
                  </AppSelect>
                </label>
                <label class="hb-field">
                  <span>走向方向</span>
                  <AppSelect :value="selectedTreeSegment.dir ?? ''" :disabled="!editingStructure" @change="onEdgeDirChange">
                    <option value="">自动</option>
                    <option value="上">上</option>
                    <option value="下">下</option>
                    <option value="右">右</option>
                  </AppSelect>
                </label>
              </div>
              <div v-if="editingStructure" class="hb-actions">
                <button
                  type="button"
                  class="tb-btn"
                  :disabled="selectedTreeSegment.lengthMm === null"
                  title="按段长的一半插入分支点"
                  @click="splitSelectedEdge"
                >
                  段中插分支点
                </button>
                <button type="button" class="tb-btn hb-danger" @click="deleteSelectedEdge">断开此段</button>
              </div>
              <p v-else-if="!readonly" class="hb-note">查看模式：段长、长度来源与走向方向只读，进入「结构编辑」后可修改。</p>
            </template>
          </template>

          <template v-else-if="selectedTreeNode">
            <div class="hb-card">
              <div class="hb-card-kicker">{{ selectedNode ? nodeKindLabel(selectedNode) : '走向节点' }}</div>
              <div class="hb-card-title">{{ selectedTreeNode.name || selectedTreeNode.id }}</div>
              <div class="hb-card-sub">{{ selectedTreeNode.kind }} · {{ selectedTreeNode.id }}</div>
            </div>
          </template>

          <template v-else>
            <div class="hb-card">
              <div class="hb-card-kicker">未选中</div>
              <div class="hb-card-title">{{ viewMode === 'bundle' ? '点接插件看连接器与出线口' : '点接插件看全孔位，点导线看单线走向' }}</div>
              <div class="hb-card-sub">
                {{
                  viewMode === 'bundle'
                    ? '束线图：接插件只画简图与孔号格，主线 / 分支按走向树自动出线；默认出线口贴接插件边缘，可进入结构编辑新增、改名或连到分支点 / 并接点。'
                    : '原理图式线束图：接插件按原理图符号画全孔位，默认端子线汇入汇总线与整束主线；点选导线后隐藏总线，从孔位沿束中心线追踪到终点。'
                }}
              </div>
            </div>
            <div class="hb-form">
              <div class="hb-kv"><span>接插件</span><b>{{ scene.summary.connectors }}</b></div>
              <div class="hb-kv"><span>分支点</span><b>{{ scene.summary.branches }}</b></div>
              <div class="hb-kv"><span>并接点</span><b>{{ scene.summary.splices }}</b></div>
              <div class="hb-kv"><span>分支段</span><b>{{ scene.summary.segments }}</b></div>
              <div class="hb-kv"><span>总长</span><b>{{ scene.summary.lengthMm }} mm</b></div>
            </div>
            <div class="hb-actions">
              <button
                v-if="!readonly"
                type="button"
                class="tb-btn"
                :class="{ active: editStructure }"
                @click="toggleEditStructure"
              >
                {{ editStructure ? '退出结构编辑' : '进入结构编辑' }}
              </button>
            </div>
            <p class="hb-note">当前分支 / 功能范围只筛显示；改结构、改段长会影响所有视图与出图。未保存前可按 Ctrl+Z 撤销。</p>
          </template>

          <!-- 走向节点信息：护套 / 分支点 / 固定点等共用。侧边栏内用「编辑」按钮切换只读 / 编辑 -->
          <template v-if="selectedTreeNode && !topoSelectedRun">
            <div class="hb-node-block">
              <div class="hb-pin-title">
                <span>节点信息</span>
                <em v-if="nodePropsEditable">编辑中</em>
                <div class="hb-node-head-actions">
                  <button
                    type="button"
                    class="tb-btn hb-node-more-btn"
                    title="节点操作菜单：改上级、出线方向、居中、删除等"
                    aria-haspopup="menu"
                    @click.stop="openNodeActionMenu($event)"
                  >
                    操作
                  </button>
                  <button
                    v-if="!readonly"
                    type="button"
                    class="tb-btn hb-node-edit-btn"
                    :class="{ active: nodePropsEditable }"
                    :title="nodePropsEditable ? '完成节点属性编辑，切回只读' : '编辑节点属性：名称、类型、上级节点、备注'"
                    @click="nodeEditMode = !nodeEditMode"
                  >
                    {{ nodePropsEditable ? '完成' : '编辑' }}
                  </button>
                </div>
              </div>
              <div class="hb-node-body">
                <div v-if="nodePropsEditable" class="hb-form">
                  <label class="hb-field">
                    <span>名称</span>
                    <input
                      type="text"
                      :value="selectedTreeNode.name"
                      placeholder="如 分支点 A / 顶灯 1"
                      @change="onNodeFieldChange('name', $event)"
                    />
                  </label>
                  <label
                    v-if="selectedTreeNode.kind !== '接插件' && (selectedTreeNode.kind === '分支点' || selectedTreeNode.kind === '过孔' || selectedTreeNode.kind === '固定点')"
                    class="hb-field"
                  >
                    <span>节点类型</span>
                    <AppSelect :value="selectedTreeNode.kind" @change="onNodeKindChange">
                      <option v-for="item in TREE_KINDS.filter((kind) => kind !== '接插件')" :key="item" :value="item">{{ item }}</option>
                    </AppSelect>
                  </label>
                  <label v-if="selectedTreeNode.kind === '接插件'" class="hb-field">
                    <span>接插件</span>
                    <input type="text" :value="selectedConnectorText" readonly />
                  </label>
                  <label class="hb-field">
                    <span>上级节点</span>
                    <AppSelect
                      :value="parentOf(segments, selectedTreeNode.id) ?? ''"
                      :disabled="parentOptions.length === 0"
                      @change="onParentChange(selectedTreeNode.id, $event)"
                    >
                      <option value="">（作为起点）</option>
                      <option v-for="item in parentOptions" :key="item.id" :value="item.id">{{ item.name || item.id }}</option>
                    </AppSelect>
                  </label>
                  <label class="hb-field">
                    <span>备注</span>
                    <input
                      type="text"
                      :value="selectedTreeNode.remark ?? ''"
                      placeholder="选填"
                      @change="onNodeFieldChange('remark', $event)"
                    />
                  </label>
                </div>
                <div v-else class="hb-node-summary">
                  <div class="hb-kv"><span>名称</span><b>{{ selectedTreeNode.name || selectedTreeNode.id }}</b></div>
                  <div class="hb-kv"><span>节点类型</span><b>{{ selectedTreeNode.kind }}</b></div>
                  <div v-if="selectedTreeNode.kind === '接插件'" class="hb-kv">
                    <span>接插件</span><b>{{ selectedConnectorText }}</b>
                  </div>
                  <div class="hb-kv"><span>上级节点</span><b>{{ selectedParentText }}</b></div>
                  <div class="hb-kv"><span>备注</span><b>{{ selectedTreeNode.remark || '—' }}</b></div>
                </div>
              </div>
            </div>
            <div v-if="editingStructure" class="hb-actions">
              <button type="button" class="tb-btn" @click="addChildNode('分支点')">加下级分支点</button>
              <button
                v-if="selectedTreeNode.kind !== '接插件'"
                type="button"
                class="tb-btn hb-danger"
                @click="deleteSelectedNode"
              >
                删除节点
              </button>
            </div>
            <p v-if="!readonly" class="hb-note">
              <template v-if="nodePropsEditable">
                节点属性编辑中：改完点「完成」回到只读；名称、类型、上级与备注写回结构草稿，保存结构后生效。
              </template>
              <template v-else>
                节点属性只读：点击「节点信息」右侧的「编辑」后可修改名称、类型、上级与备注；{{ topoSelectedHouse ? '出线方向、出线口、' : '' }}结构增删与段长在「结构编辑」或右键菜单中操作。
              </template>
            </p>
          </template>

          <!-- 分支点等树节点的上下级思维导图：放在详情之后，查看态也能看，编辑态可改 -->
          <div v-if="selectedTreeMindmap && !topoSelectedRun" class="hb-mindmap">
            <div class="hb-mindmap-head">
              <span>上下级</span>
              <em>思维导图</em>
            </div>
            <div class="hb-mindmap-body">
              <HarnessMindmapNode :node="selectedTreeMindmap" />
            </div>
          </div>
        </div>
        <div
          v-if="!android"
          class="hb-inspector-resize hb-inspector-resize-right"
          title="左右拖动调整检查器宽度"
          @pointerdown="startInspectorResize($event, 'right')"
        ></div>
      </aside>

        <button
          v-if="inspectorHidden && !android"
          type="button"
          class="hb-inspector-restore"
          title="显示检查器"
          @click="showInspector"
        >
          <span class="hb-restore-grip" aria-hidden="true">⋮⋮</span>
          检查器
        </button>
      </div>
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