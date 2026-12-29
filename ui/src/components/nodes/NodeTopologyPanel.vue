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
  saveHarnessTree,
  saveHarnessExtras,
  seedHarnessTree,
  type ConnectorRow,
  type SegmentTableRow,
  type TreeDoc
} from '../../api/harness'
import { openTreeWindow } from '../../api/boardWindow'
import { useTreeDraft, type TreePick } from '../../composables/useTreeDraft'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { incomingOf, mergeLength } from '../../ui/harnessTree'
import {
  branchPointWarnings,
  childCountOf,
  topologyRows
} from '../../ui/nodeModule'
import {
  TOPOLOGY_VIEW_OPTIONS,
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
      return '走向是唯一结构编辑器；拖节点改上级，右侧抽屉改属性和工艺附件'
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
const branchWarnings = computed(() =>
  branchPointWarnings(nodes.value, segments.value, props.connectors)
)
const routeProblems = computed(() => {
  // 有未保存改动时后端的旧问题清单已经过期，只显示本地能确定的；没改过才合并后端结果。
  const lines = dirty.value
    ? [...issues.value, ...branchWarnings.value]
    : [...backendProblems.value, ...issues.value, ...branchWarnings.value]
  return [...new Set(lines)]
})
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
  if (shownView.value === 'route' && next !== null && drawerTab.value === null) drawerTab.value = 'props'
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
    loading.value = false
    creating.value = false
    return
  }
  loading.value = true
  try {
    const doc = await harnessTree(id)
    if (seq !== loadSeq) return
    load(doc)
    savedSegmentTable.value = []
    creating.value = false
    drawerTab.value = null
  } catch (err) {
    if (seq !== loadSeq) return
    clear()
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
    if (payload.mode === 'parent' && payload.kind === '分支点') {
      const parent = nodes.value.find((item) => item.id === payload.parentId)
      if (parent?.kind === '分支点' && childCountOf(nodes.value, segments.value, parent.id) === 0) {
        toastError(
          '这个分支点目前还没有其他下级，直接再串一个分支点只会得到一进一出的过道。先给它挂一个接插件或另一条去向，再在这里续接分支点。',
          '新建分支点'
        )
        return
      }
    }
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
  <div class="nt-pane">
    <div class="nt-bar">
      <div class="nt-ctx">
        <b>{{ panelTitle }}</b>
        <span class="nt-meta">
          {{ rows.length }} 个拓扑节点 · {{ connectorNodeCount }} 个接插件节点
        </span>
        <span v-if="dirty" class="nt-dirty">有未保存的结构改动</span>
      </div>
      <span class="fill" />
      <el-button
        size="small"
        :icon="RefreshLeft"
        :disabled="!canUndo"
        title="撤销（Ctrl+Z）"
        @click="undo()"
      />
      <el-button
        size="small"
        :icon="RefreshRight"
        :disabled="!canRedo"
        title="重做（Ctrl+Shift+Z）"
        @click="redo()"
      />
      <el-button size="small" :icon="Plus" :disabled="loading" @click="startCreate">
        {{ creating ? '收起新建' : '新建节点' }}
      </el-button>
      <template v-if="shownView === 'route'">
        <el-button
          size="small"
          :class="{ active: drawerTab === 'props' }"
          title="打开 / 收起节点和分支段属性"
          @click="toggleDrawer('props')"
        >属性</el-button>
        <el-button
          size="small"
          :class="{ active: drawerTab === 'extras' }"
          title="打开 / 收起工艺与附件"
          @click="toggleDrawer('extras')"
        >工艺与附件</el-button>
        <el-button
          v-if="!standalone && allowMultiWindow !== false"
          size="small"
          title="在单独一个窗口里打开走向（可拖到副屏）"
          @click="openInWindow"
        >独立窗口</el-button>
      </template>
      <el-button
        size="small"
        type="primary"
        :loading="busy"
        :disabled="!dirty || loading"
        @click="save"
      >
        保存走向
      </el-button>
    </div>

    <div v-if="!routeOnly" class="nt-sub">
      <span>{{ shownView === 'route' ? '走向画布是唯一的结构编辑入口；清单 / 树形 / 正交拓扑 / 路径链 / 卡片用于查看和定位。' : '清单、树形、正交拓扑等用于查看和定位；新建、换上级、删除统一在「走向」里完成。' }}</span>
      <span class="fill" />
      <button type="button" class="nt-link" @click="emit('open-harness')">
        接插件节点（{{ connectorNodeCount }}）→ 线束清单
      </button>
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
      <span class="fill" />
      <span v-if="viewHint" class="nt-view-hint">{{ viewHint }}</span>
    </div>

    <div v-if="shownView === 'route' && creating" class="nt-form-wrap">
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

    <!-- 走向：主画布 + 右侧抽屉 -->
    <div v-if="shownView === 'route'" class="route-body">
      <div class="route-main">
        <TreeCanvas
          :nodes="nodes"
          :segments="segments"
          :problems="routeProblems"
          :connectors="connectors"
          :busy="busy || loading"
          :editable="true"
          :selected-id="selectedId"
          @seed="seed"
          @pick="pickFromCanvas"
          @move="moveFromCanvas"
        />
      </div>

      <aside v-if="drawerTab" class="route-drawer" aria-label="走向侧边面板">
        <header class="rd-head">
          <div class="rd-tabs" role="tablist" aria-label="走向侧边面板">
            <button
              type="button"
              role="tab"
              class="rd-tab"
              :class="{ active: drawerTab === 'props' }"
              :aria-selected="drawerTab === 'props'"
              @click="drawerTab = 'props'"
            >属性</button>
            <button
              type="button"
              role="tab"
              class="rd-tab"
              :class="{ active: drawerTab === 'extras' }"
              :aria-selected="drawerTab === 'extras'"
              @click="drawerTab = 'extras'"
            >工艺与附件</button>
          </div>
          <span class="fill" />
          <button type="button" class="rd-close" title="收起侧边面板" @click="drawerTab = null">×</button>
        </header>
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

    <!-- 查看视图：清单 / 树形 / 正交拓扑 / 路径链 / 表格 / 分组卡片 -->
    <template v-else>
      <div v-if="shownIssues.length" class="nt-issues">
        <div v-for="issue in shownIssues" :key="issue">{{ issue }}</div>
      </div>

      <div v-if="loading" class="nt-empty">正在读取走向节点…</div>

      <div v-else-if="!nodes.length" class="nt-empty">
        <p>这条线束还没有走向节点。</p>
        <p class="nt-empty-sub">
          拓扑节点挂在走向树上：先按接插件铺一版初始走向，或新建一个起点节点，再回来加分支点 / 过孔 / 固定点。
        </p>
        <div class="nt-empty-ops">
          <el-button
            v-if="connectors.length && connectors.every((item) => item.id.trim() !== '')"
            size="small"
            type="primary"
            :loading="busy"
            @click="seed"
          >按接插件铺一版</el-button>
          <el-button size="small" @click="openInRoute('')">去走向编辑</el-button>
        </div>
      </div>

      <div v-else class="nt-body">
        <div class="nt-list">
          <template v-if="shownView === 'list'">
            <button
              v-for="row in rows"
              :key="row.id"
              type="button"
              class="nt-row"
              :class="{ active: selectedId === row.id }"
              :style="{ paddingLeft: `${12 + row.depth * 14}px` }"
              @click="selectNode(row.id)"
            >
              <span class="nt-kind">{{ row.kind }}</span>
              <span class="nt-name">{{ row.name }}</span>
              <span class="nt-subtext">
                {{ row.parentId ? `上级：${row.parentName}` : '起点' }} · 下级 {{ row.childCount }}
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
              <div class="nt-detail-head">
                <b>{{ selectedTopologyRow.name }}</b>
                <span class="nt-kind">{{ selectedTopologyRow.kind }}</span>
              </div>
              <dl>
                <dt>上级</dt><dd>{{ selectedTopologyRow.parentName || '（起点）' }}</dd>
                <dt>下级数</dt><dd>{{ selectedTopologyRow.childCount }}</dd>
              </dl>
              <p class="nt-detail-note">查看视图只读；修改结构请进入走向画布。</p>
              <el-button size="small" type="primary" plain @click="openInRoute(selectedTopologyRow.id)">
                在走向中编辑
              </el-button>
            </div>
          </template>
          <template v-else-if="selectedConnectorNode">
            <div class="nt-detail">
              <div class="nt-detail-head">
                <b>{{ selectedConnectorNode.name || selectedConnectorNode.connector || '接插件节点' }}</b>
                <span class="nt-kind">接插件</span>
              </div>
              <p class="nt-detail-note">接插件节点只读，孔位与配对在线束清单里维护；走向里的位置挂接可在「走向」中调整。</p>
              <el-button size="small" plain @click="emit('open-harness')">去线束清单</el-button>
            </div>
          </template>
          <div v-else class="nt-side-empty">
            在主视图点选节点查看详情，或切到「走向」画布编辑结构。
          </div>
        </aside>
      </div>
    </template>
  </div>
</template>

<style scoped>
.nt-pane { flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.nt-bar { flex: 0 0 auto; display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); padding: var(--space-3) var(--space-4); border-bottom: 1px solid var(--color-border-subtle); background: var(--color-surface-subtle); }
.nt-ctx { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); min-width: 0; }
.nt-ctx b { font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); color: var(--color-text); }
.nt-meta { color: var(--color-text-muted); font-size: var(--font-size-xs); }
.nt-dirty { padding: 0 var(--space-2); border-radius: var(--radius-pill); background: var(--color-warning-soft); color: var(--color-warning); font-size: var(--font-size-2xs); }
.fill { flex: 1; }
.nt-sub { flex: 0 0 auto; display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); padding: var(--space-2) var(--space-4); border-bottom: 1px solid var(--color-border-subtle); background: var(--color-surface); color: var(--color-text-muted); font-size: var(--font-size-xs); }
.nt-link { padding: 0; border: 0; background: transparent; color: var(--color-accent); font: inherit; font-size: var(--font-size-xs); cursor: pointer; }
.nt-link:hover { text-decoration: underline; }
.nt-viewbar { flex: 0 0 auto; display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); padding: var(--space-2) var(--space-4); border-bottom: 1px solid var(--color-border-subtle); background: var(--color-surface-subtle); }
.nt-view-tabs { display: flex; align-items: center; gap: 2px; max-width: 100%; overflow-x: auto; scrollbar-width: none; }
.nt-view-tabs::-webkit-scrollbar { display: none; }
.nt-view-tab { flex: 0 0 auto; height: var(--control-h-xl); padding: 0 var(--space-4); border: 1px solid transparent; border-radius: var(--radius-control); background: transparent; color: var(--color-text-muted); font: inherit; font-size: var(--font-size-xs); cursor: pointer; white-space: nowrap; transition: background var(--transition-fast), color var(--transition-fast), border-color var(--transition-fast); }
.nt-view-tab:hover { background: var(--color-surface-hover); color: var(--color-text); }
.nt-view-tab.active { border-color: var(--color-accent-border); background: var(--color-surface); color: var(--color-accent-soft-fg); font-weight: var(--font-weight-semibold); }
.nt-view-hint { color: var(--color-text-muted); font-size: var(--font-size-xs); }
.nt-form-wrap { flex: 0 0 auto; padding: var(--space-3) var(--space-4); border-bottom: 1px solid var(--color-border-subtle); background: var(--color-surface); }
.nt-issues { flex: 0 0 auto; max-height: 96px; overflow: auto; padding: var(--space-2) var(--space-4); border-bottom: 1px solid var(--color-danger-soft); background: var(--color-danger-soft); color: var(--color-danger); font-size: var(--font-size-xs); line-height: var(--line-height-ui); }
.nt-empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: var(--space-2); padding: var(--space-6); color: var(--color-text-secondary); font-size: var(--font-size-sm); text-align: center; }
.nt-empty p { margin: 0; }
.nt-empty-sub { max-width: 540px; color: var(--color-text-muted); font-size: var(--font-size-xs); }
.nt-empty-ops { display: flex; align-items: center; flex-wrap: wrap; justify-content: center; gap: var(--space-2); margin-top: var(--space-2); }
.nt-body { flex: 1; min-height: 0; display: flex; align-items: stretch; gap: var(--space-3); padding: var(--space-3); }
.nt-list { flex: 1; min-width: 0; min-height: 0; overflow: auto; display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-2); border: 1px solid var(--color-border-subtle); border-radius: var(--radius-panel); background: var(--color-surface); }
.nt-row { flex: 0 0 auto; display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 2px var(--space-2); align-items: center; padding: var(--space-2) var(--space-3); border: 1px solid transparent; border-radius: var(--radius-control); background: transparent; color: var(--color-text); font: inherit; text-align: left; cursor: pointer; }
.nt-row:hover { background: var(--color-surface-hover); }
.nt-row.active { border-color: var(--color-accent-border); background: var(--color-accent-soft-subtle); }
.nt-kind { padding: 0 var(--space-2); border-radius: var(--radius-pill); background: var(--color-surface-muted); color: var(--color-text-secondary); font-size: var(--font-size-2xs); white-space: nowrap; }
.nt-row.active .nt-kind { background: var(--color-accent-soft); color: var(--color-accent-soft-fg); }
.nt-name { font-size: var(--font-size-sm); font-weight: var(--font-weight-medium); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.nt-subtext { grid-column: 1 / -1; color: var(--color-text-muted); font-size: var(--font-size-2xs); }
.nt-list-empty { padding: var(--space-4); color: var(--color-text-muted); font-size: var(--font-size-xs); line-height: var(--line-height-ui); }
.nt-side { width: min(360px, 42%); min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; border: 1px solid var(--color-border-subtle); border-radius: var(--radius-panel); background: var(--color-surface); }
.nt-side-empty { flex: 1; display: flex; align-items: center; justify-content: center; padding: var(--space-4); color: var(--color-text-muted); font-size: var(--font-size-xs); line-height: var(--line-height-ui); text-align: center; }
.nt-detail { padding: var(--space-4); display: flex; flex-direction: column; gap: var(--space-3); overflow: auto; }
.nt-detail-head { display: flex; align-items: center; gap: var(--space-2); flex-wrap: wrap; }
.nt-detail-head b { font-size: var(--font-size-md); overflow-wrap: anywhere; }
.nt-detail dl { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: var(--space-2) var(--space-3); margin: 0; font-size: var(--font-size-sm); }
.nt-detail dt { color: var(--color-text-muted); }
.nt-detail dd { margin: 0; color: var(--color-text); overflow-wrap: anywhere; }
.nt-detail-note { margin: 0; color: var(--color-text-muted); font-size: var(--font-size-xs); line-height: var(--line-height-ui); }

/* 走向：画布铺满，属性 / 工艺附件按需进入右侧抽屉 */
.route-body { flex: 1; min-height: 0; min-width: 0; display: flex; position: relative; overflow: hidden; background: var(--color-surface); }
.route-main { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.route-main > :first-child { flex: 1; min-height: 0; }
.route-drawer { flex: 0 0 340px; width: min(340px, 34%); min-height: 0; display: flex; flex-direction: column; overflow: hidden; border-left: 1px solid var(--color-border-subtle); background: var(--color-surface); z-index: 4; }
.rd-head { flex: 0 0 auto; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-2) var(--space-2) var(--space-3); border-bottom: 1px solid var(--color-border-subtle); background: var(--color-surface-subtle); }
.rd-tabs { display: flex; align-items: center; gap: 2px; min-width: 0; overflow-x: auto; scrollbar-width: none; }
.rd-tabs::-webkit-scrollbar { display: none; }
.rd-tab { flex: 0 0 auto; height: var(--control-h-md); padding: 0 var(--space-3); border: 1px solid transparent; border-radius: var(--radius-control); background: transparent; color: var(--color-text-muted); font: inherit; font-size: var(--font-size-xs); white-space: nowrap; cursor: pointer; }
.rd-tab:hover { background: var(--color-surface-hover); color: var(--color-text); }
.rd-tab.active { border-color: var(--color-accent-border); background: var(--color-surface); color: var(--color-accent-soft-fg); font-weight: var(--font-weight-semibold); }
.rd-close { flex: 0 0 auto; width: 30px; height: 30px; border: 0; border-radius: var(--radius-control); background: transparent; color: var(--color-text-muted); font-size: 20px; line-height: 1; cursor: pointer; }
.rd-close:hover { background: var(--color-surface-hover); color: var(--color-text); }
.rd-body { flex: 1; min-height: 0; overflow: auto; -webkit-overflow-scrolling: touch; overscroll-behavior: contain; }
.rd-empty { padding: var(--space-5) var(--space-4); color: var(--color-text-muted); font-size: var(--font-size-xs); line-height: var(--line-height-ui); text-align: center; }

/* 安卓平板即使视口宽于 900px，也让走向画布独占主区，属性 / 工艺附件从右侧覆盖进入。 */
:global(html.is-android .route-drawer) {
  position: absolute;
  top: 0;
  right: 0;
  bottom: 0;
  width: min(340px, 86%);
  box-shadow: var(--shadow-lg, 0 8px 28px rgba(0, 0, 0, 0.16));
}
:global(html.is-android .rd-body) { -webkit-overflow-scrolling: touch; overscroll-behavior: contain; }

@media (max-width: 900px) {
  .nt-bar,
  .nt-sub,
  .nt-viewbar { padding: var(--space-2) var(--space-3); }
  .nt-view-hint { display: none; }
  .nt-body { flex-direction: column; gap: var(--space-2); padding: var(--space-2); }
  .nt-list { flex: 1 1 45%; }
  .nt-side { width: auto; flex: 1 1 55%; }
  .route-drawer { position: absolute; top: 0; right: 0; bottom: 0; width: min(340px, 86%); box-shadow: var(--shadow-lg, 0 8px 28px rgba(0, 0, 0, 0.16)); }
}
</style>
