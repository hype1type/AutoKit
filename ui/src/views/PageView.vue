<script setup lang="ts">
/**
 * 数据页（旧版 tools/pages）。
 *
 * 左：条目列表（标题 + 更新时间），右：条目表单 + 表格。
 * 表单和表格都是「改本地草稿 → 落盘」，落盘一律走 command（save_entry），
 * 前端不直接碰文件，也不复制 core 的校验/默认值规则。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open, save } from '@tauri-apps/plugin-dialog'

import {
  deletePage,
  exportPageJsonFile,
  exportPageMarkdownFile,
  getPage,
  importPageFile,
  moveEntry,
  newEntry,
  removeEntry,
  saveEntry,
  type ColumnDef,
  type Entry,
  type PagePayload,
  type TableRow
} from '../api/pages'
import { errorText } from '../api/ipc'
import { useAppStore } from '../stores/app'
import DataTable from '../components/DataTable.vue'
import EntryForm from '../components/pages/EntryForm.vue'

const props = defineProps<{ pageName: string }>()

const app = useAppStore()

const payload = ref<PagePayload | null>(null)
const activeId = ref('')
const draft = ref<Entry | null>(null)
const dirty = ref(false)
const loading = ref(false)
const showTable = ref(true)

let saveTimer = 0

const page = computed(() => payload.value?.page ?? null)
const entries = computed(() => page.value?.条目 ?? [])
const activeEntry = computed(() => entries.value.find((entry) => entry.id === activeId.value) ?? null)

/** 这一条生效的表列（模板「列不固定」时是条目自己的）。 */
const columns = computed<ColumnDef[]>(() => {
  if (!draft.value || !payload.value) return []
  return payload.value.columns[draft.value.id] ?? []
})

/** 表行：`表.行` 直接是数组，core 就是这么存的。 */
const rows = computed<TableRow[]>(() => draft.value?.表?.行 ?? [])

/** 各列最终宽度：后端按 core 的 `layout::table_widths` 算好给的。 */
const widths = computed<number[]>(() =>
  draft.value ? (payload.value?.widths[draft.value.id] ?? []) : []
)

const tableKeyColumn = computed(() => draft.value?.行键列 || payload.value?.template?.表?.行键列 || '')
const tableDef = computed(() => payload.value?.template?.表 ?? null)
const colWidth = computed(() => draft.value?.表列宽 || tableDef.value?.统一列宽 || 0)
const rowHeight = computed(() => draft.value?.表行高 || tableDef.value?.行高 || 0)
const tableAlign = computed(() => draft.value?.表对齐 || tableDef.value?.内容对齐 || '居左')
const showBorders = computed(() => tableDef.value?.显示表格线 !== false)
const autoWidth = computed(() => draft.value?.表自适应列宽 ?? tableDef.value?.列宽自适应 ?? false)
const mergeByValue = computed(() => tableDef.value?.默认合并单元格 !== false)
const openColumns = computed(() => tableDef.value?.列不固定 === true)

const canTable = computed(() => columns.value.length > 0)

async function load(keepActive = false) {
  loading.value = true
  try {
    const next = await getPage(props.pageName)
    payload.value = next
    const list = next.page.条目
    if (!keepActive || !list.some((entry) => entry.id === activeId.value)) {
      activeId.value = list[0]?.id ?? ''
    }
    selectEntry(activeId.value)
    app.setStatus(
      `页面「${next.page.名称}」：${list.length} 条${next.template ? ` · 模板 ${next.template.名称}` : ' · 无模板'}`
    )
  } catch (err) {
    payload.value = null
    app.fail(err, '读取页面失败')
  } finally {
    loading.value = false
  }
}

function selectEntry(id: string) {
  activeId.value = id
  const entry = entries.value.find((item) => item.id === id)
  // 深拷贝：改表单不直接影响已加载的列表，保存后才回填
  draft.value = entry ? (JSON.parse(JSON.stringify(entry)) as Entry) : null
  dirty.value = false
}

function markDirty() {
  dirty.value = true
  window.clearTimeout(saveTimer)
  saveTimer = window.setTimeout(() => void commit(true), 900)
}

async function commit(silent = false) {
  if (!draft.value) return
  window.clearTimeout(saveTimer)
  try {
    const next = await saveEntry(props.pageName, draft.value)
    payload.value = next
    // 用服务端回来的那份刷新草稿（core 会补 更新时间 等字段）
    const fresh = next.page.条目.find((entry) => entry.id === draft.value?.id)
    if (fresh) draft.value = JSON.parse(JSON.stringify(fresh)) as Entry
    dirty.value = false
    if (!silent) app.setStatus(`已保存：${draft.value.标题}`, 'ok')
  } catch (err) {
    app.fail(err, '保存失败')
  }
}

