<!--
  BOM 汇总表：全展平、按零件号合并的一张平表。

  和结构树是两种看法（结构看「装在哪」，汇总看「一共多少」），骨架完全不同，
  所以拆成两个组件 —— 混在一个文件里改哪边都要先看另一边。

  **这里故意没有「图纸 / 数模」两列**（用户定的口径，只在结构页核对）：汇总表一行是
  好几处实例合并出来的，勾一下不知道勾的是哪一处；树上每个节点有明确位置，才对得上。
-->
<script setup lang="ts">
import type { PartAssist } from '../../api/parts'
import { instanceTitle, rowCode, rowName, type BomPart } from '../../ui/bom'
import KbProductButton from './KbProductButton.vue'

const props = defineProps<{
  parts: BomPart[]
  /** 零件号 → 目录信息（换标准件库名、决定挂不挂「产品」按钮） */
  infos: Record<string, PartAssist>
}>()
</script>

<template>
  <div class="rows">
    <div class="row">
      <span class="head-cell no">序号</span>
      <span class="head-cell code">零件号</span>
      <span class="head-cell name">名称</span>
      <span class="head-cell qty">数量</span>
    </div>
    <div v-for="(part, index) in props.parts" :key="`${part.零件号}-${index}`" class="row">
      <span class="no">{{ index + 1 }}</span>
      <span class="code mono" :title="part.零件号">{{ part.零件号 || '—' }}</span>
      <!-- 名称 + 「产品」按钮同一格：按钮给**能解析成标准件**的行（点开是那一类标准件的图） -->
      <span class="name-cell">
        <span class="name" :title="rowName(part, props.infos)">{{ rowName(part, props.infos) || '—' }}</span>
        <span v-if="part.装配" class="asm" title="子装配：下面还有零件，合计零件数时不算它">装配</span>
        <KbProductButton v-if="rowCode(part, props.infos)" :code="rowCode(part, props.infos)" />
      </span>
      <!-- 实例名不进列，挂在数量上：追溯单个件时才需要 -->
      <span class="qty mono" :title="instanceTitle(part)">{{ part.数量 }}</span>
    </div>
  </div>
</template>

<style scoped>
/* 四列网格：序号窄、名称宽；数量靠右（跟图纸表格的习惯一致） */
.rows {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--b-line, var(--border));
  border-radius: var(--radius-control);
  overflow-x: auto;
  overflow-y: hidden;
  min-width: 0;
  background: var(--panel);
}

.row {
  display: grid;
  grid-template-columns: 48px minmax(150px, 1.15fr) minmax(190px, 1.7fr) 64px;
  align-items: center;
  gap: 8px;
  padding: 0 10px;
  min-width: 480px;
  min-height: 38px;
  font-size: var(--font-size-sm);
  border-top: 1px solid var(--b-line, var(--border));
  transition: background var(--transition-fast);
}

/* 第一行是表头：不画上边框，用面板色和数据行区分 */
.row:first-child {
  border-top: 0;
  min-height: 30px;
  background: var(--b-sheet, var(--sheet-bg));
}

/* 隔行浅底：BOM 常有几十行，不隔行很容易串行 */
.row:not(:first-child):nth-child(odd) {
  background: var(--b-sheet, var(--sheet-bg));
}

.row:not(:first-child):hover {
  background: var(--b-hover, var(--row-hover));
}

.head-cell {
  font-size: var(--font-size-xs);
  color: var(--muted);
  font-weight: var(--font-weight-medium);
}

.no {
  color: var(--muted);
  font-size: var(--font-size-xs);
}

.no,
.qty {
  text-align: right;
}

.code,
.name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

/* 名称格：文字省略 + 右边一张「产品」按钮（只给能解析成标准件的行） */
.name-cell {
  display: flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
}

.name-cell .name {
  flex: 1;
}

.name-cell :deep(.el-button) {
  padding: 0 4px;
  height: 20px;
  font-size: var(--font-size-xs);
}

/* 装配标记：小标签，跟在名称后面（不是列，不占宽度） */
.asm {
  flex: none;
  font-size: inherit;
  line-height: 1.2;
  padding: 1px 4px;
  border-radius: var(--radius-micro);
  color: var(--muted);
  background: var(--b-chip-bg, var(--row-hover));
  white-space: nowrap;
}

.qty {
  font-weight: var(--font-weight-bold);
  color: var(--text);
  font-variant-numeric: tabular-nums;
}
</style>
