<script setup lang="ts">
/**
 * 数据页（旧版 tools/pages）：左条目列表、右条目表单 + 表格。
 *
 * 表单和表格都是「改本地草稿 → 落盘」，落盘一律走 command（save_entry），
 * 前端不直接碰文件，也不复制 core 的校验/默认值规则。
 *
 * 查看（只读）/ 编辑（表单 + 可编辑表格）两态：默认查看，点「编辑」才进编辑态。
 * 快捷键 Ctrl+S 保存；条目右键：查看 / 编辑 / 历史 / 分组 / 导出 / 删除。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Clock, Plus, Refresh } from '@element-plus/icons-vue'

import {
  duplicateEntry,
  getPage,
  moveEntry,
  newEntry,
  removeEntry,
  saveEntry,
  type Entry,
  type PagePayload
} from '../api/pages'

import { useEntryDrag } from '../composables/useEntryDrag'
import { useEntrySelection } from '../composables/useEntrySelection'
import { useTableLayout } from '../composables/useTableLayout'
import { useTitleBlock } from '../composables/useTitleBlock'
import { usePageIo } from '../composables/usePageIo'
import { useEntryGroups } from '../composables/useEntryGroups'
import { usePageHistory } from '../composables/usePageHistory'
import { placeMenu } from '../ui/contextMenu'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'
import EntryForm from '../components/pages/EntryForm.vue'
import EntryList from '../components/pages/EntryList.vue'
import EntryMenu from '../components/pages/EntryMenu.vue'
import TemplateTag from '../components/pages/TemplateTag.vue'
import EntryVersionsDialog from '../components/pages/EntryVersionsDialog.vue'
import EntryTable from '../components/pages/EntryTable.vue'

const props = defineProps<{ pageName: string }>()

const app = useAppStore()

const payload = ref<PagePayload | null>(null)
/**
 * 表格那一块（`components/pages/EntryTable.vue`）的实例。
 *
 * 只有「更多 → 导入 CSV 到表格」要跨组件叫它 —— 那个入口在工具栏下拉里，
 * 表格自己的工具栏放不下（和「更多」里其它导出/导入是同一组动作）。
 */
const tablePanel = ref<InstanceType<typeof EntryTable> | null>(null)
const activeId = ref('')
const draft = ref<Entry | null>(null)
const dirty = ref(false)
const loading = ref(false)
const showTable = ref(true)
/**
 * 侧栏分组（建组 / 改名 / 删组 / 拖条目归类）。
 *
 * 具体实现搬到 `composables/useEntryGroups.ts` 了：那一块只认「页名 + 条目数组」，
 * 跟页面怎么画没关系，留在 1900 行的视图里既读不下去也没法单独想清楚。
 *
 * `entries` 在下面才算出来，所以传 getter（computed 是惰性的，真读它的时候已经就绪）。
 */
const {
  entryGroups,
  entryAssign,
  collapsedGroups,
  groupedEntries,
  addGroup,
  renameGroup,
  removeGroup,
  assignEntry,
  loadGroups
} = useEntryGroups(
  () => props.pageName,
  () => entries.value
)
// ---------------------------------------------------------------------------
// 多选删除
// ---------------------------------------------------------------------------
// 多选的状态与点击语义在 `composables/useEntrySelection`：勾一条、全选、Shift 连选
// 都是集合运算，写在视图里只能靠手点验证；这里只剩「删」。
const {
  multiMode,
  selected,
  allOn,
  toggleMulti,
  togglePick,
  toggleAll,
  onEntryClick,
  reset: resetSelection
} = useEntrySelection({
  entries: () => entries.value,
  activeId: () => activeId.value,
  suppressed: () => clickSuppressed(),
  open: (id) => void selectEntry(id)
})

