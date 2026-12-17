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
        {{ props.tagConfig.title }}
      </span>
    </div>
    <div v-for="row in props.rows" :key="row.path" class="trow">
      <span class="pcode" :style="{ paddingLeft: `${6 + row.depth * 12}px` }" :title="row.node.零件号">
        <span
          v-if="row.hasChildren"
          class="caret"
          :class="{ open: row.open }"
          role="button"
          tabindex="0"
          @click="emit('toggle', row)"
          @keydown.enter.prevent="emit('toggle', row)"
        >{{ row.open ? '▾' : '▸' }}</span>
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
      <span v-if="props.tagConfig" class="tag-col" :title="props.tagConfig.title">
        <el-select
          v-if="row.node.零件号"
          :model-value="props.tags[row.node.零件号] ?? []"
          multiple
          collapse-tags
          collapse-tags-tooltip
          clearable
          size="small"
          :placeholder="''"
          @update:model-value="(value: unknown) => emit('tag', row.node.零件号, Array.isArray(value) ? value.map(String) : [])"
        >
          <el-option
            v-for="option in props.tagConfig.options"
            :key="option"
            :label="option"
            :value="option"
          />
        </el-select>
        <span v-else class="dash">—</span>
      </span>
    </div>
  </div>
</template>

<style scoped>
.tree {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--line);
  border-radius: 4px;
  overflow: hidden;
  min-width: 0;
}

/* 六列：零件号（带缩进）/ 名称 / 本层 / 累计 / 图纸 / 数模；配了下拉列再多一列 */
.trow {
  display: grid;
  grid-template-columns: minmax(104px, 1.1fr) minmax(116px, 1.6fr) 44px 52px 40px 40px;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  min-height: 24px;
  font-size: 12px;
  border-top: 1px solid var(--line);
}

.tree.has-tag .trow {
  grid-template-columns: minmax(104px, 1.1fr) minmax(116px, 1.6fr) 44px 52px 40px 40px minmax(120px, 150px);
}

.tag-col {
  display: flex;
  align-items: center;
  min-width: 0;
}

.tag-col :deep(.el-select) {
  width: 100%;
}

.tag-col :deep(.el-select__wrapper) {
  min-height: 22px;
  padding: 0 4px;
}

.tag-col :deep(.el-select__tags) {
  flex-wrap: nowrap;
  overflow: hidden;
}

.tag-col .dash {
  color: var(--muted);
  font-size: 10px;
}

.trow:first-child {
  border-top: 0;
  background: var(--panel);
}

.trow:nth-child(even) {
  background: var(--sheet-bg);
}

.head-cell {
  font-size: 11px;
  color: var(--muted);
}

/* 零件号格：缩进 + caret + 可省略的编号 */
.pcode {
  display: flex;
  align-items: center;
  gap: 2px;
  min-width: 0;
}

.pn {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  min-width: 0;
}

.caret {
  flex: none;
  width: 12px;
  text-align: center;
  font-size: 9px;
  color: var(--muted);
  cursor: pointer;
  user-select: none;
}

.caret:hover,
.caret.open {
  color: var(--text);
}

.caret-space {
  flex: none;
  width: 12px;
}

.name-cell {
  display: flex;
  align-items: center;
  gap: 2px;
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
  font-size: 11px;
}

/* 装配标记：小标签，跟在名称后面（不是列，不占宽度） */
.asm {
  flex: none;
  font-size: 9px;
  line-height: 1;
  padding: 2px 4px;
  border-radius: 3px;
  color: var(--muted);
  background: color-mix(in srgb, var(--border) 45%, transparent);
  white-space: nowrap;
}

/* 勾选列：居中，别把行撑高（行高 24px，勾选框 20px） */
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

.mark .dash {
  color: var(--muted);
  font-size: 10px;
}

.qty {
  text-align: right;
  font-weight: 600;
  color: var(--text);
}

/* 累计列再重一点：本层是备料数，累计才是整台要几个 */
.total {
  font-weight: 700;
}
</style>
