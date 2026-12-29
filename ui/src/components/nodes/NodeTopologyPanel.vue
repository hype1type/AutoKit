<script setup lang="ts">
/**
 * 节点模块的「拓扑节点」页签。
 *
 * 走 `harnessTree` / `saveHarnessTree`，只管理走向树里的分支点 / 过孔 / 固定点：
 * - 接插件节点不在这里编辑，只作为上级候选与只读计数出现；
 * - 并接点仍归 `WireDoc.splices`，在本模块的「并接点」页签维护；
 * - 分支段长度 / 段固定点（卡扣、扎带、支架）仍在线束清单 → 走向里维护。
 *
 * 新建与删除都复用 `useTreeDraft` / `harnessTree` 的规则，不在视图里另写一套。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Plus, RefreshLeft, RefreshRight } from '@element-plus/icons-vue'

import {
  harnessTree,
  saveHarnessTree,
  seedHarnessTree,
  type ConnectorRow
} from '../../api/harness'
import { useTreeDraft, type TreePick } from '../../composables/useTreeDraft'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import { incomingOf, mergeLength } from '../../ui/harnessTree'
import {
  TOPOLOGY_KINDS,
  isTopologyKind,
  topologyRows
} from '../../ui/nodeModule'
import {
  TOPOLOGY_VIEW_OPTIONS,
  type TopologyViewMode
} from '../../ui/nodeTopologyViews'
import TreeInspector from '../harness/TreeInspector.vue'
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

const props = defineProps<{
  harnessId: string
  connectors: ConnectorRow[]
}>()

const emit = defineEmits<{
  'update:dirty': [value: boolean]
  'update:count': [value: number]
  saved: []
  'edit-tree': []
  'open-harness': []
}>()

const tree = useTreeDraft(() => props.connectors)
const {
  nodes,
  segments,
  problems: backendProblems,
  picked,
  dirty,
  canUndo,
  canRedo,
  issues,
  load,
  clear,
  add,
  remove,
  split,
  patchNode,
  move,
  unparent,
  undo,
  redo,
  pick
} = tree

const loading = ref(false)
const busy = ref(false)
const creating = ref(false)
const viewMode = ref<TopologyViewMode>('list')
const nonListView = computed<Exclude<TopologyViewMode, 'list'>>(() =>
  viewMode.value === 'list' ? 'tree' : viewMode.value
)
const viewHint = computed(() => {
  switch (viewMode.value) {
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
    default:
      return ''
  }
})

const allowedKinds = [...TOPOLOGY_KINDS]
const selectedId = computed(() => (picked.value?.kind === 'node' ? picked.value.id : ''))
const selectedNode = computed(() => {
  const node = nodes.value.find((item) => item.id === selectedId.value)
  return node && isTopologyKind(node.kind) ? node : undefined
})
const rows = computed(() => topologyRows(nodes.value, segments.value, props.connectors))
const connectorNodeCount = computed(
  () => nodes.value.filter((node) => node.kind === '接插件').length
)
const canSeed = computed(
  () =>
    nodes.value.length === 0 &&
    props.connectors.length > 0 &&
    props.connectors.every((item) => item.id.trim() !== '')
)
const shownIssues = computed(() => {
  if (issues.value.length) return issues.value
  return dirty.value ? [] : backendProblems.value
})

watch(
  dirty,
  (value) => emit('update:dirty', value),
  { immediate: true }
)
watch(
  () => rows.value.length,
  (value) => emit('update:count', value),
  { immediate: true }
)

let loadSeq = 0

async function reload(): Promise<void> {
  const id = props.harnessId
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
    creating.value = false
  } catch (err) {
    if (seq !== loadSeq) return
    clear()
    toastError(err, '读走向')
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

onMounted(() => void reload())
onBeforeUnmount(() => emit('update:dirty', false))
watch(() => props.harnessId, () => void reload())

async function seed(): Promise<void> {
  if (!props.harnessId || busy.value) return
  busy.value = true
  try {
    const doc = await seedHarnessTree(props.harnessId, false)
    load(doc)
    toastOk('已按接插件铺一版走向，可以接着加分支点 / 过孔 / 固定点')
  } catch (err) {
    toastError(err, '铺走向')
  } finally {
    busy.value = false
  }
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

function selectNode(id: string): void {
  const next: TreePick = id ? { kind: 'node', id } : null
  pick(next)
}

async function removeNodeAt(id: string): Promise<void> {
  const node = nodes.value.find((item) => item.id === id)
  if (!node) return
  const into = incomingOf(segments.value, id)
  const out = segments.value.filter((segment) => segment.from === id && segment.to !== id)
  const name = node.name || node.id

  let message = `删除节点「${name}」？`
  if (into === null) {
    message +=
      out.length > 0
        ? `\n它是起点：删掉后下面 ${out.length} 个节点会各自成为起点，保存时会报「多个起点」。`
        : '\n它是起点也是末端，删掉后这条走向就空了。'
  } else if (out.length === 0) {
    message += '\n它是末端：删掉后上级那一段保持原样，长度不变。'
  } else {
    const merged = mergeLength(into, out[0])
    const lengthText =
      merged.lengthMm === null
        ? '合并后的段长度会清空（有一段没填长度）'
        : `合并后的段长 = ${into.lengthMm ?? 0} + ${out[0].lengthMm ?? 0} = ${merged.lengthMm} mm`
    message +=
      `\n它是中间节点：${out.length} 个下级会挂到它的上级下面；` +
      `进入的段和通往「${out[0].to}」的段会合并，${lengthText}。`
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

function addChildNode(kind: string): void {
  if (!selectedId.value) return
  add(kind, selectedId.value)
}

function moveSelected(parentId: string): void {
  if (!selectedId.value) return
  const problem = move(selectedId.value, parentId)
  if (problem) toastError(problem, '换上级')
}

async function save(): Promise<void> {
  if (!props.harnessId || busy.value) return
  if (issues.value.length) {
    toastError(issues.value[0], `走向有 ${issues.value.length} 处问题`)
    return
  }
  busy.value = true
  try {
    const doc = await saveHarnessTree(props.harnessId, nodes.value, segments.value)
    load(doc)
    toastOk('拓扑节点已保存')
    emit('saved')
  } catch (err) {
    toastError(err, '保存拓扑节点')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="nt-pane">
    <div class="nt-bar">
      <div class="nt-ctx">
        <b>拓扑节点</b>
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
      <el-button
        size="small"
        :icon="Plus"
        :disabled="loading"
        @click="creating = !creating"
      >
        {{ creating ? '收起新建' : '新建节点' }}
      </el-button>
      <el-button size="small" @click="emit('edit-tree')">走向编辑</el-button>
      <el-button
        size="small"
        type="primary"
        :loading="busy"
        :disabled="!dirty || loading"
        @click="save"
      >
        保存拓扑
      </el-button>
    </div>

    <div class="nt-sub">
      <span>只管理走向树里的分支点 / 过孔 / 固定点；段固定点（卡扣 / 扎带等）仍在线束清单 → 走向里维护。</span>
      <span class="fill" />
      <button type="button" class="nt-link" @click="emit('open-harness')">
        接插件节点（{{ connectorNodeCount }}）→ 线束清单
      </button>
    </div>

    <div class="nt-viewbar">
      <div class="nt-view-tabs" role="tablist" aria-label="拓扑节点视图">
        <button
          v-for="option in TOPOLOGY_VIEW_OPTIONS"
          :key="option.id"
          type="button"
          role="tab"
          class="nt-view-tab"
          :class="{ active: viewMode === option.id }"
          :aria-selected="viewMode === option.id"
          @click="viewMode = option.id"
        >
          {{ option.label }}
        </button>
      </div>
      <span class="fill" />
      <span v-if="viewHint" class="nt-view-hint">{{ viewHint }}</span>
    </div>

    <NodeCreateForm
      v-if="creating"
      :nodes="nodes"
      :segments="segments"
      :connectors="connectors"
      :busy="busy"
      :preferred-parent-id="selectedId"
      @create="createNode"
      @cancel="creating = false"
    />

    <div v-if="shownIssues.length" class="nt-issues">
      <div v-for="issue in shownIssues" :key="issue">{{ issue }}</div>
    </div>

    <div v-if="loading" class="nt-empty">正在读取走向节点…</div>

    <div v-else-if="!nodes.length" class="nt-empty">
      <p>这条线束还没有走向节点。</p>
      <p class="nt-empty-sub">
        拓扑节点挂在走向树上：先按接插件铺一版初始走向，或点上方「新建节点」先建一个起点节点，再回来加分支点 / 过孔 / 固定点。
      </p>
      <div class="nt-empty-ops">
        <el-button
          v-if="canSeed"
          size="small"
          type="primary"
          :loading="busy"
          @click="seed"
        >
          按接插件铺一版
        </el-button>
        <el-button size="small" @click="emit('edit-tree')">去走向编辑</el-button>
      </div>
    </div>

    <div v-else class="nt-body">
      <div class="nt-list">
        <template v-if="viewMode === 'list'">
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
            目前只有接插件节点，还没有分支点 / 过孔 / 固定点。点上方「新建节点」挂到接插件下面。
          </div>
        </template>
        <NodeTopologyViews
          v-else
          :view="nonListView"
          :rows="rows"
          :nodes="nodes"
          :segments="segments"
          :connectors="connectors"
          :selected-id="selectedId"
          @select="selectNode"
        />
      </div>

      <aside class="nt-side">
        <TreeInspector
          v-if="selectedId && selectedNode"
          :nodes="nodes"
          :segments="segments"
          :connectors="connectors"
          :selected-id="selectedId"
          selected-kind="node"
          :allowed-kinds="allowedKinds"
          hint="改上级＝换挂接；类型只开放分支点 / 过孔 / 固定点。段长与段固定点仍在线束清单 → 走向里维护。"
          @patch-node="patchNode(selectedId, $event)"
          @move-to="moveSelected"
          @unparent="unparent(selectedId)"
          @remove="removeNodeAt(selectedId)"
          @add-child="addChildNode"
        />
        <div v-else class="nt-side-empty">
          在主视图点节点查看 / 修改属性；切换视图后选中状态保持同步。
        </div>
      </aside>
    </div>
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
@media (max-width: 900px) {
  .nt-bar,
  .nt-sub,
  .nt-viewbar { padding: var(--space-2) var(--space-3); }
  .nt-view-hint { display: none; }
  .nt-body { flex-direction: column; gap: var(--space-2); padding: var(--space-2); }
  .nt-list { flex: 1 1 45%; }
  .nt-side { width: auto; flex: 1 1 55%; }
}
</style>
