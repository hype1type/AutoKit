<script setup lang="ts">
/**
 * 线束清单的「走向」分区：只改走向结构（分支点、段长、方向），不再兼看整束线束图。
 *
 * 图纸已经搬到「图纸」工作台（原理图 / 线束图 / 出图）。这里只保留**输入数据**的编辑：
 * 走向树决定线长与路径，改完保存后线束图和出图会按新数据重算。
 *
 * 分工：
 * - `TreeCanvas`：可编辑的走向结构图（拖节点 = 换上级、点选、滚轮缩放）；
 * - `TreeInspector`：改节点属性 / 段长 / 方向，不再承担画板职责。
 */
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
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
import { useTreeDraft } from '../../composables/useTreeDraft'
import { incomingOf, mergeLength } from '../../ui/harnessTree'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import TreeCanvas from './TreeCanvas.vue'
import TreeInspector from './TreeInspector.vue'
import TreeExtrasPanel from './TreeExtrasPanel.vue'

const props = withDefaults(defineProps<{
  harnessId: string
  /** 线束「编号 + 名称」：独立窗口的标题用它，空就只写「走向」。 */
  title?: string
  /** 线束里的接插件（节点要指过去，面板里也要选）。 */
  connectors: ConnectorRow[]
  /** 线束本体存过一次就 +1：接插件可能被删了，走向要重读才能报出悬空引用。 */
  reloadKey?: number
  /** 当前分区是否可见：`v-show` 下仍挂载，隐藏时不抢键盘快捷键。 */
  active?: boolean
  /** 本编辑器已经跑在独立窗口里：不再显示「独立窗口」按钮（避免自己再开自己）。 */
  standalone?: boolean
  /** 是否允许「独立窗口」入口（Android 单窗口传 false）。 */
  allowMultiWindow?: boolean
}>(), { allowMultiWindow: true })

const emit = defineEmits<{
  saved: []
  /** 节点 / 分支段 / 问题数：父的标签角标与「完成度」用（不复制这里的判定）。 */
  summary: [{ nodes: number; segments: number; problems: number }]
}>()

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
  move: moveNode,
  unparent,
  add,
  remove,
  patchNode,
  patchSegment,
  setExtras,
  pick
} = useTreeDraft(() => props.connectors)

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
const segmentTable = computed(() => (dirty.value ? localSegmentTable.value : savedSegmentTable.value.length > 0 ? savedSegmentTable.value : localSegmentTable.value))

function onExtras(patch: {
  fixedPoints?: typeof fixedPoints.value
  protections?: typeof protections.value
  attachments?: typeof attachments.value
}): void {
  setExtras(patch)
}
const busy = ref(false)
const loading = ref(false)
const inspectRef = ref<HTMLElement | null>(null)
/** 检查器高度：0 = 自动（最多 44%），拖过分隔条之后用像素。 */
const inspectH = ref(0)

let splitFrom: { y: number; h: number } | null = null

function onSplitDown(event: PointerEvent): void {
  splitFrom = { y: event.clientY, h: inspectRef.value?.clientHeight ?? 160 }
  window.addEventListener('pointermove', onSplitMove)
  window.addEventListener('pointerup', onSplitUp, { once: true })
  event.preventDefault()
}

function onSplitMove(event: PointerEvent): void {
  if (splitFrom === null) return
  inspectH.value = Math.min(420, Math.max(96, splitFrom.h + (splitFrom.y - event.clientY)))
}

function onSplitUp(): void {
  splitFrom = null
  window.removeEventListener('pointermove', onSplitMove)
}

const selectedKind = computed<'node' | 'edge' | ''>(() => picked.value?.kind ?? '')
const selectedId = computed(() => picked.value?.id ?? '')

/**
 * 结构图上要显示的问题。
 *
 * 有未保存改动时不显示后端那份：那是**上一次保存时**算的，改完就旧了 ——
 * 拿旧问题指着一棵新树，比不显示更误导。本地能看出来的（多个起点、孤立节点）照显。
 */
const problems = computed(() => {
  const lines = dirty.value ? issues.value : [...backendProblems.value, ...issues.value]
  return [...new Set(lines)]
})

async function reload(): Promise<void> {
  if (!props.harnessId) {
    clear()
    return
  }
  loading.value = true
  try {
    load(await harnessTree(props.harnessId))
    savedSegmentTable.value = []
  } catch (err) {
    clear()
    toastError(err, '读走向')
  } finally {
    loading.value = false
  }
}

