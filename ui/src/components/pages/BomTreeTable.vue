<!--
  BOM 结构树的一张表。

  行已经由父组件摊平（`visibleTree`）—— 这里只负责画和折叠，不碰折叠状态的存储：
  状态在 `BomField` 里（换清单时要整体重置），这里 emit 回去。

  最后两列是**人工核对**的勾选框：系统里有没有上传图纸 / 数模。只在结构页有
  （汇总页一行是多处合并出来的，勾了不知道勾的是哪一处，见 `BomSummaryTable` 的说明）。

  为什么单独一个文件：`BomField` 已经顶到组件行数上限（§1.2），而且「树」和「汇总表」
  是两种完全不同的骨架，混在一个文件里改哪边都要先看另一边。
-->
<script setup lang="ts">
import type { PartAssist } from '../../api/parts'
import {
  instanceTitle,
  rowCode,
  rowName,
  type BomMarkSets,
  type BomTagConfig,
  type MarkKind,
  type TreeRow
} from '../../ui/bom'
import BomTagSelect from './BomTagSelect.vue'
import KbProductButton from './KbProductButton.vue'

const props = defineProps<{
  /** 已按折叠状态摊平的行（收起的节点不在这里） */
  rows: TreeRow[]
  /** 零件号 → 目录信息（换标准件库名、决定挂不挂「产品」按钮） */
  infos: Record<string, PartAssist>
  /** 已勾上的零件号（图纸 / 数模各一组） */
  marks: BomMarkSets
  /** 模板配置的下拉多选列；null = 老模板 / 没配候选值，不显示这一列 */
  tagConfig: BomTagConfig | null
  /** 零件号 → 已选中的候选值 */
  tags: Record<string, string[]>
}>()

const emit = defineEmits<{
  toggle: [row: TreeRow]
  /** 勾 / 取消一格：`code` 是零件号，父组件负责写回块值 */
  mark: [kind: MarkKind, code: string, next: boolean]
  /** 改一行下拉多选：只带候选值，父组件写回块值 */
  tag: [code: string, values: string[]]
}>()

const MARK_TITLE: Record<MarkKind, string> = {
  图纸: '系统里已经有这个件的图纸（2D）就勾上',
  数模: '系统里已经有这个件的数模（3D）就勾上'
}

/** 两列的勾选种类（模板里 v-for 用，顺序就是列顺序）。 */
const MARKS: MarkKind[] = ['图纸', '数模']
</script>

<template>
  <div class="tree" :class="{ 'has-tag': props.tagConfig }">
    <div class="trow head">
      <span class="head-cell pcode">零件号</span>
      <span class="head-cell name">名称</span>
      <span class="head-cell qty" title="一个父件下装几个（装子装配时按这个备料）">本层</span>
      <span class="head-cell qty" title="乘上祖先链的用量：整台总成实际要几个">累计</span>
      <span class="head-cell mark" :title="MARK_TITLE['图纸']">图纸</span>
      <span class="head-cell mark" :title="MARK_TITLE['数模']">数模</span>
      <span v-if="props.tagConfig" class="head-cell tag-col" :title="`模板里配置的下拉列（可多选）`">
        <span class="tag-head-name">{{ props.tagConfig.title }}</span>
        <span class="head-badge">模板配置 · 多选</span>
      </span>
    </div>
    <div
      v-for="row in props.rows"
      :key="row.path"
      class="trow"
      :class="{ 'is-open': row.hasChildren && row.open }"
    >
      <span class="pcode" :style="{ paddingLeft: `${10 + row.depth * 16}px` }" :title="row.node.零件号">
        <button
          v-if="row.hasChildren"
          type="button"
          class="caret"
          :class="{ open: row.open }"
          :aria-expanded="row.open"
          :aria-label="`${row.open ? '收起' : '展开'} ${row.node.零件号 || row.node.名称 || ''}`"
          :title="row.open ? '收起子件' : '展开子件'"
          @click="emit('toggle', row)"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path
              d="m9.5 7 5 5-5 5"
              fill="none"
              stroke="currentColor"
              stroke-width="1.7"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
        </button>
        <span v-else class="caret-space" />
        <span class="pn mono">{{ row.node.零件号 || '—' }}</span>
      </span>
      <span class="name-cell">
        <span class="name" :title="rowName(row.node, props.infos)">{{ rowName(row.node, props.infos) || '—' }}</span>
        <span v-if="row.node.装配" class="asm" title="子装配：下面还有零件，合计零件数时不算它">装配</span>
        <KbProductButton v-if="rowCode(row.node, props.infos)" :code="rowCode(row.node, props.infos)" />
      </span>
      <span class="qty mono" :title="instanceTitle({ 数量: row.node.本层, 实例名: row.node.实例名 })">{{ row.node.本层 }}</span>
      <span class="qty mono total" :title="`整台总成共 ${row.node.累计} 个`">{{ row.node.累计 }}</span>
      <!-- 没有零件号的行没地方挂这个标记（键就是零件号），给一条横杠 -->
      <span v-for="kind in MARKS" :key="kind" class="mark" :title="MARK_TITLE[kind]">
        <el-checkbox
          v-if="row.node.零件号"
          size="small"
          :model-value="props.marks[kind].has(row.node.零件号)"
          @update:model-value="emit('mark', kind, row.node.零件号, Boolean($event))"
        />
        <span v-else class="dash">—</span>
      </span>
      <!-- 模板配置的下拉多选列：只在结构页有；只能选候选值，可清空，默认空 -->
      <span v-if="props.tagConfig" class="tag-col">
        <BomTagSelect
          v-if="row.node.零件号"
          :model-value="props.tags[row.node.零件号] ?? []"
          :options="props.tagConfig.options"
          :label="props.tagConfig.title"
          @update:model-value="(values: string[]) => emit('tag', row.node.零件号, values)"
        />
        <span v-else class="dash">—</span>
      </span>
    </div>
  </div>
