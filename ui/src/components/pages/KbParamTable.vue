<!--
  一个零件的参数表：标准件名称 / 表头 / 参数 · 数值 · 范围 · 判定。

  为什么单独一个文件：`KbField.vue` 已贴着「组件 ≤ 600 行」的上限（AGENTS §1.2），
  而这张表是纯展示 —— 排序在 `ui/kb.ts`（`orderParams`），这里只负责画出来。

  `multi` 由外面传：多个零件时每块是固定宽度（列宽按容器分），
  单个零件时整块按内容宽度（`max-content`）——否则勾叉会被顶到老右边，跟参数名离得老远。
  这个判断原来写在父级的 `.parts:not(.multi) .rows` 里，scoped 样式跨不过组件边界，
  所以改成 prop。
-->
<script setup lang="ts">
import { Check, CircleClose } from '@element-plus/icons-vue'

import type { KbCheckRecord } from '../../ui/kb'

const props = defineProps<{
  /** 参数行（**已经排好序**：`零件编号` → 校核表列序 → 其余）。 */
  rows: [string, string][]
  /** 上一次的校核结论（没有就是「没校核过」，不画范围/判定两列）。 */
  check?: KbCheckRecord
  /** 要不要画「范围 / 判定」两列。 */
  columns: boolean
  /** 多个零件并排时的固定宽度模式。 */
  multi: boolean
  /** 目录里的标准件名称，显示在「零件编号」上方一行（空 = 目录里没有这个编号）。 */
  name?: string
}>()

function verdictOf(name: string) {
  return props.check?.参数?.[name]
}

/** 「范围」那一格的悬停说明：校核表里的参数名 + 实际对照，方便和 CATIA 参数名对上。 */
function rangeTitle(name: string): string {
  const verdict = verdictOf(name)
  if (!verdict?.expected) return '校核表里没有这一项'
  const label = verdict.label
  if (!label || label === name) return `校核表参数：${name}`
  return `校核表参数：${label}\n（这里叫 ${name}）`
}
</script>

<template>
  <div class="rows" :class="[{ 'with-range': columns }, { multi }]">
    <!-- 一行 = 参数 / 数值 / 范围 / 是否符合。范围直接写出来（不是只在悬停里），
         悬停提示照旧，方便一眼对照：da  5mm  5~5.75  ✓ -->
    <div class="row">
      <span class="head-cell key">参数</span>
      <span class="head-cell val">数值</span>
      <span v-if="columns" class="head-cell range">范围</span>
      <span v-if="columns" class="head-cell mark">判定</span>
    </div>
    <!-- 标准件名称：紧贴「零件编号」上方一行，超长末尾省略（悬停看全称） -->
    <div v-if="name" class="row">
      <span class="part-name" :class="{ 'with-range': columns }" :title="name">{{ name }}</span>
    </div>
    <div v-for="[param, value] in rows" :key="param" class="row">
      <span class="key">{{ param }}</span>
      <span class="val mono" :title="value">{{ value === '' ? '—' : value }}</span>
      <!-- 悬停显示「校核表里的参数名」，方便和 CATIA 参数名对照 -->
      <span v-if="columns" class="range mono" :title="rangeTitle(param)">
        {{ verdictOf(param)?.expected || '—' }}
      </span>
      <!-- 符合标准打绿勾、不符合打红叉，一眼挑出来 -->
      <el-icon
        v-if="columns && verdictOf(param)?.status === 'ok'"
        class="mark ok"
        :title="`符合：${verdictOf(param)?.expected ?? ''}`"
      >
        <Check />
      </el-icon>
      <el-icon
        v-else-if="columns && verdictOf(param)?.status === 'bad'"
        class="mark bad"
        :title="`不符合：标准 ${verdictOf(param)?.expected ?? ''}，实际 ${value}`"
      >
        <CircleClose />
      </el-icon>
      <span v-else-if="columns" class="mark" />
    </div>
  </div>
</template>

<style scoped>
/* 参数竖排：名字 / 值 / 范围 / 勾叉，逐行对下来最省劲 */
.rows {
  display: grid;
  /* 参数 | 数值 | 范围 | 是否符合 */
  grid-template-columns: max-content minmax(0, 1fr) max-content max-content;
  gap: 1px 12px;
  align-items: baseline;
}

/* 没校核过（没有范围 / 判定列）：一行只有 参数 + 数值 两个格子。
   列数必须跟格子数一致 —— 空出来的那一列会把下一行的「参数」顶到第 3 列，
   表现就是「读取后排版乱掉、一行变好几列」。 */
.rows:not(.with-range) {
  grid-template-columns: max-content minmax(0, 1fr);
}

/* 单个零件：值 / 范围列也按内容宽（1fr 会把它撑开，勾叉跑到角落） */
.rows:not(.multi) {
  grid-template-columns: max-content max-content max-content max-content;
}

.rows:not(.multi):not(.with-range) {
  grid-template-columns: max-content max-content;
}

.rows:not(.multi) .val {
  max-width: 320px;
}

.row {
  display: contents;
}

.row .key {
  font-size: 11px;
  color: var(--hint-text);
  white-space: nowrap;
}

.row .val {
  font-size: 12px;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

/* 表头一行：参数 / 数值 / 范围（浅色小字，别抢数据） */
.row .head-cell {
  font-size: 10px;
  color: var(--hint-text);
  letter-spacing: 0.04em;
  padding-bottom: 2px;
  border-bottom: 1px solid var(--border);
  white-space: nowrap;
}

/* 范围：直接写出来，不用悬停（悬停提示保留，鼠标停上去还是能看到原文） */
.row .range {
  font-size: 11px;
  color: var(--accent-deep, var(--accent));
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 220px;
}

/* 标准件名称：占满整行；超长末尾省略（多零件时块只有 230px 宽，长名字很常见） */
.row .part-name {
  grid-column: 1 / -1;
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
  margin-bottom: 2px;
}

.mark {
  flex: none;
  width: 12px;
  height: 12px;
  font-size: 12px;
}

.mark.ok {
  color: #2f9e6f;
}

.mark.bad {
  color: var(--danger, #d93b30);
}
</style>
