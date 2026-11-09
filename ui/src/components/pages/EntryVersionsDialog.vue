<script setup lang="ts">
/**
 * 条目历史（`entry_history`）：每保存一次留一份旧版，能看差异、能还原。
 *
 * 只画 + 调 api，不碰草稿：还原成功后把新的 payload 交给 `PageView`，
 * 由它替换当前页数据（那里才知道草稿要不要重算）。
 *
 * 差异只比「块」的文本值 + 表行数 —— 这是人实际会看的两样；
 * 列宽 / 行高这种摆设上的改动不值得在历史里刷一屏。
 */
import { computed, ref, watch } from 'vue'
import { Refresh } from '@element-plus/icons-vue'

import {
  entryHistory,
  entryHistoryRead,
  entryHistoryRestore,
  type Entry,
  type EntryHistoryItem
} from '../../api/pages'
import { errorText } from '../../api/ipc'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  modelValue: boolean
  pageName: string
  entryId: string
  /** 当前这一条（用来算差异）；没有就只显示历史内容。 */
  current?: Entry
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  (e: 'restored', entry: Entry): void
}>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const items = ref<EntryHistoryItem[]>([])
const loading = ref(false)
const error = ref('')
const activeFile = ref('')
const activeEntry = ref<Entry | null>(null)
const reading = ref(false)

/** 值 → 一行字（表格值只报行数，块值按文本）。 */
function textOf(value: unknown): string {
  if (value === null || value === undefined) return ''
  if (typeof value === 'string') return value.trim()
  if (typeof value === 'number' || typeof value === 'boolean') return String(value)
  if (Array.isArray(value)) return `${value.length} 行`
  return JSON.stringify(value) ?? ''
}

/** 一版历史 vs 当前：只列有变化的块。 */
const changes = computed(() => {
  const old = activeEntry.value
  if (!old) return []
  const now = props.current
  const keys = new Set([...Object.keys(old.块 ?? {}), ...Object.keys(now?.块 ?? {})])
  const rows: { key: string; before: string; after: string }[] = []
  for (const key of keys) {
    const before = textOf((old.块 ?? {})[key])
    const after = textOf((now?.块 ?? {})[key])
    if (before !== after) rows.push({ key, before, after })
  }
  return rows
})

/** 表行数变化（没有表就是 0）。 */
function rowsOf(entry: Entry | null): number {
  const table = entry?.表 as { 行?: unknown[] } | undefined
  return Array.isArray(table?.行) ? table.行.length : 0
}

async function load() {
  error.value = ''
  loading.value = true
  activeFile.value = ''
  activeEntry.value = null
  try {
    items.value = await entryHistory(props.pageName, props.entryId)
    if (items.value[0]) await select(items.value[0].file)
  } catch (err) {
    error.value = errorText(err)
    items.value = []
  } finally {
    loading.value = false
  }
}

async function select(file: string) {
  activeFile.value = file
  reading.value = true
  try {
    activeEntry.value = await entryHistoryRead(props.pageName, props.entryId, file)
  } catch (err) {
    activeEntry.value = null
    toastError(err, '读这一版历史失败')
  } finally {
    reading.value = false
  }
}

async function restore() {
  const file = activeFile.value
  if (!file) return
  const ok = await confirmAction(
    '把这一条内容还原成这一版？\n现在的这一份会先存进历史，所以还原错了还能再还回来。',
    { title: '还原历史版本', confirmText: '还原' }
  )
  if (!ok) return
  try {
    const payload = await entryHistoryRestore(props.pageName, props.entryId, file)
    const entry = payload.page.条目.find((item) => item.id === props.entryId)
    if (entry) emit('restored', entry)
    toastOk('已还原到这一版（改动还在草稿里，记得保存）')
    visible.value = false
  } catch (err) {
    toastError(err, '还原失败')
  }
}

watch(
  () => [props.modelValue, props.entryId] as const,
  ([open]) => {
    if (open) void load()
  },
  // 组件是按需渲染的（`v-if`）：挂载时弹窗可能已经是开着的，那时没有「打开」这一次变化
  { immediate: true }
)
</script>

