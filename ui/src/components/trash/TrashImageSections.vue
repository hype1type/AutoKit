<script setup lang="ts">
/**
 * 回收站 · 图片分类的两段表格：挂图移除 / 孤儿图片。
 *
 * 只负责显示与转发行动作；数据、筛选都在 `TrashPanel`，写盘仍在 `useTrashActions`。
 */
import { Delete, RefreshLeft } from '@element-plus/icons-vue'

import type { TrashRow } from '../../api/image'
import type { OrphanTrashRow } from '../../api/maintenance'
import type { TrashActionRow } from './trashRows'

const props = defineProps<{
  images: TrashRow[]
  orphans: OrphanTrashRow[]
  imageTotal: number
  orphanTotal: number
  hasQuery: boolean
}>()

const emit = defineEmits<{
  (e: 'restore', target: TrashActionRow): void
  (e: 'purge', target: TrashActionRow): void
}>()

function matchCount(shown: number, total: number): string {
  return props.hasQuery && shown !== total ? `${shown} / ${total}` : String(total)
}
</script>

<template>
  <div class="img-scroll">
    <section class="img-section">
      <header class="img-section-head">
        <b>挂图移除</b>
        <span class="count">{{ matchCount(images.length, imageTotal) }}</span>
        <span class="hint">从槽位上摘下来、还能挂回去的图</span>
      </header>
      <el-table v-if="images.length" :data="images" size="small">
        <el-table-column label="编号 · 槽位" min-width="150">
          <template #default="{ row }">
            <span class="mono strong">{{ row.code }}</span>
            <span class="sub"> · {{ row.slot }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="original" label="原文件名" min-width="200" show-overflow-tooltip />
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column prop="time" label="移除时间" width="150" />
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <span :title="row.canRestore ? '挂回原槽位' : '原槽位已被占用，无法挂回'">
                <el-button
                  link
                  type="primary"
                  :icon="RefreshLeft"
                  :disabled="!row.canRestore"
                  @click="emit('restore', { kind: 'images', row })"
                >
                  挂回
                </el-button>
              </span>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'images', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="img-empty">
        {{ hasQuery ? '没有匹配的「挂图移除」图片' : '没有「挂图移除」的图片' }}
      </div>
    </section>

    <section class="img-section">
      <header class="img-section-head">
        <b>孤儿图片</b>
        <span class="count">{{ matchCount(orphans.length, orphanTotal) }}</span>
        <span class="hint">清理时从页面 / 规格目录挪进来的，还原会放回原处</span>
      </header>
      <el-table v-if="orphans.length" :data="orphans" size="small">
        <el-table-column label="文件名" min-width="200" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="mono strong">{{ row.name }}</span>
          </template>
        </el-table-column>
        <el-table-column label="原位置" min-width="200" show-overflow-tooltip>
          <template #default="{ row }">
            <span class="sub">{{ row.original || '原位置未知' }}</span>
          </template>
        </el-table-column>
        <el-table-column prop="sizeText" label="大小" width="90" align="right" />
        <el-table-column prop="at" label="移入时间" width="150" />
        <el-table-column label="" width="176" align="right">
          <template #default="{ row }">
            <div class="row-actions">
              <el-button
                link
                type="primary"
                :icon="RefreshLeft"
                @click="emit('restore', { kind: 'orphans', row })"
              >
                还原
              </el-button>
              <el-button
                link
                type="danger"
                :icon="Delete"
                @click="emit('purge', { kind: 'orphans', row })"
              >
                彻底删除
              </el-button>
            </div>
          </template>
        </el-table-column>
      </el-table>
      <div v-else class="img-empty">
        {{ hasQuery ? '没有匹配的孤儿图片' : '没有孤儿图片' }}
      </div>
    </section>
  </div>
</template>

<style scoped>
.img-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 12px;
  padding: 11px 12px 12px;
}

.img-section {
  flex: none;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-md);
  overflow: hidden;
  background: var(--color-surface);
}

.img-section-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 7px 11px;
  background: var(--color-surface-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
}

.img-section-head b {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.img-section-head .count {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
}

.img-section-head .hint {
  margin-left: auto;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.img-empty {
  padding: 18px 12px;
  text-align: center;
  font-size: var(--font-size-sm);
  color: var(--color-text-faint);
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

.sub {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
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
