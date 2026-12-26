<script setup lang="ts">
/**
 * 标准件解析（旧版 tools/parser）。
 *
 * 界面只负责「摆」：拆行、查重、组记录、筛选、导出全在 Rust 侧
 * （迁移文档 §1 铁律 2）。这里调 command 拿数据，按 C 方案摆成
 * 「左输入栏 · 中结果列表 · 右详情检查器」（与 `docs/parser-redesign-ui.html` 的 C 一致）。
 *
 * 快捷键（与旧版 keys.rs 一致）：
 *   Ctrl+Enter 解析 · Ctrl+S 导出 TXT · Ctrl+Shift+S 导出 CSV ·
 *   Ctrl+A 全部标记（无焦点）· Ctrl+Z 撤销标记（无焦点）· Ctrl+I 收起输入栏
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'

import {
  clearMarks,
  emptyCounts,
  exportCsv,
  exportText,
  exportTextFile,
  exportXlsx,
  filterRecords,
  importEntries,
  markedCodes,
  parseCodes,
  parserBatch,
  parserClear,
  parserConfig,
  saveParserConfig,
  setMarked,
  undoMarks,
  type ParseBatch,
  type ParserConfig,
  type RecordCounts,
  type RecordFilter,
  type RecordRow
} from '../api/parser'
import { copyText } from '../api/clipboard'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { useAppStore } from '../stores/app'
import { confirmAction, toast, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'
import { inputLineCount, tableRowsOf, type TableRow } from '../ui/parserTable'
import FieldPanel from '../components/parser/FieldPanel.vue'
import HistoryPanel from '../components/parser/HistoryPanel.vue'
import ParserInspector from '../components/parser/ParserInspector.vue'
import ParserResultList from '../components/parser/ParserResultList.vue'

const app = useAppStore()

const input = ref('')
const batch = ref<ParseBatch | null>(null)
const records = ref<RecordRow[]>([])
/** 六个筛子各多少条（后端随筛选结果一起给，徽标和行数同源）。 */
const counts = ref<RecordCounts>(emptyCounts())
const filter = ref<RecordFilter>('all')
const keyword = ref('')
const busy = ref(false)
const config = ref<ParserConfig | null>(null)
const showFields = ref(false)
const showHistory = ref(false)
/**
 * 选中行的 `record.index`（不是数组下标）。
 *
 * 筛选 / 搜索会把 `records` 换成子集，下标会变，而 `index` 是解析时发的、不会变；
 * 按它记选中，换筛子时同一条还选得中，掉出筛选范围就回落到第一条。
 */
const selectedKey = ref<number | null>(null)

// ---- 导出项 ----
/** 「录入状态」不是解析字段，是导出时算出来的列，单独用这个名字表示。 */
const MARK_COLUMN = '录入状态'
/** 当前导出项；空数组 = 默认（输出字段 + 录入状态），和旧版行为一致。 */
const exportColumns = ref<string[]>([])
const showExportItems = ref(false)
/** 对话框里的临时勾选（点保存才生效）。 */
const exportDraft = ref<string[]>([])

/** 可选的导出项：这一批的输出字段在前，再把记录里出现过的其它键（备注 / 是否重复…）补上。 */
const exportCandidates = computed(() => {
  const seen = new Set<string>()
  const list: string[] = []
  const push = (name: string) => {
    if (!name || seen.has(name)) return
    seen.add(name)
    list.push(name)
  }
  for (const name of batch.value?.fields ?? []) push(name)
  for (const name of config.value?.order ?? []) push(name)
  for (const record of batch.value?.records ?? []) {
    for (const name of Object.keys(record.values)) push(name)
  }
  push(MARK_COLUMN)
  return list
})

/** 实际传给导出的列：没配过就传空数组，让后端按默认来。 */
function columnsForExport(): string[] {
  return exportColumns.value
}

function openExportItems() {
  exportDraft.value = exportColumns.value.length
    ? [...exportColumns.value]
    : [...exportCandidates.value]
  showExportItems.value = true
}

function checkAllItems() {
  exportDraft.value = [...exportCandidates.value]
}

function clearAllItems() {
  exportDraft.value = []
}

