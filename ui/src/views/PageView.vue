<script setup lang="ts">
/**
 * 数据页（旧版 tools/pages）。
 *
 * 左：条目列表，右：条目表单 + 表格。
 * 表单和表格都是「改本地草稿 → 落盘」，落盘一律走 command（save_entry），
 * 前端不直接碰文件，也不复制 core 的校验/默认值规则。
 *
 * 条目分两种视图（旧版也是这样）：**查看**（只读，值直接排出来）和**编辑**\n * （表单 + 可编辑表格）。默认打开是查看，点「编辑」才进编辑态，保存后回到查看。\n *\n * 快捷键：Ctrl+S 保存当前条目；条目右键菜单：查看 / 编辑 / 加入分组 / 导出 / 删除。\n * 条目顺序靠**拖动**（指针事件），多选后可以批量删除。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { save as saveDialogFn, open as openDialogFn } from '@tauri-apps/plugin-dialog'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Plus, Refresh } from '@element-plus/icons-vue'

import {
  deletePage,
  exportPageJsonFile,
  exportPageMarkdownFile,
  exportPageFill,
  entryWidths,
  exportSingleEntry,
  duplicateEntry,
  getPage,
  importEntryFile,
  importPageFile,
  importPageFill,
  moveEntry,
  newEntry,
  removeEntry,
  saveEntry,
  type ColumnDef,
  type Entry,
  type PagePayload,
  type TableRow
} from '../api/pages'
import { parseCsv } from '@virt-table/vanilla/sheet-import'

import { copyText } from '../api/clipboard'
import { TITLE_EXCLUDED } from '../ui/blockKinds'
import { useEntryGroups } from '../composables/useEntryGroups'
import { readTextFile } from '../api/system'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'
import DataTable from '../components/DataTable.vue'
import EntryForm from '../components/pages/EntryForm.vue'

const props = defineProps<{ pageName: string }>()

const app = useAppStore()

const payload = ref<PagePayload | null>(null)
/** 表格组件实例：复制框选区域要读它的选区。 */
const tableRef = ref<InstanceType<typeof DataTable> | null>(null)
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
const multiMode = ref(false)
const selected = ref(new Set<string>())

function toggleMulti() {
  multiMode.value = !multiMode.value
  if (!multiMode.value) selected.value = new Set()
}

function togglePick(entry: Entry, on: boolean) {
  const next = new Set(selected.value)
  if (on) next.add(entry.id)
  else next.delete(entry.id)
  selected.value = next
}

function toggleAll(on: boolean) {
  selected.value = on ? new Set(entries.value.map((entry) => entry.id)) : new Set()
}

/** 点条目：多选模式下是勾选（Shift 连选），平时是打开。 */
function onEntryClick(entry: Entry, event: MouseEvent) {
  if (!multiMode.value) {
    if (!suppressClick) void selectEntry(entry.id)
    return
  }
  if (event.shiftKey && activeId.value) {
    const ids = entries.value.map((item) => item.id)
    const from = ids.indexOf(activeId.value)
    const to = ids.indexOf(entry.id)
    if (from >= 0 && to >= 0) {
      const next = new Set(selected.value)
      for (let i = Math.min(from, to); i <= Math.max(from, to); i += 1) next.add(ids[i])
      selected.value = next
      return
    }
  }
  togglePick(entry, !selected.value.has(entry.id))
}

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
    selected.value = new Set()
    multiMode.value = false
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

// ---------------------------------------------------------------------------
// 拖动排序（指针事件：WebView2 里 HTML5 拖放不可靠）
// ---------------------------------------------------------------------------
const dragId = ref('')
const dragOverId = ref('')
const dragAfter = ref(false)
/**
 * 松手时会落到哪个组（`null` = 没压在组标题上）。
 *
 * 用 `null` 而不是空串：空串是「未分组」这个**真实存在**的组名，
 * 两者必须能区分开，否则拖到「未分组」标题上会被当成「没拖到组上」。
 */
const dragOverGroup = ref<string | null>(null)
/** 刚拖完的那一下 click 要吞掉，否则会顺手打开条目。 */
let suppressClick = false

/**
 * 条目拖拽。**一套指针事件管两种落点**：
 *
 * - 压在别的条目行上 → 上下排序（`reorderTo`）
 * - 压在组标题上 → 整条归到那个组（`moveToGroup`）
 *
 * 为什么不用 HTML5 的 `dragstart` / `drop`：WebView2 里那套不可靠，而且一旦给行加
 * `draggable="true"` 就会吃掉 pointer 事件，两个机制互相打架。之前组标题上挂的
 * `@drop` 从来没触发过，就是这个原因——所以这里只留指针这一套。
 */
function startDrag(entry: Entry, event: PointerEvent) {
  if (multiMode.value) return
  const target = event.target as HTMLElement | null
  if (event.button !== 0 || target?.closest('.pick, .el-checkbox, .group-head')) return
  const startX = event.clientX
  const startY = event.clientY
  let active = false
  const move = (moveEvent: PointerEvent) => {
    if (!active) {
      if (Math.abs(moveEvent.clientY - startY) + Math.abs(moveEvent.clientX - startX) < 5) return
      active = true
      dragId.value = entry.id
    }
    const under = document.elementFromPoint(moveEvent.clientX, moveEvent.clientY)
    // 组标题优先于条目行：压上标题就整条归组，不再算排序落点
    const head = under?.closest('.group-head') as HTMLElement | null
    if (head) {
      dragOverGroup.value = head.dataset.group ?? ''
      dragOverId.value = ''
      return
    }
    dragOverGroup.value = null
    const row = under?.closest('.entry') as HTMLElement | null
    if (!row) return
    const id = row.dataset.id ?? ''
    if (!id || id === entry.id) {
      dragOverId.value = ''
      return
    }
    const rect = row.getBoundingClientRect()
    dragOverId.value = id
    dragAfter.value = moveEvent.clientY > rect.top + rect.height / 2
  }
  const up = async () => {
    window.removeEventListener('pointermove', move)
    window.removeEventListener('pointerup', up)
    const targetId = dragOverId.value
    const after = dragAfter.value
    const group = dragOverGroup.value
    const moved = active
    dragId.value = ''
    dragOverId.value = ''
    dragOverGroup.value = null
    if (!moved) return
    suppressClick = true
    setTimeout(() => (suppressClick = false), 120)
    if (group !== null) {
      await moveToGroup(entry, group)
      return
    }
    if (!targetId) return
    // 落在别的组的条目上 = 既想进那个组、又想排在那一条旁边。
    // 只排序不改组的话，条目会从眼睛里「消失」（跑到原来的组里重新排），
    // 所以这里先把组跟上。
    const targetGroup = entryAssign.value[targetId] ?? ''
    if (targetGroup !== (entryAssign.value[entry.id] ?? '')) {
      await moveToGroup(entry, targetGroup)
    }
    await reorderTo(entry.id, targetId, after)
  }
  window.addEventListener('pointermove', move)
  window.addEventListener('pointerup', up)
}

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
/**
 * 条目标题来自哪个块（**整页统一**，必填）。
 *
 * 存 `ui_extra.json` 的 `titleBlock:<页名>`：core 的 Template / UiState 都没有这个字段，
 * 塞进去会在下次保存时被丢掉。没配过就默认第一个「文字类」块，保证总有一个来源。
 */
