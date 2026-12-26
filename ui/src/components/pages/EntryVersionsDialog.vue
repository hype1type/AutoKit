<script setup lang="ts">
/**
 * 条目历史（`entry_history`）：每保存一次留一份旧版，能看差异、能还原。
 *
 * 只画 + 调 api，不碰草稿：还原成功后把新的 payload 交给 `PageView`，
 * 由它替换当前页数据（那里才知道草稿要不要重算）。
 *
 * ## 对比基准为什么默认是「下一版」而不是「现在」
 *
 * 留档记的是**保存之前**的内容，所以相邻两份之间正好差「那一次保存改了什么」：
 *
 * ```text
 * 留档 19:23:45 → 留档 19:29:35 → ... → 留档 20:43:49 → 现在的内容
 *        ↑ 两份之间 = 前一次保存改的
 * ```
 *
 * 默认拿「现在」当基准的话，刚保存完打开历史，最新那一份和现在一模一样，
 * 屏幕上就是一句「这一版和当前内容一样」—— 看起来像没有对比。
 * 所以默认往后比（最新那份才比到现在），想算「还原会改什么」再切「对比现在」。
 *
 * 差异只比「标题 + 块的内容 + 表行数」：列宽 / 行高 / 对齐这种摆设上的改动
 * 不值得在历史里刷一屏。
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
import { diffValue, type DiffSeg } from '../../ui/textDiff'

const props = defineProps<{
  modelValue: boolean
  pageName: string
  entryId: string
  /** 当前这一条（「对比现在」的基准）；没有就只显示历史内容。 */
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
/** 选中的那一份。 */
const activeEntry = ref<Entry | null>(null)
/** 它**后面**那一份（更新的留档；最新那份就是「现在」）。 */
const afterEntry = ref<Entry | null>(null)
const reading = ref(false)
/** 对比基准：`next` = 往后比（默认），`now` = 和现在的内容比。 */
const compare = ref<'next' | 'now'>('next')

/** 读过的存档（点来点去不重复问后端）。 */
const cache = new Map<string, Entry>()

/** 值 → 多行文本：数组一行一项，改一个件号就只高亮那一行。 */
function textOf(value: unknown): string {
  if (value === null || value === undefined) return ''
  if (typeof value === 'string') return value.trim()
  if (typeof value === 'number' || typeof value === 'boolean') return String(value)
  if (Array.isArray(value)) {
    if (value.length === 0) return ''
    return value
      .map((item) => (typeof item === 'string' ? item : JSON.stringify(item)))
      .join('\n')
  }
  return JSON.stringify(value, null, 2) ?? ''
}

interface ChangeRow {
  key: string
  /** 块的存亡：整块新填的标「新增」，整块清空的标「删除」。 */
  tag: '新增' | '删除' | ''
  segs: DiffSeg[]
}

/** 一版 → 基准版：只列真的变了的块（含标题）。 */
const changes = computed<ChangeRow[]>(() => {
  const before = activeEntry.value
  if (!before) return []
  const after = compare.value === 'now' ? props.current : afterEntry.value ?? undefined
  const rows: ChangeRow[] = []
  const push = (key: string, oldText: string, newText: string) => {
    if (oldText === newText) return
    const tag = !oldText && newText ? '新增' : oldText && !newText ? '删除' : ''
    rows.push({ key, tag, segs: diffValue(oldText, newText) })
  }
  push('标题', (before.标题 ?? '').trim(), (after?.标题 ?? '').trim())
  const oldBlocks = before.块 ?? {}
  const newBlocks = after?.块 ?? {}
  const keys = [...Object.keys(oldBlocks), ...Object.keys(newBlocks).filter((k) => !(k in oldBlocks))]
  for (const key of keys) push(key, textOf(oldBlocks[key]), textOf(newBlocks[key]))
  return rows
})

/** 表行数变化（没有表就是 0）——单列一行，不混进块里。 */
function rowsOf(entry: Entry | null | undefined): number {
  const table = entry?.表 as { 行?: unknown[] } | undefined
  return Array.isArray(table?.行) ? table.行.length : 0
}

const rowDelta = computed(() => {
  const before = activeEntry.value
  if (!before) return null
  const after = compare.value === 'now' ? props.current : afterEntry.value ?? undefined
  const oldCount = rowsOf(before)
  const newCount = rowsOf(after)
  if (oldCount === newCount) return null
  return { before: oldCount, after: newCount }
})

/** 短时间：`11-09 19:23:45`。 */
function shortTime(time: string): string {
  return time.length >= 19 ? time.slice(5) : time
}

/** 顶上那句「从哪儿比到哪儿」。 */
const baseText = computed(() => {
  const index = items.value.findIndex((item) => item.file === activeFile.value)
  if (compare.value === 'now') return '这一版 → 现在的内容（还原后就是这个差）'
  const newer = index > 0 ? items.value[index - 1] : null
  if (newer) return `这一版 → 往后那一版 ${shortTime(newer.time)}（那一次保存改了什么）`
  return '这一版 → 现在（没有比它更新的留档）'
})