/** 恢复默认：输出字段 + 录入状态（旧版导出的就是这些）。 */
function resetItems() {
  const defaults = batch.value?.fields ?? []
  exportDraft.value = defaults.length ? [...defaults, MARK_COLUMN] : [...exportCandidates.value]
}

async function saveExportItems() {
  const picked = exportCandidates.value.filter((name) => exportDraft.value.includes(name))
  if (picked.length === 0) {
    toast('至少要勾一项', 'error')
    return
  }
  exportColumns.value = picked
  showExportItems.value = false
  try {
    await uiExtraSet('exportColumns', picked)
  } catch {
    /* 存不上就用这一次，不影响导出 */
  }
  toastOk(`导出项已保存（${picked.length} 项）`)
}

/** 列表要显示的行（纯转换在 `ui/parserTable.ts`，这里只管算一次）。 */
const tableRows = computed(() => tableRowsOf(records.value))

/** 输入栏底部那行：空行不算，与解析侧一致。 */
const inputLines = computed(() => inputLineCount(input.value))

/** 条目太多时切「极速文本模式」（旧版阈值 800，这里照搬）。 */
const FAST_LIMIT = 800
const fastMode = computed(() => records.value.length > FAST_LIMIT)
const fastText = computed(
  () => records.value.map((r) => r.plain).join('') + '\n' + (batch.value?.summary ?? '')
)
const markedCount = computed(() => records.value.filter((r) => r.batchMarked).length)
const inputVisible = computed(() => app.inputPaneVisible)

/** 选中那条在当前筛选结果里的位置（0 起；-1 = 没选中 / 已掉出筛选）。 */
const selectedPos = computed(() => records.value.findIndex((r) => r.index === selectedKey.value))
/** 检查器要画的那一行。 */
const selectedRow = computed<TableRow | null>(() => {
  const pos = selectedPos.value
  return pos >= 0 ? (tableRows.value[pos] ?? null) : null
})

let searchTimer = 0

async function loadConfig() {
  try {
    config.value = await parserConfig()
  } catch (err) {
    toastError(err, '读取解析设置失败')
  }
}

async function runParse() {
  if (busy.value) return
  const text = input.value.trim()
  if (!text) {
    toast('请输入至少一个编号', 'error')
    return
  }
  busy.value = true
  try {
    const result = await parseCodes(input.value)
    batch.value = result
    records.value = result.records
    selectedKey.value = null
    toast(result.summary, result.fail > 0 ? 'error' : 'ok')
    await refreshFiltered()
  } catch (err) {
    toastError(err, '解析失败')
  } finally {
    busy.value = false
  }
}

async function refreshFiltered() {
  try {
    const result = await filterRecords(filter.value, keyword.value.trim())
    records.value = result.rows
    counts.value = result.counts
    // 原来选中的那条不在当前筛选里了 → 选第一条（没有就空着，检查器整个不显示）
    if (!records.value.some((r) => r.index === selectedKey.value)) {
      selectedKey.value = records.value[0]?.index ?? null
    }
  } catch (err) {
    toastError(err, '筛选失败')
  }
}

function onFilter(id: RecordFilter) {
  if (filter.value === id) return
  filter.value = id
  void refreshFiltered()
}

/** 空态上的「看全部 / 清空搜索并看全部」：筛子和关键词一起清掉。 */
function doResetFilter() {
  filter.value = 'all'
  keyword.value = ''
  window.clearTimeout(searchTimer)
  void refreshFiltered()
}

function onSelectRow(row: TableRow) {
  selectedKey.value = row.index
}

function onSearch() {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => void refreshFiltered(), 150)
}

/**
 * 右键 / 检查器「在标准件目录打开」：跳到标准件目录。
 *
 * 跳的是**品种**（`Q` + 品种代号，例如 `Q1201016TF61` → `Q120`），不是完整编号：
 * 完整编号在目录里通常只有「品种」那一条，规格 / 性能 / 表面处理是它的属性，
 * 按完整编号跳会找不到对应页。
 */
function openInCatalog(record: RecordRow) {
  const feature = (record.values['特征代号'] ?? '').trim().charAt(0) || 'Q'
  const variety = (record.values['品种代号'] ?? '').trim()
  const code = variety ? `${feature}${variety}` : record.code.trim()
  if (!code) return
  app.requestNav({ tool: 'catalog', code })
}