const titleBlock = ref('')
const titleKey = computed(() => `titleBlock:${props.pageName}`)
/** 能当标题来源的块（图片 / 复制 / 脚本 / CATIA宏这类不算）。 */
const titleCandidates = computed(() =>
  (payload.value?.blocks ?? []).filter((block) => !TITLE_EXCLUDED.includes(block.类型))
)

async function loadTitleBlock() {
  const candidates = titleCandidates.value
  try {
    const saved = await uiExtraGet<string>(titleKey.value)
    if (saved && candidates.some((block) => block.键 === saved)) {
      titleBlock.value = saved
      return
    }
  } catch {
    /* 读不到就走默认 */
  }
  const fallback = candidates[0]?.键 ?? ''
  titleBlock.value = fallback
  if (fallback) void uiExtraSet(titleKey.value, fallback)
}

async function pickTitleBlock(key: string) {
  titleBlock.value = key
  try {
    await uiExtraSet(titleKey.value, key)
    app.setStatus(`条目标题改为取自「${key}」`, 'ok')
  } catch (err) {
    toastError(err, '保存标题来源失败')
  }
}

/** 按「标题来源块」算这一条的标题；块里没内容返回空串。 */
function titleFrom(entry: Entry): string {
  const key = titleBlock.value
  if (!key) return ''
  const value = entry.块?.[key]
  if (value == null) return ''
  if (Array.isArray(value)) return value.map((item) => String(item)).join(' ').trim()
  if (typeof value === 'object') {
    const record = value as Record<string, unknown>
    return String(record.零件编号 ?? record.文件名 ?? '').trim()
  }
  return String(value).trim()
}
/** 条目视图：查看（只读）/ 编辑。 */
const mode = ref<'view' | 'edit'>('view')

const page = computed(() => payload.value?.page ?? null)
const entries = computed(() => page.value?.条目 ?? [])

const columns = computed<ColumnDef[]>(() => {
  if (!draft.value || !payload.value) return []
  // 编辑态 + 模板开了「列不固定」：用**草稿里这一条自己的列**。
  // 否则刚加的列要等保存后才出现，看着像「加了没反应」。
  if (mode.value === 'edit' && tableDef.value?.列不固定 && draft.value.表列?.length) {
    return draft.value.表列
  }
  return payload.value.columns[draft.value.id] ?? []
})

const rows = computed<TableRow[]>(() => draft.value?.表?.行 ?? [])

/**
 * 编辑态当场重算的列宽。
 *
 * payload.widths 是按**已保存**的条目算的；编辑态刚拨「列宽自适应」还没保存时，
 * 那份不会变，看着就像开关没反应。所以切开关 / 进编辑态时用 entry_widths 重算一份。
 */
const draftWidths = ref<number[] | null>(null)

const widths = computed<number[]>(() => {
  if (!draft.value) return []
  if (mode.value === 'edit' && draftWidths.value) return draftWidths.value
  return payload.value?.widths[draft.value.id] ?? []
})

/** 按当前草稿重算列宽（切「列宽自适应」、进编辑态时调）。 */
async function refreshDraftWidths() {
  if (!draft.value || mode.value !== 'edit') {
    draftWidths.value = null
    return
  }
  try {
    draftWidths.value = await entryWidths(props.pageName, draft.value)
  } catch {
    draftWidths.value = null
  }
}

const tableKeyColumn = computed(
  () => draft.value?.行键列 || payload.value?.template?.表?.行键列 || ''
)
const tableDef = computed(() => payload.value?.template?.表 ?? null)
const colWidth = computed(() => draft.value?.表列宽 || tableDef.value?.统一列宽 || 0)
const rowHeight = computed(() => draft.value?.表行高 || tableDef.value?.行高 || 0)
const tableAlign = computed(() => draft.value?.表对齐 || tableDef.value?.内容对齐 || '居左')
const showBorders = computed(() => tableDef.value?.显示表格线 !== false)
const autoWidth = computed(() => draft.value?.表自适应列宽 === true)
/**
 * 相同文本的相邻单元格合并显示。
 *
 * 存哪：core 的 Entry.table 是个自由 JSON（core 只读其中的 行），所以把
 * 合并相同 记在这份数据里 —— 跟着条目一起导出 / 导入，换台机器也还在。
 */
const mergeSame = computed(() => draft.value?.表?.合并相同 !== false)

function toggleMerge(value: boolean) {
  if (!draft.value) return
  if (!draft.value.表) draft.value.表 = { 行: [] }
  draft.value.表.合并相同 = value
  markDirty()
}
const openColumns = computed(() => tableDef.value?.列不固定 === true)
const canTable = computed(() => columns.value.length > 0)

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
 * 编辑 → 查看：先把改动存掉。
 *
 * 用户拨到「查看」表达的是「我改完了，看看效果」，不该把改动留在草稿里丢掉；
 * 这条 watch 兜住所有切法（顶部单选、快捷键、撤销后再切）。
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

