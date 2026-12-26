<script setup lang="ts">
/**
 * 「交叉引用」块：指向另一页某一条的某一个块。
 *
 * 值的形状：`{页, 条目, 键, 文本, 时间}`
 *
 * - `条目` 存的是**内部 id**，不是标题 —— 标题会改（「线束」改成「前舱线束」），
 *   改完引用就断；id 永远指向那一条。
 * - `文本` 是**存下来的快照**。目标被删了、页被改名了，界面不能静默变空 ——
 *   得把「原来引的是什么」显示出来，人才知道要去修哪一处。
 *
 * 显示时优先读目标的**当前值**（跨页走 `get_page`）：这是「活引用」的意思。
 * 只有读不到（页没了 / 条目被删了）才回落到快照，并标红。
 *
 * 引用块自己不可手改（不然有人会把它改成一段死文字），但可以「断开」——
 * 断开就是把快照留成普通文字，由调用方决定怎么落值。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { Link, Position, Refresh } from '@element-plus/icons-vue'

import type { BlockDef, Entry, PagePayload } from '../../api/pages'
import { getPage, listPages } from '../../api/pages'
import { useAppStore } from '../../stores/app'
import { toastError } from '../../ui/feedback'
import { TEXT_KINDS } from '../../ui/textKinds'
import { PAGE_PREFIX } from '../../views/registry'

/** 引用块的值。 */
interface RefValue {
  页?: string
  条目?: string
  键?: string
  文本?: string
  时间?: string
}

const props = defineProps<{
  block: BlockDef
  modelValue?: RefValue | null
  readonly: boolean
  /** 写回引用（选目标 / 刷新快照 / 断开都走它）。 */
  onChange: (value: RefValue | null) => void
}>()

/** 目标的当前状态。 */
type State = 'unset' | 'ok' | 'stale' | 'missing' | 'error'

/*
 * 初始就按「有链接」显示**快照**：读目标要走一次 IPC，是异步的。
 * 若先显示「还没有链接」，查看态和纸面上会闪一下空 —— 打印更糟，
 * 两帧后就出纸，可能正好拍到那一瞬间。
 */
const state = ref<State>(props.modelValue?.页 ? 'ok' : 'unset')
/** 目标现在的文本（读到了才有；读之前先显示快照）。 */
const current = ref(String(props.modelValue?.文本 ?? ''))
/** 目标那条目的标题（显示「引的是谁」）。 */
const targetTitle = ref('')
/**
 * 目标块的名字（显示名）。
 *
 * 键是内部编码（`txt01` / `ref02`），给人看的是显示名 —— 以前这一行直接印键，
 * 改成编码规则之后就会显示成「门总装 · 前门线束 · txt01」，等于没说引的是什么。
 */
const targetLabel = ref('')

const snapshot = computed(() => (props.modelValue?.文本 ?? '').trim())
const target = computed(() => props.modelValue ?? {})
const app = useAppStore()

/**
 * 跳到原文：切到目标那一页，并选中被引用的条目。
 *
 * 走 `requestNav`（唯一的导航入口）：当前页还有没保存的改动时它会先问，
 * 不会为了跳一下就把草稿丢掉。
 *
 * 页还在但条目没了（`state === 'missing'`）也允许跳 —— 落到那一页上，
 * 人还能自己找；只有「页都读不到」时才禁用。
 */
async function jumpToSource() {
  const ref_ = props.modelValue
  if (!ref_?.页) return
  await app.requestNav({
    tool: `${PAGE_PREFIX}${ref_.页}`,
    pageName: ref_.页,
    entryId: ref_.条目
  })
}

function asText(value: unknown): string {
  if (value === null || value === undefined) return ''
  if (Array.isArray(value)) return value.map((item) => asText(item)).filter(Boolean).join('、')
  if (typeof value === 'object') return ''
  return String(value)
}

/** 读目标当前值。`write` = 顺手把快照更新掉（用户点「刷新」时）。 */
async function load(write = false) {
  const ref_ = props.modelValue
  if (!ref_?.页 || !ref_?.条目 || !ref_?.键) {
    state.value = 'unset'
    current.value = ''
    targetTitle.value = ''
    targetLabel.value = ''
    return
  }
  try {
    const payload = await getPage(ref_.页)
    const entry = payload.page.条目?.find((item: Entry) => item.id === ref_.条目)
    if (!entry) {
      state.value = 'missing'
      current.value = ''
      targetTitle.value = ''
      targetLabel.value = ''
      return
    }
    targetTitle.value = entry.标题 || entry.id
    targetLabel.value =
      (payload.blocks ?? []).find((block) => block.键 === ref_.键)?.显示名 || ''
    const text = asText(entry.块?.[ref_.键]).trim()
    current.value = text
    state.value = text === snapshot.value ? 'ok' : 'stale'
    if (write && text !== snapshot.value) {
      props.onChange({ ...ref_, 文本: text, 时间: new Date().toLocaleString() })
    }
  } catch (err) {
    state.value = 'error'
    toastError(err, '读不到被引用的页')
  }
}

onMounted(() => void load())
watch(
  () => [props.modelValue?.页, props.modelValue?.条目, props.modelValue?.键].join('|'),
  () => void load()
)

// ---------------------------------------------------------------------------
// 选目标
// ---------------------------------------------------------------------------

const picking = ref(false)
const pages = ref<{ name: string; title: string }[]>([])
const payload = ref<PagePayload | null>(null)
const pick = ref({ 页: '', 条目: '', 键: '' })

