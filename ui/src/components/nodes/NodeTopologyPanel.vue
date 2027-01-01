<script setup lang="ts">
/**
 * 节点模块的「拓扑节点」工作区。
 *
 * 同一份 `harnessTree` 草稿、同一个保存按钮：
 * - 清单 / 树形图 / 正交拓扑 / 路径链 / 表格 / 分组卡片：查看、筛选、定位节点；
 * - 走向：唯一的结构编辑器，画布占满主区域，节点 / 段属性和工艺附件放右侧抽屉；
 * - 并接点仍走 `WireDoc.splices`，在节点模块的「并接点」页签维护。
 *
 * 结构编辑统一收口到「走向」视图，避免拓扑视图和走向各维护一套加节点 / 改上级 / 删除逻辑。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Plus, RefreshLeft, RefreshRight } from '@element-plus/icons-vue'

import { errorText } from '../../api/ipc'
import {
  harnessProject,
  harnessTree,
  harnessWires,
  saveHarnessTree,
  saveHarnessExtras,
  seedHarnessTree,
  type ConnectorRow,
  type SegmentTableRow,
  type SpliceRow,
  type TreeDoc,
  type WireRow
} from '../../api/harness'
import { openTreeWindow } from '../../api/boardWindow'
import { useTreeDraft, type TreePick } from '../../composables/useTreeDraft'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { branchLabels, incomingOf, mergeLength } from '../../ui/harnessTree'
import {
  branchPointProblemItems,
  topologyRows,
  type TopologyRow
} from '../../ui/nodeModule'
import { dedupeTreeProblems, type TreeProblem } from '../../ui/treeProblems'
import {
  TOPOLOGY_VIEW_OPTIONS,
  formatTopologyLength,
  topologyKindClass,
  topologyViewLabel,
  type TopologyViewMode
} from '../../ui/nodeTopologyViews'
import TreeCanvas from '../harness/TreeCanvas.vue'
import TreeInspector from '../harness/TreeInspector.vue'
import TreeExtrasPanel from '../harness/TreeExtrasPanel.vue'
import NodeCreateForm from './NodeCreateForm.vue'
import NodeTopologyViews from './NodeTopologyViews.vue'

interface CreatePayload {
  mode: 'root' | 'parent' | 'segment'
  kind: string
  name: string
  parentId: string
  segmentId: string
  atMm: number
}

const props = withDefaults(defineProps<{
  harnessId: string
  connectors: ConnectorRow[]
  /** 当前视图（父可用 v-model:view-mode 控制，比如从别处跳到走向）。 */
  viewMode?: TopologyViewMode
  /** 外部数据需要重读时 +1（独立窗口重新获得焦点）。有未保存草稿时不覆盖。 */
  reloadKey?: number
  /** 当前节点面板是否处于可见状态（隐藏时不抢键盘快捷键）。 */
  active?: boolean
  /** 跑在独立窗口里：不显示「独立窗口」按钮。 */
  standalone?: boolean
  /** 是否允许「独立窗口」入口（Android 单窗口传 false）。 */
  allowMultiWindow?: boolean
  /** 独立窗口的线束标题。 */
  title?: string
  /** 独立窗口只显示走向画布，不显示拓扑多视图页签。 */
  routeOnly?: boolean
}>(), {
  viewMode: 'list',
  active: true,
  allowMultiWindow: true,
  routeOnly: false
})

const emit = defineEmits<{
  'update:viewMode': [value: TopologyViewMode]
  'update:dirty': [value: boolean]
  'update:count': [value: number]
  saved: []
  'open-harness': []
}>()

const tree = useTreeDraft(() => props.connectors)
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
  issueItems,
  issues,
  load,
  clear,
  undo,
  redo,
  move,
  unparent,
  add,
  split,
  remove,
  patchNode,
  patchSegment,
  setExtras,
  pick
} = tree

const loading = ref(false)
const busy = ref(false)
const creating = ref(false)
/** 导线与并接点：走向图只读叠加并接点用；读失败不影响走向本身编辑。 */
const wireRows = ref<WireRow[]>([])
const spliceRows = ref<SpliceRow[]>([])
const viewMode = ref<TopologyViewMode>(props.viewMode)
watch(() => props.viewMode, (next) => {
  if (next && next !== viewMode.value) viewMode.value = next
})
const shownView = computed<TopologyViewMode>(() => (props.routeOnly ? 'route' : viewMode.value))
const nonRouteView = computed<Exclude<TopologyViewMode, 'list' | 'route'>>(() =>
  shownView.value === 'list' || shownView.value === 'route' ? 'tree' : shownView.value
)

function setView(next: TopologyViewMode): void {
  if (props.routeOnly) return
  if (viewMode.value === next) return
  viewMode.value = next
  emit('update:viewMode', next)
}

const viewHint = computed(() => {
  switch (shownView.value) {
    case 'list':
      return '清单用于查找与定位节点；结构修改统一到「走向」'
    case 'tree':
      return '树形图按走向层级展开；接插件只读，点节点选中'
    case 'ortho':
      return '正交拓扑用直角折线表示分支；点节点选中'
    case 'table':
      return '表格列出全部拓扑节点；点击行选中'
    case 'paths':
      return '每条路径从起点走到末端；按末端节点拆分路径链'
    case 'cards':
      return '按分支点 / 过孔 / 固定点分组展示；点卡片选中'
    case 'route':
      return '走向是唯一结构编辑器；拖节点改上级，右侧抽屉改属性和工艺附件；并接点按锚点只读显示'
    default:
      return ''
  }
})

const selectedKind = computed<'node' | 'edge' | ''>(() => picked.value?.kind ?? '')
const selectedId = computed(() => picked.value?.id ?? '')
const selectedNode = computed(() =>
  selectedKind.value === 'node' ? nodes.value.find((item) => item.id === selectedId.value) : undefined
)
const selectedEdge = computed(() =>
  selectedKind.value === 'edge' ? segments.value.find((item) => item.id === selectedId.value) : undefined
)
const selectedTopologyRow = computed(() => rows.value.find((row) => row.id === selectedId.value))
const selectedConnectorNode = computed(() => {
  if (selectedKind.value !== 'node') return undefined
  const node = nodes.value.find((item) => item.id === selectedId.value)
  return node?.kind === '接插件' ? node : undefined
})
const rows = computed(() => topologyRows(nodes.value, segments.value, props.connectors))
const connectorNodeCount = computed(
  () => nodes.value.filter((node) => node.kind === '接插件').length
)

/** 名字本身已经带「过孔 · / 固定点 ·」前缀时，不再重复显示类型角标。 */
function nameHasKindPrefix(row: TopologyRow): boolean {
  return row.name.startsWith(`${row.kind} · `) || row.name === `${row.kind}（未命名）`
}

function rowKindClass(kind: string): string {
  return topologyKindClass(kind)
}

interface RowChild {
  id: string
  name: string
  kind: string
  lengthText: string
}

const selectedRowChildren = computed<RowChild[]>(() => {
  const row = selectedTopologyRow.value
  if (!row) return []
  const labels = branchLabels(nodes.value, segments.value)
  return segments.value
    .filter((segment) => segment.from === row.id && segment.to !== row.id)
    .map((segment) => {
      const target = nodes.value.find((node) => node.id === segment.to)
      if (!target) return null
      return {
        id: target.id,
        name: topologyViewLabel(target, props.connectors, labels),
        kind: target.kind,
        lengthText: formatTopologyLength(segment.lengthMm)
      }
    })
    .filter((item): item is RowChild => Boolean(item))
})

