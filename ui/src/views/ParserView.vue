<script setup lang="ts">
/**
 * 标准件解析（旧版 tools/parser）。
 *
 * 界面只负责「摆」：拆行、查重、组记录、筛选、导出全在 Rust 侧
 * （迁移文档 §1 铁律 2）。这里调 command 拿卡片数据，画出来。
 *
 * 快捷键（与旧版 keys.rs 一致）：
 *   Ctrl+Enter 解析 · Ctrl+S 导出 TXT · Ctrl+Shift+S 导出 CSV ·
 *   Ctrl+A 全部标记（无焦点）· Ctrl+Z 撤销标记（无焦点）· Ctrl+I 收起输入栏
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog'
import { Delete, Download, Refresh, Upload } from '@element-plus/icons-vue'

import {
  clearMarks,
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
  type RecordFilter,
  type RecordRow
} from '../api/parser'
import { copyText } from '../api/clipboard'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { useAppStore } from '../stores/app'
import { confirmAction, toast, toastError, toastOk } from '../ui/feedback'
import { useHotkeys } from '../ui/hotkeys'
import FieldPanel from '../components/parser/FieldPanel.vue'
import HistoryPanel from '../components/parser/HistoryPanel.vue'

const app = useAppStore()

const input = ref('')
const batch = ref<ParseBatch | null>(null)
const records = ref<RecordRow[]>([])
const filter = ref<RecordFilter>('all')
const keyword = ref('')
const busy = ref(false)
const config = ref<ParserConfig | null>(null)
const showFields = ref(false)
const showHistory = ref(false)
const inputWidth = ref(app.parserInputWidth || 420)
const focusedIndex = ref(-1)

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

const FILTERS: { id: RecordFilter; label: string }[] = [
  { id: 'all', label: '全部' },
  { id: 'dup', label: '重复' },
  { id: 'warn', label: '告警' },
  { id: 'error', label: '错误' },
  { id: 'unmarked', label: '未录入' },
  { id: 'marked', label: '已录入' }
]

/** 条目太多时切「极速文本模式」（旧版阈值 800，这里照搬）。 */
const FAST_LIMIT = 800
const fastMode = computed(() => records.value.length > FAST_LIMIT)
const fastText = computed(
  () => records.value.map((r) => r.plain).join('') + '\n' + (batch.value?.summary ?? '')
)
const markedCount = computed(() => records.value.filter((r) => r.batchMarked).length)
const inputVisible = computed(() => app.inputPaneVisible)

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
    records.value = await filterRecords(filter.value, keyword.value.trim())
    focusedIndex.value = -1
  } catch (err) {
    toastError(err, '筛选失败')
  }
}

function switchFilter() {
  void refreshFiltered()
}

function onSearch() {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => void refreshFiltered(), 150)
}

/**
 * 右键一条：跳到标准件目录。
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

/** 结果卡片上下挪（无输入焦点时；旧版 key_idle 的 ↑↓）。 */
function moveFocus(delta: number) {
  if (records.value.length === 0) return
  focusedIndex.value = Math.min(Math.max(0, focusedIndex.value + delta), records.value.length - 1)
  document
    .querySelector(`.card[data-index="${focusedIndex.value}"]`)
    ?.scrollIntoView({ block: 'nearest' })
}

function focusSearchInput() {
  const el = document.querySelector<HTMLInputElement>('.result-search input')
  el?.focus()
  el?.select()
}

function startDrag(event: MouseEvent) {
  const startX = event.clientX
  const startWidth = inputWidth.value
  const move = (e: MouseEvent) => {
    inputWidth.value = Math.min(900, Math.max(240, startWidth + (e.clientX - startX)))
  }
  const up = () => {
    void app.persistInputWidth(inputWidth.value)
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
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
      const record = records.value[focusedIndex.value]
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
    }
  } catch {
    /* 首次启动没有上一批，正常 */
  }
})

