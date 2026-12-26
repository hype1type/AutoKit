<script setup lang="ts">
/**
 * 代号册设置页左栏：册架（方案 A）。
 *
 * 三套代号册设置页共用：搜索、选一册打开、设为当前、删除非当前册、新建 / 导入。
 * 只负责画与发事件，不持有业务状态；选中的那一册由父组件按 `selectedId` 传入。
 *
 * 当前册有绿色「在用」标；点卡片只是打开编辑，不自动改当前册——「设为当前」
 * 是单独的按钮，避免「只想看一眼」就把孔位表 / 接插件下拉的认表切走。
 */
import { computed, ref } from 'vue'
import { Search } from '@element-plus/icons-vue'

const props = defineProps<{
  books: Array<{ id: string; name: string; source: string; count: number; current: boolean }>
  /** 正在编辑的册子 id（新建未保存的草稿是空串，不高亮任何卡片）。 */
  selectedId?: string
  busy?: boolean
  loading?: boolean
}>()

const emit = defineEmits<{
  (e: 'pick', id: string): void
  (e: 'use', id: string): void
  (e: 'remove', book: { id: string; name: string; source: string; count: number; current: boolean }): void
  (e: 'create'): void
  (e: 'import'): void
}>()

const keyword = ref('')

const rows = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  if (!q) return props.books
  return props.books.filter(
    (book) =>
      (book.name ?? '').toLowerCase().includes(q) || (book.source ?? '').toLowerCase().includes(q)
  )
})

function onPick(id: string) {
  if (props.busy) return
  emit('pick', id)
}

function stateText(book: { id: string; current: boolean }): string {
  const selected = book.id === props.selectedId
  if (selected) return book.current ? '正在编辑当前册' : '正在查看'
  if (book.current) return '当前在用'
  return '点击查看 / 编辑'
}
</script>

<template>
  <div class="rail">
    <div class="rail-head">
      <h3>代号册</h3>
      <span>{{ books.length }} 册</span>
    </div>

    <el-input
      v-model="keyword"
      size="small"
      clearable
      :prefix-icon="Search"
      placeholder="搜索代号册 / 来源"
      class="rail-search"
    />

    <div class="rail-list">
      <div v-if="loading && !books.length" class="rail-empty">正在读取代号册…</div>
      <div v-else-if="!rows.length" class="rail-empty">
        {{ keyword.trim() ? '没有匹配的代号册' : '还没有代号册' }}
      </div>
      <div
        v-for="book in rows"
        :key="book.id"
        class="book-card"
        :class="{ selected: book.id === selectedId, disabled: busy }"
        role="button"
        tabindex="0"
        @click="onPick(book.id)"
        @keydown.enter.prevent="onPick(book.id)"
      >
        <div class="bc-top">
          <div class="bc-name">{{ book.name }}</div>
          <span v-if="book.current" class="pill"><i></i>在用</span>
        </div>
        <div class="bc-meta">
          <span>{{ book.count }} 条</span>
          <span class="sep">·</span>
          <span>{{ book.source || '自建' }}</span>
        </div>
        <div class="bc-foot">
          <span class="bc-state">{{ stateText(book) }}</span>
          <span v-if="!book.current" class="bc-actions">
            <button
              type="button"
              class="bc-link primary"
              :disabled="busy"
              title="设为当前正在用的代号册"
              @click.stop="emit('use', book.id)"
            >
              设为当前
            </button>
            <button
              type="button"
              class="bc-link danger"
              :disabled="busy"
              title="删掉这一册（挪进回收目录）"
              @click.stop="emit('remove', book)"
            >
              删除
            </button>
          </span>
        </div>
      </div>
    </div>

    <div class="rail-foot">
      <el-button size="small" :loading="busy" @click="emit('create')">＋ 新建一册</el-button>
      <el-button size="small" :loading="busy" @click="emit('import')">导入</el-button>
    </div>
  </div>
</template>

<style scoped>
.rail {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}

.rail-head {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 14px 12px 8px;
}

.rail-head h3 {
  margin: 0;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.rail-head span {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
}

.rail-search {
  flex: none;
  /* el-input 默认 width:100%，叠加左右外边距就会超出册架右边缘；改成自动拉伸。 */
  width: auto;
  align-self: stretch;
  margin: 0 10px 9px;
}

.rail-search :deep(.el-input__wrapper) {
  border-radius: var(--radius-control);
}

.rail-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 2px 9px 10px;
}

.book-card {
  padding: 9px 10px 7px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  cursor: pointer;
  outline: none;
  transition:
    border-color var(--transition-fast),
    background var(--transition-fast),
    box-shadow var(--transition-fast);
}

.book-card:hover {
  border-color: var(--color-border-strong);
  box-shadow: var(--shadow-sm);
}

.book-card:focus-visible {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 2px var(--color-accent-soft);
}

.book-card.selected {
  border-color: var(--color-accent);
  background: var(--color-accent-soft-subtle);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--color-accent-soft) 70%, transparent);
}

.book-card.disabled {
  cursor: default;
}

.bc-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 6px;
}

.bc-name {
  min-width: 0;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  line-height: 1.4;
  color: var(--color-text);
  overflow-wrap: anywhere;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow: hidden;
}

.pill {
  flex: none;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 19px;
  padding: 0 7px;
  border: 1px solid color-mix(in srgb, var(--color-success) 26%, transparent);
  border-radius: var(--radius-pill);
  background: var(--color-success-soft);
  color: var(--color-success);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  line-height: 1;
  white-space: nowrap;
}

.pill i {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

.bc-meta {
  display: flex;
  align-items: center;
  gap: 5px;
  margin-top: 6px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.bc-meta .sep {
  color: var(--color-border-strong);
}

.bc-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  min-height: 26px;
  margin-top: 7px;
  padding-top: 6px;
  border-top: 1px dashed var(--color-border-subtle);
}

.bc-state {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.bc-actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
}

.bc-link {
  padding: 0;
  border: 0;
  background: transparent;
  font: inherit;
  font-size: var(--font-size-xs);
  line-height: 1.5;
  white-space: nowrap;
  cursor: pointer;
}

.bc-link.primary {
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
}

.bc-link.primary:hover {
  color: var(--color-accent);
}

.bc-link.danger {
  color: var(--color-text-faint);
}

.bc-link.danger:hover {
  color: var(--color-danger);
}

.bc-link:disabled {
  opacity: 0.45;
  cursor: default;
}

.rail-empty {
  padding: 30px 8px;
  text-align: center;
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--color-text-faint);
}

.rail-foot {
  flex: none;
  display: flex;
  gap: 6px;
  padding: 9px 10px 10px;
  border-top: 1px solid var(--color-border-subtle);
}

.rail-foot :deep(.el-button) {
  flex: 1;
  margin-left: 0;
}

html.is-android .rail-head {
  padding: 8px 10px 4px;
}
html.is-android .rail-search {
  margin: 0 8px 6px;
  width: auto;
}
html.is-android .rail-list {
  gap: 5px;
  padding: 2px 7px 8px;
}
html.is-android .book-card {
  padding: 6px 8px 5px;
}
html.is-android .bc-name {
  display: block;
  white-space: nowrap;
  text-overflow: ellipsis;
  -webkit-line-clamp: unset;
}
html.is-android .bc-meta {
  margin-top: 3px;
}
html.is-android .bc-foot {
  min-height: 22px;
  margin-top: 4px;
  padding-top: 4px;
}
html.is-android .rail-foot {
  padding: 6px 8px 8px;
}
html.is-android .rail-foot :deep(.el-button) {
  padding: 0 6px;
  font-size: var(--font-size-sm);
}
</style>