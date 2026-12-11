<!--
  解析结果表：一条记录一行。

  没有卡片视图了（用户拍的板）——卡片一张 307px 只装得下一条，核对 8 条要滚三次。
  这里一行 30px，一屏 22 行，异常挂文字标签（不只是底色），录入状态收成行首那个圆圈。

  这一层只画 + emit，不改数据：
  - 点行（任意位置）→ `mark`，标记已录入 / 取消（与旧卡片的行为一致，手快）
  - 点行首圆圈 → 同样 `mark`（圆圈只是个更明确的靶子，行为相同）
  - 点行尾箭头 → 展开全部字段（**不改标记**，所以 `@click.stop`）
  - 右键 → `catalog`，按品种代号跳标准件目录
  展开状态留在本组件里：它是纯视图状态，视图重建就没了正合适（与筛选无关）。
-->
<script setup lang="ts">
import { ref } from 'vue'

import { EMPTY_CELL, TABLE_COLUMNS, type TableRow } from '../../ui/parserTable'

defineProps<{
  rows: TableRow[]
  /** 键盘 ↑↓ 停在那一行（`record.index`）。 */
  focusedIndex: number
  /** 解析过一批没有：决定空状态说「没有结果」还是「还没解析」。 */
  hasBatch: boolean
}>()

const emit = defineEmits<{
  (event: 'mark', row: TableRow): void
  (event: 'catalog', row: TableRow): void
}>()

const open = ref(new Set<string>())

function isOpen(row: TableRow): boolean {
  return open.value.has(row.key)
}

function toggle(row: TableRow) {
  // Set 是响应式的（Vue 3 对 Set/Map 做了代理），但换一个实例更省心
  const next = new Set(open.value)
  if (next.has(row.key)) next.delete(row.key)
  else next.add(row.key)
  open.value = next
}

/** 名称列的悬停全文：名称 + 备注，比只显示名称有用。 */
function nameTitle(row: TableRow): string {
  return row.remark ? `${row.name} · ${row.remark}` : row.name
}

function markHint(row: TableRow): string {
  if (row.mark === 'on') return '点一下取消「已录入」；右键去标准件目录（按品种代号跳）'
  return '点一下标记为「已录入」；右键去标准件目录（按品种代号跳）'
}

defineExpose({ isOpen })
</script>

<template>
  <div v-if="rows.length === 0" class="empty">
    <el-empty
      :description="hasBatch ? '当前筛选下没有记录' : '把编号粘到左边，点「解析」（Ctrl+Enter）'"
      :image-size="70"
    />
  </div>

  <div v-else class="table-wrap">
    <div class="thead">
      <span />
      <span v-for="column in TABLE_COLUMNS" :key="column">{{ column }}</span>
      <span />
    </div>

    <div class="tbody">
      <template v-for="(row, i) in rows" :key="row.key">
        <div
          class="trow"
          :class="[row.rowClass, { marked: row.mark !== '', focus: i === focusedIndex, even: i % 2 === 1 }]"
          :data-index="i"
          :title="markHint(row)"
          @click="emit('mark', row)"
          @contextmenu.prevent.stop="emit('catalog', row)"
        >
          <span class="dot-cell"><span class="dot" :class="row.mark" /></span>
          <span class="idx">{{ String(row.index).padStart(2, '0') }}</span>
          <span class="code" :class="row.codeClass" :title="row.code">{{ row.code }}</span>
          <span class="nm" :title="nameTitle(row)">
            <span :class="{ err: row.isError }">{{ row.name }}</span>
            <span v-if="row.remark" class="rm">{{ row.remark }}</span>
          </span>
          <span class="num" :class="{ dim: row.spec === EMPTY_CELL }">{{ row.spec }}</span>
          <span class="num" :class="{ dim: row.material === EMPTY_CELL }">{{ row.material }}</span>
          <span class="num" :class="{ dim: row.surface === EMPTY_CELL }">{{ row.surface }}</span>
          <span class="std" :title="row.standard">{{ row.standard }}</span>
          <span class="state">
            <span v-if="row.tag" class="tag" :class="row.tag.cls">{{ row.tag.text }}</span>
          </span>
          <button
            type="button"
            class="chev"
            :class="{ open: isOpen(row) }"
            :aria-expanded="isOpen(row)"
            :title="isOpen(row) ? '收起全部字段' : '展开全部字段'"
            @click.stop="toggle(row)"
          >
            ▸
          </button>
        </div>

        <!-- 展开：后端给的全部「字段：值」原样铺三层。表格列里看不到的（备注、是否重复、
             目录备注、规格核对）都在这里，所以不必为了看得全再切回卡片。 -->
        <div v-if="isOpen(row)" class="detail">
          <div v-for="[label, value] in row.detail" :key="label" class="kv">
            <span class="k" :title="label">{{ label }}</span>
            <span class="v selectable" :title="value">{{ value }}</span>
          </div>
          <p v-if="row.detail.length === 0" class="kv-empty">这条记录没有更多字段</p>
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

/* 表头与行共用一套列宽：改一处必须改另一处，所以两处都挂在同一个选择器上 */
.thead,
.trow {
  display: grid;
  grid-template-columns: 30px 34px 118px minmax(170px, 1fr) 56px 46px 46px 116px 86px 24px;
  align-items: center;
  min-width: 720px;
  padding: 0 10px;
}

