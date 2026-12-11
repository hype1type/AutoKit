<!--
  接插件结果表：一条型号一行。

  原来是「一条一张卡 + 一排三行色块」，8 条要滚 2.6 屏、一屏只看得到 2 条（实测 658×617）。
  现在一行 32px：型号 / 类型 / 一句话结论 / 段命中 n/n，全部分段收进展开区 ——
  核对时点开，平时不占高度。为什么不是固定列的表：端子和护套的段完全不一样长
  （11 段 vs 7 段，字段名也不同），排成列必然是空的比有的多。

  这一层只画 + emit，不改数据（取值与判定在 `ui/connectorTable.ts`，那边有单测）。
-->
<script setup lang="ts">
import { ref } from 'vue'

import { CONNECTOR_COLUMNS, type ConnectorRow } from '../../ui/connectorTable'

const props = defineProps<{
  rows: ConnectorRow[]
  /** 解析过一批没有：决定空状态说「没有结果」还是「筛选下没有」。 */
  hasBatch: boolean
}>()

const open = ref(new Set<string>())

function isOpen(row: ConnectorRow): boolean {
  return open.value.has(row.key)
}

function toggle(row: ConnectorRow) {
  // Set 是响应式的（Vue 3 对 Set/Map 做了代理），但换一个实例更省心
  const next = new Set(open.value)
  if (next.has(row.key)) next.delete(row.key)
  else next.add(row.key)
  open.value = next
}

/** 段命中那一格的悬停说明：数字背后是后端的置信度，别让人猜 11/11 是什么意思。 */
function segTitle(row: ConnectorRow): string {
  const missing = row.totalCount - row.okCount
  const base = missing === 0 ? '每一段都在规则表里' : `${missing} 段没对上`
  return `${base} · 置信度 ${row.confidence}%`
}

defineExpose({ isOpen })
</script>

<template>
  <div v-if="rows.length === 0" class="empty">
    <el-empty
      :description="hasBatch ? '当前筛选下没有型号' : '把型号粘到左边，点「解析」（Ctrl+Enter）'"
      :image-size="70"
    />
  </div>

  <div v-else class="table-wrap">
    <div class="thead">
      <span v-for="(column, at) in CONNECTOR_COLUMNS" :key="column" :class="{ grow: at === 3, right: at === 4 }">
        {{ column }}
      </span>
      <span />
    </div>

    <div class="tbody">
      <template v-for="row in rows" :key="row.key">
        <div
          class="crow"
          :class="{ bad: row.bad, open: isOpen(row) }"
          :title="row.bad ? '点开看是哪一段没对上' : '点开看每一段的含义'"
          @click="toggle(row)"
        >
          <span class="idx">{{ String(row.index + 1).padStart(2, '0') }}</span>
          <span class="model" :title="row.model">{{ row.model }}</span>
          <span class="kind" :class="row.kindClass">{{ row.kindText }}</span>
          <span class="concl" :class="{ bad: row.bad }">{{ row.conclusion }}</span>
          <span class="seg" :class="{ no: row.okCount < row.totalCount, low: row.lowConfidence }" :title="segTitle(row)">
            {{ row.okCount }}/{{ row.totalCount }}
          </span>
          <span class="chev" :class="{ open: isOpen(row) }" :aria-expanded="isOpen(row)">▸</span>
        </div>

        <!-- 展开：分段铺成一行内联碎片（字段 值 · 含义），没对上的标红。
             备注与去重键也放这儿 —— 它们是「这一条为什么这么判」「和哪条重复」，
             常驻在每行上只会把行高撑起来。 -->
        <div v-if="isOpen(row)" class="detail">
          <div class="pills">
            <span v-for="(segment, at) in row.segments" :key="at" class="pill" :class="{ bad: !segment.ok }">
              <b>{{ segment.text || '—' }}</b>
              <i>{{ segment.field }}</i>
              <em v-if="segment.meaning">· {{ segment.meaning }}</em>
            </span>
          </div>
          <ul v-if="row.notes.length" class="notes">
            <li v-for="(note, at) in row.notes" :key="at">{{ note }}</li>
          </ul>
          <p v-if="row.specKey" class="spec">
            去重键 <span class="mono">{{ row.specKey }}</span>
            <span class="tip">（材质 / 包装 / 镀层 / 标记不同的算同一规格）</span>
          </p>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.empty {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
}

