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
import { computed, ref } from 'vue'

import { EMPTY_CELL, splitCode, TABLE_COLUMNS, type TableRow } from '../../ui/parserTable'

const props = defineProps<{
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

/** 每行的「代号 / 解释」在这里拆一次，模板里用现成的，不在插值里反复调函数。 */
const cells = computed(() =>
  props.rows.map((row) => ({
    row,
    material: splitCode(row.material),
    surface: splitCode(row.surface)
  }))
)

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
      <span class="col-dot" />
      <span v-for="column in TABLE_COLUMNS" :key="column.key" :class="`col-${column.key}`">{{ column.label }}</span>
      <span class="col-chev" />
    </div>

    <div class="tbody">
      <template v-for="({ row, material, surface }, i) in cells" :key="row.key">
        <div
          class="trow"
          :class="[row.rowClass, { marked: row.mark !== '', focus: i === focusedIndex, even: i % 2 === 1 }]"
          :data-index="i"
          :title="markHint(row)"
          @click="emit('mark', row)"
          @contextmenu.prevent.stop="emit('catalog', row)"
        >
          <span class="dot-cell col-dot"><span class="dot" :class="row.mark" /></span>
          <span class="idx col-idx">{{ String(row.index).padStart(2, '0') }}</span>
          <span class="code col-code" :class="row.codeClass" :title="row.code">{{ row.code }}</span>
          <span class="nm col-name" :title="nameTitle(row)">
            <span :class="{ err: row.isError }">{{ row.name }}</span>
            <span v-if="row.remark" class="rm">{{ row.remark }}</span>
          </span>
          <span class="num col-spec" :class="{ dim: row.spec === EMPTY_CELL }" :title="row.spec">{{ row.spec }}</span>
          <!-- 材料 / 表面是「代号 - 中文名」的长串，整串塞不进一行：拆开，
               代号等宽体一定看得见，中文按剩余宽度省略（完整值在悬停与展开区）。 -->
          <span class="num col-material" :class="{ dim: row.material === EMPTY_CELL }" :title="row.material">
            <span class="cd">{{ material.code }}</span>
            <span v-if="material.note" class="cn">{{ material.note }}</span>
          </span>
          <span class="num col-surface" :class="{ dim: row.surface === EMPTY_CELL }" :title="row.surface">
            <span class="cd">{{ surface.code }}</span>
            <span v-if="surface.note" class="cn">{{ surface.note }}</span>
          </span>
          <span class="std col-standard" :title="row.standard">{{ row.standard }}</span>
          <span class="state col-state">
            <span v-if="row.tag" class="tag" :class="row.tag.cls">{{ row.tag.text }}</span>
          </span>
          <button
            type="button"
            class="chev col-chev"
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
  /* 列宽按结果区自身宽度调整，不按窗口 —— 输入栏拖宽拖窄、侧栏收起，结果区都会变,
     但它一变窗口宽度不变，媒体查询就傻了。 */
  container-type: inline-size;
}

/* 表头与行共用一套列宽：改一处必须改另一处，所以两处都挂在同一个选择器上。
   宽度按真实最长文本量出来（Consolas 12px / 雅黑 12px）：
     编号 Q32012T13F61 79px、规格 06655 32px、材料 T32 - 钢 12.9 81px、
     表面最长的 F39 - 镀锌 漂白钝化（三价铬钝化）194px、标准最长 192px。
   于是：编号 88（原来 118，白空 39）、规格 42（原来 56）、状态 50（原来 86）；
   材料/表面改成「代号 + 灰字解释」，代号一定读得到，解释按余量省略。
   间距用 column-gap 统一给 8px —— 原来只在表头给了 padding-right，
   行里没有，截断的解释和状态标签就贴在一起了。 */
.thead,
.trow {
  display: grid;
  grid-template-columns: 20px 20px 88px minmax(130px, 220px) 42px 80px minmax(86px, 1.2fr) 50px 20px;
  column-gap: 8px;
  align-items: center;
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
  border-left: 1.5px solid var(--color-text-on-accent);
  border-bottom: 1.5px solid var(--color-text-on-accent);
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

/* 名称与备注都会截断，但备注该先让位：给它的收缩权重是名称的 3 倍。
   原来备注是 flex:none，名称被挤到硬切（连省略号都没有）—— 名称才是一行里最该读全的。 */
.nm > :first-child {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  flex: 0 1 auto;
}

.nm .err {
  color: var(--card-error);
}

.nm .rm {
  color: var(--hint-text);
  font-size: 11.5px;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  flex: 0 3 auto;
}

.num {
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--text);
  gap: 5px;
}

/* 代号：等宽体、不压缩 —— 这一列窄下来时先牺牲解释，绝不牺牲代号 */
.num .cd {
  flex: none;
}

/* 解释：中文用正文字体（等宽体的中文回退字形很难看），放不下就省略号 */
.num .cn {
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  font-family: var(--font-ui);
  font-size: 11px;
  color: var(--hint-text);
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

/* ── 按结果区宽度分档 ─────────────────────────────────────────────
   默认窗口 1250 − 侧栏 190 − 输入栏 420 = 结果区只有 635px。硬排 9 列只能横向滚动，
   滚出去的那几列等于没有。所以窄的时候整列收掉「采用标准」——它的值在展开区里，
   品种代号本身就带着标准，是全表里最不急着看的那列——把宽度还给名称与材料/表面。

   `.col-standard` 的 display 必须写在 `.trow > *` 之后：那条规则给每个格子写了
   display:flex，同特异性下只能靠源码顺序压住，所以这些全放文件末尾。 */

/* 默认（620–759px，也就是把输入栏拉开时的默认外框）：标准整列收掉 */
.col-standard {
  display: none;
}

/* 620px 以下：连「表面」也收，只留编号/名称/规格/材料/状态 */
@container (max-width: 619px) {
  .thead,
  .trow {
    grid-template-columns: 20px 20px 84px minmax(130px, 200px) 40px 76px 48px 20px;
  }

  .col-surface {
    display: none;
  }
}

/* 760px 以下：备注让位给名称。
   名称 12 个字（实测最长的「塑料用六角法兰面自攻螺钉」144px）就占满这一列了，
   再挂个备注只能两个都截成「六角法兰面… / 粗牙普通…」，那样一行里没有一段是完整的。
   备注在悬停（名称的 title 带「名称 · 备注」）和展开区里都还在。 */
@container (max-width: 759px) {
  .nm .rm {
    display: none;
  }
}

/* 760px 以上：标准回来，但压到 116px（`GB/T 6177.1—2000` 实测 102px）。
   名称列封顶 220 —— 否则窗口一宽，多出来的几十像素全堆在名称后面变成空白，
   而真正会被截的「表面 / 采用标准」一点没多。多出来的宽度该给会截断的那两列。 */
@container (min-width: 760px) {
  .thead,
  .trow {
    grid-template-columns:
      20px 20px 88px minmax(130px, 220px) 42px 80px minmax(92px, 1fr) minmax(116px, 1.2fr) 50px 20px;
  }

  .col-standard {
    display: flex;
  }
}

/* 1040px 以上（输入栏收起时）：标准能拉到 200 左右，最常见那两条 192px 的标准并列也读得全 */
@container (min-width: 1040px) {
  .thead,
  .trow {
    grid-template-columns:
      20px 20px 92px minmax(150px, 260px) 44px 92px minmax(96px, 1fr) minmax(116px, 1.4fr) 54px 20px;
  }
}
</style>