const selectedRowSegment = computed(() => {
  const row = selectedTopologyRow.value
  return row ? incomingOf(segments.value, row.id) : null
})

const selectedConnectorInfo = computed(() => {
  const node = selectedConnectorNode.value
  if (!node) return undefined
  return props.connectors.find((item) => item.id === node.connector)
})

const selectedConnectorLabel = computed(() => {
  const node = selectedConnectorNode.value
  if (!node) return ''
  const labels = branchLabels(nodes.value, segments.value)
  return topologyViewLabel(node, props.connectors, labels)
})
const branchWarningItems = computed(() =>
  branchPointProblemItems(nodes.value, segments.value, props.connectors)
)
const branchWarnings = computed(() => branchWarningItems.value.map((item) => item.text))
const routeProblemItems = computed<TreeProblem[]>(() => {
  // 有未保存改动时后端的旧问题清单已经过期，只显示本地能确定的；没改过才合并后端结果。
  const backend: TreeProblem[] = dirty.value
    ? []
    : backendProblems.value.map((text) => ({ text }))
  return dedupeTreeProblems([
    ...backend,
    ...issueItems.value,
    ...branchWarningItems.value
  ])
})
const routeProblems = computed(() => routeProblemItems.value.map((item) => item.text))
const shownIssues = computed(() => {
  if (dirty.value) return routeProblems.value
  return [...new Set([...issues.value, ...backendProblems.value, ...branchWarnings.value])]
})
const panelTitle = computed(() =>
  props.standalone && (props.title ?? '').trim() !== '' ? `${props.title} · 走向` : '拓扑节点'
)
const treeCount = computed(
  () => nodes.value.filter((node) => node.kind !== '并接点' && node.kind !== 'splice').length
)

/** 上次保存返回的段表（含准确导线数）；未保存前先用本地预览。 */
const savedSegmentTable = ref<SegmentTableRow[]>([])
const localSegmentTable = computed<SegmentTableRow[]>(() => {
  const label = (id: string): string => {
    const node = nodes.value.find((item) => item.id === id)
    return node?.name || node?.connector || node?.id || id
  }
  return segments.value.map((seg) => {
    const fps = fixedPoints.value.filter((item) => item.segmentId === seg.id)
    const pros = protections.value.filter((item) => item.segmentId === seg.id)
    return {
      id: seg.id,
      from: seg.from,
      to: seg.to,
      fromLabel: label(seg.from),
      toLabel: label(seg.to),
      lengthMm: seg.lengthMm ?? null,
      lengthSrc: seg.lengthSrc ?? '',
      wrap: seg.wrap ?? '',
      wireCount: 0,
      fixedSummary: fps
        .map((item) => `${item.kind || '固定点'}${item.positionMm !== null ? `@${item.positionMm}` : ''}`)
        .join('、'),
      protectionSummary: pros
        .map(
          (item) =>
            `${item.material || '包覆'} ${item.startMm ?? 0}-${item.endMm ?? seg.lengthMm ?? '?'}${item.spec ? ` ${item.spec}` : ''}`
        )
        .join('、')
    }
  })
})
const segmentTable = computed(() =>
  dirty.value
    ? localSegmentTable.value
    : savedSegmentTable.value.length > 0
      ? savedSegmentTable.value
      : localSegmentTable.value
)

/** 右侧抽屉：属性 / 工艺与附件。默认收起，画布独占主区域。 */
type DrawerTab = 'props' | 'extras'
const drawerTab = ref<DrawerTab | null>(null)

function toggleDrawer(tab: DrawerTab): void {
  drawerTab.value = drawerTab.value === tab ? null : tab
}

watch(shownView, (next) => {
  if (next !== 'route') {
    creating.value = false
    drawerTab.value = null
    return
  }
  if (!creating.value && selectedKind.value !== '' && drawerTab.value === null) drawerTab.value = 'props'
})
watch(() => picked.value, (next) => {
  if (shownView.value === 'route' && next !== null && drawerTab.value === null && !creating.value) {
    drawerTab.value = 'props'
  }
})

watch(dirty, (value) => emit('update:dirty', value), { immediate: true })
watch(
  () => rows.value.length,
  (value) => emit('update:count', value),
  { immediate: true }
)

let loadSeq = 0

async function reload(force = false): Promise<void> {
  const id = props.harnessId
  if (!force && dirty.value && nodes.value.length > 0) {
    toastOk('有未保存的走向改动，暂未自动重读；保存后再刷新')
    return
  }
  const seq = ++loadSeq
  if (!id) {
    clear()
    wireRows.value = []
    spliceRows.value = []
    loading.value = false
    creating.value = false
    return
  }
  loading.value = true
  try {
    const [doc, wireDoc] = await Promise.all([
      harnessTree(id),
      harnessWires(id).catch(() => null)
    ])
    if (seq !== loadSeq) return
    wireRows.value = wireDoc?.wires ?? []
    spliceRows.value = wireDoc?.splices ?? []
    load(doc)
    savedSegmentTable.value = []
    creating.value = false
    drawerTab.value = null
  } catch (err) {
    if (seq !== loadSeq) return
    clear()
    wireRows.value = []
    spliceRows.value = []
    toastError(err, '读走向')
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

onMounted(() => {
  window.addEventListener('keydown', onRouteKeyDown)
  void reload(true)
})
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onRouteKeyDown)
  emit('update:dirty', false)
})
watch(() => props.harnessId, () => void reload(true))
watch(
  () => props.reloadKey,
  (next, prev) => {
    if (next === undefined || next === prev) return
    void reload(false)
  }
)

/** 走向画布快捷键：只在「走向」视图可见时生效，输入控件内不抢键。 */
function onRouteKeyDown(event: KeyboardEvent): void {
  if (!props.active || shownView.value !== 'route') return
  const target = event.target as HTMLElement | null
  const tag = String(target?.tagName ?? '').toLowerCase()
  if (tag === 'input' || tag === 'textarea' || tag === 'select' || target?.isContentEditable === true) {
    return
  }
  const key = String(event.key ?? '').toLowerCase()
  if (event.ctrlKey && (key === 'z' || key === 'y')) {
    event.preventDefault()
    if (key === 'y' || event.shiftKey) redo()
    else undo()
    return
  }
  if (key === 'escape') {
    pick(null)
    return
  }
  if (key !== 'delete' && key !== 'backspace') return
  const current = picked.value
  if (current === null) return
  event.preventDefault()
  if (current.kind === 'node') {
    void removeNodeAt(current.id)
    return
  }
  const segment = segments.value.find((item) => item.id === current.id)
  if (segment !== undefined) void removeEdge(segment.to)
}

function selectNode(id: string): void {
  const next: TreePick = id ? { kind: 'node', id } : null
  pick(next)
}

function pickFromCanvas(next: TreePick): void {
  pick(next)
}

function moveFromCanvas(payload: { id: string; parentId: string }): void {
  const issue = move(payload.id, payload.parentId)
  if (issue) toastError(issue, '换上级')
}