.thead {
  position: sticky;
  top: 0;
  z-index: 2;
  height: 28px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: 11px;
  color: var(--muted);
}

.thead > span {
  padding-right: 6px;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.trow {
  height: 30px;
  border-bottom: 1px solid var(--border);
  font-size: 12px;
  cursor: pointer;
  position: relative;
}

/* 斑马纹用显式 class 传，不用 :nth-child —— 展开行会插在行与行之间，
   nth-child 数的是「节点」，一展开整列就错一格 */
.trow.even {
  background: var(--row-hover);
}

.trow:hover {
  background: var(--accent-soft);
}

/* grid 子项默认 min-width:auto，长文本会把整行撑开，省略号也就截不住了 */
.trow > * {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  display: flex;
  align-items: center;
}

.trow.focus {
  outline: 1px solid var(--card-focus, var(--accent));
  outline-offset: -1px;
}

/* 异常行：底色 + 左边 3px 色条。底色很淡，认异常要靠状态列的标签。 */
.trow.is-dup {
  background: var(--card-bg-duplicate);
}

.trow.is-warn {
  background: var(--card-bg-warn);
}

.trow.is-err {
  background: var(--card-bg-error);
  cursor: default;
}

.trow.is-dup::before,
.trow.is-warn::before,
.trow.is-err::before {
  content: '';
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 3px;
}

.trow.is-dup::before {
  background: var(--card-duplicate);
}

.trow.is-warn::before {
  background: var(--card-warn);
}

.trow.is-err::before {
  background: var(--card-error);
}

/* 已录入 / 历史已录：文字转灰，但别灰到看不清 —— 还是要能读的正文 */
.trow.marked .code,
.trow.marked .nm,
.trow.marked .num,
.trow.marked .std {
  color: var(--muted);
}

.dot-cell {
  display: flex;
  align-items: center;
}

.dot {
  width: 13px;
  height: 13px;
  border-radius: 50%;
  border: 1.5px solid var(--card-border);
  background: var(--panel);
  flex: none;
}

.dot.on {
  border-color: var(--card-marked);
  background: var(--card-marked);
}

.dot.on::after {
  content: '';
  display: block;
  width: 6px;
  height: 3.5px;
  margin: 2.5px 0 0 2.5px;
  border-left: 1.5px solid #fff;
  border-bottom: 1.5px solid #fff;
  transform: rotate(-45deg);
}

.dot.hist {
  border-color: var(--card-history-marked);
  position: relative;
}

.dot.hist::after {
  content: '';
  position: absolute;
  inset: 2px;
  border-radius: 50%;
  background: var(--card-history-marked);
  opacity: 0.45;
}

.idx {
  color: var(--hint-text);
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}

.code {
  font-family: var(--font-mono);
  font-weight: 700;
  font-size: 12px;
  color: var(--accent-deep);
}

.code.dup {
  color: var(--card-title-duplicate, var(--card-duplicate));
}

.code.warn {
  color: var(--card-title-warn, var(--card-warn));
}

.code.bad {
  color: var(--card-error);
}

.nm {
  color: var(--text);
  gap: 7px;
}

.nm .err {
  color: var(--card-error);
}

.nm .rm {
  color: var(--hint-text);
  font-size: 11.5px;
  flex: none;
}

.num {
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--text);
}

.num.dim {
  color: var(--hint-text);
}

.std {
  font-size: 11px;
  color: var(--muted);
}

.state {
  overflow: visible;
}

/* 状态标签：不只是底色 —— 灰度打印、色弱、深色主题下都要认得出这是「重复」 */
.tag {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 17px;
  padding: 0 6px;
  border-radius: 3px;
  font-size: 10.5px;
  line-height: 1;
  white-space: nowrap;
}

.tag::before {
  content: '';
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

.tag.dup {
  background: var(--card-bg-duplicate);
  color: var(--card-duplicate);
}

.tag.warn {
  background: var(--card-bg-warn);
  color: var(--card-warn);
}

.tag.err {
  background: var(--card-bg-error);
  color: var(--card-error);
}

.chev {
  width: 24px;
  height: 24px;
  padding: 0;
  border: none;
  border-radius: 3px;
  background: transparent;
  color: var(--hint-text);
  font-size: 10px;
  cursor: pointer;
  transition: transform 0.12s ease;
}

.chev.open {
  transform: rotate(90deg);
}

.chev:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.detail {
  display: grid;
  /* 按可用宽度分列：宽窗口 2 列、窄窗口 1 列。
     没做 3 列：标签固定 128px，3 列时值只剩 90 来像素，「规格核对」这种说明
     会被截到只剩三个字 —— 展开区的意义就是不截断。 */
  grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
  gap: 2px 26px;
  padding: 8px 12px 10px 74px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
}

.kv {
  display: flex;
  gap: 8px;
  min-width: 0;
  font-size: 11.5px;
  line-height: 1.8;
}

/* 标签不换行：像「机械性能/材料代号」这种 11 个字的标签一换行，
   同一行的值就被顶到第二行，整片看起来像排版坏了 */
.kv .k {
  width: 128px;
  flex: none;
  color: var(--muted);
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.kv .v {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  color: var(--text);
}

.kv-empty {
  grid-column: 1 / -1;
  margin: 0;
  font-size: 11.5px;
  color: var(--hint-text);
}
</style>
