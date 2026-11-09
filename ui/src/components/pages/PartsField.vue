<script setup lang="ts">
/**
 * 「标准件」块（对齐旧版 `tools/pages/parts.rs`）。
 *
 * 存法照旧：一行 `型号` 或 `型号<Tab>名称` —— 只写型号时名称**现查目录**（目录里改名，
 * 页面上跟着变）；带名称的是「这一条自己的叫法」（比如螺纹生成器拼出来的
 * `螺母-M05*0.8`）。规则全在 core（`partcode` / `thread`），这里只排界面。
 *
 * 布局：左边搜型号 → 已加列表；右边看选中件的**标准件图**（点图放大）。
 * 只读态也是这个布局（图照样能看），只是没有搜索框和螺纹生成器。
 * 编辑态多一条螺纹名生成器：公称直径 + 螺距 chips + 件名 → 预览 → 用这个名称。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { DocumentCopy } from '@element-plus/icons-vue'

import { searchCatalog, type CatalogRow } from '../../api/catalog'
import { copyText, readClipboardText } from '../../api/clipboard'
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
import { usePartImage } from '../../composables/usePartImage'
import PreviewDialog from '../catalog/PreviewDialog.vue'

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
/** 正在查的那些：同一型号同时被列表和右栏问到，只发一次 IPC。 */
const assistPending = new Map<string, Promise<void>>()

function loadAssist(model: string): Promise<void> {
  if (!model || assists.value[model]) return Promise.resolve()
  const running = assistPending.get(model)
  if (running) return running
  const task = partAssist(model)
    .then((assist) => {
      assists.value[model] = assist
    })
    .catch(() => {
      /* 查不到就退化成「只有型号」，不影响录入 */
    })
    .finally(() => assistPending.delete(model))
  assistPending.set(model, task)
  return task
}

// 右栏那张图的状态（选中哪一件、图从哪来）。**要建在下面那个 rows watch 之前**：
// watch 带 `immediate`，setup 里当场就会跑，读一个还没声明的 ref 是 TDZ 报错 ——
// 报错被 Vue 吞掉，表现就是「只有一个件时右栏不出图」（第一件没被自动选中）。
const { picked, imageUrl, previewOpen, previewPaths, previewStart } = usePartImage(
  async (model) => {
    // 目录编号可能还没查回来（刷新 / 刚加进来 / 只有一个件时尤其明显）：
    // 不等它就会拿**完整件号**去问图（`Q3201016`），一张都问不到 —— 右栏空着、点了也没反应。
    await loadAssist(model)
    return assists.value[model]?.code || model
  }
)