async function toggleMark(record: RecordRow) {
  if (record.kind === 'error') {
    toast('错误记录不能标记为已录入', 'error')
    return
  }
  const next = !record.batchMarked
  try {
    await setMarked([record.code], next)
    markLocal(record.code, next)
    app.setStatus(next ? `已标记「${record.code}」为已录入` : `已取消「${record.code}」的标记`, 'ok')
  } catch (err) {
    toastError(err, '标记失败')
  }
}

function markLocal(code: string, marked: boolean) {
  for (const record of records.value) {
    if (record.code === code) {
      record.batchMarked = marked
      record.markText = marked ? '已录入' : '未录入'
    }
  }
}

async function markAll() {
  const codes = records.value.filter((r) => r.kind !== 'error' && !r.batchMarked).map((r) => r.code)
  if (codes.length === 0) {
    toast('没有需要标记的记录')
    return
  }
  try {
    await setMarked(codes, true)
    for (const code of codes) markLocal(code, true)
    toastOk(`本批已标记 ${codes.length} 条为已录入`)
  } catch (err) {
    toastError(err, '标记失败')
  }
}

async function doUndo() {
  try {
    const label = await undoMarks()
    if (!label) {
      toast('没有可撤销的操作')
      return
    }
    const marked = new Set(await markedCodes())
    for (const record of records.value) {
      record.batchMarked = marked.has(record.code)
      record.historyMarked = marked.has(record.code)
    }
    toastOk(`已撤销：${label}`)
  } catch (err) {
    toastError(err, '撤销失败')
  }
}

async function doClearMarks() {
  const ok = await confirmAction('清除全部录入标记？\n（可以用「撤销」恢复）', {
    title: '清除标记',
    danger: true,
    confirmText: '清除'
  })
  if (!ok) return
  try {
    await clearMarks()
    for (const record of records.value) {
      record.batchMarked = false
      record.historyMarked = false
    }
    toastOk('已清除全部录入标记')
  } catch (err) {
    toastError(err, '清除标记失败')
  }
}

async function doClear() {
  input.value = ''
  batch.value = null
  records.value = []
  selectedKey.value = null
  try {
    await parserClear()
  } catch {
    /* 清空失败不重要：界面已经空了 */
  }
  toast('已清空')
}

async function doImport() {
  try {
    const picked = await openDialog({
      multiple: false,
      filters: [
        { name: '表格文件', extensions: ['csv', 'xlsx', 'xlsm', 'xls'] },
        { name: '所有文件', extensions: ['*'] }
      ]
    })
    if (!picked || Array.isArray(picked)) return
    const entries = await importEntries(picked)
    const text = entries.map((e) => (e.remark ? `${e.code} ${e.remark}` : e.code)).join('\n') + '\n'
    if (input.value.trim()) {
      const replace = await confirmAction(
        `共读取到 ${entries.length} 条编号。\n\n确定 = 替换当前输入；取消 = 追加到现有输入之后`,
        { title: '导入方式', confirmText: '替换' }
      )
      input.value = replace ? text : input.value.replace(/\n*$/, '\n') + text
    } else {
      input.value = text
    }
    if (!app.inputPaneVisible) await app.toggleInputPane()
    toastOk(`已导入 ${entries.length} 条编号`)
  } catch (err) {
    toastError(err, '导入失败')
  }
}

async function doExportText() {
  try {
    const content = await exportText(filter.value, keyword.value.trim(), columnsForExport())
    if (!content.trim()) {
      toast('没有可导出的结果', 'error')
      return
    }
    const path = await saveDialog({
      defaultPath: '解析结果.txt',
      filters: [{ name: '文本文件', extensions: ['txt'] }]
    })
    if (!path) return
    const count = await exportTextFile(path, filter.value, keyword.value.trim(), columnsForExport())
    toastOk(`已导出 TXT（${count} 条）：${path}`)
  } catch (err) {
    toastError(err, '导出失败')
  }
}

