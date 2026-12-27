<script setup lang="ts">
import AppSelect from '../components/common/AppSelect.vue'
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
import {
  Clock,
  MoreFilled,
  Plus,
  Refresh
} from '@element-plus/icons-vue'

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
import { usePagePdf } from '../composables/usePagePdf'
import { useEntryGroups } from '../composables/useEntryGroups'
import { usePageHistory } from '../composables/usePageHistory'
import { usePageDraft } from '../composables/usePageDraft'
import { copyText } from '../api/clipboard'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'
import EntryForm from '../components/pages/EntryForm.vue'
import EntryList from '../components/pages/EntryList.vue'
import EntryMenu from '../components/pages/EntryMenu.vue'
import EntryVersionsDialog from '../components/pages/EntryVersionsDialog.vue'
import EntryTable from '../components/pages/EntryTable.vue'
import PdfPreviewOverlay from '../components/pages/PdfPreviewOverlay.vue'

const props = defineProps<{ pageName: string }>()

const app = useAppStore()
/** 整页已按 `page` 缩放；中间条目纸面再补乘自己的相对字号。 */
const entryPaperStyle = computed(() => ({ zoom: app.pageEntryScale }))

const payload = ref<PagePayload | null>(null)
/**
 * 表格那一块（`components/pages/EntryTable.vue`）的实例。
 *
 * 只有「更多 → 导入 CSV 到表格」要跨组件叫它 —— 那个入口在工具栏下拉里，
 * 表格自己的工具栏放不下（和「更多」里其它导出/导入是同一组动作）。
 */
