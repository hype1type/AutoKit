<script setup lang="ts">
/**
 * 接插件解析中栏（方案 B 三栏工作台）：搜索 + 类型筛选 + 一行一条的型号清单。
 *
 * 只画 + emit：选中的型号、筛选、搜索词都由 `ConnectorView` 持有 ——
 * 右栏检查器跟着「当前选中」走，状态留在这里就会两边各说各的。
 *
 * 一行为什么不展示分段：端子和护套的段完全不一样长（11 段 vs 7 段），
 * 塞进一行只能截断；分段明细归右栏检查器竖排对齐。
 */
import { Close, Search } from '@element-plus/icons-vue'

import {
  CONNECTOR_FILTERS,
  CONNECTOR_FILTER_LABELS,
  segSummaryOf,
  type ConnectorCounts,
  type ConnectorFilter,
  type ConnectorRow
} from '../../ui/connectorTable'

const props = defineProps<{
  /** 已套筛选 + 搜索的可见行。 */
  rows: ConnectorRow[]
  /** 整批条数（右上角 `可见 / 整批` 用）。 */
  total: number
  /** 解析过一批没有：决定空状态说「还没有结果」还是「筛选下没有」。 */
  hasBatch: boolean
  filter: ConnectorFilter
  counts: ConnectorCounts
  query: string
  /** 当前选中行的 key（来自视图，点了才 emit 回去改）。 */
  activeKey: string
}>()

const emit = defineEmits<{
  (e: 'update:filter', value: ConnectorFilter): void
  (e: 'update:query', value: string): void
  (e: 'pick', key: string): void
  (e: 'reset'): void
}>()

function onInput(event: Event) {
  emit('update:query', (event.target as HTMLInputElement).value)
}
</script>

<template>
  <section class="conn-list">
    <div class="list-tools">
      <div class="searchbox">
        <el-icon class="sb-ico"><Search /></el-icon>
        <input
          :value="query"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="筛型号 / 结论，如 护套、6.3"
          @input="onInput"
        />
        <button v-if="query" type="button" class="sb-clear" title="清空搜索" @click="emit('update:query', '')">
          <el-icon><Close /></el-icon>
        </button>
      </div>
      <div class="chip-row">
        <button
          v-for="id in CONNECTOR_FILTERS"
          :key="id"
          type="button"
          class="chip-btn"
          :class="{ on: filter === id }"
          @click="emit('update:filter', id)"
        >
          {{ CONNECTOR_FILTER_LABELS[id] }}<span class="cn">{{ counts[id] }}</span>
        </button>
        <span class="count">{{ rows.length }} / {{ total }}</span>
      </div>
    </div>

    <div class="list-scroll">
      <template v-if="rows.length">
        <button
          v-for="row in rows"
          :key="row.key"
          type="button"
          class="list-row"
          :class="{ on: row.key === activeKey, bad: row.bad }"
          :title="row.conclusion"
          @click="emit('pick', row.key)"
        >
          <span class="idx">{{ String(row.index + 1).padStart(2, '0') }}</span>
          <span class="main">
            <span class="l1">
              <span class="model">{{ row.model }}</span>
              <span class="kind-tag" :class="row.kindClass">{{ row.kindText }}</span>
            </span>
            <span class="l2" :class="{ bad: row.bad }">{{ row.conclusion }}</span>
          </span>
          <span class="seg" :class="{ no: row.okCount < row.totalCount }" :title="segSummaryOf(row)">
            {{ row.okCount }}/{{ row.totalCount }}
          </span>
        </button>
      </template>

      <div v-else-if="!hasBatch" class="empty">
        <b>还没有结果</b>
        <p>把型号粘到左边，点「解析」。</p>
      </div>

      <div v-else class="empty">
        <b v-if="query.trim()">查不到「{{ query.trim() }}」</b>
        <b v-else>当前筛选下没有型号</b>
        <p>换个关键词，或者切回「全部」。</p>
        <div class="empty-actions">
          <button type="button" class="reset-btn" @click="emit('reset')">重置筛选</button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.conn-list {
  width: 306px;
  flex: none;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.list-tools {
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px 8px 7px;
  background: var(--color-surface-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
}

.searchbox {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  min-width: 0;
  padding: 0 8px;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.searchbox:focus-within {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 3px var(--color-accent-soft);
}

.sb-ico {
  flex: none;
  font-size: var(--font-size-md);
  color: var(--color-text-muted);
}

.searchbox input {
  flex: 1;
  min-width: 0;
  height: 100%;
  padding: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--color-text);
  font: 12px/1 var(--font-ui);
}

.searchbox input::placeholder {
  color: var(--color-text-placeholder);
}

.sb-clear {
  flex: none;
  width: 18px;
  height: 18px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--color-text-muted);
  display: grid;
  place-items: center;
  cursor: pointer;
  font-size: var(--font-size-xs);
}

.sb-clear:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.chip-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px;
  min-width: 0;
}

