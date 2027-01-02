<script setup lang="ts">
/**
 * 回收站 · 「资料与库」三栏（代号册 / 校核文件 / 记录型快照）的通用表格。
 *
 * 三类行形状一致（`DataTrashRow`），只画 + emit「哪一栏的哪一行」，调用归父组件。
 */
import { Delete, RefreshLeft } from '@element-plus/icons-vue'

import EmptyState from '../common/EmptyState.vue'
import type { DataTrashKind, DataTrashRow } from '../../api/dataTrash'

const props = defineProps<{
  tab: DataTrashKind
  label: string
  desc: string
  summary: string
  hasQuery: boolean
  rows: DataTrashRow[]
}>()

const emit = defineEmits<{
  (e: 'restore', target: { kind: DataTrashKind; row: DataTrashRow }): void
  (e: 'purge', target: { kind: DataTrashKind; row: DataTrashRow }): void
}>()

const NO_MATCH_HINT = '换个关键词试试，或清空搜索框查看全部。'
</script>

<template>
  <div class="panel-bar">
    <b>{{ props.label }}</b>
    <span class="hint">{{ props.desc }}</span>
    <span class="fill" />
    <span class="summary">{{ props.summary }}</span>
  </div>

  <div class="table-wrap">
    <el-table v-if="props.rows.length" :data="props.rows" size="small" height="100%">
      <el-table-column label="类别" width="120" show-overflow-tooltip>
        <template #default="{ row }">
          <span class="strong">{{ row.kindLabel }}</span>
        </template>
      </el-table-column>
      <el-table-column label="名称" min-width="170" show-overflow-tooltip>
        <template #default="{ row }">
          <span class="mono strong">{{ row.name }}</span>
        </template>
      </el-table-column>
      <el-table-column prop="note" label="说明" min-width="220" show-overflow-tooltip />
      <el-table-column prop="sizeText" label="大小" width="90" align="right" />
      <el-table-column label="删除时间" width="150">
        <template #default="{ row }">{{ row.time || '—' }}</template>
      </el-table-column>
      <el-table-column label="" width="176" align="right">
        <template #default="{ row }">
          <div class="row-actions">
            <el-button
              link
              type="primary"
              :icon="RefreshLeft"
              @click="emit('restore', { kind: props.tab, row })"
            >
              还原
            </el-button>
            <el-button
              link
              type="danger"
              :icon="Delete"
              @click="emit('purge', { kind: props.tab, row })"
            >
              彻底删除
            </el-button>
          </div>
        </template>
      </el-table-column>
    </el-table>
    <div v-else class="empty-wrap">
      <EmptyState
        compact
        :title="props.hasQuery ? `没有匹配的${props.label}` : `${props.label}回收站是空的`"
        :description="props.hasQuery ? NO_MATCH_HINT : ''"
      />
    </div>
  </div>
</template>

<style scoped>
.panel-bar {
  flex: none;
  min-height: 36px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  background: var(--color-surface-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
}

.panel-bar b {
  flex: none;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.panel-bar .hint {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.fill {
  flex: 1;
}

.summary {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  font-variant-numeric: tabular-nums;
}

.table-wrap {
  flex: 1;
  min-height: 0;
  overflow: hidden;
}

.empty-wrap {
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 20px;
}

.empty-wrap :deep(.ui-empty) {
  width: 100%;
  max-width: 360px;
}

:deep(.el-table) {
  --el-table-border-color: var(--color-border-subtle);
  --el-table-header-bg-color: var(--color-surface-subtle);
  --el-table-row-hover-bg-color: var(--color-row-hover);
  font-size: var(--font-size-sm);
}

:deep(.el-table th.el-table__cell) {
  padding: 6px 0;
  font-weight: var(--font-weight-semibold);
}

:deep(.el-table td.el-table__cell) {
  padding: 7px 0;
}

:deep(.el-table .cell) {
  line-height: 1.5;
}

.mono {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
}

.strong {
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.row-actions {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 4px;
}

.row-actions :deep(.el-button) {
  height: 24px;
  padding: 0 5px;
  font-size: var(--font-size-sm);
}

.row-actions :deep(.el-button + .el-button) {
  margin-left: 0;
}
</style>
