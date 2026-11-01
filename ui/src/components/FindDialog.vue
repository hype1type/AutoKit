<script setup lang="ts">
/**
 * 全库搜索（旧版 finder，Ctrl+Shift+F）。
 *
 * 索引与匹配全在 Rust（core 的 `find::Index` + 数据页扫描），这里只画结果：
 *  - ↑↓ 挑结果，Enter 跳过去，Esc 关；
 *  - 目录结果 → 切到目录页并选中那个编号；
 *  - 数据页结果 → 切到那一页并选中那条条目。
 */
import { computed, nextTick, ref, watch } from 'vue'
import { Search } from '@element-plus/icons-vue'

import { find, type FindHit } from '../api/search'
import { useAppStore } from '../stores/app'
import { PAGE_PREFIX } from '../views/registry'
import { toastError } from '../ui/feedback'

const app = useAppStore()
const props = defineProps<{ modelValue: boolean }>()
const emit = defineEmits<{ (e: 'update:modelValue', value: boolean): void }>()

const visible = computed({
  get: () => props.modelValue,
  set: (value: boolean) => emit('update:modelValue', value)
})

const keyword = ref('')
const hits = ref<FindHit[]>([])
const active = ref(0)
const busy = ref(false)
const inputEl = ref<HTMLInputElement | null>(null)

let timer = 0

/** 对话框有过渡动画，必须等 `opened` 之后再聚焦，否则会落到体后的输入框上。 */
async function focusInput() {
  await nextTick()
  const instance = inputEl.value as unknown as { focus?: () => void } | null
  instance?.focus?.()
  if (keyword.value.trim()) void run()
}

watch(visible, (open) => {
  if (open) void focusInput()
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
  busy.value = true
  try {
    hits.value = await find(text, 200)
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

function open(hit: FindHit | undefined) {
  if (!hit) return
  if (hit.kind === 'catalog') {
    app.requestNav({ tool: 'catalog', code: hit.entry })
    app.setStatus(`已跳到标准件目录：${hit.entry}`, 'ok')
  } else {
    const tool = `${PAGE_PREFIX}${hit.page}`
    app.requestNav({ tool, pageName: hit.page, entryId: hit.entry })
    app.setStatus(`已跳到数据页「${hit.page}」：${hit.title}`, 'ok')
  }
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
    open(hits.value[active.value])
    event.preventDefault()
  }
}
</script>

<template>
  <el-dialog
    v-model="visible"
    title="全库搜索"
    width="700px"
    align-center
    append-to-body
    :show-close="false"
    @opened="focusInput"
  >
    <div class="bar">
      <el-input
        ref="inputEl"
        v-model="keyword"
        placeholder="编号 / 产品名称 / 采用标准 / 备注 / 规格明细 / 数据页内容（空格分隔多个词，全部命中才算）"
        clearable
        :prefix-icon="Search"
        @keydown="onKeydown"
      />
      <span class="hint">↑↓ 选择 · Enter 跳转 · Esc 关闭</span>
    </div>

    <div class="hits scroll">
      <div
        v-for="(hit, index) in hits"
        :key="`${hit.kind}-${hit.page}-${hit.entry}-${index}`"
        class="find-hit"
        :class="{ active: index === active }"
        :data-index="index"
        @click="open(hit)"
        @mouseenter="active = index"
      >
        <span class="kind" :class="hit.kind">{{ hit.kind === 'catalog' ? '目录' : '数据页' }}</span>
        <span class="title">
          <b class="mono">{{ hit.kind === 'catalog' ? hit.entry : hit.title }}</b>
          <span v-if="hit.kind === 'catalog'" class="name">{{ hit.title }}</span>
          <span v-else class="name">· {{ hit.page }}</span>
        </span>
        <span class="field">{{ hit.field }}</span>
        <span class="line mono">{{ hit.line }}</span>
      </div>
      <div v-if="!busy && keyword.trim() && hits.length === 0" class="hint empty">
        没有匹配的东西。换个词试试，或者用空格分隔多个条件（全部命中才算）。
      </div>
      <div v-if="!keyword.trim()" class="hint empty">
        输入关键词开始搜索：编号、产品名称、采用标准、备注、规格明细、数据页里的内容都能搜到。
      </div>
    </div>
  </el-dialog>
</template>

<style scoped>
.bar {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.hits {
  margin-top: 8px;
  max-height: 56vh;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  padding: 4px;
}

.find-hit {
  display: grid;
  grid-template-columns: 48px 1fr auto;
  grid-template-areas:
    'kind title field'
    'kind line line';
  gap: 2px 8px;
  padding: 5px 8px;
  border-radius: 4px;
  cursor: pointer;
}

.find-hit.active {
  background: var(--accent-soft);
}

.kind {
  grid-area: kind;
  font-size: 10px;
  color: #fff;
  border-radius: 3px;
  text-align: center;
  padding: 1px 0;
  height: 16px;
  margin-top: 2px;
  background: var(--accent);
}

.kind.page {
  background: var(--guide);
}

.title {
  grid-area: title;
  font-size: 12.5px;
  display: flex;
  gap: 8px;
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
  font-size: 10.5px;
  color: var(--hint-text);
  white-space: nowrap;
}

.line {
  grid-area: line;
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.empty {
  padding: 24px 12px;
  text-align: center;
  line-height: 1.7;
}
</style>