/** 画布右键 / 长按菜单的动作：仍走现有草稿动作，不在画布组件里直接改数据。 */
function onCanvasCommand(payload: {
  kind: 'props' | 'addChild' | 'remove' | 'removeEdge'
  target: 'node' | 'edge'
  id: string
}): void {
  if (payload.target === 'node') {
    if (payload.kind === 'remove') {
      void removeNodeAt(payload.id)
      return
    }
    if (selectedKind.value !== 'node' || selectedId.value !== payload.id) {
      pick({ kind: 'node', id: payload.id })
    }
    if (payload.kind === 'addChild') {
      creating.value = true
      drawerTab.value = null
    } else if (payload.kind === 'props') {
      drawerTab.value = 'props'
    }
    return
  }
  if (payload.kind === 'removeEdge') {
    const segment = segments.value.find((item) => item.id === payload.id)
    if (segment) void removeEdge(segment.to)
    return
  }
  if (selectedKind.value !== 'edge' || selectedId.value !== payload.id) {
    pick({ kind: 'edge', id: payload.id })
  }
  if (payload.kind === 'props') drawerTab.value = 'props'
}

function moveSelected(parentId: string): void {
  if (!selectedId.value) return
  const problem = move(selectedId.value, parentId)
  if (problem) toastError(problem, '换上级')
}

function openInRoute(id = selectedId.value): void {
  setView('route')
  if (id) selectNode(id)
}

function startCreate(): void {
  if (shownView.value !== 'route') setView('route')
  drawerTab.value = null
  creating.value = !creating.value
}

async function createNode(payload: CreatePayload): Promise<void> {
  if (busy.value) return
  busy.value = true
  try {
    if (payload.mode === 'root') {
      add(payload.kind, null, payload.name)
    } else if (payload.mode === 'parent') {
      if (!payload.parentId) {
        toastError('先选一个上级节点', '新建节点')
        return
      }
      add(payload.kind, payload.parentId, payload.name)
    } else {
      const problem = split(payload.segmentId, payload.atMm, payload.name)
      if (problem) {
        toastError(problem, '段中插入')
        return
      }
    }
    creating.value = false
    toastOk('已加节点，保存后生效')
  } finally {
    busy.value = false
  }
}

/**
 * 铺 / 重铺走向。
 *
 * 空树直接铺；已有走向是推倒重来，必须明确确认，只有确认才带 `force`。
 */
async function seed(): Promise<void> {
  if (!props.harnessId || busy.value) return
  if (props.connectors.some((item) => !item.id)) {
    toastError('先点「保存」（接插件编号与 id 由后端分配），再铺走向', '铺走向')
    return
  }
  if (treeCount.value > 0 && !(await confirmReseed())) return
  busy.value = true
  try {
    load(await seedHarnessTree(props.harnessId, treeCount.value > 0))
    savedSegmentTable.value = []
    toastOk('已按接插件重铺：分支点与段长清掉了，接插件节点 id 没动')
  } catch (err) {
    if (!errorText(err).includes('已经有走向')) {
      toastError(err, '铺走向')
      return
    }
    busy.value = false
    if (!(await confirmReseed())) return
    busy.value = true
    try {
      load(await seedHarnessTree(props.harnessId, true))
      savedSegmentTable.value = []
      toastOk('已按接插件重铺：分支点与段长清掉了，接插件节点 id 没动')
    } catch (again) {
      toastError(again, '重铺走向')
    }
  } finally {
    busy.value = false
  }
}

async function confirmReseed(): Promise<boolean> {
  const lines = [
    `现有 ${treeCount.value} 个走向节点、${segments.value.length} 段会被清掉。`,
    '',
    '· 分支点、过孔、固定点（要重新加）',
    '· 每段的长度和方向（要重新填）',
    '',
    '保住的：接插件节点（id 不变，导线还指着它）、导线、并接点。'
  ]
  return confirmAction(lines.join('\n'), {
    title: '按接插件重铺走向',
    danger: true,
    preformatted: true,
    confirmText: '重铺'
  })
}

async function save(): Promise<void> {
  if (!props.harnessId || busy.value) return
  if (issues.value.length) {
    toastError(issues.value[0], `走向有 ${issues.value.length} 处问题`)
    return
  }
  busy.value = true
  try {
    const doc: TreeDoc = await saveHarnessTree(props.harnessId, nodes.value, segments.value)
    const extrasDoc = await saveHarnessExtras(
      props.harnessId,
      fixedPoints.value,
      protections.value,
      attachments.value
    )
    load({
      ...doc,
      fixedPoints: extrasDoc.fixedPoints,
      protections: extrasDoc.protections,
      attachments: extrasDoc.attachments
    })
    savedSegmentTable.value = extrasDoc.segmentTable
    toastOk('走向已保存')
    emit('saved')
  } catch (err) {
    toastError(err, '保存走向')
  } finally {
    busy.value = false
  }
}

/** 在单独窗口打开走向（桌面多窗口；Android 传 allowMultiWindow=false）。 */
async function openInWindow(): Promise<void> {
  if (props.standalone || props.allowMultiWindow === false) return
  const project = harnessProject()
  if (project === '') {
    toastError('还没有选中项目：先在标题栏选一个项目', '打开走向窗口')
    return
  }
  if (!props.harnessId) {
    toastError('先选一条线束', '打开走向窗口')
    return
  }
  try {
    await openTreeWindow(project, props.harnessId, props.title ?? '')
  } catch (err) {
    toastError(err, '打开走向窗口')
  }
}

async function removeEdge(to: string): Promise<void> {
  const segment = segments.value.find((item) => item.to === to)
  if (segment === undefined) return
  const fromNode = nodes.value.find((item) => item.id === segment.from)
  const toNode = nodes.value.find((item) => item.id === segment.to)
  const labelOf = (node: typeof fromNode, fallback: string): string =>
    node?.name || node?.connector || node?.id || fallback
  const from = labelOf(fromNode, segment.from)
  const end = labelOf(toNode, segment.to)
  const ok = await confirmAction(
    `删除分支段「${from} → ${end}」？\n删掉后终点「${end}」节点还在，会变成起点。`,
    {
      title: '删除分支段',
      danger: true,
      preformatted: true,
      confirmText: '删除'
    }
  )
  if (!ok) return
  unparent(to)
}

/**
 * 删节点前先问一句 —— 因为「删一个点」实际动的是几条边。
 * 中间节点删除时，下级挂到上级、两段合并，长度相加。
 */
async function removeNodeAt(id: string): Promise<void> {
  const node = nodes.value.find((item) => item.id === id)
  if (node === undefined) return
  if (node.kind === '接插件') {
    toastError('接插件节点由线束清单统一维护：要删除它请在「线束清单」里删对应接插件', '删除节点')
    return
  }
  const into = incomingOf(segments.value, id)
  const out = segments.value.filter((segment) => segment.from === id && segment.to !== id)
  const name = node.name || node.id

  let message = `删除节点「${name}」？`
  if (into === null) {
    message +=
      out.length > 0
        ? `\n它是起点：删掉后下面 ${out.length} 个节点会各自成为起点，结构里会报「多个起点」，要手动接回去。`
        : '\n它是起点也是末端（只有一个节点），删掉后这条走向就空了。'
  } else if (out.length === 0) {
    message += '\n它是末端：删掉后上级那一段保持原样，长度不变。'
  } else {
    const lines = out.map((segment) => {
      const merged = mergeLength(into, segment)
      const target = nodes.value.find((item) => item.id === segment.to)
      const label = target?.name || target?.connector || segment.to
      const sum =
        merged.lengthMm === null
          ? '长度未填（两段里有一段没有长度）'
          : `合并后 ${merged.lengthMm} mm${merged.lengthSrc === '' ? '（来源未填）' : `（${merged.lengthSrc}）`}`
      return `· 到「${label}」：${into.lengthMm ?? '—'} + ${segment.lengthMm ?? '—'} = ${sum}`
    })
    message += `\n它下面 ${out.length} 条分支段会挂到上级，段长相加（不是丢掉）：\n${lines.join('\n')}`
  }

  const ok = await confirmAction(message, {
    title: '删除节点',
    danger: true,
    preformatted: true,
    confirmText: '删除'
  })
  if (!ok) return
  remove(id)
}

