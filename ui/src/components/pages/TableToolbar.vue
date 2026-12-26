<script setup lang="ts">
/**
 * 表格工具条：行 / 列计数、排序、筛选、列显隐与冻结。
 *
 * 从 `EntryTable.vue` 拆出来：那块组件本来就在 500 行上下，再塞两个 popover
 * 就要破 §1.2 的 600 行线了。这里**只画 + emit**，状态在 `useTableView`。
 */
import { computed } from 'vue'
import { Filter, Operation, View } from '@element-plus/icons-vue'

import type { ColumnDef } from '../../api/pages'
import type { TableView } from '../../ui/tableView'

const props = defineProps<{
  columns: ColumnDef[]
  view: TableView
  /** 行键列：永远固定在左，这里只显示一个「固定」标记。 */
  keyColumn: string
  rowCount: number
  /** 被筛掉的行数（0 = 没筛）。 */
  filteredOut: number
  /** 有没有生效的排序 / 筛选。 */
  active: boolean
  /** 有没有列被藏起来 / 额外冻结。 */
  columnsTouched: boolean
}>()

const emit = defineEmits<{
  /** 选一列来排序（空串 = 取消排序）。 */
  (e: 'set-sort', key: string): void
  (e: 'set-filter', key: string, text: string): void
  (e: 'clear-filters'): void
  (e: 'toggle-hidden', key: string): void
  (e: 'toggle-frozen', key: string): void
  (e: 'show-all-columns'): void
}>()

/** 每一列当前的筛选词。 */
function filterOf(key: string): string {
  return props.view.filters[key] ?? ''
}

const hiddenCount = computed(() => props.view.hidden.length)

function onFilter(key: string, value: string) {
  emit('set-filter', key, value)
}
</script>

<template>
  <div class="table-tools">
    <!-- 排序 / 筛选：一列一个输入框，边打边筛 -->
    <el-popover placement="bottom-start" :width="320" trigger="click">
      <template #reference>
        <el-badge :is-dot="active" :offset="[-2, 4]">
          <el-button size="small" :icon="Filter">排序 / 筛选</el-button>
        </el-badge>
      </template>
      <div class="pane">
        <div class="pane-title">
          排序
          <span class="hint">点表头也能排：升序 → 降序 → 取消</span>
        </div>
        <div class="pane-row">
          <el-select
            :model-value="view.sortKey"
            size="small"
            clearable
            placeholder="按哪一列"
            class="grow"
            @update:model-value="(value: string) => emit('set-sort', value ?? '')"
          >
            <el-option v-for="column in columns" :key="column.键" :label="column.键" :value="column.键" />
          </el-select>
          <el-radio-group :model-value="view.sortDir" size="small" disabled>
            <el-radio-button value="asc">升</el-radio-button>
            <el-radio-button value="desc">降</el-radio-button>
          </el-radio-group>
        </div>

        <div class="pane-title">筛选（包含文字）</div>
        <div v-for="column in columns" :key="column.键" class="pane-row">
          <span class="col-name">{{ column.键 }}</span>
          <el-input
            :model-value="filterOf(column.键)"
            size="small"
            clearable
            placeholder="不筛就留空"
            class="grow"
            @update:model-value="(value: string) => onFilter(column.键, value)"
          />
        </div>
        <div class="pane-foot">
          <span class="hint">筛掉 {{ filteredOut }} 行 · 共 {{ rowCount }} 行</span>
          <span class="fill" />
          <el-button size="small" text @click="emit('clear-filters')">清除</el-button>
        </div>
      </div>
    </el-popover>

    <!-- 列显隐 / 冻结 -->
    <el-popover placement="bottom-start" :width="260" trigger="click">
      <template #reference>
        <el-badge :is-dot="columnsTouched" :offset="[-2, 4]">
          <el-button size="small" :icon="View">列（{{ columns.length - hiddenCount }}）</el-button>
        </el-badge>
      </template>
      <div class="pane">
        <div class="pane-title">
          显示 / 固定在左
          <span class="hint">行键列永远固定</span>
        </div>
        <div v-for="column in columns" :key="column.键" class="col-line">
          <el-checkbox
            :model-value="!view.hidden.includes(column.键)"
            size="small"
            @change="emit('toggle-hidden', column.键)"
          >
            {{ column.键 }}
          </el-checkbox>
          <span class="fill" />
          <el-checkbox
            :model-value="column.键 === keyColumn || view.frozen.includes(column.键)"
            :disabled="column.键 === keyColumn"
            size="small"
            @change="emit('toggle-frozen', column.键)"
          >
            固定
          </el-checkbox>
        </div>
        <div class="pane-foot">
          <span class="hint">藏起来不影响数据，只是不看</span>
          <span class="fill" />
          <el-button size="small" text @click="emit('show-all-columns')">全部显示</el-button>
        </div>
      </div>
    </el-popover>

    <!-- 排序状态提示：让人知道现在看到的不是原始顺序 -->
    <span v-if="active" class="filter-pill">
      <el-icon><Operation /></el-icon>
      {{ view.sortKey ? `按「${view.sortKey}」${view.sortDir === 'asc' ? '升序' : '降序'}` : '已筛选' }}
      <button class="pill-x" title="清除排序 / 筛选" @click="emit('clear-filters')">×</button>
    </span>
  </div>
</template>

<style scoped>
.table-tools {
  display: flex;
  align-items: center;
  gap: 6px;
}

.table-tools :deep(.el-button) {
  margin-left: 0;
}

.pane {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 420px;
  overflow: auto;
}

.pane-title {
  display: flex;
  align-items: baseline;
  gap: 6px;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}

.pane-title .hint {
  font-weight: var(--font-weight-normal);
  font-size: var(--font-size-xs);
}

.pane-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.grow {
  flex: 1;
  min-width: 0;
}

.col-name {
  flex: none;
  width: 92px;
  font-size: var(--font-size-sm);
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.col-line {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: var(--font-size-sm);
}

.pane-foot {
  display: flex;
  align-items: center;
  gap: 6px;
  padding-top: 4px;
  border-top: 1px solid var(--border);
}

.fill {
  flex: 1;
}

.filter-pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 24px;
  padding: 0 6px 0 8px;
  border-radius: var(--radius-control);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  color: var(--accent-deep, var(--accent));
  font-size: var(--font-size-xs);
}

.pill-x {
  border: none;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font-size: var(--font-size-md);
  line-height: 1;
  padding: 0 2px;
}
</style>