/** 表格「列宽自适应」是**这一条**的显示偏好（core 存在条目上，不在模板里）。 */
function toggleAutoWidth(value: boolean) {
  if (!draft.value) return
  draft.value.表自适应列宽 = value
  markDirty()
  void refreshDraftWidths()
}

/**
 * 编辑态里改一下 → 标脏。
 *
 * 不再「停手 0.9 秒自动落盘」：现在有「查看 / 编辑」两态，自动落盘会让
 * 「放弃改动」根本点不上（点开时已经存进去了）。保存只走 Ctrl+S / 保存按钮。
 */
/**
 * 条目内容变了。
 *
 * 编辑态只标脏（等用户点保存）；**查看态**不会有别的编辑入口，走到这里的一定是
 * 「快速标记」类改动（知识工程块的「已校对」），直接静默存掉，不打扰用户。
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
 * 把草稿写回去（标题先按「标题来源块」统一）。
 *
 * - `pageName` 默认当前页；**切页时必须显式传旧页名**——切页那一刻 `props.pageName`
 *   已经变成新页了，拿它去存会把旧页的草稿写进新页。
 * - `replacePayload = false` 时只落盘、不动 `payload`（切页时 `payload` 马上要被覆盖）。
 *
 * 返回是否成功：失败时调用方**必须停止后续动作**（比如别切条目），否则草稿就丢了。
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
 * 离开这条草稿之前，把没保存的改动落盘。
 *
 * 页名取 `payload` 里的而不是 `props.pageName`：切页的瞬间 props 已经指向新页了。
 * 草稿对应的条目不在当前页里（已经切过页 / 条目被删）时直接放行，没什么可救的。
 *
 * 落盘期间有第二个调用进来（手快连点两条）就复用它那一次，不要并发写同一页：
 * 后端的保存是「整页重写」，两次并发写会互相覆盖，还可能各自读到半份文件。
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

function onCellEdit(edit: { rowIndex: number; key: string; value: string }) {
  // 只读态（或者刚切回查看）不该再改数据：表格已经重建过，这里是兜底
  if (!draft.value || mode.value !== 'edit') return
  const list = draft.value.表?.行
  if (!list) return
  const row = list[edit.rowIndex]
  if (!row) return
  row[edit.key] = edit.value
  markDirty()
}

/**
 * 导入 CSV 到表格（编辑态）。
 *
 * 解析用库自带的 `parseCsv`（纯逻辑、会嗅分隔符，中文 Excel 的分号 / 制表符也认）；
 * 读文件借后端 `read_text_file`（前端拿不到文件系统）。
 * 对齐规则：CSV 首行是表头 → 按**表头文字**对到当前列；看不出表头就按列顺序灌。
 */
async function doImportCsv() {
  if (!draft.value || mode.value !== 'edit') {
    app.setStatus('先切到编辑态再导入', 'error')
    return
  }
  try {
    const picked = await openDialogFn({
      multiple: false,
      filters: [{ name: 'CSV / TSV', extensions: ['csv', 'tsv', 'txt'] }]
    })
    if (!picked || Array.isArray(picked)) return
    const text = await readTextFile(picked)
    const grid = parseCsv(text)
    if (grid.length === 0) {
      app.setStatus('这个文件里没有可读的行', 'error')
      return
    }
    if (!draft.value) {
      app.setStatus('先切到编辑态再导入', 'error')
      return
    }
    const header = grid[0].map((cell) => String(cell ?? '').trim())
    const byTitle = columnTitleMap()
    const looksLikeHeader = header.some((cell) => byTitle.has(cell))
    const body = looksLikeHeader ? grid.slice(1) : grid

    // CSV 比表宽就**自动加列**（模板允许改列时）：按 CSV 表头当列名，
    // 这样导一份比现有表宽的文件不用先手工加列。
    const width = Math.max(header.length, ...body.map((line) => line.length))
    if (openColumns.value) {
      const used = new Set((draft.value.表列 ?? []).map((column) => column.键))
      for (let index = draft.value.表列?.length ?? 0; index < width; index += 1) {
        let key = looksLikeHeader && header[index] ? header[index] : `新列${index + 1}`
        if (used.has(key)) {
          let n = 2
          while (used.has(`${key}${n}`)) n += 1
          key = `${key}${n}`
        }
        used.add(key)
        draft.value.表列 = draft.value.表列 ?? []
        draft.value.表列.push({
          键: key,
          表头: [key],
          单位: '',
          类型: '文字',
          对齐: '',
          宽度: 0
        })
        for (const row of tableRows()) row[key] = ''
        byTitle.set(key, key)
      }
    }

    const cols = columns.value
    if (cols.length === 0) {
      app.setStatus('这一条还没有表列，先在模板里定义列', 'error')
      return
    }
    // 表头 → 列键；对不上的列留空（不硬塞到别的列里）
    const order: string[] = looksLikeHeader
      ? header.map((title) => byTitle.get(title) ?? '')
      : cols.map((column) => column.键)

    const list = tableRows()
    let filled = 0
    for (const line of body) {
      if (line.every((cell) => String(cell ?? '').trim() === '')) continue
      const row: TableRow = {}
      for (const column of cols) row[column.键] = ''
      line.forEach((cell, index) => {
        const key = order[index]
        if (!key) return
        row[key] = cell == null ? '' : String(cell)
      })
      list.push(row)
      filled += 1
    }
    markDirty()
    await refreshDraftWidths()
    toastOk(`已导入 ${filled} 行${looksLikeHeader ? '（按表头对齐）' : '（按列顺序）'}`)
  } catch (err) {
    toastError(err, '导入 CSV 失败')
  }
}

/**
/** 表头文字 → 列键（导入对齐用）。 */
function columnTitleMap(): Map<string, string> {
  const map = new Map<string, string>()
  for (const column of columns.value) {
    const title = (column.表头 ?? []).join(' ').trim()
    if (title) map.set(title, column.键)
    map.set(column.键, column.键)
  }
  return map
}

/**
 * 复制表格内容：有框选就复制框选那一片，没有就复制右键点到的那一行
 * （TSV，粘到 Excel 直接成表；剪贴板走后端命令，见 DataTable 的注释）。
 */