function onExtras(patch: {
  fixedPoints?: typeof fixedPoints.value
  protections?: typeof protections.value
  attachments?: typeof attachments.value
}): void {
  setExtras(patch)
}
</script>

<template>
  <div class="nt-pane" :class="{ 'nt-pane--route': shownView === 'route' }">
    <div class="nt-bar">
      <div class="nt-ctx">
        <b>{{ routeOnly ? '走向画布' : panelTitle }}</b>
        <span class="nt-meta">{{ rows.length }} 个拓扑节点 · {{ connectorNodeCount }} 个接插件节点</span>
        <span v-if="dirty" class="nt-dirty">有未保存的结构改动</span>
      </div>
      <div class="nt-actions">
        <div class="nt-action-group">
          <el-button
            class="nt-icon-btn"
            size="small"
            :icon="RefreshLeft"
            :disabled="!canUndo"
            title="撤销（Ctrl+Z）"
            aria-label="撤销"
            @click="undo()"
          />
          <el-button
            class="nt-icon-btn"
            size="small"
            :icon="RefreshRight"
            :disabled="!canRedo"
            title="重做（Ctrl+Shift+Z）"
            aria-label="重做"
            @click="redo()"
          />
        </div>
        <el-button class="nt-new" size="small" :icon="Plus" :disabled="loading" @click="startCreate">
          {{ creating ? '收起新建' : '新建节点' }}
        </el-button>
        <div v-if="shownView === 'route'" class="nt-segment" role="group" aria-label="走向侧边面板">
          <button
            type="button"
            class="nt-segment-btn"
            :class="{ active: drawerTab === 'props' }"
            :aria-pressed="drawerTab === 'props'"
            title="打开 / 收起节点和分支段属性"
            @click="toggleDrawer('props')"
          >
            属性
          </button>
          <button
            type="button"
            class="nt-segment-btn"
            :class="{ active: drawerTab === 'extras' }"
            :aria-pressed="drawerTab === 'extras'"
            title="打开 / 收起工艺与附件"
            @click="toggleDrawer('extras')"
          >
            工艺与附件
          </button>
        </div>
        <el-button
          v-if="shownView === 'route' && !standalone && allowMultiWindow !== false"
          class="nt-window-btn"
          size="small"
          title="在单独一个窗口里打开走向（可拖到副屏）"
          @click="openInWindow"
        >
          独立窗口
        </el-button>
        <el-button
          type="primary"
          class="nt-save"
          size="small"
          :loading="busy"
          :disabled="!dirty || loading"
          @click="save"
        >
          保存走向
        </el-button>
      </div>
    </div>

    <div v-if="!routeOnly" class="nt-viewbar">
      <div class="nt-view-tabs" role="tablist" aria-label="拓扑节点视图">
        <button
          v-for="option in TOPOLOGY_VIEW_OPTIONS"
          :key="option.id"
          type="button"
          role="tab"
          class="nt-view-tab"
          :class="{ active: shownView === option.id }"
          :aria-selected="shownView === option.id"
          @click="setView(option.id)"
        >
          {{ option.label }}
        </button>
      </div>
      <span v-if="viewHint" class="nt-view-hint">{{ viewHint }}</span>
      <span class="fill" />
      <button
        type="button"
        class="nt-link"
        title="到线束清单查看接插件孔位"
        @click="emit('open-harness')"
      >
        接插件节点（{{ connectorNodeCount }}）→ 线束清单
      </button>
    </div>

    <!-- 走向：唯一结构编辑器；主画布 + 右侧属性 / 工艺附件抽屉 -->
    <template v-if="shownView === 'route'">
      <div class="route-body">
        <div v-if="creating" class="nt-form-wrap">
          <NodeCreateForm
            :nodes="nodes"
            :segments="segments"
            :connectors="connectors"
            :busy="busy"
            :preferred-parent-id="selectedKind === 'node' ? selectedId : ''"
            @create="createNode"
            @cancel="creating = false"
          />
        </div>

        <div class="route-main">
          <TreeCanvas
            :nodes="nodes"
            :segments="segments"
            :problems="routeProblemItems"
            :connectors="connectors"
            :wires="wireRows"
            :splices="spliceRows"
            :busy="busy || loading"
            :editable="true"
            :selected-id="selectedId"
            :reset-key="harnessId"
            :drawer-open="Boolean(drawerTab)"
            @seed="seed"
            @pick="pickFromCanvas"
            @move="moveFromCanvas"
            @command="onCanvasCommand"
          />
        </div>

        <aside v-if="drawerTab" class="route-drawer" aria-label="走向侧边面板">
          <div class="rd-toolbar">
            <span class="rd-title">{{ drawerTab === 'props' ? '属性' : '工艺与附件' }}</span>
            <button type="button" class="rd-close" title="收起侧边面板" aria-label="收起侧边面板" @click="drawerTab = null">
              ×
            </button>
          </div>
          <div class="rd-body">
            <template v-if="drawerTab === 'props'">
              <TreeInspector
                v-if="selectedId && (selectedNode || selectedEdge)"
                :nodes="nodes"
                :segments="segments"
                :connectors="connectors"
                :selected-id="selectedId"
                :selected-kind="selectedKind"
                @patch-node="patchNode(selectedId, $event)"
                @patch-segment="patchSegment(selectedId, $event.lengthMm, $event.lengthSrc, $event.dir)"
                @move-to="moveSelected"
                @unparent="unparent(selectedId)"
                @remove="removeNodeAt(selectedId)"
                @remove-edge="removeEdge"
                @add-child="startCreate"
              />
              <div v-else class="rd-empty">
                点选画布中的节点或分支段查看 / 修改属性；拖节点到另一个节点上＝改上级。
              </div>
            </template>
            <TreeExtrasPanel
              v-else
              :harness-id="harnessId"
              :segments="segments"
              :segment-id="selectedKind === 'edge' ? selectedId : ''"
              :fixed-points="fixedPoints"
              :protections="protections"
              :attachments="attachments"
              :segment-table="segmentTable"
              @update:fixed-points="onExtras({ fixedPoints: $event })"
              @update:protections="onExtras({ protections: $event })"
              @update:attachments="onExtras({ attachments: $event })"
            />
          </div>
        </aside>
      </div>
    </template>

    <!-- 查看视图：清单 / 树形 / 正交拓扑 / 路径链 / 表格 / 分组卡片 -->
    <template v-else>
      <div v-if="shownIssues.length" class="nt-issues">
        <div v-for="issue in shownIssues" :key="issue">{{ issue }}</div>
      </div>

      <div v-if="loading" class="nt-empty">正在读取走向节点…</div>

      <div v-else-if="!nodes.length" class="nt-empty">
        <span class="nt-empty-glyph" aria-hidden="true">
          <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
            <path d="M10 3.5v4M10 7.5 5.2 12.2M10 7.5v5.5M10 7.5l4.8 4.7" />
            <circle cx="10" cy="3.5" r="1.4" fill="currentColor" stroke="none" />
            <circle cx="5.2" cy="12.2" r="1.4" fill="currentColor" stroke="none" />
            <circle cx="10" cy="13" r="1.4" fill="currentColor" stroke="none" />
            <circle cx="14.8" cy="12.2" r="1.4" fill="currentColor" stroke="none" />
          </svg>
        </span>
        <p>这条线束还没有走向节点。</p>
        <span class="nt-empty-sub">
          拓扑节点挂在走向树上：先按接插件铺一版初始走向，或新建一个起点节点，再回来加分支点 / 过孔 / 固定点。
        </span>
        <div class="nt-empty-ops">
          <el-button
            v-if="connectors.length && connectors.every((item) => item.id.trim() !== '')"
            size="small"
            type="primary"
            :loading="busy"
            @click="seed"
          >
            按接插件铺一版
          </el-button>
          <el-button size="small" @click="openInRoute('')">去走向编辑</el-button>
        </div>
      </div>

      <div v-else class="nt-body">
        <div class="nt-list" :class="{ 'nt-list--views': shownView !== 'list' }" aria-label="拓扑节点清单">
          <template v-if="shownView === 'list'">
            <button
              v-for="row in rows"
              :key="row.id"
              type="button"
              class="nt-row"
              :class="{ active: selectedId === row.id }"
              :style="{ paddingLeft: `${12 + row.depth * 14}px` }"
              :aria-pressed="selectedId === row.id"
              @click="selectNode(row.id)"
            >
              <span class="nt-kind-glyph" :class="rowKindClass(row.kind)" aria-hidden="true">
                <svg v-if="row.kind === '分支点'" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M10 3.5v4" />
                  <circle cx="10" cy="3.5" r="1.4" fill="currentColor" stroke="none" />
                  <path d="M10 7.5 5.2 12.2M10 7.5l4.8 4.7" />
                  <circle cx="5.2" cy="12.2" r="1.4" fill="currentColor" stroke="none" />
                  <circle cx="14.8" cy="12.2" r="1.4" fill="currentColor" stroke="none" />
                  <path d="M10 7.5v5.5" />
                </svg>
                <svg v-else-if="row.kind === '过孔'" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7">
                  <circle cx="10" cy="10" r="5.6" />
                  <circle cx="10" cy="10" r="2.1" fill="currentColor" stroke="none" opacity="0.35" />
                </svg>
                <svg v-else viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M10 2.8c2.3 2.6 3.6 5 3.6 7.5a3.6 3.6 0 1 1-7.2 0c0-2.5 1.3-4.9 3.6-7.5Z" />
                  <circle cx="10" cy="10.3" r="1.25" fill="currentColor" stroke="none" />
                  <path d="M4.2 16.6h11.6" />
                </svg>
              </span>
              <span class="nt-row-text">
                <span class="nt-row-name">{{ row.name }}</span>
                <span class="nt-row-sub">
                  <span v-if="!nameHasKindPrefix(row)" class="nt-kind-pill" :class="rowKindClass(row.kind)">{{ row.kind }}</span>
                  <span v-if="row.parentId" class="nt-row-parent">来自 {{ row.parentName }}</span>
                  <span v-else class="nt-row-parent">路线起点</span>
                </span>
              </span>
              <span class="nt-row-tail">
                <span class="nt-row-count">{{ row.childCount }} 下级</span>
                <span class="nt-chevron" aria-hidden="true">›</span>
              </span>
            </button>
            <div v-if="!rows.length" class="nt-list-empty">
              目前只有接插件节点，还没有分支点 / 过孔 / 固定点。点上方「新建节点」进入走向并挂到接插件下面。
            </div>
          </template>
          <NodeTopologyViews
            v-else
            :view="nonRouteView"
            :rows="rows"
            :nodes="nodes"
            :segments="segments"
            :connectors="connectors"
            :selected-id="selectedId"
            @select="selectNode"
          />
        </div>

        <aside class="nt-side">
          <template v-if="selectedTopologyRow">
            <div class="nt-detail">
              <div class="nt-detail-hero">
                <span class="nt-kind-glyph nt-kind-glyph--lg" :class="rowKindClass(selectedTopologyRow.kind)" aria-hidden="true">
                  <svg v-if="selectedTopologyRow.kind === '分支点'" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M10 3.5v4" />
                    <circle cx="10" cy="3.5" r="1.4" fill="currentColor" stroke="none" />
                    <path d="M10 7.5 5.2 12.2M10 7.5l4.8 4.7" />
                    <circle cx="5.2" cy="12.2" r="1.4" fill="currentColor" stroke="none" />
                    <circle cx="14.8" cy="12.2" r="1.4" fill="currentColor" stroke="none" />
                    <path d="M10 7.5v5.5" />
                  </svg>
                  <svg v-else-if="selectedTopologyRow.kind === '过孔'" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7">
                    <circle cx="10" cy="10" r="5.6" />
                    <circle cx="10" cy="10" r="2.1" fill="currentColor" stroke="none" opacity="0.35" />
                  </svg>
                  <svg v-else viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                    <path d="M10 2.8c2.3 2.6 3.6 5 3.6 7.5a3.6 3.6 0 1 1-7.2 0c0-2.5 1.3-4.9 3.6-7.5Z" />
                    <circle cx="10" cy="10.3" r="1.25" fill="currentColor" stroke="none" />
                    <path d="M4.2 16.6h11.6" />
                  </svg>
                </span>
                <div class="nt-detail-title">
                  <b>{{ selectedTopologyRow.name }}</b>
                  <span v-if="!nameHasKindPrefix(selectedTopologyRow)" class="nt-kind-pill" :class="rowKindClass(selectedTopologyRow.kind)">
                    {{ selectedTopologyRow.kind }}
                  </span>
                </div>
              </div>

              <dl class="nt-facts">
                <div class="nt-fact">
                  <dt>上级</dt>
                  <dd>{{ selectedTopologyRow.parentName || '（起点）' }}</dd>
                </div>
                <div class="nt-fact">
                  <dt>下级数</dt>
                  <dd>{{ selectedTopologyRow.childCount }}</dd>
                </div>
                <div v-if="selectedRowSegment" class="nt-fact">
                  <dt>所在分支段</dt>
                  <dd>
                    {{ formatTopologyLength(selectedRowSegment.lengthMm) }}
                    <span v-if="selectedTopologyRow.parentId" class="nt-fact-extra">· 接上级</span>
                  </dd>
                </div>
              </dl>

              <div v-if="selectedRowChildren.length" class="nt-children">
                <span class="nt-section-label">下级节点</span>
                <div class="nt-child-list">
                  <button
                    v-for="child in selectedRowChildren"
                    :key="child.id"
                    type="button"
                    class="nt-child"
                    @click="selectNode(child.id)"
                  >
                    <span class="nt-child-kind" :class="rowKindClass(child.kind)">{{ child.kind }}</span>
                    <span class="nt-child-name">{{ child.name }}</span>
                    <span class="nt-child-length">{{ child.lengthText }}</span>
                  </button>
                </div>
              </div>
              <p v-else class="nt-detail-note">这个节点下面还没有下级。</p>

              <p class="nt-detail-note">查看视图只读；修改结构请进入走向画布。</p>
              <el-button class="nt-detail-primary" size="small" type="primary" plain @click="openInRoute(selectedTopologyRow.id)">
                在走向中编辑
              </el-button>
            </div>
          </template>
          <template v-else-if="selectedConnectorNode">
            <div class="nt-detail">
              <div class="nt-detail-hero">
                <span class="nt-kind-glyph nt-kind-glyph--lg connector" aria-hidden="true">
                  <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
                    <rect x="5" y="5" width="10" height="10" rx="2" />
                    <path d="M8 2.8v2.2M12 2.8v2.2M8 15v2.2M12 15v2.2M2.8 8H5M2.8 12H5M15 8h2.2M15 12h2.2" />
                  </svg>
                </span>
                <div class="nt-detail-title">
                  <b>{{ selectedConnectorLabel || selectedConnectorNode.name || selectedConnectorNode.connector || '接插件节点' }}</b>
                  <span class="nt-kind-pill connector">接插件</span>
                </div>
              </div>

              <dl v-if="selectedConnectorInfo" class="nt-facts">
                <div class="nt-fact">
                  <dt>型号</dt>
                  <dd>{{ (selectedConnectorInfo.model ?? '').trim() || '未填' }}</dd>
                </div>
                <div class="nt-fact">
                  <dt>孔位</dt>
                  <dd>{{ selectedConnectorInfo.cavities }} 孔</dd>
                </div>
              </dl>

              <p class="nt-detail-note">接插件节点只读，孔位与配对在线束清单里维护；走向里的位置挂接可在「走向」中调整。</p>
              <div class="nt-detail-actions">
                <el-button size="small" type="primary" plain @click="openInRoute(selectedConnectorNode.id)">
                  在走向中定位
                </el-button>
                <el-button size="small" @click="emit('open-harness')">去线束清单</el-button>
              </div>
            </div>
          </template>
          <div v-else class="nt-side-empty">
            <span class="nt-empty-glyph nt-empty-glyph--soft" aria-hidden="true">
              <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
                <path d="M10 3.5v4M10 7.5 5.2 12.2M10 7.5l4.8 4.7M10 7.5v5.5" />
                <circle cx="10" cy="3.5" r="1.4" fill="currentColor" stroke="none" />
                <circle cx="5.2" cy="12.2" r="1.4" fill="currentColor" stroke="none" />
                <circle cx="10" cy="13" r="1.4" fill="currentColor" stroke="none" />
                <circle cx="14.8" cy="12.2" r="1.4" fill="currentColor" stroke="none" />
              </svg>
            </span>
            <p>点选节点查看详情</p>
            <span>在主视图选择节点，或切到「走向」画布编辑结构。</span>
          </div>
        </aside>
      </div>
    </template>
  </div>
