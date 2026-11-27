<script setup lang="ts">
/**
 * 纸面上的一张表。
 *
 * 从 `PrintSheet.vue` 里抽出来的：一页可能有**好几张表**（模板那张共用的表 +
 * 若干个表格块），每张都要同一套 colgroup / 表头 / 对齐。抄两遍的话，
 * 改一次列宽规则就要记得改两处 —— 那种漏改在纸面上是看不出来的。
 *
 * 类名 `.tbl` 沿用 `PrintSheet.vue` 里的全局样式（那边不能加 scoped，
 * 打印时要把应用外壳整个藏掉），所以这里不重复定义表格本身的样式。
 */
import type { PrintTable } from '../../ui/printSheet'

const props = defineProps<{ table: PrintTable }>()

/** 列对齐：`left` / `center` / `right`（CSV 与模板里的中文「左/中/右」已在上游折算）。 */
function cellAlign(table: PrintTable, index: number): 'left' | 'center' | 'right' {
  const raw = table.columns[index]?.align ?? 'left'
  if (raw === 'center' || raw === 'right') return raw
  return 'left'
}
</script>

<template>
  <div class="print-table">
    <h3 v-if="table.label" class="tbl-name">{{ table.label }}</h3>
    <table class="tbl">
      <colgroup>
        <col
          v-for="column in table.columns"
          :key="column.key"
          :style="{ width: `${column.width}%` }"
        />
      </colgroup>
      <thead>
        <tr>
          <th
            v-for="(column, columnIndex) in table.columns"
            :key="column.key"
            :style="{ textAlign: cellAlign(table, columnIndex) }"
          >
            {{ column.label }}<small v-if="column.unit">（{{ column.unit }}）</small>
          </th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, rowIndex) in table.rows" :key="rowIndex">
          <td
            v-for="(cell, cellIndex) in row"
            :key="cellIndex"
            :style="{ textAlign: cellAlign(table, cellIndex) }"
          >
            {{ cell }}
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