onBeforeUnmount(() => window.clearTimeout(searchTimer))
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <el-button type="primary" :loading="busy" @click="runParse">解析</el-button>
      <el-button @click="doClear">清空</el-button>
      <el-button :icon="Upload" @click="doImport">导入清单</el-button>
      <span class="sep" />
      <el-button @click="showFields = true">输出字段</el-button>
      <el-button @click="showHistory = true">历史库</el-button>
      <el-button :icon="Refresh" @click="app.toggleInputPane()">
        {{ inputVisible ? '收起输入栏' : '展开输入栏' }}
      </el-button>
      <span class="sep" />
      <el-button
        :disabled="records.length === 0"
        :title="`当前导出项：${exportColumns.length ? exportColumns.join('、') : '默认（输出字段 + 录入状态）'}`"
        @click="openExportItems"
      >
        导出项{{ exportColumns.length ? `（${exportColumns.length}）` : '' }}
      </el-button>
      <el-button :icon="Download" :disabled="records.length === 0" @click="doExportText">
        导出 TXT
      </el-button>
      <el-button :icon="Download" :disabled="records.length === 0" @click="doExportCsv">
        导出 CSV
      </el-button>
      <el-button :icon="Download" :disabled="records.length === 0" @click="doExportXlsx">
        导出 Excel
      </el-button>
      <el-button :disabled="records.length === 0" @click="doCopy">复制</el-button>
      <span class="sep" />
      <el-button :disabled="records.length === 0" @click="markAll">全部标记</el-button>
      <el-button :disabled="records.length === 0" @click="doUndo">撤销</el-button>
      <el-button :icon="Delete" :disabled="records.length === 0" @click="doClearMarks">
        清除标记
      </el-button>
      <span class="fill" />
      <span class="hint">
        查重 {{ config?.enableDupCheck ? '开' : '关' }} · 自动记历史
        {{ config?.autoAddHistory ? '开' : '关' }} · 已录入 {{ markedCount }}
      </span>
    </div>

    <div class="body">
      <div v-show="inputVisible" class="input-pane" :style="{ width: `${inputWidth}px` }">
        <div class="pane-head">
          <span>输入编号（一行一条，行内空格后是备注）</span>
          <span class="fill" />
          <span class="hint">Ctrl+Enter 解析</span>
        </div>
        <el-input
          v-model="input"
          type="textarea"
          class="input mono"
          resize="none"
          spellcheck="false"
          placeholder="Q32012T13F61&#10;Q150B0650 备注写在这里&#10;Q614B14"
        />
      </div>
      <div v-show="inputVisible" class="splitter" @mousedown.prevent="startDrag" />

      <div class="result-pane">
        <div class="result-head">
          <el-radio-group v-model="filter" size="small" @change="switchFilter">
            <el-radio-button v-for="item in FILTERS" :key="item.id" :value="item.id">
              {{ item.label }}
            </el-radio-button>
          </el-radio-group>
          <el-input
            v-model="keyword"
            class="result-search"
            size="small"
            placeholder="在结果里搜（空格=且，中文逗号=或）"
            clearable
          />
          <span class="fill" />
          <span class="hint ellipsis">{{ batch?.summary || '还没有解析结果' }}</span>
        </div>

        <div class="result-body">
          <pre v-if="fastMode" class="fast mono selectable">{{ fastText }}</pre>
          <div v-else class="cards scroll">
            <article
              v-for="(record, index) in records"
              :key="record.index"
              class="card"
              :class="[
                record.kind,
                { marked: record.batchMarked || record.historyMarked, focus: index === focusedIndex }
              ]"
              :data-index="index"
              :title="
                record.batchMarked
                  ? '点一下取消「已录入」；右键去标准件目录（按品种代号跳）'
                  : '点一下标记为「已录入」；右键去标准件目录（按品种代号跳）'
              "
              @click="toggleMark(record)"
              @contextmenu.prevent.stop="openInCatalog(record)"
            >
              <header>
                <span class="idx">{{ record.index }}</span>
                <span class="code mono">{{ record.code }}</span>
                <span class="title">{{ record.title }}</span>
                <span v-if="record.batchMarked" class="badge ok">已录入</span>
                <span v-else-if="record.historyMarked" class="badge ghost">历史已录</span>
              </header>
              <div v-if="record.rows.length" class="rows">
                <div v-for="[label, value] in record.rows" :key="label" class="row-item">
                  <span class="label">{{ label }}</span>
                  <span class="value selectable">{{ value }}</span>
                </div>
              </div>
            </article>
            <el-empty
              v-if="records.length === 0"
              :description="batch ? '当前筛选下没有记录' : '把编号粘到左边，点「解析」（Ctrl+Enter）'"
              :image-size="70"
            />
          </div>
        </div>
      </div>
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

