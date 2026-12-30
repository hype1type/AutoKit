<script setup lang="ts">
/**
 * 跨库搜索（Ctrl+Shift+F）：标准件目录 / 数据页 / 接插件库 / 线束，一个框。
 *
 * 两个来源、两种时机：
 *  - **目录 + 数据页**走 `find_all`：321 个编号现算是毫秒级，不缓存也就没有陈旧问题；
 *  - **接插件库 + 线束**在打开对话框时各取一次快照，之后本地过滤。线束索引要读盘
 *    （导线分片），每次敲字都到后端重建一遍就是几百毫秒一次延迟（§17 第 6 条）。
 *
 * 词法两边一致（`ui/query.ts`）才能拼在一起；合并 / 排序 / 跳转的规则全在
 * `ui/crossSearch.ts`（纯函数，有单测），这里只管取数、键盘、画。
 */
import { computed, nextTick, ref, watch } from 'vue'
import { Search } from '@element-plus/icons-vue'

import { listConnectorParts, type PartRow } from '../api/connectorLibrary'
import { harnessIndex, type IndexEntryRow } from '../api/harness'
import { find } from '../api/search'
import { useAppStore } from '../stores/app'
import {
  connectorLibraryHits,
  fromFind,
  harnessHits,
  hitLabel,
  hitStatus,
  hitTarget,
  mergeHits,
  type CrossHit
} from '../ui/crossSearch'
import { toastError } from '../ui/feedback'
import { parseQuery } from '../ui/query'

const app = useAppStore()
const props = defineProps<{ modelValue: boolean }>()
const emit = defineEmits<{ (e: 'update:modelValue', value: boolean): void }>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const keyword = ref('')
const hits = ref<CrossHit[]>([])
const active = ref(0)
const busy = ref(false)
const inputEl = ref<HTMLInputElement | null>(null)

/** 两个本地库的快照（打开对话框时取一次；关掉就作废，下次打开重新取）。 */
const parts = ref<PartRow[]>([])
const entries = ref<IndexEntryRow[]>([])
let snapshot: Promise<void> | null = null

let timer = 0

/** 取快照。两个库读不出来只是少两类结果，不能连目录搜索一起停掉。 */
function loadSnapshot(): Promise<void> {
  snapshot ??= (async () => {
    const [library, index] = await Promise.all([
      listConnectorParts().catch(() => [] as PartRow[]),
      harnessIndex()
        .then((doc) => doc.entries)
        .catch(() => [] as IndexEntryRow[])
    ])
    parts.value = library
    entries.value = index
  })()
  return snapshot
}

/** 对话框有过渡动画，必须等 `opened` 之后再聚焦，否则会落到体后的输入框上。 */
async function focusInput() {
  await nextTick()
  const instance = inputEl.value as unknown as { focus?: () => void } | null
  instance?.focus?.()
  if (keyword.value.trim()) void run()
}

watch(visible, (open) => {
  if (open) {
    // 数据会变（新建了线束、改了件号）：每次打开都重取，别拿上次的
    snapshot = null
    void loadSnapshot()
    void focusInput()
  }
})

watch(keyword, () => {
  window.clearTimeout(timer)
  timer = window.setTimeout(() => void run(), 160)
})

async function run() {
  const text = keyword.value.trim()
  if (!text) {
    hits.value = []
    return
  }
  const groups = parseQuery(text)
  busy.value = true
  try {
    // 快照和搜索并行：本地两类要等快照，目录那类不用
    const [, remote] = await Promise.all([loadSnapshot(), find(text, 200).catch(() => [])])
    hits.value = mergeHits(
      [
        remote.map(fromFind),
        connectorLibraryHits(parts.value, groups),
        harnessHits(entries.value, groups)
      ],
      groups,
      200
    )
    active.value = 0
  } catch (err) {
    toastError(err, '搜索失败')
  } finally {
    busy.value = false
  }
}

function move(delta: number) {
  if (hits.value.length === 0) return
  active.value = (active.value + delta + hits.value.length) % hits.value.length
  document
    .querySelector(`.find-hit[data-index="${active.value}"]`)
    ?.scrollIntoView({ block: 'nearest' })
}