const tablePanel = ref<InstanceType<typeof EntryTable> | null>(null)
const activeId = ref('')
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
  groupedTree,
  collapsedGroups,
  addGroup,
  renameGroup,
  removeGroup,
  assignEntry,
  assignMany,
  groupOf,
  groupPath,
  expandGroup,
  toggleCollapse,
  expandAll,
  collapseAll,
  loadGroups
} = useEntryGroups(
  () => props.pageName,
  () => entries.value,
  { nested: true }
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
async function moveToGroup(entry: Entry, groupId: string) {
  if (groupOf(entry.id) === groupId) return
  await assignEntry(entry.id, groupId)
  // 归进收着的组（含未分组）要把它展开，否则拖完屏幕上什么都没变
  expandGroup(groupId)
  const path = groupPath(entry.id).join(' / ')
  app.setStatus(path ? `已归入「${path}」` : `已移出分组：${entry.标题}`, 'ok')
}

/** 多选归组：一次落盘，状态提示说清几条。 */
async function moveSelectedToGroup(entry: Entry, groupId: string) {
  if (!(multiMode.value && selected.value.size > 1 && selected.value.has(entry.id))) {
    await moveToGroup(entry, groupId)
    return
  }
  await assignMany([...selected.value], groupId)
  expandGroup(groupId)
  const path = groupPath(entry.id).join(' / ')
  app.setStatus(path ? `已把 ${selected.value.size} 条归入「${path}」` : `已把 ${selected.value.size} 条移出分组`, 'ok')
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
    groupOf: (id) => groupOf(id),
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

const page = computed(() => payload.value?.page ?? null)
const entries = computed(() => page.value?.条目 ?? [])

// ---------------------------------------------------------------------------
// 草稿 / 保存语义
// ---------------------------------------------------------------------------
// 全应用只有三条保存路径（显式保存、离开时问一句、标脏），实现都在
// `composables/usePageDraft` 里。视图这边只负责接线，不再自己判断模式。
const {
  draft,
  dirty,
  mode,
  saving,
  markDirty,
  onEntryChange,
  commit,
  leaveDraft,
  selectEntry: openDraft,
  startEdit: enterEdit,
  cancelEdit,
  saveAndView,
  reset: resetDraft
} = usePageDraft({
  pageName: () => props.pageName,
  payload,
  entries: () => entries.value,
  titleFrom,
  status: (text, kind) => app.setStatus(text, kind ?? 'info')
})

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

async function load(intentEntryId?: string, what = '刷新') {
  // 切页 / 刷新前先处理没保存的草稿：`props.pageName` 可能已经是新页了，所以
  // 落盘按 `payload` 里的旧页名走（`leaveDraft` 内部就是这么取的）。
  if (!(await leaveDraft(what))) return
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
 * 打开某一条。切之前交给 `usePageDraft` 问一句（保存 / 不保存 / 别走）——
 * 草稿一换，没保存的改动就没了，这是最典型的静默丢数据。
 *
 * 被拦下时 `activeId` 不动，左边的高亮也留在原处。
 */
async function selectEntry(id: string) {
  if (await openDraft(id)) activeId.value = id
}

/** 进编辑态（顺带把列宽按当前列重算一遍）。 */
function startEdit() {
  if (!draft.value) return
  enterEdit()
  void refreshDraftWidths()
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

// 导出 PDF：先铺纸预览、用户点头才落盘。整套流程在 `composables/usePagePdf`。

const {
  sheet: printSheet,
  busy: printBusy,
  hiddenKeys: pdfHiddenKeys,
  setHiddenKeys: setPdfHiddenKeys,
  preview: previewPdf,
  exportNow: exportPdfNow,
  close: closePdfPreview
} = usePagePdf({
  payload: () => payload.value,
  pageName: () => props.pageName,
  current: () => draft.value
})

/** 侧边栏（方案 B）收起/展开由 `PdfPreviewOverlay` 自己管（每次铺纸重新挂载）。 */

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

/** 顶栏「更多」菜单（方案 A 的图标按钮 + 自绘菜单）。 */
const moreOpen = ref(false)
const morePos = ref({ top: 44, left: 0 })

function toggleMore(event: MouseEvent) {
  if (moreOpen.value) {
    moreOpen.value = false
    return
  }
  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect()
  const width = 194
  const height = 390
  const edge = 8
  morePos.value = {
    left: Math.max(edge, Math.min(window.innerWidth - width - edge, rect.right - width)),
    top: Math.max(edge, Math.min(window.innerHeight - height - edge, rect.bottom + 4))
  }
  moreOpen.value = true
}

function chooseMore(command: string) {
  moreOpen.value = false
  if (command === 'remove') void removeActive()
  else if (command === 'export-md') void doExport(true)
  else if (command === 'pdf-page') void previewPdf('page')
  else if (command === 'pdf-entry') void previewPdf('entry', activeId.value)
  else if (command === 'export-json') void doExport(false)
  else if (command === 'export-fill') void doExportFill()
  else if (command === 'import-fill') void doImportFill()
  else if (command === 'import-entry') void doImportEntry()
  else if (command === 'import-csv') importCsv()
  else if (command === 'import-page') void doImport()
  else if (command === 'remove-page') void removePage()
}

/** 表格区高度：VirtTable 要明确高度，按行数给（最少 140、最多 420）。 */
const tableBoxHeight = computed(() => {
  const base = rows.value.length * 34 + (mode.value === 'edit' ? 118 : 78)
  return Math.min(420, Math.max(140, base))
})

function changeMode(next: 'view' | 'edit') {
  if (next === 'edit' && !draft.value) return
  mode.value = next
}

function onTitleInput(event: Event) {
  if (!draft.value) return
  draft.value.标题 = (event.target as HTMLInputElement).value
  markDirty()
}

// 条目历史：状态在 `usePageHistory`；还原后**不能走 `load()`**（它先 flushDraft，会盖掉刚还原的内容）
const {
  open: historyOpen,
  entry: historyEntry,
  openFor: openHistory,
  openActive: openHistoryActive,
  restored: onHistoryRestored
} = usePageHistory(
  async (entryId) => {
    payload.value = await getPage(props.pageName)
    activeId.value = entryId
    // 还原是后端直接写的：草稿重新从盘上取，脏标记清掉（那份旧草稿已经被覆盖了）
    resetDraft(null)
    await selectEntry(entryId)
    app.setStatus('已还原历史版本（记得保存）', 'ok')
  },
  () => payload.value?.page.条目.find((entry) => entry.id === activeId.value) ?? null
)

function onEntryContext(entry: Entry, event: MouseEvent) {
  // 贴边翻转与窗口夹取统一交给 EntryMenu 里的共用 ContextMenu 处理
  menu.value = { entry, x: event.clientX, y: event.clientY }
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
    if (target) await moveSelectedToGroup(target.entry, kind.slice(6))
    return
  }
  const target = menu.value
  menu.value = null
  if (!target) return
  if (kind === 'new-group') {
    await addGroup()
    return
  }
  if (kind === 'copy-title') {
    await copyText(target.entry.标题)
    toastOk('已复制标题')
    return
  }
  if (kind === 'copy-json') {
    await copyText(JSON.stringify(target.entry, null, 2))
    toastOk('已复制为 JSON')
    return
  }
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
  // 多选状态下删的是所选那几条（菜单文案也写明了条数）
  if (multiMode.value && selected.value.size > 1 && selected.value.has(target.entry.id)) {
    await deleteSelected()
    return
  }
  await selectEntry(target.entry.id)
  await removeActive()
}

/** 顶栏的模板名：点一下去「数据模板」并选中这一份（模板清单按文件名主干对，不按显示名）。 */
function openTemplate() {
  const stem = payload.value?.page?.模板
  if (!stem) return
  void app.requestNav({ tool: 'template', template: stem })
}

useHotkeys(() => [
  { key: 's', ctrl: true, inEditable: true, handler: () => void commit() },
  // 菜单里标了 Enter / F2，这里就得真的能按（不标做不到的快捷键）
  {
    key: 'f2',
    handler: () => {
      if (!activeId.value) return
      mode.value = 'edit'
    }
  },
  {
    key: 'enter',
    handler: () => {
      if (!activeId.value) return
      mode.value = 'view'
    }
  }
])

watch(
  () => props.pageName,
  () => void load(undefined, '切换页面')
)

/** 关窗拦截的解绑函数（组件卸载时要摘，免得挂一串死监听）。 */
let unlistenClose: (() => void) | null = null

/**
 * 导航守卫（切工具页时被调用）。
 *
 * 具体问什么交给 `leaveDraft`：保存 / 不保存 / 别走。存成具名函数是为了**卸载时
 * 只注销自己那一份** —— 新旧视图的卸载/挂载顺序不保证，无参注销会把刚挂上来的
 * 那份守卫清掉。
 */
const leaveGuard = () => leaveDraft('离开')

onMounted(async () => {
  const intent = app.consumeNav(`page:${props.pageName}`)
  await load(intent?.entryId)
  // 切工具页会卸载这个视图，草稿跟着没 —— 交给统一的导航守卫拦一下
  setLeaveGuard(leaveGuard)
  // 关窗口时草稿还有改动 → 先问再关；拿不到窗口句柄（跑纯前端 / 权限没开）就当没这层保护
  try {
    unlistenClose = await getCurrentWindow().onCloseRequested(async (event) => {
      // 选「不保存」或保存成功后 `dirty` 已经是 false，`close()` 再触发一次回调
      // 也只会直接放行 —— 不需要额外的「通行证」标记，也就没有「反复问、窗口关不掉」的死循环。
      if (!dirty.value) return
      event.preventDefault()
      if (!(await leaveDraft('关闭窗口'))) return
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
  <div class="view dw-page page-view">
    <!-- 顶栏：方案 A 纸面工作台 -->
    <div class="dw-bar">
      <div class="dw-title">
        <span class="dw-tool-ico">页</span>
        <div>
          <b>{{ page?.名称 ?? props.pageName }}</b>
          <small>
            数据页 ·
            <button
              v-if="payload?.page?.模板"
              type="button"
              class="dw-tpl-link"
              title="点一下去「数据模板」查看这个模板的字段"
              @click="openTemplate"
            >模板 {{ payload.template?.名称 || payload.page.模板 }}</button>
            <template v-else>模板「未指定」</template>
            · {{ payload?.blocks.length ?? 0 }} 字段<template v-if="canTable"> · 1 张表</template>
          </small>
        </div>
      </div>

      <div class="dw-actions">
        <button type="button" class="dw-btn soft" @click="addEntry">
          <Plus />
          <span>新建条目</span>
        </button>

        <template v-if="draft">
          <div class="dw-mode-seg" title="查看 / 编辑">
            <button type="button" :class="{ on: mode === 'view' }" @click="changeMode('view')">
              查看
            </button>
            <button type="button" :class="{ on: mode === 'edit' }" @click="changeMode('edit')">
              编辑
            </button>
          </div>

          <button
            type="button"
            class="dw-btn ghost icon"
            :disabled="!activeId"
            title="当前条目的历史版本"
            @click="openHistoryActive"
          >
            <Clock />
          </button>

          <span class="dw-warn-tag" v-if="payload?.template?.锁定">锁定</span>

          <span class="dw-dirty" :class="{ on: dirty }">
            <i />
            {{ dirty ? '未保存' : '已保存' }}
          </span>

          <template v-if="dirty || mode === 'edit'">
            <button type="button" class="dw-btn" :disabled="saving" @click="cancelEdit">
              放弃
            </button>
            <button
              type="button"
              class="dw-btn primary"
              :disabled="saving"
              @click="saveAndView"
            >
              {{ saving ? '保存中…' : '保存' }}
            </button>
          </template>
        </template>

        <button type="button" class="dw-btn ghost icon" title="刷新" @click="load()">
          <Refresh />
        </button>
        <button
          type="button"
          class="dw-btn ghost icon"
          title="更多"
          @click="toggleMore"
        >
          <MoreFilled />
        </button>
      </div>
    </div>

    <div v-if="loading" class="dw-empty">正在读取页面…</div>
    <div v-else-if="!payload" class="dw-empty">读不出这一页</div>
    <div v-else class="dw-body">
      <EntryList
        :entries="entries"
        :groups="groupedTree"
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
        :page-name="pageName"
        @add-group="addGroup"
        @toggle-multi="toggleMulti"
        @toggle-all="toggleAll"
        @delete-selected="deleteSelected"
        @toggle-pick="togglePick"
        @toggle-collapse="toggleCollapse"
        @expand-all="expandAll"
        @collapse-all="collapseAll"
        @rename-group="renameGroup"
        @remove-group="removeGroup"
        @add-subgroup="addGroup"
        @open="onEntryClick"
        @context="onEntryContext"
        @drag-start="startDrag"
        @click-blank="closeMenu"
      />

      <div class="dw-canvas-col">
        <template v-if="draft">
          <div class="dw-stagebg" :style="entryPaperStyle">
            <div class="dw-paper entry-paper sheet" data-scheme="D">
              <!-- 纸面头部：模板名 / 大标题 + 状态 / 元信息 -->
              <div class="sheet-top">
                <div class="sheet-head">
                  <div class="pa-crumb">
                    <span class="sh-ico">记</span>
                    <b>{{ payload.template?.名称 || page?.名称 }}</b>
                    <span class="crumb-sep">/</span>
                    <span>{{ payload.template ? '数据记录单' : '数据页' }}</span>
                  </div>
                  <span class="crumb-index">
                    条目 {{ entries.findIndex((item) => item.id === draft?.id) + 1 }} /
                    {{ entries.length }}
                  </span>
                </div>

                <div class="sheet-titlebar">
                  <div class="st-main">
                    <div class="st-title-row">
                      <h2 v-if="mode === 'view'" class="st-title">
                        {{ draft.标题 || '（无标题）' }}
                      </h2>
                      <input
                        v-else
                        class="st-title-input"
                        :value="draft.标题"
                        placeholder="条目标题"
                        @input="onTitleInput"
                      />
                      <div class="sh-badges">
                        <span class="dw-pill" :class="mode === 'edit' ? 'accent' : 'muted'">
                          {{ mode === 'edit' ? '编辑中' : '查看' }}
                        </span>
                        <span class="dw-pill" :class="dirty ? 'warn' : 'ok'">
                          {{ dirty ? '未保存' : '已保存' }}
                        </span>
                        <span v-if="payload.template?.锁定" class="dw-pill warn">模板锁定</span>
                      </div>
                    </div>

                    <div class="st-meta">
                      <span class="meta-item">
                        <span class="meta-k">更新</span>
                        <span class="meta-v">{{ draft.更新时间 || '—' }}</span>
                      </span>
                      <span class="meta-item">
                        <span class="meta-k">分组</span>
                        <span class="meta-v">{{ groupPath(draft.id).join(' / ') || '未分组' }}</span>
                      </span>
                      <span class="meta-item">
                        <span class="meta-k">字段</span>
                        <span class="meta-v">{{ payload.blocks.length }} 项</span>
                      </span>
                      <span v-if="canTable" class="meta-item">
                        <span class="meta-k">表格</span>
                        <span class="meta-v">{{ rows.length }} 行 × {{ columns.length }} 列</span>
                      </span>
                    </div>
                  </div>

                  <div class="st-side">
                    <label v-if="titleCandidates.length" class="st-source">
                      <span>标题来源</span>
                      <AppSelect
                        :value="titleBlock"
                        @change="
                          pickTitleBlock(($event.target as HTMLSelectElement).value)
                        "
                      >
                        <option
                          v-for="block in titleCandidates"
                          :key="block.键"
                          :value="block.键"
                        >
                          {{ block.显示名 || block.键 }}
                        </option>
                      </AppSelect>
                    </label>
                  </div>
                </div>
              </div>

              <!-- 字段 + 表格（方案 A：编号分节记录纸） -->
              <div class="sheet-body">
                <EntryForm
                  :page-name="props.pageName"
                  :entry="draft"
                  :blocks="payload.blocks"
                  :orphans="payload.orphans.filter((o) => o.entry === draft?.id)"
                  :readonly="mode === 'view'"
                  sectioned
                  @change="onEntryChange()"
                />

                <div v-if="canTable && showTable" class="pa-sec paper-table">
                  <div class="tblock-head pa-sec-head">
                    <span class="pa-sec-no" />
                    <b>{{ payload.template?.表?.键 || '明细表' }}</b>
                    <span class="tblock-meta">
                      {{ rows.length }} 行 × {{ columns.length }} 列
                    </span>
                    <span class="fill" />
                    <template v-if="mode === 'edit'">
                      <button
                        type="button"
                        class="mini-toggle"
                        :class="{ on: autoWidth }"
                        title="列宽自适应"
                        @click="toggleAutoWidth(!autoWidth)"
                      >
                        列宽自适应
                      </button>
                      <button
                        type="button"
                        class="mini-toggle"
                        :class="{ on: mergeSame }"
                        title="相邻单元格文本一样时合并显示"
                        @click="toggleMerge(!mergeSame)"
                      >
                        合并相同
                      </button>
                    </template>
                    <button
                      type="button"
                      class="mini-toggle"
                      title="隐藏这张表"
                      @click="showTable = false"
                    >
                      隐藏
                    </button>
                  </div>
                  <div class="pt-body" :style="{ height: `${tableBoxHeight}px` }">
                    <EntryTable
                      v-if="showTable"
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
                  </div>
                </div>

                <div v-else-if="payload.blocks.length === 0 && !canTable" class="paper-empty">
                  <b>这一页的模板里没有块也没有表</b>
                  <span>到「数据模板」里改，或新建一个带块的工具页</span>
                </div>
              </div>

              <div class="sheet-foot">
                <span v-if="dirty"><i class="dw-warndot" />草稿有改动，点右上角保存落盘</span>
                <span v-else><i class="dw-okdot" />内容已保存</span>
                <span>· {{ entries.length }} 条条目</span>
                <span class="hint">
                  <template v-if="canTable && !showTable">
                    <button
                      type="button"
                      class="foot-link"
                      @click="showTable = true"
                    >
                      显示表格
                    </button>
                    ·
                  </template>
                  {{ mode === 'view' ? '点右上角「编辑」后可修改字段与表格' : '改完点「保存」，Ctrl+S 也可以' }}
                </span>
              </div>
            </div>
          </div>

          <div class="dw-canvas-foot">
            <span v-if="dirty"><i class="dw-warndot" />未保存</span>
            <span v-else><i class="dw-okdot" />已保存</span>
            <span>· {{ payload.blocks.length }} 个字段{{ canTable ? ' · 1 张表' : '' }}</span>
            <span>· 第 {{ entries.findIndex((item) => item.id === draft?.id) + 1 }} / {{ entries.length }} 条</span>
            <span class="hint">
              {{ mode === 'view' ? '查看态只读；需要修改时切到编辑' : '正在编辑：字段与表格改动都先落草稿' }}
            </span>
          </div>
        </template>

        <div v-else class="dw-empty paper-empty-box">左边挑一条条目开始查看或编辑</div>
      </div>
    </div>

    <EntryMenu
      :menu="menu"
      :groups="groupedTree"
      :current-group="menu ? groupOf(menu.entry.id) : ''"
      :selected-count="multiMode ? selected.size : 0"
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

    <!-- 更多菜单：Teleport 到 body，避免被内容区的 overflow / zoom 裁掉或压住 -->
    <Teleport to="body">
      <template v-if="moreOpen">
        <div class="dw-more-backdrop" @click="moreOpen = false" />
        <div class="dw-more-menu" :style="{ top: `${morePos.top}px`, left: `${morePos.left}px` }">
          <button type="button" class="danger" :disabled="!draft" @click="chooseMore('remove')">
            删除条目…
          </button>
          <div class="msep" />
          <button type="button" @click="chooseMore('export-md')">导出 Markdown…</button>
          <button type="button" :disabled="printBusy" @click="chooseMore('pdf-page')">
            导出 PDF（整页）…
          </button>
          <button
            type="button"
            :disabled="printBusy || !activeId"
            @click="chooseMore('pdf-entry')"
          >
            导出 PDF（当前条目）…
          </button>
          <button type="button" @click="chooseMore('export-json')">导出整页 JSON…</button>
          <button type="button" @click="chooseMore('export-fill')">导出填写用 JSON…</button>
          <div class="msep" />
          <button type="button" @click="chooseMore('import-fill')">导入填写结果…</button>
          <button type="button" @click="chooseMore('import-entry')">导入条目文件…</button>
          <button type="button" :disabled="!canTable" @click="chooseMore('import-csv')">
            导入 CSV 到表格…
          </button>
          <button type="button" @click="chooseMore('import-page')">导入整页为新页…</button>
          <div class="msep" />
          <button type="button" class="danger" @click="chooseMore('remove-page')">
            删除整页…
          </button>
        </div>
      </template>
    </Teleport>

    <!-- 导出 PDF 的预览：左侧版面大纲（勾选不上纸的块）+ 右侧整屏纸面 -->
    <PdfPreviewOverlay
      v-if="printSheet"
      :sheet="printSheet"
      :page-name="pageName"
      :blocks="payload?.blocks ?? []"
      :hidden-keys="pdfHiddenKeys"
      :busy="printBusy"
      @update:hidden-keys="setPdfHiddenKeys"
      @save="exportPdfNow"
      @cancel="closePdfPreview"
    />
  </div>
</template>

<style scoped src="./PageView.css"></style>

