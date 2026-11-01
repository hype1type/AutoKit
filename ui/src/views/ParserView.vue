<script setup lang="ts">
/**
 * 标准件解析（旧版 tools/parser）。
 *
 * 界面只负责「摆」：拆行、查重、组记录、筛选、导出全在 Rust 侧
 * （迁移文档 §1 铁律 2）。这里调 command 拿卡片数据，画出来。
 */
import { computed, onMounted, ref } from 'vue'
import { open, save } from '@tauri-apps/plugin-dialog'

import {
  clearMarks,
  exportCsv,
  exportText,
  exportTextFile,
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
import { errorText } from '../api/ipc'
import { useAppStore } from '../stores/app'
import FieldPanel from '../components/parser/FieldPanel.vue'

const app = useAppStore()

const input = ref('')
const batch = ref<ParseBatch | null>(null)
const records = ref<RecordRow[]>([])
const filter = ref<RecordFilter>('all')
const keyword = ref('')
const busy = ref(false)
const config = ref<ParserConfig | null>(null)
const showFields = ref(false)
const inputWidth = ref(app.parserInputWidth || 420)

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
const fastText = computed(() => records.value.map((r) => r.plain).join('') + '\n' + (batch.value?.summary ?? ''))

const markedCount = computed(() => records.value.filter((r) => r.batchMarked).length)

let searchTimer = 0

async function loadConfig() {
  try {
    config.value = await parserConfig()
  } catch (err) {
    app.fail(err, '读取解析设置失败')
  }
}

async function runParse() {
  if (busy.value) return
  const text = input.value.trim()
  if (!text) {
    app.setStatus('请输入至少一个编号', 'error')
    return
  }
  busy.value = true
  try {
    const result = await parseCodes(input.value)
    batch.value = result
    records.value = result.records
    app.setStatus(result.summary, result.fail > 0 ? 'error' : 'ok')
    await refreshFiltered()
  } catch (err) {
    app.fail(err, '解析失败')
  } finally {
    busy.value = false
  }
}

async function refreshFiltered() {
  try {
    records.value = await filterRecords(filter.value, keyword.value.trim())
  } catch (err) {
    app.fail(err, '筛选失败')
  }
}

function switchFilter(id: RecordFilter) {
  filter.value = id
  void refreshFiltered()
}

function onSearch() {
  window.clearTimeout(searchTimer)
  searchTimer = window.setTimeout(() => void refreshFiltered(), 150)
}

async function toggleMark(record: RecordRow) {
  if (record.kind === 'error') {
    app.setStatus('错误记录不能标记为已录入', 'error')
    return
  }
  try {
    await setMarked([record.code], !record.batchMarked)
    // 重新解析一次让「重复 / 历史」结论跟着标记走（与旧版一致：只重画，不重算）
    records.value = await filterRecords(filter.value, keyword.value.trim())
    markLocal(record.code, !record.batchMarked)
  } catch (err) {
    app.fail(err, '标记失败')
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
    app.setStatus('没有需要标记的记录')
    return
  }
  try {
    await setMarked(codes, true)
    for (const code of codes) markLocal(code, true)
    app.setStatus(`本批已标记 ${codes.length} 条为已录入`, 'ok')
  } catch (err) {
    app.fail(err, '标记失败')
  }
}

async function doUndo() {
  try {
    const label = await undoMarks()
    if (!label) {
      app.setStatus('没有可撤销的操作')
      return
    }
    const marked = new Set(await markedCodes())
    for (const record of records.value) {
      record.batchMarked = marked.has(record.code)
      record.historyMarked = marked.has(record.code)
    }
    app.setStatus(`已撤销：${label}`, 'ok')
  } catch (err) {
    app.fail(err, '撤销失败')
  }
}

async function doClearMarks() {
  if (!window.confirm('确定要清除全部录入标记吗？（可以用「撤销」恢复）')) return
  try {
    await clearMarks()
    for (const record of records.value) {
      record.batchMarked = false
      record.historyMarked = false
    }
    app.setStatus('已清除全部录入标记', 'ok')
  } catch (err) {
    app.fail(err, '清除标记失败')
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
  app.setStatus('已清空')
}

async function doImport() {
  try {
    const picked = await open({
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
      const replace = window.confirm(
        `共读取到 ${entries.length} 条编号。\n\n确定 = 替换当前输入；取消 = 追加到现有输入之后`
      )
      input.value = replace ? text : input.value.replace(/\n*$/, '\n') + text
    } else {
      input.value = text
    }
    app.setStatus(`已导入 ${entries.length} 条编号`, 'ok')
  } catch (err) {
    app.fail(err, '导入失败')
  }
}

async function doExportText() {
  try {
    const content = await exportText(filter.value, keyword.value.trim())
    if (!content.trim()) {
      app.setStatus('没有可导出的结果', 'error')
      return
    }
    const path = await save({ defaultPath: '解析结果.txt', filters: [{ name: '文本文件', extensions: ['txt'] }] })
    if (!path) return
    const count = await exportTextFile(path, filter.value, keyword.value.trim())
    app.setStatus(`已导出 TXT（${count} 条）：${path}`, 'ok')
  } catch (err) {
    app.fail(err, '导出失败')
  }
}

async function doExportCsv() {
  try {
    const path = await save({ defaultPath: '解析结果.csv', filters: [{ name: 'CSV 文件', extensions: ['csv'] }] })
    if (!path) return
    const count = await exportCsv(path, filter.value, keyword.value.trim())
    app.setStatus(`已导出 CSV（${count} 条）：${path}`, 'ok')
  } catch (err) {
    app.fail(err, '导出失败')
  }
}

async function doCopy() {
  try {
    const content = await exportText(filter.value, keyword.value.trim())
    if (!content.trim()) {
      app.setStatus('没有可复制的结果', 'error')
      return
    }
    await navigator.clipboard.writeText(content.trim())
    app.setStatus('已复制解析结果', 'ok')
  } catch (err) {
    app.fail(err, '复制失败')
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
    app.setStatus('输出字段已保存（下次解析生效）', 'ok')
  } catch (err) {
    app.fail(err, '保存设置失败')
  }
}

function startDrag(event: MouseEvent) {
  const startX = event.clientX
  const startWidth = inputWidth.value
  const move = (e: MouseEvent) => {
    inputWidth.value = Math.min(900, Math.max(240, startWidth + (e.clientX - startX)))
  }
  const up = () => {
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', up)
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', up)
}

onMounted(async () => {
  await loadConfig()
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
</script>

<template>
  <div class="view">
    <div class="toolbar wrap">
      <button class="primary" :disabled="busy" @click="runParse">解析</button>
      <button @click="doClear">清空</button>
      <button @click="doImport">导入清单</button>
      <span class="sep" />
      <button @click="showFields = true">输出字段</button>
      <span class="sep" />
      <button :disabled="records.length === 0" @click="doExportText">导出 TXT</button>
      <button :disabled="records.length === 0" @click="doExportCsv">导出 CSV</button>
      <button :disabled="records.length === 0" @click="doCopy">复制</button>
      <span class="sep" />
      <button :disabled="records.length === 0" @click="markAll">全部标记</button>
      <button @click="doUndo">撤销</button>
      <button :disabled="records.length === 0" @click="doClearMarks">清除标记</button>
      <span class="fill" />
      <span v-if="config" class="hint">
        查重 {{ config.enableDupCheck ? '开' : '关' }} · 自动记历史 {{ config.autoAddHistory ? '开' : '关' }}
      </span>
    </div>

    <div class="body">
      <div class="input-pane" :style="{ width: `${inputWidth}px` }">
        <div class="pane-head">
          <span>输入编号（一行一条，行内空格后是备注）</span>
        </div>
        <textarea
          v-model="input"
          class="input"
          spellcheck="false"
          placeholder="Q32012T13F61&#10;Q150B0650 备注写在这里&#10;Q614B14"
          @keydown.ctrl.enter.prevent="runParse"
        />
      </div>
      <div class="splitter" @mousedown.prevent="startDrag" />
      <div class="result-pane">
        <div class="result-head">
          <div class="chips">
            <button
              v-for="item in FILTERS"
              :key="item.id"
              class="chip"
              :class="{ on: filter === item.id }"
              @click="switchFilter(item.id)"
            >
              {{ item.label }}
            </button>
          </div>
          <input v-model="keyword" type="search" class="search" placeholder="在结果里搜" @input="onSearch" />
          <span class="fill" />
          <span class="hint">{{ batch?.summary || '还没有解析结果' }}</span>
        </div>
        <div class="result-body">
          <pre v-if="fastMode" class="fast selectable">{{ fastText }}</pre>
          <div v-else class="cards scroll">
            <article
              v-for="record in records"
              :key="record.index"
              class="card"
              :class="[record.kind, { marked: record.batchMarked || record.historyMarked }]"
              @click="toggleMark(record)"
              :title="record.batchMarked ? '点一下取消「已录入」' : '点一下标记为「已录入」'"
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
            <div v-if="records.length === 0" class="empty hint">
              {{ batch ? '当前筛选下没有记录' : '把编号粘到左边，点「解析」（Ctrl+Enter）' }}
            </div>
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
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.toolbar.wrap {
  flex-wrap: wrap;
  row-gap: 4px;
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
  min-width: 0;
  background: var(--panel);
  border-right: 1px solid var(--border);
}

.pane-head {
  flex: none;
  padding: 4px 8px;
  font-size: 11px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.input {
  flex: 1;
  border: none;
  border-radius: 0;
  padding: 8px 10px;
  font-family: var(--font-mono);
  font-size: 13px;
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

/* 汇总那句话不能被挤成竖排：最多占一半宽，超了省略 */
.result-head .hint {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 46%;
}

.chips {
  display: flex;
  gap: 4px;
  flex: none;
}

.chip {
  font-size: 11px;
  padding: 2px 9px;
  border-radius: 10px;
  background: transparent;
  border: 1px solid var(--border);
  color: var(--muted);
  flex: none;
  white-space: nowrap;
}

.chip.on {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent-deep);
}

.search {
  width: 180px;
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

.card.dup {
  border-color: var(--card-duplicate);
  border-left-color: var(--card-duplicate);
  background: var(--card-bg-duplicate);
}

.card.warn {
  border-color: var(--card-warn);
  border-left-color: var(--card-warn);
  background: var(--card-bg-warn);
}

.card.error {
  border-color: var(--card-error);
  border-left-color: var(--card-error);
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

.empty {
  margin: auto;
  padding: 30px;
}

.fill {
  flex: 1;
}
</style>