async function openPicker() {
  picking.value = true
  pick.value = {
    页: target.value.页 ?? '',
    条目: target.value.条目 ?? '',
    键: target.value.键 ?? ''
  }
  try {
    const list = await listPages()
    pages.value = list.map((meta) => ({ name: meta.name, title: meta.title || meta.name }))
    if (!pick.value.页 && pages.value.length > 0) pick.value.页 = pages.value[0].name
    await loadPage()
  } catch (err) {
    toastError(err, '读不到页面列表')
  }
}

async function loadPage() {
  payload.value = null
  if (!pick.value.页) return
  try {
    payload.value = await getPage(pick.value.页)
  } catch (err) {
    toastError(err, '读不到这一页')
  }
}

/** 能当引用源的块：值是文字的那些（图片 / 附件 / 表格 / 组不在此列）。 */
const pickBlocks = computed<BlockDef[]>(() => {
  const blocks = payload.value?.blocks ?? []
  return blocks.filter((block) => TEXT_KINDS.includes(block.类型) || block.类型 === '标签')
})

const entries = computed<Entry[]>(() => payload.value?.page.条目 ?? [])

function entryLabel(entry: Entry): string {
  return entry.标题 || entry.id
}

/** 选好的那一刻就在对话框里预览一眼，别让人盲选。 */
const preview = computed(() => {
  const entry = entries.value.find((item) => item.id === pick.value.条目)
  if (!entry || !pick.value.键) return ''
  return asText(entry.块?.[pick.value.键]).trim()
})

function confirmPick() {
  if (!pick.value.页 || !pick.value.条目 || !pick.value.键) return
  props.onChange({
    页: pick.value.页,
    条目: pick.value.条目,
    键: pick.value.键,
    文本: preview.value,
    时间: new Date().toLocaleString()
  })
  picking.value = false
}

/** 断开：把引用变回一段普通文字（值清空，文本留在块上也没用 —— 由模板决定）。 */
function unlink() {
  props.onChange(null)
}
</script>

<template>
  <div class="ref" :class="state">
    <template v-if="state === 'unset'">
      <span class="value muted">还没有链接</span>
      <el-button v-if="!readonly" size="small" :icon="Link" @click="openPicker">选择要引用的…</el-button>
    </template>

    <template v-else>
      <div class="line">
        <span class="value">{{ current || snapshot || '—' }}</span>
        <el-tag v-if="state === 'missing'" size="small" type="danger">断链</el-tag>
        <el-tag v-else-if="state === 'stale'" size="small" type="warning">目标已改</el-tag>
        <el-tag v-else-if="state === 'error'" size="small" type="info">读不到</el-tag>
        <span class="fill" />
        <el-button
          v-if="target.页 && state !== 'error'"
          size="small"
          text
          :icon="Position"
          title="跳到被引用的那一条（当前页有未保存的改动会先问）"
          @click="jumpToSource"
        >
          定位
        </el-button>
        <el-button
          v-if="!readonly"
          size="small"
          text
          :icon="Refresh"
          title="读一次目标现在的值，并更新这份快照"
          @click="load(true)"
        >
          刷新
        </el-button>
        <el-button v-if="!readonly" size="small" text @click="openPicker">改</el-button>
        <el-button v-if="!readonly" size="small" text @click="unlink">断开</el-button>
      </div>
      <div class="from">
        <template v-if="state === 'missing'">
          原来引的是「{{ snapshot || '（空）' }}」，目标已删除
        </template>
        <template v-else-if="state === 'stale'">
          {{ target.页 }} · {{ targetTitle }} · {{ targetLabel || target.键 }}（快照：{{ snapshot || '空' }}）
        </template>
        <template v-else>
          {{ target.页 }} · {{ targetTitle }} · {{ targetLabel || target.键 }}
        </template>
      </div>
    </template>

    <el-dialog v-model="picking" title="引用另一页的某个块" width="460">
      <el-form label-width="52px" size="small">
        <el-form-item label="页">
          <el-select v-model="pick.页" filterable @change="loadPage">
            <el-option
              v-for="page in pages"
              :key="page.name"
              :label="page.title"
              :value="page.name"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="条目">
          <el-select v-model="pick.条目" filterable :disabled="!payload">
            <el-option
              v-for="entry in entries"
              :key="entry.id"
              :label="entryLabel(entry)"
              :value="entry.id"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="块">
          <el-select v-model="pick.键" filterable :disabled="!payload">
            <el-option
              v-for="block in pickBlocks"
              :key="block.键"
              :label="block.显示名 || block.键"
              :value="block.键"
            />
          </el-select>
        </el-form-item>
      </el-form>
      <div class="preview">
        <span class="hint">引用后的样子：</span>
        <span class="mono">{{ preview || '（空）' }}</span>
      </div>
      <template #footer>
        <el-button size="small" @click="picking = false">取消</el-button>
        <el-button
          size="small"
          type="primary"
          :disabled="!pick.页 || !pick.条目 || !pick.键"
          @click="confirmPick"
        >
          引用
        </el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.ref {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
}

.line {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.line :deep(.el-button) {
  margin-left: 0;
}

.value {
  font-size: var(--font-size-md);
  word-break: break-word;
}

.value.muted {
  color: var(--hint-text);
}

/* 断链：红；目标已改：黄。两者都不能只是淡淡一行小字 —— 纸面上看不出来。 */
.ref.missing .value {
  color: var(--danger);
}

.ref.stale .value {
  color: var(--color-warning);
}

.from {
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.fill {
  flex: 1;
}

.preview {
  display: flex;
  gap: 6px;
  align-items: baseline;
  padding: 6px 8px;
  border-radius: var(--radius-micro);
  background: var(--color-surface-muted);
  font-size: var(--font-size-sm);
}

.mono {
  word-break: break-word;
}
</style>