onMounted(() => {
  void reload()
  window.addEventListener('keydown', onKeyDown)
})
onUnmounted(() => window.removeEventListener('keydown', onKeyDown))
watch(() => [props.harnessId, props.reloadKey], reload)

/**
 * 走向编辑区的键盘：`Delete` 删选中、`Ctrl+Z` 撤销、`Ctrl+Shift+Z` / `Ctrl+Y` 重做、
 * `Esc` 取消选中。
 *
 * 三条约束：
 * 1. **分区不可见就不抢键** —— 线束清单用 `v-show` 保留草稿，隐藏时按 Delete 不能误删走向；
 * 2. **在输入框里打字时不抢** —— 改长度时按退格会把节点删了，那是最气人的一种 bug；
 * 3. 删节点走 `removeNodeAt`：它先问合并后多长，不能从键盘绕过去。
 */
function onKeyDown(event: KeyboardEvent): void {
  if (props.active === false) return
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

/**
 * 结构里只数「走向节点」。
 *
 * 并接点在 core 里也是 `Node`，和接插件、分支点挤在 `meta.json` 的同一个数组里，
 * 但它没有段、不参与走向（图上不画）。混进这个数里，人看到「151 节点」会以为
 * 走向里真有 151 个点 —— 实际是 52 个走向节点 + 99 个压接点。
 */
const spliceCount = computed(
  () => nodes.value.filter((node) => node.kind === '并接点' || node.kind === 'splice').length
)
const treeCount = computed(() => nodes.value.length - spliceCount.value)

/** 摘要往上报一次：标签角标要「这个分区几个节点、几处事」，但判定只在这里做。 */
watch(
  () => [treeCount.value, segments.value.length, problems.value.length],
  () =>
    emit('summary', {
      nodes: treeCount.value,
      segments: segments.value.length,
      problems: problems.value.length
    }),
  { immediate: true }
)

/**
 * 铺 / 重铺走向。
 *
 * 两种情况必须分开：
 * - 空树：直接铺，什么都不用问；
 * - 已有走向：这是**推倒重来**，分支点、段长、方向全会没。确认框要把代价说清楚，
 *   并且只有点了确认才带 `force`。
 *
 * 还有一个坑：本地 `nodes` 可能已经是空的（人删光了还没保存），后端却不空。
 * 这时前端不该自己判断「有没有走向」—— 先按非 force 试一次，后端说「已经有走向了」
 * 就补一个确认框再带 force 来一遍。状态以盘上那份为准，不由界面猜。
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
    toastOk('已按接插件重铺：分支点与段长清掉了，接插件节点 id 没动')
  } catch (err) {
    // 前端以为空、盘上其实有：问一句再强制来一次
    if (!errorText(err).includes('已经有走向')) {
      toastError(err, '铺走向')
      return
    }
    busy.value = false
    if (!(await confirmReseed())) return
    busy.value = true
    try {
      load(await seedHarnessTree(props.harnessId, true))
      toastOk('已按接插件重铺：分支点与段长清掉了，接插件节点 id 没动')
    } catch (again) {
      toastError(again, '重铺走向')
    }
  } finally {
    busy.value = false
  }
}

/** 重铺前的确认：把要丢的东西点名，别让人以为是「再排一遍」。 */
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
  busy.value = true
  try {
    const doc: TreeDoc = await saveHarnessTree(
      props.harnessId,
      nodes.value,
      segments.value
    )
    // 存回来的 id 是正式的（`n-0007`）：必须用后端那份覆盖，不然接着加节点会重号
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
    // 后端的问题清单比前端全（环、多上级、悬空边），原样抛出来，别自己编
    toastError(err, '存走向')
  } finally {
    busy.value = false
  }
}

function move(payload: { id: string; parentId: string }): void {
  const issue = moveNode(payload.id, payload.parentId)
  if (issue) toastError(issue, '换上级')
}

/**
 * 在单独窗口里打开走向（可拖到副屏，主窗口继续填接插件 / 导线表）。
 * 项目 id 必须显式传过去：独立窗口是新的 JS 上下文，当前项目带不过去。
 */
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