.chip-btn {
  height: 22px;
  padding: 0 7px;
  border-radius: var(--radius-md);
  border: 1px solid var(--color-border-subtle);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font: 500 11px/1 var(--font-ui);
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  gap: 4px;
  white-space: nowrap;
  transition: border-color var(--transition-fast), color var(--transition-fast), background var(--transition-fast);
}

.chip-btn:hover {
  color: var(--color-text);
  border-color: var(--color-border-strong);
}

.chip-btn.on {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-bold);
}

.chip-btn .cn {
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  opacity: 0.8;
  font-variant-numeric: tabular-nums;
}

.count {
  margin-left: auto;
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.list-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 5px 6px 9px;
}

.list-row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 7px 8px;
  border: 0;
  border-radius: var(--radius-md);
  background: transparent;
  text-align: left;
  cursor: pointer;
  color: var(--color-text);
  transition: background var(--transition-fast);
}

.list-row + .list-row {
  margin-top: 2px;
}

.list-row:hover {
  background: var(--color-row-hover);
}

.list-row.on {
  background: var(--color-accent-soft);
}

.list-row.on::before {
  content: '';
  position: absolute;
  left: 0;
  top: 8px;
  bottom: 8px;
  width: 3px;
  border-radius: var(--radius-micro);
  background: var(--color-accent);
}

.idx {
  flex: none;
  width: 17px;
  font: 11px/1 var(--font-mono);
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
}

.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.l1 {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.model {
  min-width: 0;
  font: 700 12px/1.3 var(--font-mono);
  color: var(--color-accent-soft-fg);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.list-row.bad .model {
  color: var(--card-error);
}

.kind-tag {
  flex: none;
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  line-height: 1;
  white-space: nowrap;
}

.kind-tag.term {
  background: var(--tag-tone-2-bg);
  color: var(--tag-tone-2-fg);
}

.kind-tag.housing {
  background: var(--tag-tone-0-bg);
  color: var(--tag-tone-0-fg);
}

.kind-tag.unknown {
  background: var(--card-bg-error);
  color: var(--card-error);
}

.l2 {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.l2.bad {
  color: var(--card-error);
  font-weight: var(--font-weight-semibold);
}

.seg {
  flex: none;
  font: 11px/1 var(--font-mono);
  color: var(--color-text-muted);
  font-variant-numeric: tabular-nums;
}

.seg.no {
  color: var(--card-error);
}

.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 34px 18px;
  text-align: center;
  color: var(--color-text-muted);
}

.empty b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.empty p {
  margin: 0;
  max-width: 240px;
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--color-text-muted);
}

.empty-actions {
  display: flex;
  gap: 6px;
  margin-top: 5px;
}

.reset-btn {
  height: 25px;
  padding: 0 8px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font: 600 11.5px/1 var(--font-ui);
  cursor: pointer;
  white-space: nowrap;
}

.reset-btn:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
  color: var(--color-text);
}

@media (max-width: 1180px) {
  .conn-list {
    width: 276px;
  }
}
</style>