async function deleteSelected() {
  const ids = [...selected.value]
  if (ids.length === 0) return
  const ok = await confirmAction(`删除选中的 ${ids.length} 条条目？\n（都会进条目回收站，可以还原）`, {
    title: '删除所选条目',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    for (const id of ids) {
      payload.value = await removeEntry(props.pageName, id)
    }
    resetSelection()
    activeId.value = payload.value?.page.条目[0]?.id ?? ''
    await selectEntry(activeId.value)
    toastOk(`已删除 ${ids.length} 条（在回收站里）`)
  } catch (err) {
    toastError(err, '批量删除失败')
  }
}

/**
 * 把一条归到某个组（空串 = 移出分组）。右键「加入分组」和拖到组标题上都走这里。
 *
 * 归进组之后顺手展开那个组：组是收起来的话，拖完屏幕上什么都没变，
 * 用户会以为拖拽又没生效。
 */
async function moveToGroup(entry: Entry, name: string) {
  if ((entryAssign.value[entry.id] ?? '') === name) return
  await assignEntry(entry.id, name)
  if (name) collapsedGroups.value[name] = false
  app.setStatus(name ? `已归入「${name}」` : `已移出分组：${entry.标题}`, 'ok')
}

/**
 * 折叠 / 展开一个组。
 *
 * 归进组之后会自动展开（见 `moveToGroup`）：组是收起来的话，拖完屏幕上什么都没变，
 * 用户会以为拖拽没生效。
 */
function toggleCollapse(name: string) {
  collapsedGroups.value[name] = !collapsedGroups.value[name]
}

// ---------------------------------------------------------------------------
// 拖动排序 / 拖动归类
// ---------------------------------------------------------------------------
// 指针事件的判定（阈值、组标题优先于条目行、落点在行前还是行后）都在
// `composables/useEntryDrag` 里，这里只接两个落点动作，并把状态交给模板画高亮。

/** 把 `id` 挪到 `targetId` 前（或后）：逐格 move，复用现有 moveEntry。 */
async function reorderTo(id: string, targetId: string, after: boolean) {
  const ids = entries.value.map((entry) => entry.id)
  const from = ids.indexOf(id)
  const to = ids.indexOf(targetId)
  if (from < 0 || to < 0) return
  let steps = to - from + (after ? 1 : 0)
  if (steps > 0) steps -= 1
  if (steps === 0) return
  try {
    const delta = steps > 0 ? 1 : -1
    for (let i = 0; i < Math.abs(steps); i += 1) {
      payload.value = await moveEntry(props.pageName, id, delta)
    }
    await selectEntry(id)
  } catch (err) {
    toastError(err, '调整顺序失败')
  }
}

const { dragId, dragOverId, dragAfter, dragOverGroup, startDrag, clickSuppressed } =
  useEntryDrag<Entry>({
    disabled: () => multiMode.value,
    groupOf: (id) => entryAssign.value[id] ?? '',
    onMoveToGroup: (entry, group) => moveToGroup(entry, group),
    onReorder: (id, targetId, after) => reorderTo(id, targetId, after)
  })

// ---------------------------------------------------------------------------
// 条目标题来源（整页统一）
// ---------------------------------------------------------------------------
// 读 `ui_extra.json` 的 `titleBlock:<页名>`，没配过就默认第一个文字类块。
// 块清单要等 `payload` 到手才有，所以传 getter。
const { titleBlock, titleCandidates, loadTitleBlock, pickTitleBlock, titleFrom } = useTitleBlock(
  () => props.pageName,
  () => payload.value?.blocks ?? []
)

/** 条目视图：查看（只读）/ 编辑。 */
const mode = ref<'view' | 'edit'>('view')

const page = computed(() => payload.value?.page ?? null)
const entries = computed(() => page.value?.条目 ?? [])

// ---------------------------------------------------------------------------
// 表格显示参数
// ---------------------------------------------------------------------------
// 列 / 行 / 列宽 / 对齐 / 合并相同都是「草稿 + 模板」的映射，在
// `composables/useTableLayout`。这里只把草稿、模板和脏标记递进去。
const {
  columns,
  rows,
  widths,
  refreshDraftWidths,
  tableKeyColumn,
  colWidth,
  rowHeight,
  tableAlign,
  showBorders,
  autoWidth,
  mergeSame,
  toggleMerge,
  toggleAutoWidth,
  openColumns,
  canTable
} = useTableLayout({
  pageName: () => props.pageName,
  payload: () => payload.value,
  draft: () => draft.value,
  mode: () => mode.value,
  markDirty
})

async function load(intentEntryId?: string) {
  // 切页/刷新前先把上一页没保存的草稿存掉。这里 `props.pageName` 可能已经是新页了，
  // 所以交给 `flushDraft`（它按 `payload` 里的旧页名落盘）；存不下就整页不动，
  // 免得把用户眼前这份草稿换成别的页的数据。
  if (!(await flushDraft())) return
  loading.value = true
  try {
    const next = await getPage(props.pageName)
    payload.value = next
    void loadTitleBlock()
    void loadGroups()
    const list = next.page.条目
    const target =
      (intentEntryId && list.find((entry) => entry.id === intentEntryId)?.id) ||
      (list.some((entry) => entry.id === activeId.value) ? activeId.value : '') ||
      list[0]?.id ||
      ''
    activeId.value = target
    await selectEntry(target)
    app.setStatus(
      `页面「${next.page.名称}」：${list.length} 条${next.template ? ` · 模板 ${next.template.名称}` : ' · 无模板'}`
    )
  } catch (err) {
    payload.value = null
    toastError(err, '读取页面失败')
  } finally {
    loading.value = false
  }
}

/**
 * 打开某一条（换草稿）。
 *
 * **切之前先把没保存的改动存掉**：编辑态点到另一条时，页面上什么都没提示，
 * 草稿一换改动就没了 —— 这是最典型的静默丢数据。存失败就不切，让用户看着草稿重试。
 */
async function selectEntry(id: string) {
  if (id !== draft.value?.id && !(await flushDraft())) return
  activeId.value = id
  const entry = entries.value.find((item) => item.id === id)
  draft.value = entry ? (JSON.parse(JSON.stringify(entry)) as Entry) : null
  dirty.value = false
  // 打开一条就是「看」：要看数据时不该先看到一堆输入框
  mode.value = 'view'
}

/**
 * 编辑 → 查看：先把改动存掉（用户的意思是「改完了，看看效果」，不该留在草稿里丢）。
 */
watch(mode, async (next, prev) => {
  if (prev === 'edit' && next === 'view' && dirty.value) {
    await commit(true)
  }
})

/** 进编辑态。 */
function startEdit() {
  if (!draft.value) return
  mode.value = 'edit'
  void refreshDraftWidths()
}

/** 放弃这一轮的改动（回到 payload 里那一份）。 */
function cancelEdit() {
  if (!draft.value) return
  const entry = entries.value.find((item) => item.id === draft.value?.id)
  draft.value = entry ? (JSON.parse(JSON.stringify(entry)) as Entry) : null
  dirty.value = false
  mode.value = 'view'
}

/** 保存并回到查看态。 */
async function saveAndView() {
  await commit()
  if (!dirty.value) mode.value = 'view'
}

/**
 * 条目内容变了：编辑态只标脏（等用户点保存 —— 不再停手自动落盘，否则「放弃改动」就点不上了）；
 * **查看态**走到这里的一定是「快速标记」类改动（知识工程块的「已校对」），直接静默存掉，不打扰用户。
 */
async function onEntryChange() {
  if (mode.value === 'edit') {
    markDirty()
    return
  }
  if (!draft.value) return
  try {
    await saveEntry(props.pageName, draft.value)
    const list = payload.value?.page.条目 ?? []
    const index = list.findIndex((item) => item.id === draft.value?.id)
    if (index >= 0) list[index] = JSON.parse(JSON.stringify(draft.value)) as Entry
    app.setStatus('已保存', 'ok')
  } catch (err) {
    toastError(err, '保存失败')
  }
}

function markDirty() {
  dirty.value = true
}

/**
 * 把草稿写回去（标题先按「标题来源块」统一）。返回是否成功：失败时调用方**必须停止后续动作**。
 * - `pageName` 默认当前页；**切页时必须显式传旧页名**——那一刻 `props.pageName` 已经是新页了。
 * - `replacePayload = false` 时只落盘、不动 `payload`（切页时 `payload` 马上要被覆盖）。
 */
async function persistDraft(pageName = props.pageName, replacePayload = true): Promise<boolean> {
  if (!draft.value) return true
  // 标题统一由「标题来源块」决定（整页一个来源）
  const derived = titleFrom(draft.value)
  if (derived) draft.value.标题 = derived
  else if (!draft.value.标题.trim()) {
    app.setStatus('标题来源块还没有内容，这条暂时叫「未命名」', 'error')
    draft.value.标题 = '未命名'
  }
  try {
    const next = await saveEntry(pageName, draft.value)
    if (replacePayload) {
      payload.value = next
      const fresh = next.page.条目.find((entry) => entry.id === draft.value?.id)
      if (fresh) draft.value = JSON.parse(JSON.stringify(fresh)) as Entry
    }
    dirty.value = false
    return true
  } catch (err) {
    toastError(err, '保存失败')
    return false
  }
}

async function commit(silent = false) {
  if (!(await persistDraft())) return
  if (!silent && draft.value) toastOk(`已保存：${draft.value.标题}`)
}

/**
 * 离开这条草稿前把没保存的改动落盘。
 *
 * 页名取 `payload` 里的而不是 `props.pageName`（切页瞬间 props 已是新页）。
 * 并发调用复用同一次落盘：后端是整页重写，两次并发写会互相覆盖。
 */
let pendingFlush: Promise<boolean> | null = null

async function flushDraft(): Promise<boolean> {
  if (!dirty.value || !draft.value) return true
  const page = payload.value?.page
  if (!page) return true
  if (!page.条目.some((entry) => entry.id === draft.value?.id)) return true
  if (pendingFlush) return pendingFlush
  pendingFlush = persistDraft(page.名称, true).finally(() => {
    pendingFlush = null
  })
  return pendingFlush
}

async function addEntry() {
  try {
    const entry = await newEntry('新条目')
    payload.value = await saveEntry(props.pageName, entry)
    activeId.value = entry.id
    await selectEntry(entry.id)
    // 新条目直接进编辑态：刚建出来就是为了填的
    startEdit()
    toastOk('已新增一条（改完记得保存）')
  } catch (err) {
    toastError(err, '新增条目失败')
  }
}

async function removeActive() {
  if (!draft.value) return
  const ok = await confirmAction(`删除条目「${draft.value.标题}」？\n（会先进条目回收站，可以还原）`, {
    title: '删除条目',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  try {
    payload.value = await removeEntry(props.pageName, draft.value.id)
    activeId.value = payload.value.page.条目[0]?.id ?? ''
    await selectEntry(activeId.value)
    toastOk('条目已删除（在回收站里）')
  } catch (err) {
    toastError(err, '删除失败')
  }
}

/**
 * 复制一条条目的副本：块值、表格、列定义全带走，只换 id 和标题。
 *
 * 不做「不保存就复制」：当前草稿还有改动时提醒先保存，避免副本和看到的对不上。
 */
async function duplicateEntryOf(entry: Entry) {
  try {
    const next = await duplicateEntry(props.pageName, entry.id)
    payload.value = next
    // core 的 `Page::add` 是 push，副本一定排在最后
    const created = next.page.条目[next.page.条目.length - 1]
    if (created) {
      activeId.value = created.id
      await selectEntry(created.id)
    }
    toastOk(`已复制为「${created?.标题 ?? '副本'}」`)
  } catch (err) {
    toastError(err, '复制条目失败')
  }
}

async function move(delta: number) {
  if (!draft.value) return
  try {
    payload.value = await moveEntry(props.pageName, draft.value.id, delta)
    await selectEntry(draft.value.id)
  } catch (err) {
    toastError(err, '移动失败')
  }
}

// ---------------------------------------------------------------------------
// 表格
// ---------------------------------------------------------------------------
// 行 / 列的增删改、右键菜单、列定义弹窗、CSV 导入都在
// `components/pages/EntryTable.vue`；它直接写这份草稿的 `表` / `表列`（和数据页
// 「整条草稿一起保存」的模型一致），改完只通知这边标脏、重算列宽。

/** 工具栏「更多 → 导入 CSV 到表格」：转给表格组件。 */
function importCsv() {
  void tablePanel.value?.importCsv()
}

// ---------------------------------------------------------------------------
// 导出 / 导入 / 删除整页
// ---------------------------------------------------------------------------
// 都在 `composables/usePageIo` 里（弹框 → command → 提示，与页面状态无关）。

const {
  exportPage: doExport,
  exportEntry: doExportEntry,
  exportFill: doExportFill,
  importFill: doImportFill,
  importEntry: doImportEntry,
  importPage: doImport,
  removePage: deletePageFile
} = usePageIo({ pageName: () => props.pageName, reload: () => load() })

/** 删整页：先确认，再交给 `usePageIo`（删完切回工具页）。 */
async function removePage() {
  if (!page.value) return
  const ok = await confirmAction(
    `删除整页「${page.value.名称}」？\n（页面、图片、模板都会进回收站）`,
    { title: '删除整页', danger: true, confirmText: '删除' }
  )
  if (ok) await deletePageFile(page.value.名称)
}

const menu = ref<{ entry: Entry; x: number; y: number } | null>(null)

// 条目历史：状态在 `usePageHistory`；还原后**不能走 `load()`**（它先 flushDraft，会盖掉刚还原的内容）
const {
  open: historyOpen,
  entry: historyEntry,
  openFor: openHistory,
  openActive: openHistoryActive,
  restored: onHistoryRestored
} = usePageHistory(
  async (entryId) => {
    dirty.value = false
    payload.value = await getPage(props.pageName)
    activeId.value = entryId
    await selectEntry(entryId)
    app.setStatus('已还原历史版本（记得保存）', 'ok')
  },
  () => payload.value?.page.条目.find((entry) => entry.id === activeId.value) ?? null
)

function onEntryContext(entry: Entry, event: MouseEvent) {
  // 菜单要夹在可视区里：点最下面那条条目时，菜单从上往下排会被窗口底边裁掉。
  // 估一个尺寸（8 项 ≈ 300px），放不下就翻到指针上方 —— 算法在 `ui/contextMenu`。
  const at = placeMenu(
    { x: event.clientX, y: event.clientY },
    { width: 200, height: 300 },
    { width: window.innerWidth, height: window.innerHeight }
  )
  menu.value = { entry, x: at.x, y: at.y }
}

function closeMenu() {
  menu.value = null
}

async function menuAct(
  kind: 'view' | 'edit' | 'up' | 'down' | 'save' | 'delete' | 'export' | string
) {
  if (kind.startsWith('group:')) {
    const target = menu.value
    menu.value = null
    if (target) await moveToGroup(target.entry, kind.slice(6))
    return
  }
  const target = menu.value
  menu.value = null
  if (!target) return
  if (kind === 'move-tip') return
  if (kind === 'view') {
    await selectEntry(target.entry.id)
    return
  }
  if (kind === 'edit') {
    await selectEntry(target.entry.id)
    mode.value = 'edit'
    return
  }
  if (kind === 'export') {
    await doExportEntry(target.entry)
    return
  }
  if (kind === 'duplicate') {
    await duplicateEntryOf(target.entry)
    return
  }
  if (kind === 'history') {
    // 历史按条目 id 取；这一条不一定已经选中，所以直接用右键的那条
    openHistory(target.entry)
    return
  }
  if (kind === 'up' || kind === 'down') {
    await selectEntry(target.entry.id)
    await move(kind === 'up' ? -1 : 1)
    return
  }
  if (kind === 'save') {
    await selectEntry(target.entry.id)
    await commit()
    return
  }
  await selectEntry(target.entry.id)
  await removeActive()
}

useHotkeys(() => [{ key: 's', ctrl: true, inEditable: true, handler: () => void commit() }])

watch(
  () => props.pageName,
  () => void load()
)

/** 关窗拦截的解绑函数（组件卸载时要摘，免得挂一串死监听）。 */
let unlistenClose: (() => void) | null = null
/** 用户已经明确「丢掉改动也要关」，别再拦第二次（见关窗回调里的说明）。 */
let forceClose = false

/**
 * 「要离开了，草稿怎么办」：有改动就先存，存不下再问一句。切条目 / 切页 / 切工具页 / 关窗口共用。
 * 存失败时**留一条出路**——否则磁盘一出错，窗口就永远关不掉。
 */
async function ensureDraftSaved(where: string): Promise<boolean> {
  if (!dirty.value) return true
  if (await flushDraft()) return true
  return confirmAction(`改动没保存成功，仍然${where}？\n（这一条的改动会丢）`, {
    title: '未保存的改动',
    danger: true,
    confirmText: `仍然${where}`
  })
}

/** 导航守卫（切工具页时被调用）。存成具名函数是为了**卸载时只注销自己那一份**：新旧视图的
 *  卸载/挂载顺序不保证，无参注销可能把刚挂上来的视图的守卫清掉。 */
const leaveGuard = () => ensureDraftSaved('离开')

onMounted(async () => {
  const intent = app.consumeNav(`page:${props.pageName}`)
  await load(intent?.entryId)
  // 切工具页会卸载这个视图，草稿跟着没 —— 交给统一的导航守卫拦一下
  setLeaveGuard(leaveGuard)
  // 关窗口时草稿还有改动 → 先存再关；拿不到窗口句柄（跑纯前端 / 权限没开）就当没这层保护
  try {
    unlistenClose = await getCurrentWindow().onCloseRequested(async (event) => {
      // `forceClose` 是「用户已经确认过要丢改动」的通行证：确认后再 `close()` 会
      // 再触发一次这个回调，脏标记那时还在，没有通行证就会反复问、窗口永远关不掉。
      if (forceClose || !dirty.value) return
      event.preventDefault()
      if (!(await ensureDraftSaved('关闭窗口'))) return
      forceClose = true
      await getCurrentWindow().close()
    })
  } catch {
    unlistenClose = null
  }
})

onBeforeUnmount(() => {
  clearLeaveGuard(leaveGuard)
  unlistenClose?.()
  unlistenClose = null
})

</script>

<template>
  <div class="view">
    <!-- 工具栏只留「常用三件」：新建 / 查看-编辑 / 刷新；其余进「更多」和条目右键菜单 -->
    <div class="toolbar">
      <strong>{{ page?.名称 ?? props.pageName }}</strong>
      <TemplateTag
        v-if="payload?.template"
        :name="payload.template.名称"
        :stem="payload.page.模板"
      />
      <el-tag v-if="payload?.template?.锁定" size="small" effect="plain">锁定</el-tag>
      <span class="sep" />
      <el-button type="primary" :icon="Plus" @click="addEntry">新建条目</el-button>
      <template v-if="draft">
        <el-radio-group v-model="mode" size="small">
          <el-radio-button value="view">查看</el-radio-button>
          <el-radio-button value="edit">编辑</el-radio-button>
        </el-radio-group>
        <el-button :icon="Clock" :disabled="!activeId" title="当前条目的历史版本" @click="openHistoryActive">
          历史
        </el-button>
        <template v-if="mode === 'edit'">
          <el-button @click="saveAndView">
            保存{{ dirty ? '（未保存）' : '' }}
          </el-button>
          <el-button text @click="cancelEdit">放弃改动</el-button>
        </template>
      </template>
      <span class="fill" />
      <el-button :icon="Refresh" @click="load()">刷新</el-button>
      <el-dropdown trigger="click">
        <el-button>更多 ▾</el-button>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item divided :disabled="!draft" @click="removeActive">
              删除条目…
            </el-dropdown-item>
            <el-dropdown-item divided @click="doExport(true)">导出 Markdown…</el-dropdown-item>
            <el-dropdown-item @click="doExport(false)">导出整页 JSON…</el-dropdown-item>
            <el-dropdown-item @click="doExportFill">导出填写用 JSON（给 AI）…</el-dropdown-item>
            <el-dropdown-item divided @click="doImportFill">导入填写结果…</el-dropdown-item>
            <el-dropdown-item @click="doImportEntry">导入条目文件…</el-dropdown-item>
            <el-dropdown-item :disabled="!canTable" @click="importCsv">导入 CSV 到表格…</el-dropdown-item>
            <el-dropdown-item @click="doImport">导入整页为新页…</el-dropdown-item>
            <el-dropdown-item divided @click="removePage">删除整页…</el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
    </div>

    <el-skeleton v-if="loading" :rows="4" animated class="pad" />
    <el-empty v-else-if="!payload" description="读不出这一页" />
    <div v-else class="body">
      <EntryList
        :entries="entries"
        :groups="groupedEntries"
        :active-id="activeId"
        :dirty="dirty"
        :multi-mode="multiMode"
        :selected="selected"
        :all-picked="allOn"
        :collapsed="collapsedGroups"
        :drag-id="dragId"
        :drag-over-id="dragOverId"
        :drag-after="dragAfter"
        :drag-over-group="dragOverGroup"
        :has-template="Boolean(payload.template)"
        @add-group="addGroup"
        @toggle-multi="toggleMulti"
        @toggle-all="toggleAll"
        @delete-selected="deleteSelected"
        @toggle-pick="togglePick"
        @toggle-collapse="toggleCollapse"
        @rename-group="renameGroup"
        @remove-group="removeGroup"
        @open="onEntryClick"
        @context="onEntryContext"
        @drag-start="startDrag"
        @click-blank="closeMenu"
      />

      <section v-if="draft" class="editor">
        <div class="editor-head">
          <!-- 查看态：标题就是一行字；编辑态才换成输入框 -->
          <h2 v-if="mode === 'view'" class="title-text">{{ draft.标题 || '（无标题）' }}</h2>
          <el-input
            v-else
            v-model="draft.标题"
            class="title-input"
            placeholder="条目标题"
            @update:model-value="markDirty()"
          />
          <span class="hint">更新于 {{ draft.更新时间 }}</span>
          <span v-if="mode === 'view'" class="hint">
            · {{ payload.blocks.length }} 个字段<template v-if="canTable">
              · 表格 {{ rows.length }} 行 × {{ columns.length }} 列</template>
          </span>
          <span class="fill" />
          <el-switch
            v-if="mode === 'edit' && canTable"
            :model-value="autoWidth"
            size="small"
            active-text="列宽自适应"
            @change="toggleAutoWidth(Boolean($event))"
          />
          <el-switch
            v-if="mode === 'edit' && canTable"
            :model-value="mergeSame"
            size="small"
            active-text="合并相同"
            title="相邻单元格文本一样时合并显示（更省眼，也更好看）"
            @change="toggleMerge(Boolean($event))"
          />
          <el-checkbox v-if="canTable" v-model="showTable">显示表格</el-checkbox>
          <!-- 条目标题整页统一取一个块的值（这是必填项） -->
          <span class="hint title-source">
            标题来自
            <el-select
              :model-value="titleBlock"
              size="small"
              class="title-pick"
              placeholder="选一个块"
              @update:model-value="pickTitleBlock(String($event ?? ''))"
            >
              <el-option
                v-for="block in titleCandidates"
                :key="block.键"
                :label="block.显示名 || block.键"
                :value="block.键"
              />
            </el-select>
          </span>
        </div>

        <div class="editor-body scroll">
          <EntryForm
            :page-name="props.pageName"
            :entry="draft"
            :blocks="payload.blocks"
            :orphans="payload.orphans.filter((o) => o.entry === draft?.id)"
            :readonly="mode === 'view'"
            @change="onEntryChange()"
          />

          <EntryTable
            v-if="canTable && showTable"
            ref="tablePanel"
            :draft="draft"
            :columns="columns"
            :mode="mode"
            :key-column="tableKeyColumn"
            :col-width="colWidth"
            :row-height="rowHeight"
            :align="tableAlign"
            :show-borders="showBorders"
            :page-name="pageName"
            :auto-width="autoWidth"
            :widths="widths"
            :merge-by-value="mergeSame"
            :open-columns="openColumns"
            @dirty="markDirty()"
            @widths-changed="refreshDraftWidths()"
          />
          <el-empty
            v-else-if="payload.blocks.length === 0"
            description="这一页的模板里没有块也没有表；到「数据模板」里改，或新建一个带块的工具页"
            :image-size="70"
          />
        </div>
      </section>
      <el-empty v-else description="左边挑一条条目" class="center" />

      <EntryMenu
        :menu="menu"
        :groups="entryGroups"
        :assign="entryAssign"
        @act="menuAct"
        @close="closeMenu"
      />

      <!-- 条目历史：每保存一次留一份旧版，可看差异、可还原 -->
      <EntryVersionsDialog
        v-if="historyEntry"
        v-model="historyOpen"
        :page-name="payload?.page.名称 ?? pageName"
        :entry-id="historyEntry.id"
        :current="draft?.id === historyEntry.id ? draft : historyEntry"
        @restored="onHistoryRestored"
      />

    </div>
  </div>
</template>

<style scoped>
.pad {
  padding: 16px;
}

.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.editor {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
}

.center {
  flex: 1;
}

.editor-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.title-text {
  margin: 0;
  font-size: 15px;
  font-weight: 700;
  color: var(--text);
  max-width: 46%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.title-input {
  max-width: 340px;
}

.title-input :deep(.el-input__inner) {
  font-size: 14px;
  font-weight: 600;
}

.editor-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
}

.title-source {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.title-pick {
  width: 150px;
}

.fill {
  flex: 1;
}
</style>