async function addEntry() {
  try {
    const entry = await newEntry('新条目')
    payload.value = await saveEntry(props.pageName, entry)
    activeId.value = entry.id
    selectEntry(entry.id)
    app.setStatus('已新增一条（改完记得保存）', 'ok')
  } catch (err) {
    app.fail(err, '新增条目失败')
  }
}

async function removeActive() {
  if (!draft.value) return
  if (!window.confirm(`删除条目「${draft.value.标题}」？\n（会先进条目回收站，可以还原）`)) return
  try {
    payload.value = await removeEntry(props.pageName, draft.value.id)
    activeId.value = payload.value.page.条目[0]?.id ?? ''
    selectEntry(activeId.value)
    app.setStatus('条目已删除（在回收站里）', 'ok')
  } catch (err) {
    app.fail(err, '删除失败')
  }
}

async function move(delta: number) {
  if (!draft.value) return
  try {
    payload.value = await moveEntry(props.pageName, draft.value.id, delta)
    selectEntry(draft.value.id)
  } catch (err) {
    app.fail(err, '移动失败')
  }
}

/** 表格单元格编辑：只改本地草稿，然后走同一套自动保存。 */
function onCellEdit(payloadEdit: { rowIndex: number; key: string; value: string }) {
  if (!draft.value) return
  const list = draft.value.表?.行
  if (!list) return
  const row = list[payloadEdit.rowIndex]
  if (!row) return
  row[payloadEdit.key] = payloadEdit.value
  markDirty()
}

function addRow() {
  if (!draft.value) return
  if (!draft.value.表) draft.value.表 = { 行: [] }
  if (!draft.value.表.行) draft.value.表.行 = []
  const row: TableRow = {}
  for (const column of columns.value) row[column.键] = ''
  draft.value.表.行.push(row)
  markDirty()
}

function removeRow() {
  if (!draft.value?.表?.行?.length) return
  draft.value.表.行.pop()
  markDirty()
}

function addColumn() {
  if (!draft.value) return
  const key = window.prompt('新列的键（就是这一列数据的名字）', '新列')
  if (!key) return
  if (!draft.value.表列) draft.value.表列 = []
  draft.value.表列.push({ 键: key, 表头: [key], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 })
  for (const row of draft.value.表?.行 ?? []) row[key] = ''
  markDirty()
}

function removeColumn() {
  if (!draft.value?.表列?.length) return
  const last = draft.value.表列[draft.value.表列.length - 1]
  if (!window.confirm(`删掉最后一列「${last.键}」？这一列的数据会一起丢掉。`)) return
  draft.value.表列.pop()
  for (const row of draft.value.表?.行 ?? []) delete row[last.键]
  markDirty()
}

async function doExport(markdown: boolean) {
  try {
    // 内容由 core 生成（`export_markdown` / `export_json`），前端只挑落地路径
    const path = await save({
      defaultPath: markdown ? `${props.pageName}.md` : `${props.pageName}.json`,
      filters: markdown
        ? [{ name: 'Markdown', extensions: ['md'] }]
        : [{ name: 'JSON', extensions: ['json'] }]
    })
    if (!path) return
    const bytes = markdown
      ? await exportPageMarkdownFile(props.pageName, path)
      : await exportPageJsonFile(props.pageName, path)
    app.setStatus(`已导出：${path}（${bytes} 字节）`, 'ok')
  } catch (err) {
    app.fail(err, '导出失败')
  }
}

async function doImport() {
  try {
    const picked = await open({
      multiple: false,
      filters: [
        { name: '页面 JSON', extensions: ['json'] },
        { name: '所有文件', extensions: ['*'] }
      ]
    })
    if (!picked || Array.isArray(picked)) return
    const name = await importPageFile(picked)
    app.setStatus(`已导入页面：${name}`, 'ok')
    window.location.reload()
  } catch (err) {
    app.fail(err, '导入失败')
  }
}

async function removePage() {
  if (!page.value) return
  if (!window.confirm(`删除整页「${page.value.名称}」？\n（页面、图片、模板都会进回收站）`)) return
  try {
    const message = await deletePage(page.value.名称)
    app.setStatus(message, 'ok')
    window.location.reload()
  } catch (err) {
    app.fail(err, '删除页面失败')
  }
}

function onKeydown(event: KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key === 's') {
    event.preventDefault()
    void commit()
  }
}

watch(() => props.pageName, () => void load())