</template>

<style scoped>
/* 节点拓扑面板：内容用分组底 + 内嵌白卡；顶部操作收敛为一条工具栏，
 * 视图切换用胶囊分段控件，选中/主操作才使用强调色。 */
.nt-pane {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
}

.nt-bar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  min-height: var(--control-h-xl);
  padding: var(--space-3) var(--space-4);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface);
  box-sizing: border-box;
}

.nt-ctx {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  min-width: 0;
}

.nt-ctx b {
  color: var(--color-text);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.nt-meta {
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.nt-dirty {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 24px;
  padding: 0 var(--space-3);
  border: 1px solid color-mix(in srgb, var(--color-warning) 24%, transparent);
  border-radius: var(--radius-pill);
  background: var(--color-warning-soft);
  color: var(--color-text);
  font-size: var(--font-size-2xs);
  white-space: nowrap;
}

.nt-dirty::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: var(--radius-pill);
  background: var(--color-warning);
  flex: 0 0 auto;
}

.nt-actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  justify-content: flex-end;
  gap: var(--space-2);
  margin-left: auto;
}

.nt-action-group {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
}

.nt-actions :deep(.el-button) {
  margin-left: 0;
  height: var(--control-h-xl);
  padding: 0 var(--space-4);
  border-radius: var(--radius-control);
  border-color: var(--color-border-subtle);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-medium);
  box-shadow: none;
}

