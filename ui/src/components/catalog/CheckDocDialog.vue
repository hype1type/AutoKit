<script setup lang="ts">
/**
 * 校核文件预览（标准件目录工具栏的「校核文件」按钮打开）。
 *
 * 只画：文件从哪来、标准 / 零件名、列（label + 单位）、每行按列摊平的值。
 * 数据由 `check_read` 读出来（`CheckDoc`），格式化在 `ui/checkDoc.ts`（纯函数）。
 */
import { computed } from 'vue'

import type { CheckDoc } from '../../api/checks'
import { cellText, docColumns, docTitle } from '../../ui/checkDoc'

const props = defineProps<{
  modelValue: boolean
  doc: CheckDoc | null
  /** 当前编号（标题里写清「这份表是按哪个编号找到的」）。 */
  code: string
}>()

const emit = defineEmits<{
  (e: 'update:modelValue', value: boolean): void
  /** 替换 / 重新导入。 */
  (e: 'replace'): void
}>()

const columns = computed(() => docColumns(props.doc))
const rows = computed(() => props.doc?.rows ?? [])

function close() {
  emit('update:modelValue', false)
}

/** 一个格子的显示（统一走纯函数，免得四列各写一套）。 */
function textOf(row: Record<string, unknown>, key: string, kind: string): string {
  return cellText(row[key], kind)
}
</script>

<template>
  <el-dialog
    :model-value="props.modelValue"
    :title="docTitle(props.doc)"
    width="min(920px, 94vw)"
    top="6vh"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div v-if="doc" class="doc">
      <div class="meta">
        <span class="tag">编号 {{ code }}</span>
        <span v-if="doc.file" class="tag mono">{{ doc.file }}</span>
        <span v-if="doc.meta.table_title" class="hint">{{ doc.meta.table_title }}</span>
        <span class="hint">共 {{ columns.length }} 列 · {{ rows.length }} 行</span>
      </div>
      <div v-if="doc.meta.notes" class="notes hint">{{ doc.meta.notes }}</div>

      <el-table :data="rows" size="small" max-height="58vh" border>
        <el-table-column
          v-for="column in columns"
          :key="column.key"
          :label="column.title"
          min-width="92"
          show-overflow-tooltip
        >
          <template #default="{ row }">
            <span :class="{ key: column.kind === 'key' }">
              {{ textOf(row, column.key, column.kind) }}
            </span>
          </template>
        </el-table-column>
      </el-table>
    </div>
    <el-empty v-else description="这个编号还没有校核文件" :image-size="70" />

    <template #footer>
      <el-button @click="close">关闭</el-button>
      <el-button type="primary" @click="emit('replace')">
        {{ doc ? '重新导入…' : '导入…' }}
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.doc {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.meta {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}

.tag {
  padding: 1px 8px;
  border-radius: var(--radius-control);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  color: var(--accent-deep, var(--accent));
  font-size: var(--font-size-xs);
}

.notes {
  font-size: var(--font-size-xs);
  line-height: 1.5;
}

.key {
  font-weight: var(--font-weight-semibold);
  color: var(--accent-deep, var(--accent));
}
</style>