onMounted(() => {
  void load()
  window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  window.clearTimeout(saveTimer)
  window.removeEventListener('keydown', onKeydown)
})
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <strong>{{ page?.名称 ?? props.pageName }}</strong>
      <span v-if="payload?.template" class="badge ghost">模板 {{ payload.template.名称 }}</span>
      <span v-if="payload?.template?.锁定" class="badge">锁定</span>
      <span class="sep" />
      <button @click="addEntry">新建条目</button>
      <button :disabled="!draft" @click="removeActive">删除条目</button>
      <button :disabled="!draft" @click="move(-1)">上移</button>
      <button :disabled="!draft" @click="move(1)">下移</button>
      <span class="sep" />
      <button :disabled="!draft" @click="commit()">保存</button>
      <span class="sep" />
      <button @click="doExport(true)">导出 Markdown</button>
      <button @click="doExport(false)">导出 JSON</button>
      <button @click="doImport">导入页面</button>
      <span class="fill" />
      <button class="danger" @click="removePage">删除整页</button>
    </div>

    <div v-if="loading" class="empty hint">读取中…</div>
    <div v-else-if="!payload" class="empty hint">读不出这一页</div>
    <div v-else class="body">
      <aside class="entry-list">
        <div class="list-head">
          <span>条目 {{ entries.length }}</span>
          <span class="fill" />
          <span v-if="dirty" class="dirty">未保存</span>
        </div>
        <div class="list scroll">
          <button
            v-for="entry in entries"
            :key="entry.id"
            class="entry"
            :class="{ active: entry.id === activeId }"
            @click="selectEntry(entry.id)"
          >
            <span class="title">{{ entry.标题 || '（无标题）' }}</span>
            <span class="time hint">{{ entry.更新时间 }}</span>
          </button>
          <div v-if="entries.length === 0" class="hint empty-list">
            这一页还没有条目{{ payload.template ? '，点「新建条目」开始' : '；先给它指定一个模板' }}
          </div>
        </div>
      </aside>

      <section v-if="draft" class="editor">
        <div class="editor-head">
          <input
            v-model="draft.标题"
            class="title-input"
            placeholder="条目标题"
            @input="markDirty()"
          />
          <span class="hint">更新于 {{ draft.更新时间 }}</span>
          <span class="fill" />
          <label v-if="canTable" class="check">
            <input v-model="showTable" type="checkbox" />
            <span>显示表格</span>
          </label>
        </div>

        <div class="editor-body scroll">
          <EntryForm
            :page-name="props.pageName"
            :entry="draft"
            :blocks="payload.blocks"
            :orphans="payload.orphans.filter((o) => o.entry === draft?.id || o.title === draft?.标题)"
            @change="markDirty()"
          />

          <div v-if="canTable && showTable" class="table-wrap">
            <div class="table-head">
              <span class="hint">
                表格 {{ rows.length }} 行 × {{ columns.length }} 列
                <template v-if="tableKeyColumn"> · 行键列「{{ tableKeyColumn }}」固定在最左</template>
              </span>
              <span class="fill" />
              <template v-if="openColumns">
                <button class="mini" @click="addColumn">＋列</button>
                <button class="mini" @click="removeColumn">－列</button>
              </template>
              <button class="mini" @click="addRow">＋行</button>
              <button class="mini" @click="removeRow">－行</button>
            </div>
            <DataTable
              :columns="columns"
              :rows="rows"
              :key-column="tableKeyColumn"
              :col-width="colWidth"
              :row-height="rowHeight"
              :align="tableAlign"
              :show-borders="showBorders"
              :auto-width="autoWidth"
              :merge-by-value="mergeByValue"
              :widths="widths"
              @edit="onCellEdit"
            />
          </div>
          <div v-else-if="payload.blocks.length === 0" class="hint no-template">
            <p>这一页的模板里没有任何块，也没有表。</p>
            <p>到「数据模板」里改模板，或者新建一个带块的工具页。</p>
          </div>
        </div>
      </section>
      <section v-else class="editor empty">
        <div class="hint">左边挑一条条目</div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.entry-list {
  width: 210px;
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
  padding: 4px 8px;
  font-size: 11px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.dirty {
  color: var(--card-warn);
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
  background: transparent;
  text-align: left;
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

.empty-list {
  padding: 12px 8px;
  line-height: 1.6;
}

.editor {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel);
}

.editor.empty {
  align-items: center;
  justify-content: center;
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

.title-input {
  max-width: 340px;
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
  display: flex;
  flex-direction: column;
  flex: 1;
  min-height: 320px;
  border-top: 1px solid var(--border);
  margin-top: 8px;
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

.mini {
  font-size: 11px;
  padding: 1px 8px;
}

.no-template {
  padding: 20px;
  line-height: 1.8;
}

.badge {
  font-size: 10px;
  padding: 0 6px;
  border-radius: 8px;
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.badge.ghost {
  background: transparent;
  border: 1px solid var(--border);
  color: var(--muted);
}

.empty {
  margin: auto;
  padding: 30px;
}

.fill {
  flex: 1;
}
</style>