.nt-actions :deep(.el-button:hover:not(.is-disabled)) {
  border-color: var(--color-border-strong);
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.nt-actions :deep(.nt-icon-btn.el-button) {
  width: var(--control-h-xl);
  padding: 0;
  border-color: transparent;
  background: transparent;
}

.nt-actions :deep(.nt-icon-btn.el-button:hover:not(.is-disabled)) {
  background: var(--color-surface);
  box-shadow: var(--shadow-sm);
}

.nt-actions :deep(.el-button.is-disabled),
.nt-actions :deep(.el-button.is-disabled:hover) {
  border-color: transparent;
  background: transparent;
  color: var(--color-text-faint);
  opacity: 0.7;
}

.nt-actions :deep(.nt-save.el-button--primary) {
  padding: 0 var(--space-5);
  border-color: var(--color-accent);
  background: var(--color-accent);
  color: var(--color-text-on-accent, #fff);
  font-weight: var(--font-weight-semibold);
  box-shadow: 0 1px 2px color-mix(in srgb, var(--color-accent) 28%, transparent);
}

.nt-actions :deep(.nt-save.el-button--primary:hover:not(.is-disabled)) {
  border-color: var(--color-accent-deep);
  background: var(--color-accent-deep);
  color: var(--color-text-on-accent, #fff);
}

.nt-actions :deep(.nt-save.el-button--primary.is-disabled),
.nt-actions :deep(.nt-save.el-button--primary.is-disabled:hover) {
  border-color: var(--color-border-subtle);
  background: var(--color-surface-muted);
  color: var(--color-text-faint);
  box-shadow: none;
}

.nt-segment {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
}

.nt-segment-btn {
  height: calc(var(--control-h-xl) - 4px);
  padding: 0 var(--space-4);
  border: 0;
  border-radius: calc(var(--radius-control) - 2px);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-xs);
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast), box-shadow var(--transition-fast);
}

.nt-segment-btn:hover {
  color: var(--color-text);
}

.nt-segment-btn.active {
  background: var(--color-surface);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.nt-segment-btn:focus-visible,
.nt-view-tab:focus-visible,
.nt-row:focus-visible,
.nt-child:focus-visible,
.nt-link:focus-visible,
.rd-tab:focus-visible,
.rd-close:focus-visible {
  outline: 2px solid var(--color-accent);
  outline-offset: 2px;
}

.nt-viewbar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-4);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
  box-sizing: border-box;
}

.nt-viewbar .fill {
  flex: 1;
  min-width: var(--space-2);
}

.nt-view-tabs {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
  max-width: 100%;
  padding: 2px;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
  overflow-x: auto;
  scrollbar-width: none;
}

.nt-view-tabs::-webkit-scrollbar {
  display: none;
}

.nt-view-tab {
  flex: 0 0 auto;
  height: calc(var(--control-h-xl) - 4px);
  padding: 0 var(--space-4);
  border: 0;
  border-radius: calc(var(--radius-control) - 2px);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-xs);
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast), box-shadow var(--transition-fast);
}

