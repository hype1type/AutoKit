<script setup lang="ts">
/** 画板搜索框：输入线号 / 接插件编号 / 孔位 / 网络，下拉结果点击即定位。 */
import { computed, nextTick, ref, watch } from 'vue'

import type { BoardModel } from '../../ui/schematicBoard'
import { searchBoard, type BoardSearchHit } from '../../ui/boardSearch'

const props = defineProps<{ model: BoardModel }>()
const emit = defineEmits<{ (e: 'pick', hit: BoardSearchHit): void }>()

const query = ref('')
const open = ref(false)
const active = ref(0)
const inputRef = ref<HTMLInputElement | null>(null)

const results = computed(() => searchBoard(props.model, query.value, 14))

watch(
  () => props.model,
  () => {
    active.value = 0
  }
)
watch(results, () => {
  active.value = 0
})

function focus(): void {
  open.value = true
  void nextTick(() => {
    inputRef.value?.focus()
    inputRef.value?.select()
  })
}

function choose(hit: BoardSearchHit | undefined): void {
  if (!hit) return
  emit('pick', hit)
  open.value = false
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === 'Escape') {
    open.value = false
    inputRef.value?.blur()
    event.stopPropagation()
    return
  }
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    if (results.value.length) active.value = (active.value + 1) % results.value.length
    return
  }
  if (event.key === 'ArrowUp') {
    event.preventDefault()
    if (results.value.length) active.value = (active.value - 1 + results.value.length) % results.value.length
    return
  }
  if (event.key === 'Enter') {
    event.preventDefault()
    choose(results.value[active.value])
  }
}

function onFocusOut(): void {
  window.setTimeout(() => {
    open.value = false
  }, 120)
}

const kindLabel: Record<BoardSearchHit['kind'], string> = {
  node: '元件',
  pin: '孔位',
  wire: '导线',
  net: '网络'
}

defineExpose({ focus })
</script>

<template>
  <div class="board-search" @pointerdown.stop @click.stop @contextmenu.stop>
    <div class="search-box">
      <span class="search-icon" aria-hidden="true">⌕</span>
      <input
        ref="inputRef"
        v-model="query"
        type="text"
        class="search-input"
        placeholder="搜索 线号 / 接插件 / 孔位…"
        aria-label="搜索画板元件和导线"
        @focus="open = true"
        @input="open = true"
        @keydown="onKeydown"
        @blur="onFocusOut"
      />
      <span v-if="!query" class="search-hint">Ctrl F</span>
      <button v-else type="button" class="search-clear" title="清空搜索" @click="query = ''">×</button>
    </div>
    <div v-if="open && query.trim()" class="search-panel">
      <button
        v-for="(hit, index) in results"
        :key="`${hit.kind}:${hit.id}:${hit.pin ?? ''}`"
        type="button"
        class="search-hit"
        :class="{ active: index === active }"
        @mouseenter="active = index"
        @click="choose(hit)"
      >
        <span class="hit-kind">{{ kindLabel[hit.kind] }}</span>
        <span class="hit-text">
          <strong>{{ hit.label }}</strong>
          <small>{{ hit.sub || '—' }}</small>
        </span>
      </button>
      <div v-if="results.length === 0" class="search-empty">没有匹配的元件或导线</div>
    </div>
  </div>
</template>

<style scoped>
.board-search {
  position: absolute;
  top: 25px;
  left: 27px;
  z-index: 9;
  width: 224px;
  font-size: var(--font-size-xs);
  color: var(--text);
}
.search-box {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 28px;
  padding: 0 7px;
  border: 1px solid var(--border, #d0d7e2);
  border-radius: var(--radius-control);
  background: color-mix(in srgb, var(--panel, #fff) 94%, transparent);
  box-shadow: var(--shadow-md);
}
.search-box:focus-within {
  border-color: var(--accent, #4a69bd);
}
.search-icon {
  color: var(--muted, #7a8599);
  font-size: var(--font-size-lg);
  line-height: 1;
}
.search-input {
  flex: 1 1 auto;
  min-width: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--text, #1c2430);
  font-size: var(--font-size-xs);
  font-family: inherit;
}
.search-input::placeholder {
  color: var(--faint, #98a2b3);
}
.search-hint {
  flex: 0 0 auto;
  padding: 1px 4px;
  border: 1px solid var(--border, #d0d7e2);
  border-radius: var(--radius-control);
  color: var(--faint, #98a2b3);
  font-size: 9px;
  font-family: var(--font-mono, monospace);
}
.search-clear {
  border: 0;
  background: transparent;
  color: var(--muted, #7a8599);
  cursor: pointer;
  font-size: 15px;
  line-height: 1;
  padding: 0 2px;
}
.search-clear:hover {
  color: var(--text, #1c2430);
}
.search-panel {
  margin-top: 4px;
  max-height: 264px;
  overflow: auto;
  border: 1px solid var(--border, #d0d7e2);
  border-radius: var(--radius-control);
  background: var(--panel, #fff);
  box-shadow: var(--shadow-overlay);
  padding: 3px;
}
.search-hit {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 5px 6px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
  font-family: inherit;
}
.search-hit.active,
.search-hit:hover {
  background: color-mix(in srgb, var(--accent, #4a69bd) 13%, transparent);
}
.hit-kind {
  flex: 0 0 auto;
  padding: 1px 4px;
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, #eef2f8);
  color: var(--muted, #7a8599);
  font-size: 9px;
}
.hit-text {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.hit-text strong {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.hit-text small {
  color: var(--muted, #7a8599);
  font-size: 9.5px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.search-empty {
  padding: 10px 8px;
  color: var(--muted, #7a8599);
  font-size: var(--font-size-xs);
  text-align: center;
}
</style>