async function copyTableSelection() {
  const rowIndex = cellMenu.value?.rowIndex ?? -1
  const text = tableRef.value?.selectionText() || tableRef.value?.rowText(rowIndex) || ''
  if (!text) {
    app.setStatus('先在表格里点一格（或拖一片）再复制', 'error')
    return
  }
  try {
    await copyText(text)
    const lines = text.split('\n').length
    toastOk(`已复制 ${lines} 行（Tab 分隔，可直接粘进 Excel）`)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

// ---- 表格行 ----
/** 表格里当前「有身份」的那一行：右键过的，或最近点过的那一行。 */
const activeRow = ref(-1)

function tableRows(): TableRow[] {
  if (!draft.value) return []
  if (!draft.value.表) draft.value.表 = { 行: [] }
  if (!draft.value.表.行) draft.value.表.行 = []
  return draft.value.表.行
}

/** 在 `index` 位置插一行（-1 / 超界 = 追加到末尾）。 */
function insertRowAt(index: number) {
  if (!draft.value || mode.value !== 'edit') return
  const list = tableRows()
  const row: TableRow = {}
  for (const column of columns.value) row[column.键] = ''
  const at = index < 0 || index > list.length ? list.length : index
  list.splice(at, 0, row)
  activeRow.value = at
  markDirty()
}

/** 复制这一行（整行的值照抄）。 */
function duplicateRowAt(index: number) {
  if (!draft.value || mode.value !== 'edit') return
  const list = tableRows()
  const source = list[index]
  if (!source) return
  const copy: TableRow = { ...source }
  list.splice(index + 1, 0, copy)
  activeRow.value = index + 1
  markDirty()
}

function deleteRowAt(index: number) {
  if (!draft.value || mode.value !== 'edit') return
  const list = tableRows()
  if (index < 0 || index >= list.length) return
  list.splice(index, 1)
  activeRow.value = -1
  markDirty()
}

/** 「＋行」：追加到末尾；「－行」：删掉当前选中的那一行（没选就删最后一行）。 */
function addRow() {
  insertRowAt(-1)
}

function removeRow() {
  const list = tableRows()
  if (list.length === 0) return
  const index = activeRow.value >= 0 && activeRow.value < list.length ? activeRow.value : list.length - 1
  deleteRowAt(index)
}

// ---- 表格列（只有模板开了「列不固定」才能改） ----
/** index >= 0 = 改这一列；insertAt >= 0 = 在这之前插一列。 */
const columnDialog = ref<{
  open: boolean
  index: number
  insertAt: number
  form: ColumnForm | null
}>({
  open: false,
  index: -1,
  insertAt: -1,
  form: null
})

interface ColumnForm extends ColumnDef {
  /** 表头在弹窗里写一行，多段用 `/` 分隔。 */
  表头文本: string
}

const columnAligns = ['', '居左', '居中', '居右']

/** 打开列弹窗：`index >= 0` 改这一列；`insertAt >= 0` 在它前面插一列；都传 -1 = 追加到末尾。 */
function openColumnDialog(index = -1, insertAt = -1) {
  if (!draft.value || mode.value !== 'edit') return
  const existing = index >= 0 ? draft.value.表列?.[index] : undefined
  if (existing) {
    columnDialog.value = {
      open: true,
      index,
      insertAt: -1,
      form: {
        ...JSON.parse(JSON.stringify(existing)),
        表头文本: (existing.表头 ?? []).join(' / ')
      }
    }
    return
  }
  const used = new Set((draft.value.表列 ?? []).map((column) => column.键))
  let key = '新列'
  let n = 2
  while (used.has(key)) key = `新列${n++}`
  columnDialog.value = {
    open: true,
    index: -1,
    insertAt,
    form: { 键: key, 表头: [key], 表头文本: key, 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }
  }
}

function confirmColumn() {
  const { index, insertAt, form } = columnDialog.value
  if (!draft.value || !form) return
  const column: ColumnDef = {
    键: form.键.trim(),
    表头: form.表头文本
      .split('/')
      .map((part) => part.trim())
      .filter(Boolean),
    单位: form.单位.trim(),
    类型: form.类型,
    对齐: form.对齐,
    宽度: Number(form.宽度) || 0
  }
  if (!column.键) {
    app.setStatus('列的「键」不能空', 'error')
    return
  }
  if (!column.表头.length) column.表头 = [column.键]
  if (!draft.value.表列) draft.value.表列 = []
  const duplicate = draft.value.表列.some((item, at) => item.键 === column.键 && at !== index)
  if (duplicate) {
    app.setStatus(`列键「${column.键}」已经有一列用了`, 'error')
    return
  }
  if (index >= 0) {
    // 改键要连数据一起搬（否则原来的值全变孤儿）
    const previous = draft.value.表列[index]
    draft.value.表列[index] = column
    if (previous && previous.键 !== column.键) {
      for (const row of tableRows()) {
        if (row[previous.键] !== undefined) {
          row[column.键] = row[previous.键]
          delete row[previous.键]
        }
      }
    }
  } else if (insertAt >= 0) {
    // 插到指定位置（左插 / 右插都走这里）
    draft.value.表列.splice(insertAt, 0, column)
    for (const row of tableRows()) row[column.键] = ''
  } else {
    draft.value.表列.push(column)
    for (const row of tableRows()) row[column.键] = ''
  }
  columnDialog.value = { open: false, index: -1, insertAt: -1, form: null }
  markDirty()
  void refreshDraftWidths()
}

async function deleteColumnAt(index: number) {
  if (!draft.value?.表列 || mode.value !== 'edit') return
  const column = draft.value.表列[index]
  if (!column) return
  const ok = await confirmAction(`删掉列「${column.键}」？这一列的数据会一起丢掉。`, {
    title: '删列',
    danger: true,
    confirmText: '删除'
  })
  if (!ok) return
  draft.value.表列.splice(index, 1)
  for (const row of tableRows()) delete row[column.键]
  markDirty()
  void refreshDraftWidths()
}

// ---- 表格右键菜单 ----
const cellMenu = ref<{ rowIndex: number; colKey: string; header: boolean; x: number; y: number } | null>(null)

function onCellContext(payload: { rowIndex: number; colKey: string; header: boolean; x: number; y: number }) {
  // 查看态也弹：只留「复制选中区域」——看数据时最常干的就是把它复制出去
  activeRow.value = payload.rowIndex
  cellMenu.value = payload
}

function closeCellMenu() {
  cellMenu.value = null
}

/** 右键菜单里的动作：行操作 + 列操作（列操作只在「列不固定」时出现）。 */
async function cellMenuAct(
  kind:
    | 'insert-above'
    | 'insert-below'
    | 'duplicate'
    | 'delete-row'
    | 'insert-left'
    | 'insert-right'
    | 'edit-column'
    | 'delete-column'
) {
  const target = cellMenu.value
  cellMenu.value = null
  if (!target) return
  const index = target.rowIndex
  // 点的是表格空白处（没有具体行列）：插到末尾
  const hasRow = index >= 0
  if (kind === 'insert-above') return insertRowAt(hasRow ? index : -1)
  if (kind === 'insert-below') return insertRowAt(hasRow ? index + 1 : -1)
  if (kind === 'duplicate') return duplicateRowAt(hasRow ? index : -1)
  if (kind === 'delete-row') return deleteRowAt(hasRow ? index : -1)
  const colIndex = (draft.value?.表列 ?? []).findIndex((column) => column.键 === target.colKey)
  if (kind === 'insert-left') {
    // 表头右键也行：插到这一列前面
    openColumnDialog(-1, colIndex >= 0 ? colIndex : (draft.value?.表列?.length ?? 0))
    return
  }
  if (kind === 'insert-right') {
    openColumnDialog(-1, colIndex >= 0 ? colIndex + 1 : (draft.value?.表列?.length ?? 0))
    return
  }
  if (kind === 'edit-column') {
    if (colIndex >= 0) openColumnDialog(colIndex)
    return
  }
  if (colIndex >= 0) await deleteColumnAt(colIndex)
}

async function doExport(markdown: boolean) {
  try {
    const path = await saveDialogFn({
      defaultPath: markdown ? `${props.pageName}.md` : `${props.pageName}.json`,
      filters: markdown
        ? [{ name: 'Markdown', extensions: ['md'] }]
        : [{ name: 'JSON', extensions: ['json'] }]
    })
    if (!path) return
    const bytes = markdown
      ? await exportPageMarkdownFile(props.pageName, path)
      : await exportPageJsonFile(props.pageName, path)
    toastOk(`已导出：${path}（${bytes} 字节）`)
  } catch (err) {
    toastError(err, '导出失败')
  }
}

async function doExportEntry(entry: Entry) {
  try {
    const path = await saveDialogFn({
      defaultPath: `${entry.标题 || '条目'}.json`,
      filters: [{ name: '条目 JSON', extensions: ['json'] }]
    })
    if (!path) return
    const bytes = await exportSingleEntry(props.pageName, entry.id, path)
    toastOk(`已导出这一条：${path}（${bytes} 字节）`)
  } catch (err) {
    toastError(err, '导出条目失败')
  }
}

/** 导出「填写用」JSON：字段骨架 + 现有数据，交给 AI 填。 */
async function doExportFill() {
  try {
    const path = await saveDialogFn({
      defaultPath: `${props.pageName}-填写用.json`,
      filters: [{ name: 'JSON', extensions: ['json'] }]
    })
    if (!path) return
    const bytes = await exportPageFill(props.pageName, path)
    toastOk(`已导出填写用 JSON：${path}（${bytes} 字节）`)
  } catch (err) {
    toastError(err, '导出填写用 JSON 失败')
  }
}

/** 导入填写结果：就地写回本页（不另存新页）。 */
async function doImportFill() {
  try {
    const picked = await openDialogFn({
      multiple: false,
      filters: [{ name: 'JSON', extensions: ['json'] }]
    })
    if (!picked || Array.isArray(picked)) return
    const [updated, added, skipped] = await importPageFill(props.pageName, picked)
    await load()
    if (updated === 0 && added === 0) {
      app.setStatus(`没有可写回的数据（跳过 ${skipped} 条空行）`, 'error')
      return
    }
    toastOk(`已写回 ${updated} 条 · 新增 ${added} 条${skipped ? ` · 跳过 ${skipped} 条` : ''}`)
  } catch (err) {
    toastError(err, '导入填写结果失败')
  }
}

/** 导入一条条目文件。 */
async function doImportEntry() {
  try {
    const picked = await openDialogFn({
      multiple: false,
      filters: [{ name: '条目 JSON', extensions: ['json'] }]
    })
    if (!picked || Array.isArray(picked)) return
    const message = await importEntryFile(props.pageName, picked)
    await load()
    toastOk(message)
  } catch (err) {
    toastError(err, '导入条目失败')
  }
}

async function doImport() {
  try {
    const picked = await openDialogFn({
      multiple: false,
      filters: [
        { name: '页面 JSON', extensions: ['json'] },
        { name: '所有文件', extensions: ['*'] }
      ]
    })
    if (!picked || Array.isArray(picked)) return
    const name = await importPageFile(picked)
    await app.loadPageTools()
    toastOk(`已导入页面：${name}`)
    app.setTool(`page:${name}`)
  } catch (err) {
    toastError(err, '导入失败')
  }
}

async function removePage() {
  if (!page.value) return
  const ok = await confirmAction(
    `删除整页「${page.value.名称}」？\n（页面、图片、模板都会进回收站）`,
    { title: '删除整页', danger: true, confirmText: '删除' }
  )
  if (!ok) return
  try {
    const message = await deletePage(page.value.名称)
    await app.loadPageTools()
    app.setTool('parser')
    toastOk(message)
  } catch (err) {
    toastError(err, '删除页面失败')
  }
}

const menu = ref<{ entry: Entry; x: number; y: number } | null>(null)

function onEntryContext(entry: Entry, event: MouseEvent) {
  // 菜单要夹在可视区里：点最下面那条条目时，菜单从上往下排会被窗口底边裁掉，
  // 这里估算一个菜单高度（8 项 ≈ 300px），放不下就往上翻
  const height = 300
  const width = 200
  const x = Math.min(event.clientX, window.innerWidth - width - 8)
  const y =
    event.clientY + height > window.innerHeight
      ? Math.max(8, event.clientY - height)
      : event.clientY
  menu.value = { entry, x, y }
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
 * 「要离开了，草稿怎么办」：有改动就先存，存不下再问一句。
 *
 * 三个出口共用：切条目、切页、切工具页（`leaveGuard`）、关窗口。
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

/**
 * 导航守卫（切工具页时被调用）。存下来是为了**卸载时只注销自己那一份**：
 * 新旧视图的卸载/挂载顺序不保证，无参注销可能把刚挂上来的视图的守卫清掉。
 */
const leaveGuard = () => ensureDraftSaved('离开')

onMounted(async () => {
  const intent = app.consumeNav(`page:${props.pageName}`)
  await load(intent?.entryId)
  // 切工具页会卸载这个视图，草稿跟着没 —— 交给统一的导航守卫拦一下
  setLeaveGuard(leaveGuard)
  // 关窗口时草稿还有改动 → 先存再关。不拦的话「改了一半顺手关掉」就是全丢。
  // 拿不到窗口句柄（浏览器里跑前端 / 权限没开）不该连累页面本身，失败就当没这层保护。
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
      <el-tag v-if="payload?.template" size="small" effect="plain" type="info">
        模板 {{ payload.template.名称 }}
      </el-tag>
      <el-tag v-if="payload?.template?.锁定" size="small" effect="plain">锁定</el-tag>
      <span class="sep" />
      <el-button type="primary" :icon="Plus" @click="addEntry">新建条目</el-button>
      <template v-if="draft">
        <el-radio-group v-model="mode" size="small">
          <el-radio-button value="view">查看</el-radio-button>
          <el-radio-button value="edit">编辑</el-radio-button>
        </el-radio-group>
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
            <el-dropdown-item :disabled="!canTable" @click="doImportCsv">导入 CSV 到表格…</el-dropdown-item>
            <el-dropdown-item @click="doImport">导入整页为新页…</el-dropdown-item>
            <el-dropdown-item divided @click="removePage">删除整页…</el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
    </div>

    <el-skeleton v-if="loading" :rows="4" animated class="pad" />
    <el-empty v-else-if="!payload" description="读不出这一页" />
    <div v-else class="body">
      <aside class="entry-list" @click="closeMenu">
        <div class="list-head">
          <span>条目 {{ entries.length }}</span>
          <span class="fill" />
          <el-button size="small" type="primary" plain @click="addGroup">分组</el-button>
          <el-button size="small" :type="multiMode ? 'danger' : 'default'" plain @click="toggleMulti">
            {{ multiMode ? '退出多选' : '多选' }}
          </el-button>
          <el-tag v-if="dirty" size="small" type="warning" effect="plain">未保存</el-tag>
        </div>
        <!-- 多选条：全选 / 已选数 / 删除 -->
        <div v-if="multiMode" class="multi-bar">
          <el-checkbox
            :model-value="selected.size === entries.length && entries.length > 0"
            size="small"
            @change="toggleAll(Boolean($event))"
          >
            全选
          </el-checkbox>
          <span class="hint">已选 {{ selected.size }}</span>
          <span class="fill" />
          <el-button size="small" type="danger" :disabled="selected.size === 0" @click="deleteSelected">
            删除所选
          </el-button>
        </div>
        <div class="list scroll">
          <!-- 手动分组：组标题可折叠；条目拖到组上就归进去 -->
          <template v-for="bucket in groupedEntries" :key="bucket.name || '__none'">
            <!-- 组标题：像文件树的目录行 —— 平铺、无圆角、左侧竖条标记。
                 拖着条目压到这里就归进这个组（落点由 startDrag 的指针逻辑判定，
                 这里只负责高亮，不要再加 HTML5 的 @drop，那套在 WebView2 里不触发）。 -->
            <div
              v-if="bucket.name || bucket.entries.length > 0"
              class="group-head"
              :class="{ none: !bucket.name, 'drop-target': dragOverGroup === bucket.name }"
              :data-group="bucket.name"
            >
              <span
                class="caret"
                :class="{ open: !collapsedGroups[bucket.name] }"
                @click.stop="collapsedGroups[bucket.name] = !collapsedGroups[bucket.name]"
              />
              <span class="group-name">{{ bucket.name || '未分组' }}</span>
              <span class="count">{{ bucket.entries.length }}</span>
              <span class="fill" />
              <template v-if="bucket.name">
                <button class="ghost" title="重命名组" @click.stop="renameGroup(bucket.name)">
                  重命名
                </button>
                <button class="ghost danger" title="删除组（条目回到未分组）" @click.stop="removeGroup(bucket.name)">
                  删除
                </button>
              </template>
            </div>
            <template v-if="!bucket.name || !collapsedGroups[bucket.name]">
              <div
                v-for="entry in bucket.entries"
                :key="entry.id"
                class="entry"
                :class="{ grouped: !!bucket.name,
                  active: entry.id === activeId,
                  selected: selected.has(entry.id),
                  dragging: dragId === entry.id,
                  'drop-before': dragOverId === entry.id && dragAfter === false,
                  'drop-after': dragOverId === entry.id && dragAfter === true
                }"
                :data-id="entry.id"
                draggable="false"
                @pointerdown="startDrag(entry, $event)"
                @click="onEntryClick(entry, $event)"
                @contextmenu.prevent="onEntryContext(entry, $event)"
              >
                <el-checkbox
                  v-if="multiMode"
                  :model-value="selected.has(entry.id)"
                  size="small"
                  class="pick"
                  @click.stop
                  @change="togglePick(entry, Boolean($event))"
                />
                <span class="title">{{ entry.标题 || '（无标题）' }}</span>
                <span class="time hint">{{ entry.更新时间 }}</span>
              </div>
            </template>
          </template>
          <el-empty
            v-if="entries.length === 0"
            :description="payload.template ? '还没有条目，点「新建条目」开始' : '先给它指定一个模板'"
            :image-size="56"
          />
        </div>
      </aside>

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

          <div v-if="canTable && showTable" class="table-wrap">
            <div class="table-head">
              <span class="hint">
                表格 {{ rows.length }} 行 × {{ columns.length }} 列
                <template v-if="tableKeyColumn"> · 行键列「{{ tableKeyColumn }}」固定在最左</template>
              </span>
              <span class="fill" />
              <template v-if="mode === 'edit'">
                <template v-if="openColumns">
                  <el-button size="small" @click="openColumnDialog(-1)">＋列</el-button>
                </template>
                <el-button size="small" @click="addRow">＋行</el-button>
                <el-button size="small" :disabled="rows.length === 0" @click="removeRow">
                  －行
                </el-button>
                <span class="hint small">双击单元格改；右键插入 / 删除行列</span>
              </template>
            </div>
            <!-- key 跟着模式走：查看 / 编辑切换时整表重建，只读那套不会残留编辑器 -->
            <DataTable
              ref="tableRef"
              :key="mode"
              :columns="columns"
              :rows="rows"
              :key-column="tableKeyColumn"
              :col-width="colWidth"
              :row-height="rowHeight"
              :align="tableAlign"
              :show-borders="showBorders"
              :auto-width="autoWidth"
              :readonly="mode === 'view'"
              :widths="widths"
              :merge-by-value="mergeSame"
              @edit="onCellEdit"
              @cell-context="onCellContext"
            />
          </div>
          <el-empty
            v-else-if="payload.blocks.length === 0"
            description="这一页的模板里没有块也没有表；到「数据模板」里改，或新建一个带块的工具页"
            :image-size="70"
          />
        </div>
      </section>
      <el-empty v-else description="左边挑一条条目" class="center" />

      <teleport to="body">
        <div v-if="menu" class="ctx-mask" @click="closeMenu" @contextmenu.prevent="closeMenu" />
        <ul v-if="menu" class="ctx" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }">
          <li @click="menuAct('view')">查看</li>
          <li @click="menuAct('edit')">编辑</li>
          <li @click="menuAct('duplicate')">复制副本</li>
          <li class="sep" />
          <li @click="menuAct('move-tip')" class="hint-item">拖动条目可调整顺序</li>
          <li class="sep" />
          <li @click="menuAct('export')">导出这一条…</li>
          <li class="sep group">加入分组</li>
          <li v-if="entryGroups.length === 0" class="hint-item">
            还没有组 —— 点侧栏「分组」先建一个
          </li>
          <li v-for="name in entryGroups" :key="name" @click="menuAct(`group:${name}`)">
            归入「{{ name }}」
          </li>
          <li v-if="menu?.entry && entryAssign[menu.entry.id]" @click="menuAct('group:')">
            移出分组
          </li>
          <li class="sep" />
          <li class="danger" @click="menuAct('delete')">删除…</li>
        </ul>

        <!-- 表格右键：行操作 + 列操作（列操作只在「列不固定」时出现） -->
        <div
          v-if="cellMenu"
          class="ctx-mask"
          @click="closeCellMenu"
          @contextmenu.prevent="closeCellMenu"
        />
        <ul
          v-if="cellMenu"
          class="ctx"
          :style="{ left: `${cellMenu.x}px`, top: `${cellMenu.y}px` }"
        >
          <li @click="copyTableSelection(); closeCellMenu()">复制选中区域（Tab 分隔）</li>
          <template v-if="mode === 'edit'">
            <li class="sep group">行</li>
            <li @click="cellMenuAct('insert-above')">
              {{ cellMenu.rowIndex >= 0 ? '在上面插一行' : '在末尾加一行' }}
            </li>
            <li v-if="cellMenu.rowIndex >= 0" @click="cellMenuAct('insert-below')">
              在下面插一行
            </li>
            <li v-if="cellMenu.rowIndex >= 0" @click="cellMenuAct('duplicate')">复制这一行</li>
            <li v-if="cellMenu.rowIndex >= 0" class="danger" @click="cellMenuAct('delete-row')">
              删除这一行
            </li>
          </template>
          <template v-else>
            <li class="sep group">行 / 列</li>
            <li class="hint-item">切到「编辑」才能插入 / 删除行列</li>
          </template>
          <template v-if="mode === 'edit' && openColumns">
            <li class="sep group">列</li>
            <li @click="cellMenuAct('insert-left')">
              {{ cellMenu.colKey ? '左边插一列…' : '在末尾加一列…' }}
            </li>
            <li v-if="cellMenu.colKey" @click="cellMenuAct('insert-right')">右边插一列…</li>
            <li v-if="cellMenu.colKey" @click="cellMenuAct('edit-column')">设置这一列…</li>
            <li v-if="cellMenu.colKey" class="danger" @click="cellMenuAct('delete-column')">
              删除这一列…
            </li>
          </template>
        </ul>
      </teleport>

      <!-- 列定义弹窗（只有「列不固定」的模板才会用到） -->
      <el-dialog
        v-model="columnDialog.open"
        :title="columnDialog.index >= 0 ? '设置这一列' : '加一列'"
        width="460px"
        align-center
      >
        <el-form v-if="columnDialog.form" label-width="72px" size="small" class="col-form">
          <el-form-item label="键">
            <el-input v-model="columnDialog.form.键" class="mono" placeholder="数据的落点，表内唯一" />
          </el-form-item>
          <el-form-item label="表头">
            <el-input v-model="columnDialog.form.表头文本" placeholder="多段用 / 分隔，如：对边 / s max" />
          </el-form-item>
          <el-form-item label="单位">
            <el-input v-model="columnDialog.form.单位" placeholder="mm（可空）" />
          </el-form-item>
          <el-form-item label="类型">
            <el-radio-group v-model="columnDialog.form.类型">
              <el-radio value="文字">文字</el-radio>
              <el-radio value="数值">数值</el-radio>
            </el-radio-group>
          </el-form-item>
          <el-form-item label="对齐">
            <el-radio-group v-model="columnDialog.form.对齐">
              <el-radio v-for="item in columnAligns" :key="item" :value="item">
                {{ item || '跟随表' }}
              </el-radio>
            </el-radio-group>
          </el-form-item>
          <el-form-item label="宽度">
            <el-input-number
              v-model="columnDialog.form.宽度"
              :min="0"
              :step="10"
              controls-position="right"
            />
            <span class="hint inline">0 = 用统一列宽 / 默认 90px</span>
          </el-form-item>
        </el-form>
        <template #footer>
          <el-button @click="columnDialog.open = false">取消</el-button>
          <el-button type="primary" @click="confirmColumn">确定</el-button>
        </template>
      </el-dialog>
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

.entry-list {
  width: 215px;
  flex: none;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  border-right: 1px solid var(--border);
  min-height: 0;
}

.list-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 8px;
  font-size: 11px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 4px;
}

.entry {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  width: 100%;
  padding: 5px 8px;
  margin-bottom: 2px;
  border: 1px solid transparent;
  border-radius: var(--radius-sm);
  cursor: default;
}

.entry:hover {
  background: var(--row-hover);
}

.entry.active {
  background: var(--accent-soft);
  border-color: var(--accent);
}

.entry .title {
  font-size: 12px;
  max-width: 100%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.entry .time {
  font-size: 10px;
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

.col-form :deep(.el-form-item) {
  margin-bottom: 10px;
}

.inline {
  margin-left: 8px;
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

.table-wrap {
  /* 表格离两侧留点白：贴着窗口边缘太挤（用户实测反馈） */
  padding: 0 10px 8px;

  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 320px;
  border-top: 1px solid var(--border);
  margin-top: 8px;
}

.group-head {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 3px 6px;
  margin-top: 4px;
  font-size: 12px;
  color: var(--muted);
  border-top: 1px dashed var(--border);
  cursor: default;
}

.group-head .caret {
  cursor: pointer;
  width: 12px;
}

.group-head .group-name {
  font-weight: 600;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.group-head .fill {
  flex: 1;
}

/* 拖着条目压在这个组标题上：整条高亮，表示「松手就归进来」 */
.group-head.drop-target {
  background: var(--accent-soft);
  box-shadow: inset 0 0 0 1px var(--accent);
  border-radius: 3px;
}

.title-source {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.title-pick {
  width: 150px;
}

.table-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 10px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}

.ctx {
  position: fixed;
  z-index: 4001;
  margin: 0;
  padding: 4px;
  min-width: 168px;
  list-style: none;
  background: var(--el-bg-color-overlay);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  box-shadow: var(--el-box-shadow);
  font-size: 12.5px;
}

.ctx li {
  padding: 6px 10px;
  border-radius: 3px;
  cursor: pointer;
  color: var(--text);
}

.ctx li:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.ctx li.hint-item {
  font-size: 11px;
  color: var(--hint-text);
  cursor: default;
}

.ctx li.hint-item:hover {
  background: transparent;
}

.ctx li.group {
  padding: 4px 10px 2px;
  font-size: 10px;
  color: var(--hint-text);
  letter-spacing: 0.08em;
  cursor: default;
}

.ctx li.group:hover {
  background: transparent;
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--border);
  cursor: default;
}

.ctx li.danger {
  color: var(--danger);
}

.ctx li.danger:hover {
  background: var(--card-bg-duplicate);
}

.fill {
  flex: 1;
}
</style>

<style scoped>
/* 多选操作条 */
.multi-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  background: color-mix(in srgb, var(--danger, #d93b30) 8%, transparent);
  border-bottom: 1px solid var(--border);
}

/* 多选时条目行前面的勾选框 */
.entry .pick {
  flex: none;
  margin-right: 2px;
}

.entry.selected {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}

/* 拖动中的行 / 落点指示线 */
.entry.dragging {
  opacity: 0.45;
}

.entry.drop-before {
  box-shadow: inset 0 2px 0 0 var(--accent);
}

.entry.drop-after {
  box-shadow: inset 0 -2px 0 0 var(--accent);
}
</style>

<style scoped>
/* 分组标题：参考文件树（VS Code 资源管理器 / Windows 资源管理器）—— 平铺、无圆角、
   左侧一条主色竖条标记组，hover 整行变色，操作用小号纯文字按钮、平时隐藏。
   组内条目缩进 10px，层级一眼能看出来。 */
.group-head {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  padding: 5px 8px 5px 6px;
  border: none;
  border-radius: 0;
  border-top: 1px solid var(--border);
  border-left: 2px solid transparent;
  background: transparent;
  cursor: default;
  user-select: none;
  transition: background-color 0.1s linear, border-color 0.1s linear;
}

.group-head:hover {
  background: color-mix(in srgb, var(--accent) 6%, transparent);
  border-left-color: var(--accent);
}

/* 未分组：更淡，一条虚线分隔，视觉上退到后面 */
.group-head.none {
  border-top: 1px dashed var(--border);
  color: var(--hint-text);
}

.group-head.none .group-name {
  color: var(--hint-text);
  font-weight: 500;
}

/* 折叠箭头：CSS 三角，展开时转 90° */
.group-head .caret {
  width: 12px;
  height: 12px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  color: var(--muted);
  transition: transform 0.12s linear;
}

.group-head .caret::before {
  content: '';
  width: 0;
  height: 0;
  border-left: 4px solid currentColor;
  border-top: 3.5px solid transparent;
  border-bottom: 3.5px solid transparent;
}

.group-head .caret.open {
  transform: rotate(90deg);
}

.group-head .group-name {
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
  letter-spacing: 0.02em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 条目数：灰括号样式（跟文件树的「(12)」一样） */
.group-head .count {
  font-size: 11px;
  color: var(--hint-text);
  font-variant-numeric: tabular-nums;
}

.group-head .count::before {
  content: '(';
}

.group-head .count::after {
  content: ')';
}

.group-head .fill {
  flex: 1;
}

/* 组操作：小号纯文字，平时隐藏 */
.group-head .ghost {
  flex: none;
  border: none;
  background: transparent;
  padding: 0 4px;
  font-size: 11px;
  color: var(--muted);
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.1s linear, color 0.1s linear;
}

.group-head:hover .ghost {
  opacity: 1;
}

.group-head .ghost:hover {
  color: var(--accent);
}

.group-head .ghost.danger:hover {
  color: var(--danger, #d93b30);
}

/* 组内条目缩进，体现层级 */
.entry.grouped {
  padding-left: 20px;
}
</style>