function addRoot(): void {
  add('分支点', selectedKind.value === 'node' ? selectedId.value : null)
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
 * 删节点前先问一句 —— 因为「删一个点」实际动的是三条边。
 *
 * 删的是中间的节点时，它的下级要挂到它的上级（子树不断），连到它的那两段并成一段、
 * 长度相加：一棵 1400mm 的段删掉中间那个分支点，还是 1400mm，不是「长度未填」。
 * 这句话得提前讲清楚，否则人看到长度变了会以为算错了，或者以为删点会连带删掉下游。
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
</script>

<template>
  <div class="pane">
    <div class="bar">
      <div class="ctx">
        <span class="hint">走向树决定线长与路径；图由孔位 + 导线 + 走向树现算，不存坐标</span>
        <span v-if="loading" class="hint">读取走向…</span>
        <span v-if="dirty" class="dirty">有未保存的结构改动</span>
      </div>
      <div class="ops">
        <span class="dcount">
          {{ treeCount }} 节点 / {{ segments.length }} 段
          <span v-if="spliceCount" class="dsub">（另有 {{ spliceCount }} 个并接点在「节点」模块）</span>
        </span>
        <span class="sep" />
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
        <el-button size="small" :icon="Plus" @click="addRoot">加节点</el-button>
        <el-button
          v-if="!standalone && allowMultiWindow !== false"
          size="small"
          title="在单独一个窗口里打开走向（可拖到副屏，主窗口继续填数据）"
          @click="openInWindow"
        >独立窗口</el-button>
        <el-button size="small" type="primary" :loading="busy" :disabled="!dirty" @click="save">
          保存走向
        </el-button>
      </div>
    </div>

    <div class="body">
      <TreeCanvas
        :nodes="nodes"
        :segments="segments"
        :problems="problems"
        :connectors="connectors"
        :busy="busy || loading"
        :editable="true"
        :selected-id="selectedKind ? selectedId : ''"
        @seed="seed"
        @pick="pick($event)"
        @move="move"
      />

      <div class="hsplit" title="拖动改检查器高度" @pointerdown="onSplitDown" />

      <div
        ref="inspectRef"
        class="inspect-wrap"
        :style="inspectH > 0 ? { height: `${inspectH}px`, maxHeight: `${inspectH}px` } : {}"
      >
        <TreeInspector
          :nodes="nodes"
          :segments="segments"
          :connectors="connectors"
          :selected-id="selectedId"
          :selected-kind="selectedKind"
          @patch-node="patchNode(selectedId, $event)"
          @patch-segment="patchSegment(selectedId, $event.lengthMm, $event.lengthSrc, $event.dir)"
          @move-to="move({ id: selectedId, parentId: $event })"
          @unparent="unparent(selectedId)"
          @remove="removeNodeAt(selectedId)"
          @remove-edge="removeEdge"
          @add-child="add($event, selectedId)"
        />
        <TreeExtrasPanel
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
    </div>
  </div>
</template>

<style scoped>
.pane {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  flex: 1;
}

.bar {
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
  min-height: 36px;
  padding: 4px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.ctx {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px;
  font-size: var(--font-size-sm);
  color: var(--muted);
}

.hint {
  color: var(--hint-text);
}

.dirty {
  color: var(--card-title-warn);
}

.ops {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: 4px;
}

.dcount {
  font-size: var(--font-size-xs);
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.dsub {
  margin-left: 2px;
}

.sep {
  width: 1px;
  height: 18px;
  background: var(--border);
  margin: 0 2px;
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.body > :first-child {
  flex: 1;
  min-height: 0;
}

/* 检查器上边界：拖它改高度（96–420），不用时是自动（最多 44%）。
   做 11px 而不是 1px：这条线是整块走向区里唯一的「把手」，太细了根本抓不住。 */
.hsplit {
  flex: 0 0 11px;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--panel);
  cursor: row-resize;
  touch-action: none;
}

/* Android 平板：横向分割条加高，手指才捏得住 */
html.is-android .hsplit {
  flex-basis: 20px;
}

.hsplit::before {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  top: 0;
  height: 1px;
  background: var(--border);
}

.hsplit::after {
  content: '';
  width: 34px;
  height: 3px;
  border-radius: var(--radius-micro);
  background: var(--border);
}

.hsplit:hover::after {
  background: var(--accent);
}

.inspect-wrap {
  flex: 0 0 auto;
  max-height: 44%;
  min-height: 104px;
  overflow: auto;
  background: var(--panel);
}
</style>