async function open(hit: CrossHit | undefined) {
  if (!hit) return
  const target = hitTarget(hit)
  if (!target) return
  // 被「还有未保存改动」拦住时不能关框也不能说已跳
  if (!(await app.requestNav(target))) return
  app.setStatus(hitStatus(hit), 'ok')
  visible.value = false
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    visible.value = false
    event.preventDefault()
    return
  }
  if (event.key === 'ArrowDown') {
    move(1)
    event.preventDefault()
    return
  }
  if (event.key === 'ArrowUp') {
    move(-1)
    event.preventDefault()
    return
  }
  if (event.key === 'Enter') {
    void open(hits.value[active.value])
    event.preventDefault()
  }
}
</script>

<template>
  <el-dialog
    v-model="visible"
    title="跨库搜索"
    width="760px"
    align-center
    append-to-body
    :show-close="false"
    @opened="focusInput"
  >
    <div class="bar">
      <el-input
        ref="inputEl"
        v-model="keyword"
        placeholder="件号 / 编号 / 线号 / 图号 / 名称 / 备注 / 数据页内容（空格=且，中文逗号=或）"
        clearable
        :prefix-icon="Search"
        @keydown="onKeydown"
      />
      <span class="hint">标准件 · 数据页 · 接插件库 · 线束　↑↓ 选择 · Enter 跳转 · Esc 关闭</span>
    </div>

    <div class="hits scroll">
      <div
        v-for="(hit, index) in hits"
        :key="`${hit.kind}-${hit.sub}-${hit.page}-${hit.entry}-${index}`"
        class="find-hit"
        :class="{ active: index === active }"
        :data-index="index"
        @click="open(hit)"
        @mouseenter="active = index"
      >
        <span class="kind" :class="hit.kind">{{ hitLabel(hit) }}</span>
        <span class="title">
          <b class="mono">{{ hit.kind === 'page' ? hit.title : hit.entry }}</b>
          <span v-if="hit.kind === 'page'" class="name">· {{ hit.page }}</span>
          <span v-else class="name">{{ hit.title }}</span>
        </span>
        <span class="field">{{ hit.field }}</span>
        <span class="line mono">{{ hit.line }}</span>
      </div>
      <div v-if="!busy && keyword.trim() && hits.length === 0" class="hint empty">
        没有匹配的东西。换个词试试，或者用空格分隔多个条件（全部命中才算）。
      </div>
      <div v-if="!keyword.trim()" class="hint empty">
        输入关键词开始搜索：标准件编号、产品名称、采用标准、接插件库中的件号、接插件编号、线号、
        图号、器件位号、数据页内容都能搜到。
      </div>
    </div>
  </el-dialog>
</template>

<style scoped>
.bar {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.hits {
  margin-top: var(--space-3);
  max-height: 56vh;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: var(--space-1);
}

.find-hit {
  display: grid;
  grid-template-columns: 56px 1fr auto;
  grid-template-areas:
    'kind title field'
    'kind line line';
  gap: 2px 8px;
  padding: 5px 8px;
  border-radius: var(--radius-control);
  cursor: pointer;
}

.find-hit.active {
  background: var(--accent-soft);
}

.kind {
  grid-area: kind;
  font-size: var(--font-size-2xs);
  color: var(--text-on-accent);
  border-radius: var(--radius-micro);
  text-align: center;
  padding: 1px 0;
  height: 16px;
  margin-top: 2px;
  background: var(--accent);
}

.kind.page {
  background: var(--muted);
}

.kind.connector_library {
  background: var(--accent-deep);
}

.kind.harness {
  background: var(--guide);
}

.title {
  grid-area: title;
  font-size: var(--font-size-md);
  display: flex;
  gap: var(--space-3);
  align-items: baseline;
  overflow: hidden;
}

.name {
  color: var(--muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.field {
  grid-area: field;
  font-size: var(--font-size-xs);
  color: var(--hint-text);
  white-space: nowrap;
}

.line {
  grid-area: line;
  font-size: var(--font-size-xs);
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.empty {
  padding: var(--space-8) var(--space-5);
  text-align: center;
  line-height: 1.7;
}
</style>