.nt-view-tab:hover {
  color: var(--color-text);
}

.nt-view-tab.active {
  background: var(--color-surface);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.nt-view-hint {
  min-width: 0;
  max-width: 340px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
}

.nt-link {
  display: inline-flex;
  align-items: center;
  height: var(--control-h-xl);
  padding: 0 var(--space-4);
  border: 0;
  border-radius: var(--radius-pill);
  background: transparent;
  color: var(--color-accent-soft-fg);
  font: inherit;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast);
}

.nt-link:hover {
  background: var(--color-accent-soft);
}

.nt-issues {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: 2px;
  margin: var(--space-3) var(--space-6) 0;
  padding: var(--space-3) var(--space-4);
  border: 1px solid color-mix(in srgb, var(--color-danger) 22%, transparent);
  border-radius: var(--radius-control);
  background: var(--color-danger-soft, var(--color-warning-soft));
  color: var(--color-danger, var(--color-text));
  font-size: var(--font-size-xs);
  line-height: var(--line-height-ui);
}

.nt-issues p {
  margin: 0;
}

.nt-form-wrap {
  position: absolute;
  left: var(--space-6);
  top: var(--space-4);
  z-index: 6;
  width: min(520px, calc(100% - 32px));
  max-height: calc(100% - 24px);
  overflow: auto;
  box-sizing: border-box;
  padding: var(--space-4);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  box-shadow: var(--shadow-overlay);
}

/* 查看视图：分组底 + 左列表卡片 + 右详情卡片，左右分布直到窄于 720px 才堆叠。 */
.nt-body {
  flex: 1;
  min-height: 0;
  min-width: 0;
  display: flex;
  align-items: stretch;
  gap: var(--space-3);
  padding: var(--space-4) var(--space-6) var(--space-6);
  background: var(--color-surface-subtle);
  overflow: hidden;
}

.nt-list {
  flex: 1 1 0%;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: var(--space-2);
  overflow: auto;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  -webkit-overflow-scrolling: touch;
}

.nt-list--views {
  padding: 0;
  overflow: hidden;
  gap: 0;
}

.nt-row {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: var(--space-4);
  min-height: 52px;
  padding: var(--space-3) var(--space-4);
  border: 1px solid transparent;
  border-radius: var(--radius-panel);
  background: transparent;
  color: var(--color-text);
  font: inherit;
  text-align: left;
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.nt-row:hover {
  background: var(--color-surface-hover);
}

.nt-row.active {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  box-shadow: inset 3px 0 0 var(--color-accent);
}

.nt-kind-glyph {
  flex: 0 0 auto;
  width: 34px;
  height: 34px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-panel);
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
}

.nt-kind-glyph svg {
  width: 20px;
  height: 20px;
}

.nt-kind-glyph.branch {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.nt-kind-glyph.grommet {
  background: var(--color-success-soft);
  color: var(--color-success);
}

.nt-kind-glyph.fixed {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.nt-kind-glyph.connector {
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
}

.nt-kind-glyph--lg {
  width: 42px;
  height: 42px;
}

.nt-kind-glyph--lg svg {
  width: 24px;
  height: 24px;
}

.nt-row-text {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.nt-row-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--color-text);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
}

.nt-row-sub {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
}

.nt-kind-pill {
  flex: 0 0 auto;
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 var(--space-2);
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.nt-kind-pill.branch {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.nt-kind-pill.grommet {
  background: var(--color-success-soft);
  color: var(--color-success);
}

.nt-kind-pill.fixed {
  background: var(--color-warning-soft);
  color: var(--color-text);
}

.nt-kind-pill.connector {
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
}

.nt-row-parent {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.nt-row-tail {
  flex: 0 0 auto;
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.nt-chevron {
  color: var(--color-text-faint);
  font-size: var(--font-size-xl);
  line-height: 1;
}

.nt-empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  padding: var(--space-8) var(--space-6);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  text-align: center;
}

.nt-empty p {
  margin: 0;
  color: var(--color-text-secondary);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
}

.nt-empty-glyph {
  width: 46px;
  height: 46px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-panel);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
}

.nt-empty-glyph svg {
  width: 24px;
  height: 24px;
}

.nt-empty-glyph--soft {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.nt-side {
  flex: 0 0 auto;
  width: clamp(240px, 31%, 310px);
  min-height: 0;
  overflow: auto;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  -webkit-overflow-scrolling: touch;
}

.nt-detail {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  padding: var(--space-5);
}

.nt-detail-hero {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  min-width: 0;
}

.nt-detail-title {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 4px;
  min-width: 0;
}

.nt-detail-title b {
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--color-text);
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-bold);
}

.nt-facts {
  margin: 0;
  display: flex;
  flex-direction: column;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
}

.nt-fact {
  display: flex;
  align-items: baseline;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  border-bottom: 1px solid var(--color-border-lighter);
  font-size: var(--font-size-xs);
  line-height: var(--line-height-ui);
}

.nt-fact:last-child {
  border-bottom: 0;
}

.nt-fact dt {
  flex: 0 0 68px;
  color: var(--color-text-muted);
}

.nt-fact dd {
  flex: 1;
  min-width: 0;
  margin: 0;
  color: var(--color-text);
  font-weight: var(--font-weight-medium);
  overflow-wrap: anywhere;
}

.nt-fact-extra {
  color: var(--color-text-muted);
  font-weight: 400;
}

.nt-children {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.nt-section-label {
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0.04em;
}

.nt-child-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.nt-child {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-height: var(--control-h-xl);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text);
  font: inherit;
  font-size: var(--font-size-xs);
  text-align: left;
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.nt-child:hover {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
}

.nt-child-kind {
  flex: 0 0 auto;
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
}

.nt-child-kind.branch {
  color: var(--color-accent-soft-fg);
}

.nt-child-kind.grommet {
  color: var(--color-success);
}

.nt-child-kind.fixed {
  color: var(--color-warning);
}

.nt-child-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: var(--font-weight-medium);
}

.nt-child-length {
  flex: 0 0 auto;
  color: var(--color-text-muted);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.nt-detail-note {
  margin: 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  line-height: var(--line-height-ui);
}

.nt-detail-primary {
  align-self: flex-start;
}

.nt-detail :deep(.el-button) {
  margin-left: 0;
  height: var(--control-h-xl);
  border-radius: var(--radius-control);
  font-size: var(--font-size-xs);
}

.nt-detail :deep(.nt-detail-primary.el-button--primary.is-plain) {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
}

.nt-detail-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.nt-side-empty {
  min-height: 100%;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  padding: var(--space-8) var(--space-5);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  line-height: var(--line-height-ui);
  text-align: center;
}

.nt-side-empty p {
  margin: 0;
  color: var(--color-text-secondary);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
}

/* 走向画布：抽屉统一浮在画布右侧，不挤压画布宽度，选中时视角不跳。 */
.route-body {
  flex: 1;
  min-height: 0;
  min-width: 0;
  display: flex;
  align-items: stretch;
  gap: var(--space-3);
  padding: var(--space-4) var(--space-6) var(--space-6);
  background: var(--color-surface-subtle);
  overflow: hidden;
  position: relative;
}

.route-main {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
}

.route-drawer {
  position: absolute;
  right: var(--space-6);
  top: var(--space-4);
  bottom: var(--space-6);
  z-index: 5;
  width: min(340px, calc(100% - 32px));
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  box-shadow: var(--shadow-overlay);
}

.rd-toolbar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-bottom: 1px solid var(--color-border-subtle);
}

.rd-title {
  flex: 1;
  min-width: 0;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  letter-spacing: 0.02em;
}

.rd-tabs {
  flex: 1;
  min-width: 0;
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border-radius: var(--radius-control);
  background: var(--color-surface-muted);
}

.rd-tab {
  flex: 1;
  height: calc(var(--control-h-xl) - 4px);
  padding: 0 var(--space-3);
  border: 0;
  border-radius: calc(var(--radius-control) - 2px);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-xs);
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast), box-shadow var(--transition-fast);
}

