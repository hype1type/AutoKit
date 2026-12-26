<script setup lang="ts">
/**
 * 端子代号 · 条目区左栏：当前这一册的条目目录（选中哪条 → 右侧检查器改它）。
 *
 * 只负责画与按键：排序、筛选在父组件（传进来的 `rows` 已经排好、筛过），
 * 选哪条也只是 emit `pick` —— 选中的那条归父组件持有（保存 / 删除 / 换册都要看它）。
 *
 * 键盘 ↑↓ 直接切换：一册两百条时，鼠标点不如键盘连着翻。
 */
import { nextTick, ref, watch } from 'vue'

import type { TerminalEntry } from '../../api/terminal'

const props = defineProps<{
  /** 已排好序、筛过的条目（引用与父组件草稿里的是同一批对象）。 */
  rows: TerminalEntry[]
  /** 当前选中的那条（父组件保证一定是 `rows` 里的一个）。 */
  active: TerminalEntry | null
}>()

const emit = defineEmits<{
  (e: 'pick', entry: TerminalEntry): void
  /** 上一条 / 下一条（-1 / +1）：边界由父组件夹住。 */
  (e: 'step', delta: number): void
}>()

const listEl = ref<HTMLElement | null>(null)

/** 选中项滚进可视区：键盘 ↑↓ 连翻、或「加一条」落到末尾时，不能选中了却看不见。 */
watch(
  () => props.active,
  async () => {
    await nextTick()
    listEl.value?.querySelector<HTMLElement>('.li.on')?.scrollIntoView({ block: 'nearest' })
  }
)

function onKeydown(ev: KeyboardEvent) {
  if (ev.isComposing) return
  if (ev.key === 'ArrowDown') {
    ev.preventDefault()
    emit('step', 1)
  } else if (ev.key === 'ArrowUp') {
    ev.preventDefault()
    emit('step', -1)
  }
}
</script>

<template>
  <div ref="listEl" class="split-list" tabindex="0" @keydown="onKeydown">
    <div class="list-head">
      <span>代号</span>
      <span>名称（填进功能描述）</span>
      <span>别名</span>
    </div>
    <button
      v-for="(entry, idx) in rows"
      :key="idx"
      type="button"
      class="li"
      :class="{ on: entry === active }"
      @click="emit('pick', entry)"
    >
      <span class="li-code">{{ entry.code || '—' }}</span>
      <span class="li-name" :class="{ ph: !entry.name }">{{ entry.name || '未填名称' }}</span>
      <span class="li-count">{{ entry.aliases?.length ? `别名 ${entry.aliases.length}` : '' }}</span>
    </button>
  </div>
</template>

<style scoped>
.split-list {
  flex: 1;
  min-width: 0;
  overflow: auto;
  padding: 0 8px 8px;
  outline: none;
}

.list-head {
  position: sticky;
  top: 0;
  z-index: 2;
  display: grid;
  grid-template-columns: 66px minmax(0, 1fr) 52px;
  gap: 8px;
  align-items: center;
  height: 30px;
  padding: 0 10px;
  background: var(--color-surface-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.li {
  width: 100%;
  display: grid;
  grid-template-columns: 66px minmax(0, 1fr) 52px;
  gap: 8px;
  align-items: center;
  height: 32px;
  padding: 0 10px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  text-align: left;
  cursor: pointer;
  color: var(--color-text);
  transition: background 0.1s;
}

.li:hover {
  background: var(--color-row-hover);
}

.li.on {
  background: var(--color-accent-soft-subtle);
  box-shadow: inset 2px 0 0 var(--color-accent);
}

.li-code {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.li.on .li-code {
  color: var(--color-accent-soft-fg);
}

.li-name {
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.li-name.ph {
  color: var(--color-text-faint);
}

.li.on .li-name {
  color: var(--color-text);
  font-weight: var(--font-weight-medium);
}

.li-count {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  text-align: right;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
</style>