.table-wrap {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

/* 表头与行共用一套列宽，两处必须一起改。
   结果区默认只有 658px：型号 150（最长 `DJ621-E6.3B/BS2-H` 实测 123px）、
   类型 46（「待确认」3 字）、段 46（`11/11` 实测 28px），结论吃剩下的。 */
.thead,
.crow {
  display: grid;
  grid-template-columns: 20px 150px 46px minmax(0, 1fr) 46px 16px;
  column-gap: 8px;
  align-items: center;
  padding: 0 10px;
}

.thead {
  position: sticky;
  top: 0;
  z-index: 2;
  height: 24px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: 11px;
  color: var(--muted);
}

.thead > span {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

/* 段命中的数字是右对齐的，表头跟着右对齐才对得上 */
.thead > span.right {
  text-align: right;
}

.crow {
  height: 32px;
  border-bottom: 1px solid var(--border);
  font-size: 12px;
  cursor: pointer;
  position: relative;
}

.crow:hover {
  background: var(--row-hover);
}

.crow.open {
  background: var(--accent-soft);
}

/* grid 子项默认 min-width:auto，长型号会把整行撑开、省略号也就截不住 */
.crow > * {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

/* 认不出的：左边一道 3px 橙条 + 型号染红。没有底色 —— 底色会和「展开」的选中色打架 */
.crow.bad::before {
  content: '';
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 3px;
  background: var(--card-warn);
}

.idx {
  font-size: 11px;
  color: var(--hint-text);
  font-variant-numeric: tabular-nums;
}

.model {
  font-family: var(--font-mono);
  font-weight: 700;
  font-size: 12px;
  color: var(--accent-deep);
}

.crow.bad .model {
  color: var(--card-error);
}

.kind {
  font-size: 11px;
}

.kind.term {
  color: var(--card-marked);
}

.kind.housing {
  color: var(--accent-deep);
}

.kind.unknown {
  color: var(--card-title-warn, var(--card-warn));
}

.concl {
  color: var(--text);
}

.concl.bad {
  color: var(--card-error);
}

/* 段命中：`11/11` 是能核对的数字，比「90%」有用。
   有段没对上 → 红；置信度低于 60 → 加一层淡红底，提醒别自动归类。 */
.seg {
  font-family: var(--font-mono);
  font-size: 11px;
  color: var(--muted);
  text-align: right;
}

.seg.no {
  color: var(--card-error);
}

.seg.low {
  background: var(--card-bg-error);
  border-radius: 3px;
  text-align: center;
}

.chev {
  font-size: 10px;
  color: var(--hint-text);
  text-align: center;
  transition: transform 0.12s ease;
}

.chev.open {
  transform: rotate(90deg);
}

.detail {
  padding: 8px 12px 10px 34px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

/* 一行内联碎片，随宽度自然换行：比分三行的色块省一半高度，
   而且「字段 值」连在一起读更像一句话，不用去数位置。 */
.pills {
  display: flex;
  flex-wrap: wrap;
  gap: 5px 6px;
}

.pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  height: 22px;
  padding: 0 7px;
  border-radius: 4px;
  background: var(--accent-soft);
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
}

.pill b {
  font-family: var(--font-mono);
  font-size: 12px;
  font-weight: 700;
  color: var(--accent-deep);
}

.pill i {
  font-style: normal;
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--muted);
}

.pill em {
  font-style: normal;
  color: var(--text);
}

.pill.bad {
  background: var(--card-bg-error);
  border: 1px solid var(--card-error);
  color: var(--card-error);
}

.pill.bad b,
.pill.bad i,
.pill.bad em {
  color: var(--card-error);
}

.notes {
  margin: 7px 0 0;
  padding-left: 15px;
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--muted);
}

.notes li {
  margin: 1px 0;
}

.spec {
  margin: 6px 0 0;
  font-size: 11px;
  color: var(--hint-text);
}

.spec .mono {
  color: var(--muted);
}
</style>