</template>

<style scoped>
.tree {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--b-line, var(--border));
  border-radius: var(--radius-panel);
  overflow-x: auto;
  overflow-y: hidden;
  min-width: 0;
  background: var(--panel);
}

/* 六列：零件号（带缩进）/ 名称 / 本层 / 累计 / 图纸 / 数模；配了下拉列再多一列 */
.trow {
  display: grid;
  grid-template-columns: minmax(150px, 1.15fr) minmax(190px, 1.7fr) 48px 52px 44px 44px;
  align-items: center;
  gap: 8px;
  min-width: 670px;
  min-height: 38px;
  padding: 0 10px;
  border-top: 1px solid var(--b-line, var(--border));
  font-size: var(--font-size-sm);
  transition: background var(--transition-fast);
}

.tree.has-tag .trow {
  grid-template-columns: minmax(150px, 1.15fr) minmax(190px, 1.7fr) 48px 52px 44px 44px minmax(214px, 236px);
  min-width: 850px;
}

.trow:first-child {
  border-top: 0;
  background: var(--b-sheet, var(--sheet-bg));
  min-height: 30px;
}

.trow.head .head-cell {
  color: var(--muted);
  font-weight: var(--font-weight-medium);
}

.trow:not(.head):hover {
  background: var(--b-hover, var(--row-hover));
}

.trow:not(.head):nth-child(odd) {
  background: var(--b-sheet, var(--sheet-bg));
}

.trow:not(.head):nth-child(odd):hover {
  background: var(--b-hover, var(--row-hover));
}

.trow.is-open {
  background: color-mix(in srgb, var(--b-chip-bg, var(--row-hover)) 45%, var(--panel));
}

.head-cell {
  font-size: var(--font-size-xs);
  color: var(--muted);
  white-space: nowrap;
}

.head-cell.qty {
  text-align: right;
}

.head-cell.mark {
  text-align: center;
}

.head-cell.tag-col {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}

.tag-head-name {
  overflow: hidden;
  text-overflow: ellipsis;
}

.head-badge {
  display: inline-block;
  flex: none;
  padding: 1px 5px;
  border: 1px solid var(--b-accent-border, color-mix(in srgb, var(--accent) 35%, var(--border)));
  border-radius: var(--radius-micro);
  color: var(--b-accent, var(--accent));
  background: var(--b-accent-soft, var(--accent-soft));
  font-size: var(--font-size-2xs);
  line-height: 1.35;
  font-weight: var(--font-weight-medium);
}

/* 零件号格：缩进 + caret + 可省略的编号 */
.pcode {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

/* 展开箭头：留 18px 点击区，但不画边框 / 底色、用浅灰细线 —— 它只是辅助标记，
   不能抢了零件号的注意力（之前 22px 带边框的按钮太显眼）。 */
.caret {
  flex: none;
  width: 18px;
  height: 18px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: 0;
  border-radius: var(--radius-micro);
  background: transparent;
  color: var(--b-caret, var(--muted));
  opacity: 0.72;
  cursor: pointer;
  transition: background 0.14s ease, color 0.14s ease, opacity 0.14s ease;
}

.caret svg {
  width: 12px;
  height: 12px;
  transition: transform 0.16s ease;
}

.caret.open {
  color: var(--b-caret-open, var(--muted));
  opacity: 0.9;
}

.caret.open svg {
  transform: rotate(90deg);
}

.caret:hover {
  color: var(--text);
  opacity: 1;
  background: color-mix(in srgb, var(--b-chip-bg, var(--row-hover)) 55%, transparent);
}

.caret:active {
  transform: scale(0.94);
}

.caret:focus-visible {
  outline: 1px solid color-mix(in srgb, var(--accent) 32%, transparent);
  outline-offset: 1px;
}

.caret-space {
  flex: none;
  width: 18px;
}

.pn {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-sm);
}

.name-cell {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}

.name-cell .name {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.name-cell :deep(.el-button) {
  padding: 0 4px;
  height: 20px;
  font-size: var(--font-size-xs);
}

/* 装配标记：小标签，跟在名称后面（不是列，不占宽度）；和汇总 / 路径页同一字号 */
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

/* 勾选列：居中，别把行撑高 */
.mark {
  display: flex;
  align-items: center;
  justify-content: center;
  min-width: 0;
}

.mark :deep(.el-checkbox) {
  height: 20px;
  margin-right: 0;
}

.mark :deep(.el-checkbox__inner) {
  width: 17px;
  height: 17px;
  border-radius: var(--radius-micro);
  border-color: var(--b-line-strong, var(--border));
  background: var(--panel);
}

.mark :deep(.el-checkbox__inner::after) {
  /* 保持 Element Plus 的居中锚点与 transform，只放大对勾，避免偏移 */
  left: 50%;
  top: 50%;
  width: 4px;
  height: 8px;
  transform-origin: 50%;
}

.mark :deep(.el-checkbox__input.is-checked .el-checkbox__inner) {
  border-color: var(--b-accent, var(--accent));
  background: var(--b-accent, var(--accent));
}

.mark .dash {
  color: var(--b-faint, var(--muted));
  font-size: var(--font-size-2xs);
}

.qty {
  text-align: right;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}

/* 累计列再重一点：本层是备料数，累计才是整台要几个 */
.total {
  color: var(--text);
  font-weight: var(--font-weight-bold);
}

.tag-col {
  display: flex;
  align-items: center;
  min-width: 0;
}

.tag-col .dash {
  color: var(--b-faint, var(--muted));
  font-size: var(--font-size-2xs);
}
</style>