<template>
  <el-dialog v-model="visible" title="条目历史" width="720px" class="hist-dialog">
    <div class="body">
      <aside class="list">
        <div class="list-head">
          <span class="hint">每次保存前留一份，最多 30 版</span>
          <span class="fill" />
          <el-button size="small" text :icon="Refresh" :loading="loading" @click="load" />
        </div>
        <div v-if="error" class="hint error-line">{{ error }}</div>
        <div v-else-if="items.length === 0 && !loading" class="hint empty">
          还没有历史：改一次并保存之后，旧的那一份就会出现在这里
        </div>
        <div
          v-for="item in items"
          :key="item.file"
          class="item"
          :class="{ active: item.file === activeFile }"
          @click="select(item.file)"
        >
          <span class="time mono">{{ item.time }}</span>
          <span class="hint">{{ item.blocks }} 个块</span>
        </div>
      </aside>

      <section class="detail">
        <div v-if="reading" class="hint">读这一版…</div>
        <template v-else-if="activeEntry">
          <div class="detail-head">
            <strong>{{ activeEntry.标题 || '（无标题）' }}</strong>
            <span class="hint">表 {{ rowsOf(activeEntry) }} 行</span>
          </div>
          <!-- 差异：这一版 → 当前草稿。没有变化时说一句，免得以为是空的 -->
          <div v-if="changes.length === 0" class="hint">
            这一版和当前内容一样（只有列宽 / 对齐这类显示设置不同）。
          </div>
          <div v-else class="rows">
            <div v-for="row in changes" :key="row.key" class="row">
              <span class="key">{{ row.key }}</span>
              <span class="before" :title="row.before">{{ row.before || '—' }}</span>
              <span class="arrow">→</span>
              <span class="after" :title="row.after">{{ row.after || '—' }}</span>
            </div>
            <div
              v-if="rowsOf(activeEntry) !== rowsOf(current ?? null)"
              class="row"
            >
              <span class="key">表</span>
              <span class="before">{{ rowsOf(activeEntry) }} 行</span>
              <span class="arrow">→</span>
              <span class="after">{{ rowsOf(current ?? null) }} 行</span>
            </div>
          </div>
        </template>
        <div v-else class="hint">左边挑一版看内容</div>
      </section>
    </div>

    <template #footer>
      <span class="hint footer-hint">还原只是改回内容，保存后才写进页面</span>
      <el-button @click="visible = false">关闭</el-button>
      <el-button type="primary" :disabled="!activeFile" @click="restore">还原这一版</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.body {
  display: flex;
  gap: 12px;
  min-height: 320px;
  max-height: 56vh;
}

.list {
  width: 250px;
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 2px;
  overflow: auto;
  border-right: 1px solid var(--border);
  padding-right: 8px;
}

.list-head {
  display: flex;
  align-items: center;
  gap: 6px;
  padding-bottom: 4px;
}

.fill {
  flex: 1;
}

.item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 8px;
  border-radius: var(--radius-sm);
  cursor: pointer;
  font-size: 12px;
}

.item:hover {
  background: var(--accent-soft);
}

.item.active {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.time {
  font-size: 11.5px;
}

.detail {
  flex: 1;
  min-width: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.detail-head {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.rows {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.row {
  display: grid;
  grid-template-columns: 96px minmax(0, 1fr) 16px minmax(0, 1fr);
  gap: 6px;
  align-items: baseline;
  font-size: 12px;
  padding: 2px 0;
  border-bottom: 1px dashed var(--border);
}

.key {
  font-size: 11px;
  color: var(--hint-text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.before,
.after {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.before {
  color: var(--hint-text);
  text-decoration: line-through;
}

.after {
  color: var(--text);
}

.arrow {
  color: var(--hint-text);
  text-align: center;
}

.empty {
  padding: 8px 2px;
  line-height: 1.6;
}

.error-line {
  color: var(--danger);
}

.footer-hint {
  float: left;
  line-height: 32px;
}
</style>