.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.input-pane {
  flex: none;
  display: flex;
  flex-direction: column;
  min-width: 240px;
  background: var(--panel);
  border-right: 1px solid var(--border);
}

.pane-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 10px;
  font-size: 11px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.input {
  flex: 1;
  min-height: 0;
}

.input :deep(.el-textarea__inner) {
  height: 100%;
  border: none;
  border-radius: 0;
  box-shadow: none;
  padding: 8px 10px;
  font-family: var(--font-mono);
  font-size: 13px;
  line-height: 1.6;
  resize: none;
  background: var(--panel);
}

.splitter {
  width: 5px;
  flex: none;
  cursor: col-resize;
}

.splitter:hover {
  background: var(--accent-soft);
}

.result-pane {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.result-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 8px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

.result-search {
  width: 190px;
  flex: none;
}

/* 筛选按钮不许换行（挤成两行会顶掉结果区的第一行） */
.result-head :deep(.el-radio-group) {
  flex-wrap: nowrap;
  flex: none;
}

.result-head :deep(.el-radio-button__inner) {
  padding: 4px 9px;
}

.ellipsis {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 45%;
}

.result-body {
  flex: 1;
  min-height: 0;
  display: flex;
}

.cards {
  flex: 1;
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.fast {
  flex: 1;
  margin: 0;
  padding: 10px;
  overflow: auto;
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.55;
  white-space: pre-wrap;
  word-break: break-all;
}

.card {
  border: 1px solid var(--card-border);
  border-left-width: 3px;
  border-radius: var(--radius-sm);
  background: var(--card-bg);
  padding: 5px 8px 6px;
  cursor: pointer;
}

.card:hover {
  box-shadow: var(--el-box-shadow-light);
}

.card.focus {
  outline: 1px solid var(--card-focus);
}

.card.dup {
  border-color: var(--card-duplicate);
  background: var(--card-bg-duplicate);
}

.card.warn {
  border-color: var(--card-warn);
  background: var(--card-bg-warn);
}

.card.error {
  border-color: var(--card-error);
  background: var(--card-bg-error);
  cursor: default;
}

.card.marked {
  background: var(--card-bg-marked);
  border-left-color: var(--card-marked);
}

header {
  display: flex;
  align-items: baseline;
  gap: 8px;
  font-size: 12px;
}

.idx {
  color: var(--hint-text);
  font-size: 11px;
  min-width: 18px;
}

.code {
  font-weight: 700;
  color: var(--accent-deep);
}

.dup .code {
  color: var(--card-title-duplicate);
}

.warn .code {
  color: var(--card-title-warn);
}

.error .code {
  color: var(--card-error);
}

.title {
  flex: 1;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.badge {
  font-size: 10px;
  padding: 0 6px;
  border-radius: 8px;
  border: 1px solid transparent;
}

.badge.ok {
  background: var(--card-marked);
  color: #fff;
}

.badge.ghost {
  border-color: var(--card-history-marked);
  color: var(--card-history-marked);
}

.rows {
  margin-top: 3px;
  display: flex;
  flex-direction: column;
}

.row-item {
  display: flex;
  gap: 8px;
  font-size: 12px;
  line-height: 1.5;
}

.label {
  width: 132px;
  flex: none;
  color: var(--muted);
}

.value {
  flex: 1;
  word-break: break-all;
}
</style>