.rd-tab:hover {
  color: var(--color-text);
}

.rd-tab.active {
  background: var(--color-surface);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.rd-close {
  flex: 0 0 auto;
  width: var(--control-h-xl);
  height: var(--control-h-xl);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: var(--radius-pill);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-xl);
  line-height: 1;
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast);
}

.rd-close:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.rd-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: var(--space-3);
  -webkit-overflow-scrolling: touch;
}

@media (max-width: 1100px) {
  .nt-view-hint {
    display: none;
  }
}

@media (max-width: 900px) {
  .route-drawer {
    position: absolute;
    right: var(--space-4);
    top: var(--space-4);
    bottom: var(--space-6);
    z-index: 5;
    width: min(340px, 86%);
    box-shadow: var(--shadow-overlay);
  }

  .nt-bar {
    padding: var(--space-3) var(--space-4);
    gap: var(--space-2);
  }

  .nt-viewbar {
    padding: var(--space-2) var(--space-4);
    gap: var(--space-2);
  }

  .nt-body,
  .route-body {
    padding: var(--space-3) var(--space-4) var(--space-4);
    gap: var(--space-2);
  }

  .nt-side {
    width: clamp(220px, 34%, 280px);
  }
}

@media (max-width: 720px) {
  .nt-body {
    flex-direction: column;
  }

  .nt-side {
    width: auto;
    flex: 0 1 auto;
    max-height: 42%;
  }

  .nt-actions {
    width: 100%;
  }
}

/* Android 平板：暖灰画布 + 浮层卡片；按钮高度统一走 --control-h-xl(36px)，
 * 分段控件内高 32px + 上下 2px 内边距，外高与按钮对齐；滚动条隐藏但保留滚动。
 * 注意：整体选择器必须完整包在 :global(...) 内，避免 scoped 编译泄漏到 html。 */
:global(html.is-android .nt-pane) {
  background: transparent;
}

:global(html.is-android .nt-bar) {
  min-height: 43px;
  padding: 5px 11px;
  gap: 8px;
  border-bottom-color: var(--and-card-line, var(--color-border-subtle));
  box-sizing: border-box;
}

:global(html.is-android .nt-ctx b) {
  font-size: var(--font-size-md);
}

:global(html.is-android .nt-actions .el-button) {
  height: var(--control-h-xl);
  padding: 0 14px;
  font-size: var(--font-size-sm);
  border-radius: var(--radius-and-bar, 12px);
}

:global(html.is-android .nt-actions .nt-icon-btn.el-button) {
  width: var(--control-h-xl);
  padding: 0;
}

:global(html.is-android .nt-segment) {
  padding: 2px;
  border-radius: var(--radius-and-bar, 12px);
}

:global(html.is-android .nt-segment-btn) {
  height: calc(var(--control-h-xl) - 4px);
  padding: 0 14px;
  font-size: var(--font-size-sm);
}

:global(html.is-android .nt-viewbar) {
  padding: 4px 11px;
  gap: 8px;
  border-bottom-color: var(--and-card-line, var(--color-border-subtle));
  box-sizing: border-box;
}

:global(html.is-android .nt-view-tabs) {
  max-width: 100%;
  padding: 2px;
  border-radius: var(--radius-and-bar, 12px);
}

:global(html.is-android .nt-view-tab) {
  height: calc(var(--control-h-xl) - 4px);
  padding: 0 14px;
  font-size: var(--font-size-sm);
}

:global(html.is-android .nt-link) {
  height: var(--control-h-xl);
  padding: 0 12px;
  font-size: var(--font-size-sm);
}

:global(html.is-android .nt-issues) {
  margin: 8px 12px 0;
}

:global(html.is-android .nt-body),
:global(html.is-android .route-body) {
  padding: 8px 8px 6px;
  gap: 8px;
}

:global(html.is-android .nt-list),
:global(html.is-android .nt-side),
:global(html.is-android .route-main),
:global(html.is-android .route-drawer) {
  border-color: var(--and-card-line, var(--color-border-subtle));
  border-radius: var(--radius-and-card, var(--radius-panel));
  box-shadow: var(--and-card-shadow, var(--shadow-sm));
}

:global(html.is-android .nt-list) {
  padding: 6px;
  gap: 4px;
}

:global(html.is-android .nt-list.nt-list--views) {
  padding: 0;
}

:global(html.is-android .nt-row) {
  min-height: 58px;
  gap: 12px;
  padding: 8px 12px;
  border-radius: var(--radius-and-bar, var(--radius-panel));
}

:global(html.is-android .nt-kind-glyph) {
  width: 38px;
  height: 38px;
  border-radius: var(--radius-and-bar, var(--radius-panel));
}

:global(html.is-android .nt-child) {
  min-height: var(--control-h-xl);
  font-size: var(--font-size-sm);
}

:global(html.is-android .nt-detail) {
  padding: 14px;
  gap: 12px;
}

:global(html.is-android .nt-detail .el-button) {
  height: var(--control-h-xl);
  padding: 0 16px;
  font-size: var(--font-size-sm);
  border-radius: var(--radius-and-bar, 12px);
}

:global(html.is-android .nt-empty) {
  padding: 20px 12px;
}

:global(html.is-android .nt-empty .el-button) {
  height: var(--control-h-xl);
  padding: 0 16px;
  border-radius: var(--radius-and-bar, 12px);
}

:global(html.is-android .nt-list),
:global(html.is-android .nt-side),
:global(html.is-android .route-main),
:global(html.is-android .rd-body) {
  -webkit-overflow-scrolling: touch;
}

:global(html.is-android .rd-toolbar) {
  padding: 8px 10px;
}

:global(html.is-android .rd-tab) {
  height: calc(var(--control-h-xl) - 4px);
  font-size: var(--font-size-sm);
}

:global(html.is-android .rd-close) {
  width: var(--control-h-xl);
  height: var(--control-h-xl);
  font-size: var(--font-size-2xl);
}

:global(html.is-android .route-drawer) {
  position: absolute;
  right: 8px;
  top: 8px;
  bottom: 8px;
  z-index: 5;
  width: min(340px, 86%);
  box-shadow: var(--shadow-overlay);
}

:global(html.is-android .nt-form-wrap) {
  left: 8px;
  top: 8px;
  width: calc(100% - 16px);
  max-height: calc(100% - 16px);
  padding: 12px;
}

:global(html.is-android .rd-body) {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 10px;
}

@media (prefers-reduced-motion: reduce) {
  .nt-segment-btn,
  .nt-view-tab,
  .nt-row,
  .nt-link,
  .nt-child,
  .rd-tab,
  .rd-close {
    transition: none;
  }
}
</style>