async function doExportCsv() {
  try {
    const path = await saveDialog({
      defaultPath: '解析结果.csv',
      filters: [{ name: 'CSV 文件', extensions: ['csv'] }]
    })
    if (!path) return
    const count = await exportCsv(path, filter.value, keyword.value.trim(), columnsForExport())
    toastOk(`已导出 CSV（${count} 条）：${path}`)
  } catch (err) {
    toastError(err, '导出失败')
  }
}

async function doExportXlsx() {
  try {
    const path = await saveDialog({
      defaultPath: '解析结果.xlsx',
      filters: [{ name: 'Excel 工作簿', extensions: ['xlsx'] }]
    })
    if (!path) return
    const count = await exportXlsx(path, filter.value, keyword.value.trim(), columnsForExport())
    toastOk(`已导出 Excel（${count} 条）：${path}`)
  } catch (err) {
    toastError(err, '导出失败')
  }
}

async function doCopy() {
  try {
    const content = await exportText(filter.value, keyword.value.trim(), columnsForExport())
    if (!content.trim()) {
      toast('没有可复制的结果', 'error')
      return
    }
    await copyText(content.trim())
    toastOk('已复制解析结果')
  } catch (err) {
    toastError(err, '复制失败')
  }
}

/** 「导出 ▾」里的一项：TXT / CSV / Excel / 复制到剪贴板。 */
function onExport(command: unknown) {
  if (command === 'txt') void doExportText()
  else if (command === 'csv') void doExportCsv()
  else if (command === 'xlsx') void doExportXlsx()
  else if (command === 'copy') void doCopy()
}

async function onSaveFields(payload: {
  order: string[]
  checked: Record<string, boolean>
  enableDupCheck: boolean
  autoAddHistory: boolean
}) {
  try {
    await saveParserConfig(payload)
    showFields.value = false
    await loadConfig()
    toastOk('输出字段已保存（下次解析生效）')
  } catch (err) {
    toastError(err, '保存设置失败')
  }
}

/** 结果行上下挪（无输入焦点时；旧版 key_idle 的 ↑↓）。挪完检查器跟着换。 */
function moveFocus(delta: number) {
  if (records.value.length === 0) return
  const cur = selectedPos.value >= 0 ? selectedPos.value : -1
  const next = Math.min(records.value.length - 1, Math.max(0, cur + delta))
  selectedKey.value = records.value[next].index
  document
    .querySelector(`.crow[data-index="${next}"]`)
    ?.scrollIntoView({ block: 'nearest' })
}

/**
 * 点标记圈 / 检查器按钮 → 找到对应记录。
 *
 * 按 `index` 找，不按编号：同一批里本来就可能出现两条同编号（一条原始、一条重复），
 * 按编号找会永远命中第一条，用户点第二条却标记了第一条。
 */
function recordAt(row: TableRow): RecordRow | undefined {
  return records.value.find((record) => record.index === row.index)
}

function onMarkRow(row: TableRow) {
  const record = recordAt(row)
  if (record) void toggleMark(record)
}

function onCatalogRow(row: TableRow) {
  const record = recordAt(row)
  if (record) openInCatalog(record)
}

function focusSearchInput() {
  const el = document.querySelector<HTMLInputElement>('.c-res .search-inp')
  el?.focus()
  el?.select()
}

useHotkeys(() => [
  { key: 'enter', ctrl: true, inEditable: true, handler: () => void runParse() },
  { key: 's', ctrl: true, inEditable: true, handler: () => void doExportText() },
  { key: 's', ctrl: true, shift: true, inEditable: true, handler: () => void doExportCsv() },
  // Ctrl+A / Ctrl+Z 在输入框里要留给浏览器（全选 / 撤销输入）；只有「没在打字」时
  // 才是旧版的「全部标记 / 撤销标记」。旧版 keys.rs 的语义就是这样。
  { key: 'a', ctrl: true, handler: () => void markAll() },
  { key: 'z', ctrl: true, handler: () => void doUndo() },
  { key: 'i', ctrl: true, inEditable: true, handler: () => void app.toggleInputPane() },
  { key: 'arrowdown', handler: () => moveFocus(1) },
  { key: 'arrowup', handler: () => moveFocus(-1) },
  { key: 'f', ctrl: true, handler: () => focusSearchInput() },
  {
    key: 'space',
    handler: () => {
      const record = records.value[selectedPos.value >= 0 ? selectedPos.value : 0]
      if (record) void toggleMark(record)
    }
  }
])