const emptyText = computed(() => {
  if (compare.value === 'now') return '这一版和现在一样：只有列宽 / 对齐这类显示设置不同。'
  // 最新那一份的「下一版」就是现在，措辞跟着换
  const index = items.value.findIndex((item) => item.file === activeFile.value)
  return index > 0
    ? '这一版和下一版一样：那次保存只改了列宽 / 对齐这类显示设置。'
    : '这一版和现在一样（它是最新的一版）：只有列宽 / 对齐这类显示设置不同。'
})

async function readCached(file: string): Promise<Entry> {
  const hit = cache.get(file)
  if (hit) return hit
  const entry = await entryHistoryRead(props.pageName, props.entryId, file)
  cache.set(file, entry)
  return entry
}

async function load() {
  error.value = ''
  loading.value = true
  activeFile.value = ''
  activeEntry.value = null
  afterEntry.value = null
  cache.clear()
  compare.value = 'next'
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

/** 连续点几版时只认最后一次（晚回来的不能盖掉后点的）。 */
let seq = 0

async function select(file: string) {
  const my = ++seq
  activeFile.value = file
  activeEntry.value = null
  afterEntry.value = null
  reading.value = true
  try {
    const picked = await readCached(file)
    const index = items.value.findIndex((item) => item.file === file)
    const newer = index > 0 ? items.value[index - 1] : null
    // 最新那一份的「下一状态」就是现在的内容
    const after = newer ? await readCached(newer.file) : props.current ?? null
    if (my !== seq) return
    activeEntry.value = picked
    afterEntry.value = after
  } catch (err) {
    if (my !== seq) return
    toastError(err, '读这一版历史失败')
  } finally {
    if (my === seq) reading.value = false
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
  <el-dialog v-model="visible" title="条目历史" width="820px" class="hist-dialog">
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
          <span class="time mono">{{ shortTime(item.time) }}</span>
          <span class="hint">{{ item.blocks }} 个块</span>
        </div>
      </aside>

      <section class="detail">
        <div v-if="reading" class="hint">读这一版…</div>
        <template v-else-if="activeEntry">
          <div class="detail-head">
            <strong class="title">{{ activeEntry.标题 || '（无标题）' }}</strong>
            <el-radio-group v-model="compare" size="small">
              <el-radio-button value="next">对比下一版</el-radio-button>
              <el-radio-button value="now">对比现在</el-radio-button>
            </el-radio-group>
          </div>
          <div class="hint base-line">{{ baseText }}</div>
          <!-- 差异：左边是这一版，右边是基准版；改动的字直接标出来 -->
          <div v-if="changes.length === 0 && !rowDelta" class="hint">
            {{ emptyText }}
          </div>
          <div v-else class="rows">
            <div v-for="row in changes" :key="row.key" class="row">
              <span class="key">
                {{ row.key }}
                <em v-if="row.tag" class="tag">{{ row.tag }}</em>
              </span>
              <span class="val"><span
                  v-for="(seg, index) in row.segs"
                  :key="index"
                  :class="['seg', seg.kind === '=' ? 'same' : seg.kind === '-' ? 'del' : 'add']"
                >{{ seg.text }}</span></span>
            </div>
            <div v-if="rowDelta" class="row">
              <span class="key">表</span>
              <span class="val">
                <span class="seg del">{{ rowDelta.before }} 行</span>
                <span class="arrow">→</span>
                <span class="seg add">{{ rowDelta.after }} 行</span>
              </span>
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
  max-height: 58vh;
}

.list {
  width: 190px;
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
  font-size: var(--font-size-sm);
}

.item:hover {
  background: var(--accent-soft);
}

.item.active {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.time {
  font-size: var(--font-size-sm);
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
  align-items: center;
  gap: 10px;
}

.title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.base-line {
  padding-bottom: 4px;
  border-bottom: 1px solid var(--border);
}

.rows {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.row {
  display: grid;
  grid-template-columns: 108px minmax(0, 1fr);
  gap: 8px;
  align-items: start;
  font-size: var(--font-size-sm);
  padding-bottom: 6px;
  border-bottom: 1px dashed var(--border);
}

.key {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
  word-break: break-all;
  display: flex;
  align-items: baseline;
  gap: 4px;
}

.tag {
  flex: none;
  font-style: normal;
  font-size: var(--font-size-2xs);
  padding: 0 4px;
  border-radius: var(--radius-micro);
  border: 1px solid var(--border);
  color: var(--hint-text);
}

/* 值整段显示、保留换行：以前只给一行 + 省略号，长内容根本看不出改了什么 */
.val {
  white-space: pre-wrap;
  word-break: break-word;
  line-height: 1.55;
  min-width: 0;
}

.seg.same {
  color: var(--text);
}

.seg.del {
  color: var(--diff-del);
  text-decoration: line-through;
  background: var(--diff-del-bg);
  border-radius: var(--radius-micro);
}

.seg.add {
  color: var(--diff-add);
  background: var(--diff-add-bg);
  border-radius: var(--radius-micro);
}

.arrow {
  color: var(--hint-text);
  margin: 0 4px;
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
