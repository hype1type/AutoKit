<script setup lang="ts">
/**
 * 全束搜索框：在整条线束的导线 / 孔位 / 接插件 / 并接点里查，选中一条 → 跳到对应接插件并选中对象。
 *
 * 快捷键：Ctrl/⌘+K 或 `/` 聚焦；↑↓ 选结果；Enter 跳转；Esc 收起 / 清空。
 * 空查询聚焦时显示条目统计与提示；有查询时列出命中（最多 40 条）。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import {
  KIND_LABEL,
  countByKind,
  searchSchematic,
  type SearchEntry
} from '../../ui/schematicSearch'

const props = defineProps<{
  entries: SearchEntry[]
}>()

const emit = defineEmits<{
  pick: [entry: SearchEntry]
}>()

const query = ref('')
const open = ref(false)
const active = ref(0)
const rootRef = ref<HTMLElement | null>(null)
const inputRef = ref<HTMLInputElement | null>(null)

const hits = computed(() => searchSchematic(props.entries, query.value))
const counts = computed(() => countByKind(props.entries))
const hasQuery = computed(() => query.value.trim() !== '')
const showPanel = computed(() => open.value)
const hintText = computed(() => {
  const parts = [`导线 ${counts.value.wire}`, `孔位 ${counts.value.pin}`, `接插件 ${counts.value.connector}`]
  if (counts.value.splice > 0) parts.push(`并接点 ${counts.value.splice}`)
  return parts.join(' · ')
})

watch(hits, () => {
  active.value = 0
})

function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (el === null) return false
  const tag = el.tagName
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable
}

function focusSearch(): void {
  inputRef.value?.focus()
  inputRef.value?.select()
  open.value = true
}

function onGlobalKey(event: KeyboardEvent): void {
  if ((event.ctrlKey || event.metaKey) && String(event.key ?? '').toLowerCase() === 'k') {
    event.preventDefault()
    focusSearch()
    return
  }
  if (event.key === '/' && !event.ctrlKey && !event.metaKey && !event.altKey && !isTyping(event.target)) {
    event.preventDefault()
    focusSearch()
  }
}

function onDocPointerDown(event: PointerEvent): void {
  const root = rootRef.value
  if (root === null) return
  if (!root.contains(event.target as Node)) open.value = false
}

function move(step: number): void {
  if (hits.value.length === 0) return
  const n = hits.value.length
  active.value = (active.value + step + n) % n
  const el = rootRef.value?.querySelector<HTMLElement>('.ss-hit.active')
  el?.scrollIntoView({ block: 'nearest' })
}

function choose(entry: SearchEntry | undefined): void {
  if (entry === undefined) return
  emit('pick', entry)
  open.value = false
  inputRef.value?.blur()
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    move(1)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    move(-1)
  } else if (event.key === 'Enter') {
    event.preventDefault()
    choose(hits.value[active.value])
  } else if (event.key === 'Escape') {
    event.preventDefault()
    if (hasQuery.value) query.value = ''
    else open.value = false
    inputRef.value?.blur()
  }
}

function clearQuery(): void {
  query.value = ''
  inputRef.value?.focus()
  open.value = true
}

onMounted(() => {
  window.addEventListener('keydown', onGlobalKey)
  document.addEventListener('pointerdown', onDocPointerDown, true)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onGlobalKey)
  document.removeEventListener('pointerdown', onDocPointerDown, true)
})
</script>

<template>
  <div ref="rootRef" class="ss-root">
    <div class="ss-box" :class="{ focused: open }">
      <span class="ss-ico" aria-hidden="true">⌕</span>
      <input
        ref="inputRef"
        v-model="query"
        class="ss-input"
        type="search"
        placeholder="全束搜索：线号 / 孔号 / 端子代号 / 插件名称…"
        aria-label="全束搜索"
        autocomplete="off"
        spellcheck="false"
        @focus="open = true"
        @keydown="onKeydown"
      />
      <button v-if="hasQuery" type="button" class="ss-clear" title="清空" @click="clearQuery">×</button>
      <kbd class="ss-kbd" title="按 Ctrl+K 或 / 聚焦全束搜索">Ctrl K</kbd>
    </div>

    <div v-if="showPanel" class="ss-panel">
      <template v-if="!hasQuery">
        <div class="ss-empty">
          <p class="ss-empty-title">在整条线束里搜索</p>
          <p class="ss-empty-sub">{{ hintText }}</p>
          <ul class="ss-tips">
            <li><b>线号</b> 如 C1、466</li>
            <li><b>端子代号 / 功能</b> 如 SPD、倒车电源</li>
            <li><b>接插件</b> 编号或名称，如 CN6A、仪表插头</li>
            <li>点结果跳到对应接插件并选中，图上自动滚到可见位置</li>
          </ul>
        </div>
      </template>
      <template v-else-if="hits.length > 0">
        <div class="ss-head">
          <span>命中 {{ hits.length }} 条{{ hits.length >= 40 ? '（只显示前 40 条，输细一点）' : '' }}</span>
          <span class="ss-head-tip">↑↓ 选择 · Enter 跳转 · Esc 清空</span>
        </div>
        <ul class="ss-list">
          <li
            v-for="(hit, index) in hits"
            :key="hit.key"
            class="ss-hit"
            :class="[hit.kind, { active: index === active }]"
            @mouseenter="active = index"
            @mousedown.prevent="choose(hit)"
          >
            <span class="ss-kind" :class="hit.kind">{{ KIND_LABEL[hit.kind] }}</span>
            <span class="ss-main">
              <span class="ss-title">{{ hit.title }}</span>
              <span class="ss-sub">{{ hit.sub }}</span>
            </span>
            <span class="ss-scope">{{ hit.scope }}</span>
          </li>
        </ul>
      </template>
      <div v-else class="ss-empty">
        <p class="ss-empty-title">没有匹配「{{ query.trim() }}」</p>
        <p class="ss-empty-sub">可以试试线号、端子代号、功能描述、接插件编号或名称</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ss-root {
  position: relative;
  flex: 0 1 360px;
  max-width: 480px;
  min-width: 200px;
}
.ss-box {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  transition: border-color var(--transition-fast);
}
.ss-box.focused {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-soft);
}
.ss-ico {
  color: var(--muted);
  font-size: var(--font-size-lg);
  line-height: 1;
}
.ss-input {
  flex: 1 1 auto;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: var(--font-size-sm);
  font-family: inherit;
}
.ss-input::-webkit-search-cancel-button {
  display: none;
}
.ss-clear {
  width: 18px;
  height: 18px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--muted);
  font-size: var(--font-size-lg);
  line-height: 1;
  cursor: pointer;
}
.ss-clear:hover {
  background: var(--row-hover);
  color: var(--text);
}
.ss-kbd {
  flex: 0 0 auto;
  padding: 1px 5px;
  border: 1px solid var(--border);
  border-radius: var(--radius-micro);
  background: var(--bg);
  color: var(--muted);
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  line-height: 1.5;
}
.ss-panel {
  position: absolute;
  top: calc(100% + 6px);
  right: 0;
  left: auto;
  width: 560px;
  max-width: min(560px, calc(100vw - 32px));
  max-height: min(440px, calc(100vh - 120px));
  overflow-y: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius-panel);
  background: var(--panel);
  box-shadow: var(--shadow-lg, 0 12px 34px rgba(31, 36, 48, 0.16));
  z-index: 40;
  color: var(--text);
  font-size: var(--font-size-sm);
}
.ss-head {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  padding: 7px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg, var(--bg));
  color: var(--muted);
  font-size: var(--font-size-xs);
}
.ss-head-tip {
  white-space: nowrap;
}
.ss-list {
  margin: 0;
  padding: 4px 0;
  list-style: none;
}
.ss-hit {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  cursor: pointer;
}
.ss-hit:hover,
.ss-hit.active {
  background: var(--accent-soft);
  box-shadow: inset 2px 0 0 var(--accent);
}
.ss-kind {
  flex: 0 0 auto;
  min-width: 44px;
  padding: 2px 5px;
  border-radius: var(--radius-micro);
  text-align: center;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  background: var(--color-accent-soft, var(--accent-soft));
  color: var(--color-accent-soft-fg, var(--accent));
}
.ss-kind.pin {
  background: var(--color-success-soft, #edf7f1);
  color: var(--color-success, #2f855a);
}
.ss-kind.connector {
  background: var(--color-warning-soft, #fffbf0);
  color: var(--color-warning, #b8860b);
}
.ss-kind.splice {
  background: var(--color-danger-soft, #fdf2f2);
  color: var(--color-danger, #d93b30);
}
.ss-main {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.ss-title {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ss-sub {
  font-size: var(--font-size-xs);
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ss-scope {
  flex: 0 0 auto;
  max-width: 130px;
  color: var(--muted);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ss-empty {
  padding: 12px 12px 14px;
}
.ss-empty-title {
  margin: 0;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
}
.ss-empty-sub {
  margin: 4px 0 0;
  color: var(--muted);
  font-size: var(--font-size-xs);
  line-height: 1.5;
}
.ss-tips {
  margin: 8px 0 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: 4px;
  color: var(--muted);
  font-size: var(--font-size-xs);
  line-height: 1.5;
}
.ss-tips b {
  color: var(--text);
  font-weight: var(--font-weight-semibold);
}
</style>