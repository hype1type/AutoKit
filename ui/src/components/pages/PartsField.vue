<script setup lang="ts">
/**
 * 「标准件」块（对齐旧版 `tools/pages/parts.rs`）。
 *
 * 存法照旧：一行 `型号` 或 `型号<Tab>名称` —— 只写型号时名称**现查目录**（目录里改名，
 * 页面上跟着变）；带名称的是「这一条自己的叫法」（比如螺纹生成器拼出来的
 * `螺母-M05*0.8`）。规则全在 core（`partcode` / `thread`），这里只排界面。
 *
 * 布局也照旧：左边搜型号 → 已加列表；右边看选中件的**标准件图**（没有图就摊规格表）；
 * 下面一条螺纹名生成器（公称直径 + 螺距 chips + 件名 → 预览 → 用这个名称）。
 */
import { computed, ref, watch } from 'vue'
import { CopyDocument, DocumentCopy, Plus } from '@element-plus/icons-vue'

import { searchCatalog, type CatalogRow } from '../../api/catalog'
import { copyText } from '../../api/clipboard'
import { imageBytes, slotImages } from '../../api/image'
import {
  parsePartsText,
  partAssist,
  partsJoinLine,
  threadPartName,
  threadPitches,
  type PartAssist,
  type PitchOption
} from '../../api/parts'
import { useAppStore } from '../../stores/app'
import { toastError, toastOk } from '../../ui/feedback'

const props = defineProps<{
  /** 块的键（只用来给 DOM 一个稳定前缀）。 */
  blockKey: string
  /** 值：一行一个 `型号` 或 `型号<Tab>名称`。 */
  modelValue: string[]
  readonly?: boolean
}>()

const emit = defineEmits<{ (e: 'update:modelValue', value: string[]): void }>()

const app = useAppStore()

/** 一行拆成（型号, 自己起的名字）：Tab 是 core 约定的分隔符。 */
interface Row {
  model: string
  own: string
}

const rows = computed<Row[]>(() =>
  (props.modelValue ?? []).map((line) => {
    const at = line.indexOf('\t')
    if (at < 0) return { model: line.trim(), own: '' }
    return { model: line.slice(0, at).trim(), own: line.slice(at + 1).trim() }
  })
)

/** 型号 → 目录信息（名称 / 标准 / 页次 / 自动解析的公称直径）。 */
const assists = ref<Record<string, PartAssist>>({})

async function loadAssist(model: string) {
  if (!model || assists.value[model]) return
  try {
    assists.value[model] = await partAssist(model)
  } catch {
    /* 查不到就退化成「只有型号」，不影响录入 */
  }
}

watch(
  rows,
  (list) => {
    for (const row of list) void loadAssist(row.model)
  },
  { immediate: true, deep: true }
)

/** 这一行显示的名字：自己起过用自己起的，否则用目录名。 */
function nameOf(row: Row): string {
  if (row.own) return row.own
  return assists.value[row.model]?.name ?? ''
}

function codeOf(row: Row): string {
  return assists.value[row.model]?.code || row.model
}

// ---------------------------------------------------------------------------
// 搜索 + 已加列表
// ---------------------------------------------------------------------------
const keyword = ref('')
const hits = ref<CatalogRow[]>([])
let searchSeq = 0

async function search(text: string) {
  keyword.value = text
  const query = text.trim()
  const seq = ++searchSeq
  if (!query) {
    hits.value = []
    return
  }
  try {
    const found = await searchCatalog(query, 12)
    if (seq === searchSeq) hits.value = found
  } catch {
    if (seq === searchSeq) hits.value = []
  }
}

function write(next: string[]) {
  emit('update:modelValue', next)
}

async function addModel(model: string) {
  const code = model.trim()
  if (!code) return
  if (rows.value.some((row) => row.model === code)) {
    app.setStatus(`${code} 已经在清单里了`, 'error')
    return
  }
  write([...(props.modelValue ?? []), await partsJoinLine(code, '')])
  picked.value = code
  keyword.value = ''
  hits.value = []
  void loadAssist(code)
}