watch(
  rows,
  (list) => {
    for (const row of list) void loadAssist(row.model)
    // 只读态没有搜索框，进来就把第一条的图显示出来
    if (!picked.value && list[0]) picked.value = list[0].model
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
/**
 * 「整串当型号」的解析结果。
 *
 * 目录搜索只认编号 / 名称，`YQ257B1016TF2` 这种「企业代号 + 规格后缀」的完整件号
 * 是搜不到的；但 `part_assist` 能按最长前缀（`YQ…` 从第一个 `Q` 起头）认出它属于
 * 目录里 `Q257B` 那一条 —— 和「标准件解析」用的是同一套 `partcode::catalog_code_of`。
 * 认出来了就在列表最上面多给一行「整串加进来」，回车加的是**输入的整串**（规格不丢）。
 */
const direct = ref<PartAssist | null>(null)
let searchSeq = 0

async function search(text: string) {
  keyword.value = text
  const query = text.trim()
  const seq = ++searchSeq
  direct.value = null
  if (!query) {
    hits.value = []
    return
  }
  try {
    const found = await searchCatalog(query, 12)
    if (seq !== searchSeq) return
    hits.value = found
    // 输入本身就是目录编号（`Q320`）时不用再解析：搜出来的第一条就是它
    const exact = found.some((row) => row.code.toUpperCase() === query.toUpperCase())
    if (exact || query.length < 4) return
    const assist = await partAssist(query).catch(() => null)
    if (seq !== searchSeq) return
    if (assist?.name) direct.value = assist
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
  direct.value = null
  void loadAssist(code)
}

/** 点「整串加进来」：存的是输入的完整件号（`YQ257B1016TF2`），不是目录编号。 */
function addDirect() {
  const model = keyword.value.trim()
  if (model) void addModel(model)
}

/** 回车：优先加「整串」（用户输的就是完整件号），否则加第一条命中。 */
async function addFirstHit() {
  if (direct.value) {
    addDirect()
    return
  }
  const first = hits.value[0]
  if (first) {
    void addModel(first.code)
    return
  }
  // 搜索还没回来 / 搜不到：直接把输入当件号试一次（`Q3201016` 这种带后缀的）
  const model = keyword.value.trim()
  if (model.length < 4) return
  const assist = await partAssist(model).catch(() => null)
  if (assist?.name) void addModel(model)
  else app.setStatus(`认不出「${model}」是哪一条`, 'error')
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

/**
 * 粘贴选型：**直接读剪贴板**，不再弹框让人把同样的东西再粘一遍。
 *
 * 解析仍走 core 的 `partcode::parse_parts_text`（一行一个，空格/Tab 分隔都认）。
 */
async function pasteFromClipboard() {
  try {
    const text = (await readClipboardText()).trim()
    if (!text) {
      app.setStatus('剪贴板里没有文本', 'error')
      return
    }
    const lines = await parsePartsText(text)
    if (lines.length === 0) {
      app.setStatus('剪贴板的内容里没认出型号', 'error')
      return
    }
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
    if (added > 0) {
      if (!picked.value) picked.value = lines[0]?.model ?? ''
      toastOk(`已从剪贴板加入 ${added} 条`)
    } else {
      app.setStatus('剪贴板里的型号都已经在清单里了', 'error')
    }
  } catch (err) {
    toastError(err, '读取剪贴板失败')
  }
}

/** 全部复制：一件一行 `型号 名称`（报料 / 写记录就照这个贴）。 */
async function copyAll() {
  if (rows.value.length === 0) return
  const text = rows.value
    .map((row) => `${row.model} ${nameOf(row)}`.trim())
    .join('\n')
  try {
    await copyText(text)
    toastOk(`已复制 ${rows.value.length} 条：型号 + 名称`)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

// ---------------------------------------------------------------------------
// 右栏：选中件的标准件图（状态和取图在 `usePartImage`，状态见上面的声明）
// ---------------------------------------------------------------------------

const pickedRow = computed(() => rows.value.find((row) => row.model === picked.value) ?? null)
const pickedAssist = computed(() => (picked.value ? assists.value[picked.value] : undefined))

function jumpToCatalog(row: Row) {
  app.requestNav({ tool: 'catalog', code: codeOf(row) })
}

async function copyModel(row: Row) {
  try {
    await copyText(row.model)
    toastOk(`已复制件号：${row.model}`)
  } catch (err) {
    toastError(err, '复制失败')
  }
}

/** 只复制名称（不含型号）。要「型号 名称」就用「全部复制」。 */
async function copyName(row: Row) {
  const text = nameOf(row).trim()
  if (!text) {
    app.setStatus('这一件还没有名称可复制', 'error')
    return
  }
  try {
    await copyText(text)
    toastOk(`已复制名称：${text}`)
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
  // 件名默认取**目录里的标准件名称**（不是「粘贴选型」里带的那个名字）：
  // 生成的名字应该是「标准件名称-螺纹」，粘贴进来的叫法只属于这一条数据。
  if (!noun.value) noun.value = assist?.name ?? ''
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

/**
 * 「用这个名称」：把「标准件名称 + 螺纹写法」写进这一行的「自己起的名字」。
 *
 * 预览本身就是 `thread::part_name(件名, 直径, 螺距)` —— 件名默认取目录里的
 * 标准件名称，所以结果长成 `双头螺柱-M5*0.8` 这种；粘贴文本里带的叫法不参与。
 */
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

onMounted(() => {
  if (!picked.value && rows.value[0]) picked.value = rows.value[0].model
})
</script>

<template>
  <div class="parts">
    <div class="head">
      <span class="hint">
        <template v-if="readonly">
          已挂 {{ rows.length }} 个 · 点一行右边看标准件图（点图放大）
        </template>
        <template v-else-if="rows.length === 0">还没有：左边输型号，点一条加进来</template>
        <template v-else>已加 {{ rows.length }} 个 · 点一行右边看规格</template>
      </span>
      <span class="fill" />
      <el-button
        size="small"
        :icon="DocumentCopy"
        :disabled="rows.length === 0"
        title="把清单里每一件的「型号 名称」都复制下来"
        @click="copyAll"
      >
        全部复制
      </el-button>
      <el-button v-if="!readonly" size="small" :icon="DocumentCopy" @click="pasteFromClipboard">
        粘贴选型
      </el-button>
    </div>

    <div class="cols">
      <div class="left">
        <template v-if="!readonly">
          <el-input
            :model-value="keyword"
            size="small"
            placeholder="输型号 / 完整件号（YQ257B1016TF2）/ 名称，回车加入"
            clearable
            @update:model-value="search(String($event ?? ''))"
            @keyup.enter="addFirstHit"
          />
          <div v-if="direct || hits.length" class="hits">
            <div
              v-if="direct"
              class="hit"
              :title="`整串当件号加入（目录里是 ${direct.code}）`"
              @click="addDirect"
            >
              <span class="mono code">{{ keyword.trim() }}</span>
              <span class="hint name">
                {{ direct.name }}
                <span class="via">· {{ direct.code }}</span>
              </span>
              <span class="plus">＋</span>
            </div>
            <div
              v-for="hit in hits"
              :key="hit.code"
              class="hit"
              :title="`加入 ${hit.code}`"
              @click="addModel(hit.code)"
            >
              <span class="mono code">{{ hit.code }}</span>
              <span class="hint name">{{ hit.name }}</span>
              <span class="plus">＋</span>
            </div>
          </div>
        </template>

        <div class="added">
          <div v-if="rows.length === 0" class="hint empty">
            {{ readonly ? '（还没挂标准件）' : '空的：上面搜型号，点一条就进来' }}
          </div>
          <div
            v-for="row in rows"
            :key="`add-${row.model}`"
            class="added-row"
            :class="{ active: row.model === picked }"
            :title="readonly ? `看这一件的图 / 双击去目录` : '点一行选中'"
            @click="picked = row.model"
            @dblclick="jumpToCatalog(row)"
          >
            <span class="mono code">{{ row.model }}</span>
            <span class="hint name">{{ nameOf(row) }}</span>
            <el-button
              size="small"
              text
              title="复制件号（只有型号）"
              @click.stop="copyModel(row)"
            >
              件号
            </el-button>
            <el-button
              size="small"
              text
              title="复制「型号 名称」"
              @click.stop="copyName(row)"
            >
              名称
            </el-button>
            <el-button
              size="small"
              text
              title="去目录看这一件"
              @click.stop="jumpToCatalog(row)"
            >
              ↗
            </el-button>
            <el-button
              v-if="!readonly"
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
          </div>
          <div v-if="nameOf(pickedRow)" class="hint">{{ nameOf(pickedRow) }}</div>
          <div class="hint meta">
            <template v-if="pickedAssist?.standard">{{ pickedAssist.standard }} · </template>
            页次 {{ pickedAssist?.page || '—' }}
          </div>
          <div class="thumb" :class="{ clickable: Boolean(imageUrl) }">
            <img
              v-if="imageUrl"
              :src="imageUrl"
              class="thumb-img"
              :title="`点一下放大：${pickedRow.model}`"
              @click="previewOpen = true"
            />
            <span v-else class="hint small">这件还没有标准件图（去目录挂「标准件」图）</span>
          </div>
          <div v-if="imageUrl" class="hint small center">点图放大</div>
        </template>
        <div v-else class="hint small empty-right">点左边一条，这里显示它的标准件图</div>
      </div>
    </div>

    <!-- 螺纹名生成器（只读态不显示：它的作用是改这一行的叫法） -->
    <div v-if="!readonly && pickedRow" class="thread">
      <div class="thread-line">
        <span class="hint">公称直径</span>
        <el-input
          v-model="dia"
          size="small"
          class="dia"
          placeholder="如 5"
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
          {{ dia ? '这个直径没有螺距档位' : '型号里看不出直径，手填一个（如 5）' }}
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

    <!-- 点图放大：目录那套看大图弹窗（Esc 关、← → 换图、滚轮缩放） -->
    <PreviewDialog
      v-model="previewOpen"
      :paths="previewPaths"
      :start="previewStart"
      :title="pickedRow?.model"
    />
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
  flex-wrap: wrap;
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
.added-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 3px 8px;
  font-size: 12px;
  cursor: pointer;
  /* 窄的时候让它换行（按钮掉到下一行），而不是把名称挤没 */
  flex-wrap: wrap;
  row-gap: 2px;
}

.hit:hover,
.added-row:hover {
  background: var(--row-hover);
}

.added-row.active {
  background: var(--accent-soft);
}

/* 「整串加进来」那一行末尾的目录编号：小一号、压暗，别和名称抢注意力 */
.via {
  color: var(--muted);
  font-size: 11px;
}

.code {
  flex: none;
  font-weight: 700;
  color: var(--accent-deep);
}

.name {
  /* 名称占中间：件号在左、按钮在右，中间的余量都归名称（用户实测要求的排版）。
     `min-width` 兜住下限，窗口很窄时靠整行换行（.added-row 是 flex-wrap）而不是被压没。 */
  flex: 1 1 auto;
  min-width: 6em;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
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
  height: 150px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--sheet-bg);
  overflow: hidden;
}

.thumb.clickable {
  cursor: zoom-in;
}

.thumb-img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  cursor: zoom-in;
}

.small {
  font-size: 10.5px;
}

.center {
  text-align: center;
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