watch(keyword, onSearch)

onMounted(async () => {
  await loadConfig()
  // 上次配的导出项（没配过就是空 = 默认：输出字段 + 录入状态）
  try {
    const saved = await uiExtraGet<string[]>('exportColumns')
    if (Array.isArray(saved)) {
      exportColumns.value = saved.filter((name) => typeof name === 'string' && name.trim())
    }
  } catch {
    /* 读不到就用默认 */
  }
  try {
    const restored = await parserBatch()
    if (restored.records.length) {
      batch.value = restored
      records.value = restored.records
      // 恢复的这批也要拿到计数，否则徽标全 0 而列表有行（看起来像统计坏了）
      await refreshFiltered()
    }
  } catch {
    /* 首次启动没有上一批，正常 */
  }
})

onBeforeUnmount(() => window.clearTimeout(searchTimer))
</script>

<template>
  <div class="view parser-view">
    <!-- 顶栏：标题 · 收起输入栏 · 本批提示 · 输出字段 / 历史库 -->
    <div class="parse-top">
      <span class="p-title">
        <span class="ico" aria-hidden="true">
          <svg viewBox="0 0 16 16">
            <path
              d="m4 5 3 3-3 3M8.6 11h3.4"
              fill="none"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </span>
        标准件解析
      </span>
      <span class="sep" />
      <el-button text size="small" @click="app.toggleInputPane()">
        {{ inputVisible ? '收起输入栏' : '展开输入栏' }}
      </el-button>
      <span class="fill" />
      <span class="p-hint">
        查重 {{ config?.enableDupCheck ? '开' : '关' }} · 自动记历史
        {{ config?.autoAddHistory ? '开' : '关' }} · 本批标记 {{ markedCount }}
      </span>
      <el-button size="small" @click="showFields = true">输出字段</el-button>
      <el-button size="small" @click="showHistory = true">历史库</el-button>
    </div>

    <div class="p-body">
      <!-- 左：输入栏（固定 286px，不拖宽；要腾地方就收起） -->
      <div v-show="inputVisible" class="in-pane">
        <div class="in-head">
          <b>输入编号</b>
          <span>一行一条 · 空格后是备注</span>
        </div>
        <el-input
          v-model="input"
          type="textarea"
          class="in-ta mono"
          resize="none"
          spellcheck="false"
          placeholder="Q32012T13F61&#10;Q150B0650 备注写在这里&#10;Q614B14"
        />
        <div class="in-foot">
          <span class="in-count">共 {{ inputLines }} 行</span>
          <span class="fill" />
          <el-button text size="small" @click="doImport">导入</el-button>
          <el-button text size="small" @click="doClear">清空</el-button>
          <el-button type="primary" size="small" :loading="busy" @click="runParse">解析</el-button>
        </div>
      </div>

      <!-- 中：筛选 + 搜索 + 摘要 + 本批操作 + 结果列表 -->
      <ParserResultList
        :rows="tableRows"
        :counts="counts"
        :filter="filter"
        :keyword="keyword"
        :summary="batch?.summary || '还没有解析结果'"
        :has-batch="batch !== null"
        :fast-mode="fastMode"
        :fast-text="fastText"
        :selected-key="selectedKey"
        :export-picked="exportColumns.length"
        @filter="onFilter"
        @keyword="keyword = $event"
        @select="onSelectRow"
        @mark="onMarkRow"
        @catalog="onCatalogRow"
        @reset="doResetFilter"
        @mark-all="markAll"
        @undo="doUndo"
        @clear-marks="doClearMarks"
        @export-items="openExportItems"
        @export="onExport"
      />

      <!-- 右：选中那条的详情检查器 -->
      <ParserInspector
        v-if="selectedRow && !fastMode"
        :row="selectedRow"
        :pos="selectedPos"
        :total="tableRows.length"
        @mark="onMarkRow"
        @catalog="onCatalogRow"
      />
    </div>

    <FieldPanel
      v-if="showFields && config"
      :config="config"
      @close="showFields = false"
      @save="onSaveFields"
    />
    <HistoryPanel v-model="showHistory" @updated="loadConfig()" />

    <!-- 导出项：CSV / Excel 按勾选项做表头，TXT 只输出勾选的字段 -->
    <el-dialog v-model="showExportItems" title="导出项" width="520px" append-to-body>
      <div class="export-items">
        <div class="hint">
          CSV / Excel：勾选的项就是表头（顺序按这里的顺序）；
          TXT：只输出勾选的字段。<br />
          告警 / 错误行是结论，任何情况下都会保留。
        </div>
        <el-checkbox-group v-model="exportDraft" class="items">
          <el-checkbox v-for="name in exportCandidates" :key="name" :value="name" :label="name" />
        </el-checkbox-group>
        <el-empty v-if="exportCandidates.length === 0" description="先解析一批编号" :image-size="60" />
      </div>
      <template #footer>
        <div class="export-foot">
          <el-button size="small" text @click="checkAllItems">全选</el-button>
          <el-button size="small" text @click="clearAllItems">清空</el-button>
          <el-button size="small" text @click="resetItems">恢复默认</el-button>
          <span class="fill" />
          <el-button size="small" @click="showExportItems = false">取消</el-button>
          <el-button size="small" type="primary" @click="saveExportItems">保存</el-button>
        </div>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.export-items {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.export-items .items {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 12px;
  max-height: 46vh;
  overflow: auto;
}

.export-foot {
  display: flex;
  align-items: center;
  gap: 6px;
}

.parser-view {
  background: var(--color-bg);
}

/* 顶栏 40px：标题 + 收起输入栏 + 提示 + 输出字段 / 历史库（演示稿 C 的 .p-top） */
.parse-top {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 40px;
  padding: 0 12px;
  background: var(--color-surface);
  border-bottom: 1px solid var(--color-border-subtle);
}

.parse-top :deep(.el-button + .el-button) {
  margin-left: 0;
}

.p-title {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  white-space: nowrap;
}

.p-title .ico {
  width: 20px;
  height: 20px;
  border-radius: var(--radius-control);
  display: grid;
  place-items: center;
  background: var(--color-accent-soft);
  color: var(--color-accent);
}

.p-title .ico svg {
  width: 12px;
  height: 12px;
}

.parse-top .sep {
  width: 1px;
  height: 14px;
  flex: none;
  background: var(--color-border-subtle);
}

.p-hint {
  padding-right: 4px;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.p-body {
  flex: 1;
  min-height: 0;
  display: flex;
}

/* 输入栏：固定 286px（演示稿 C），没有分隔条 */
.in-pane {
  width: 286px;
  flex: none;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
  border-right: 1px solid var(--color-border-subtle);
}

.in-head {
  flex: none;
  display: flex;
  align-items: baseline;
  gap: 7px;
  padding: 9px 12px 4px;
}

.in-head b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
  white-space: nowrap;
}

.in-head span {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.in-ta {
  flex: 1;
  min-height: 0;
}

.in-ta :deep(.el-textarea) {
  height: 100%;
}

.in-ta :deep(.el-textarea__inner) {
  height: 100%;
  padding: 4px 12px 10px;
  border: 0;
  border-radius: 0;
  box-shadow: none;
  background: transparent;
  font-family: var(--font-mono);
  font-size: var(--font-size-md);
  line-height: 1.72;
  color: var(--color-text);
  resize: none;
}

.in-ta :deep(.el-textarea__inner::placeholder) {
  color: var(--color-text-placeholder);
}

.in-foot {
  flex: none;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 7px 8px 8px 10px;
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.in-foot :deep(.el-button + .el-button) {
  margin-left: 0;
}

.in-count {
  padding-left: 2px;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

/* Android 平板：顶栏折成两行，竖屏时输入栏改到上方、结果区占满宽度。 */
html.is-android .parse-top {
  height: auto;
  min-height: 44px;
  flex-wrap: wrap;
  gap: 6px 8px;
  padding: 6px 10px;
}

@media (max-width: 900px) {
  html.is-android .p-hint {
    order: 5;
    flex: 1 1 100%;
    padding: 0 2px;
  }

  .p-body {
    flex-direction: column;
  }

  .in-pane {
    width: 100%;
    flex: 0 0 38%;
    border-right: 0;
    border-bottom: 1px solid var(--color-border-subtle);
  }
}
</style>