/** 回车：加第一条命中。 */
function addFirstHit() {
  const first = hits.value[0]
  if (first) void addModel(first.code)
}

function removeModel(model: string) {
  write(
    (props.modelValue ?? []).filter((line) => {
      const at = line.indexOf('\t')
      return (at < 0 ? line.trim() : line.slice(0, at).trim()) !== model
    })
  )
  if (picked.value === model) picked.value = ''
}

/** 粘贴选型：整段文本交给 core 解析，去重后追加。 */
const pasteOpen = ref(false)
const pasteText = ref('')

async function applyPaste() {
  const text = pasteText.value.trim()
  if (!text) return
  try {
    const lines = await parsePartsText(text)
    const existing = new Set(rows.value.map((row) => row.model))
    const next = [...(props.modelValue ?? [])]
    let added = 0
    for (const line of lines) {
      if (!line.model || existing.has(line.model)) continue
      existing.add(line.model)
      next.push(await partsJoinLine(line.model, line.name))
      void loadAssist(line.model)
      added += 1
    }
    write(next)
    pasteOpen.value = false
    pasteText.value = ''
    toastOk(added > 0 ? `已加入 ${added} 条` : '这些型号都已经在清单里了')
  } catch (err) {
    toastError(err, '解析选型文本失败')
  }
}

// ---------------------------------------------------------------------------
// 右栏：选中件的标准件图 / 规格表
// ---------------------------------------------------------------------------
const picked = ref('')
const imageUrl = ref('')

watch(picked, (model) => {
  void showPicked(model)
})

async function showPicked(model: string) {
  imageUrl.value = ''
  if (!model) return
  const code = assists.value[model]?.code || model
  try {
    const bundle = await slotImages(code)
    const part = bundle.slots.find((slot) => slot.slot === '标准件' && slot.path)
    if (!part?.path) return
    const bytes = await imageBytes(part.path)
    imageUrl.value = URL.createObjectURL(new Blob([bytes]))
  } catch {
    /* 没有标准件图就留空，界面会退化成规格摘要 */
  }
}

const pickedRow = computed(() => rows.value.find((row) => row.model === picked.value) ?? null)
const pickedAssist = computed(() => (picked.value ? assists.value[picked.value] : undefined))

function jumpToCatalog(row: Row) {
  app.requestNav({ tool: 'catalog', code: codeOf(row) })
}

async function copyName(row: Row) {
  const text = `${row.model} ${nameOf(row)}`.trim()
  try {
    await copyText(text)
    toastOk(`已复制：${text}`)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

// ---------------------------------------------------------------------------
// 螺纹名生成器（旧版 parts_thread_box）
// ---------------------------------------------------------------------------
const noun = ref('')
const dia = ref('')
const pitch = ref('')
const pitches = ref<PitchOption[]>([])
const preview = ref('')
/** 直径是手填的还是从型号解析的（界面上标「手填 / 自动」）。 */
const diaManual = ref(false)

async function syncThread() {
  const model = picked.value
  if (!model) return
  const assist = assists.value[model] ?? (await partAssist(model).catch(() => null))
  if (assist) assists.value[model] = assist
  if (!diaManual.value) dia.value = assist?.autoDiameter ?? ''
  if (!noun.value) noun.value = nameOf(pickedRow.value ?? { model, own: '' })
  try {
    pitches.value = dia.value ? await threadPitches(dia.value) : []
  } catch {
    pitches.value = []
  }
  if (!pitches.value.some((item) => item.pitch === pitch.value)) {
    pitch.value = pitches.value[0]?.pitch ?? ''
  }
  await refreshPreview()
}

async function refreshPreview() {
  if (!picked.value || !dia.value || !pitch.value) {
    preview.value = ''
    return
  }
  try {
    preview.value = await threadPartName(noun.value, dia.value, pitch.value)
  } catch {
    preview.value = ''
  }
}

watch(picked, () => {
  diaManual.value = false
  noun.value = ''
  pitch.value = ''
  void syncThread()
})

watch([dia, pitch], () => {
  void syncThread()
})

watch(noun, () => {
  void refreshPreview()
})

/** 「用这个名称」：把预览写进这一行的「自己起的名字」里。 */
async function useThreadName() {
  const row = pickedRow.value
  if (!row || !preview.value) return
  const line = await partsJoinLine(row.model, preview.value)
  write(
    (props.modelValue ?? []).map((item) => {
      const at = item.indexOf('\t')
      const model = at < 0 ? item.trim() : item.slice(0, at).trim()
      return model === row.model ? line : item
    })
  )
  toastOk(`已把这一行改名为「${preview.value}」`)
}
</script>

<template>
  <!-- 只读：一行一条，点行跳目录，另给「复制名称」 -->
  <div v-if="readonly" class="parts-readonly">
    <div v-if="rows.length === 0" class="hint">（还没挂标准件）</div>
    <div
      v-for="row in rows"
      :key="`ro-${row.model}`"
      class="ro-row"
      :title="`去目录看 ${codeOf(row)}`"
      @click="jumpToCatalog(row)"
    >
      <span class="mono code">{{ row.model }}</span>
      <span class="hint name">{{ nameOf(row) }}</span>
      <span class="fill" />
      <el-button size="small" text :icon="CopyDocument" @click.stop="copyName(row)">
        复制名称
      </el-button>
      <span class="hint jump">查看 ↗</span>
    </div>
  </div>

  <!-- 编辑 -->
  <div v-else class="parts">
    <div class="head">
      <span class="hint">
        <template v-if="rows.length === 0">还没有：左边输型号，点一条加进来</template>
        <template v-else>已加 {{ rows.length }} 个 · 点一行右边看规格</template>
      </span>
      <span class="fill" />
      <el-button size="small" :icon="DocumentCopy" @click="pasteOpen = true">粘贴选型…</el-button>
    </div>

    <div class="cols">
      <div class="left">
        <el-input
          :model-value="keyword"
          size="small"
          placeholder="输型号（Q3）或名称（螺栓），回车加第一条"
          clearable
          @update:model-value="search(String($event ?? ''))"
          @keyup.enter="addFirstHit"
        />
        <div v-if="hits.length" class="hits">
          <div
            v-for="hit in hits"
            :key="hit.code"
            class="hit"
            :title="`加入 ${hit.code}`"
            @click="addModel(hit.code)"
          >
            <span class="mono code">{{ hit.code }}</span>
            <span class="hint name">{{ hit.name }}</span>
            <el-icon class="plus"><Plus /></el-icon>
          </div>
        </div>

        <div class="added">
          <div v-if="rows.length === 0" class="hint empty">
            空的：上面搜型号，点一条就进来
          </div>
          <div
            v-for="row in rows"
            :key="`add-${row.model}`"
            class="added-row"
            :class="{ active: row.model === picked }"
            @click="picked = row.model"
          >
            <span class="mono code">{{ row.model }}</span>
            <span class="hint name">{{ nameOf(row) }}</span>
            <span class="fill" />
            <el-button
              size="small"
              text
              title="去目录看这一件"
              @click.stop="jumpToCatalog(row)"
            >
              ↗
            </el-button>
            <el-button
              size="small"
              text
              type="danger"
              title="从清单里移出"
              @click.stop="removeModel(row.model)"
            >
              ×
            </el-button>
          </div>
        </div>
      </div>

      <div class="right">
        <template v-if="pickedRow">
          <div class="spec-head">
            <span class="mono code">{{ pickedRow.model }}</span>
            <span class="fill" />
            <el-button size="small" text :icon="CopyDocument" @click="copyName(pickedRow)">
              复制名称
            </el-button>
          </div>
          <div v-if="nameOf(pickedRow)" class="hint">{{ nameOf(pickedRow) }}</div>
          <div class="hint meta">
            <template v-if="pickedAssist?.standard">{{ pickedAssist.standard }} · </template>
            页次 {{ pickedAssist?.page || '—' }}
          </div>
          <div class="thumb">
            <el-image v-if="imageUrl" :src="imageUrl" fit="contain" class="thumb-img" preview-teleported />
            <span v-else class="hint small">这件还没有标准件图（去目录挂「标准件」图）</span>
          </div>
        </template>
        <div v-else class="hint small empty-right">点左边一条，这里显示它的标准件图</div>
      </div>
    </div>

    <!-- 螺纹名生成器 -->
    <div v-if="pickedRow" class="thread">
      <div class="thread-line">
        <span class="hint">公称直径</span>
        <el-input
          v-model="dia"
          size="small"
          class="dia"
          placeholder="M5"
          @input="diaManual = true"
        />
        <span class="hint small">{{ diaManual ? '手填' : '自动' }}</span>
        <span class="hint">件名</span>
        <el-input v-model="noun" size="small" class="noun" placeholder="取这一件的产品名称" />
      </div>
      <div class="pitches">
        <el-tag
          v-for="item in pitches"
          :key="item.pitch"
          size="small"
          :type="item.pitch === pitch ? 'primary' : 'info'"
          :effect="item.pitch === pitch ? 'dark' : 'plain'"
          class="pitch"
          @click="pitch = item.pitch"
        >
          {{ item.pitch }}<template v-if="item.coarse">（粗）</template>
        </el-tag>
        <span v-if="pitches.length === 0" class="hint small">
          {{ dia ? '这个直径没有螺距档位' : '型号里看不出直径，手填一个（如 M5）' }}
        </span>
      </div>
      <div class="preview mono">{{ preview || '—' }}</div>
      <div class="thread-actions">
        <el-button size="small" type="primary" :disabled="!preview" @click="useThreadName">
          用这个名称
        </el-button>
        <span class="hint small">只改这一行的叫法，不动目录</span>
      </div>
    </div>

    <el-dialog v-model="pasteOpen" title="粘贴选型" width="480px" align-center>
      <el-input
        v-model="pasteText"
        type="textarea"
        :autosize="{ minRows: 6, maxRows: 14 }"
        placeholder="把选型文本整段贴进来（一行一个，型号和名称用空格或 Tab 分隔都行）"
      />
      <template #footer>
        <el-button @click="pasteOpen = false">取消</el-button>
        <el-button type="primary" @click="applyPaste">加入清单</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.parts {
  display: flex;
  flex-direction: column;
  gap: 6px;
  width: 100%;
}

.head {
  display: flex;
  align-items: center;
  gap: 6px;
}

.cols {
  display: flex;
  gap: 8px;
  align-items: flex-start;
}

.left {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.hits,
.added {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  overflow: hidden;
}

.hits {
  max-height: 170px;
  overflow-y: auto;
}

.hit,
.added-row,
.ro-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 3px 8px;
  font-size: 12px;
  cursor: pointer;
}

.hit:hover,
.added-row:hover,
.ro-row:hover {
  background: var(--row-hover);
}

.added-row.active {
  background: var(--accent-soft);
}

.ro-row {
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  margin-bottom: 3px;
}

.code {
  flex: none;
  font-weight: 700;
  color: var(--accent-deep);
}

.name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.jump {
  flex: none;
  color: var(--accent);
}

.plus {
  flex: none;
  color: var(--accent);
}

.empty {
  padding: 8px;
}

.right {
  width: 240px;
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 3px;
}

.spec-head {
  display: flex;
  align-items: center;
  gap: 4px;
}

.meta {
  font-size: 10.5px;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.thumb {
  height: 140px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
  overflow: hidden;
}

.thumb-img {
  width: 100%;
  height: 100%;
}

.small {
  font-size: 10.5px;
}

.empty-right {
  border: 1px dashed var(--border);
  border-radius: var(--radius-sm);
  padding: 12px;
}

.thread {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-top: 6px;
  border-top: 1px solid var(--border);
}

.thread-line {
  display: flex;
  align-items: center;
  gap: 6px;
}

.dia {
  width: 82px;
  flex: none;
}

.noun {
  flex: 1;
  min-width: 0;
}

.pitches {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.pitch {
  cursor: pointer;
}

.preview {
  font-weight: 700;
  font-size: 12px;
  color: var(--text);
}

.thread-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.fill {
  flex: 1;
}
</style>
