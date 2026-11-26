<!--
  分组树的一个节点：标题行 + 自己的条目 + 递归子组。

  条目行只给外壳（`.entry[data-id]`、拖拽落点 class、缩进），内容由调用方用
  `#row` 插槽画 —— 数据页的条目是「标题 + 时间」两行，模板清单是「名字 + 块数」
  一行，两者只有外层一样。

  为什么必须递归：嵌套之后折叠父组要连带子组一起消失。写成「拍平 + 算缩进」的话，
  折叠得手动过滤一片条目，漏一个就会在收起的组里冒出条目。

  **缩进由 `.g-children` 容器承担**（每层 `margin-left: 10px` + 一条竖向引导线），
  行自己只用固定内边距。以前是「行上写 `padding-left: 6 + (depth-1)*12`」，层级只能
  靠空白猜：侧栏只有 215px，五层缩进吃掉 48px，再加上 hover 时冒出来的三个按钮，
  名字直接被挤没了（`.group-name` 没有 `min-width: 0`，flex 项不肯缩到内容以下，
  长名字连省略号都出不来，被 `.list` 的 `overflow: auto` 硬切掉）。
  改成容器缩进后：引导线一眼看出层级、每层只要 10px、行宽不再被 depth 侵蚀。

  只管画和 emits：增删改、归属、拖拽判定都在视图 / `useEntryGroups` 里。
-->
<script setup lang="ts">
import type { GroupTreeNode } from '../../ui/groupTree'
import { MAX_DEPTH } from '../../ui/groupTree'

defineOptions({ name: 'GroupTreeNode' })

interface RowState {
  activeId: string
  multiMode: boolean
  selected: Set<string>
  collapsed: Record<string, boolean>
  dragId: string
  dragOverId: string
  dragAfter: boolean
  dragOverGroup: string | null
  /** 搜索中：忽略折叠状态强制展开，否则命中的条目藏在收起的组里等于没搜到。 */
  forceOpen?: boolean
}

defineSlots<{ row: (props: { item: any }) => unknown }>()

const props = withDefaults(
  defineProps<{
    node: GroupTreeNode<any>
    state: RowState
    /** 允许建子组（条目和模板都开了）。 */
    nested?: boolean
    /** 行主键：条目用 id，模板用 name（模板摘要里没有 id）。 */
    idOf?: (item: any) => string
  }>(),
  {
    nested: true,
    idOf: (item: any) => String(item?.id ?? item?.name ?? '')
  }
)

const emit = defineEmits<{
  (e: 'toggle-collapse', id: string): void
  (e: 'rename-group', id: string): void
  (e: 'remove-group', id: string): void
  (e: 'add-subgroup', id: string): void
  (e: 'row-click', item: any, event: MouseEvent): void
  (e: 'row-context', item: any, event: MouseEvent): void
  (e: 'row-pointerdown', item: any, event: PointerEvent): void
}>()

function folded(): boolean {
  if (props.state.forceOpen) return false
  return props.state.collapsed[props.node.id] === true
}

function canAddChild(): boolean {
  return props.nested && props.node.id !== '' && props.node.depth < MAX_DEPTH
}

/** 组名悬停提示：名字本身全树唯一，够用来认人（路径太长反而看不完）。 */
function nameTip(): string {
  if (!props.node.id) return '未分组'
  return `${props.node.name}（${props.node.total} 条）`
}
</script>

<template>
  <div class="g-node">
    <div
      v-if="node.id || node.entries.length > 0"
      class="group-head"
      :class="{
        none: !node.id,
        root: node.depth === 1 && node.id !== '',
        'drop-target': state.dragOverGroup === node.id
      }"
      :data-group="node.id"
      :data-depth="node.depth"
    >
      <span
        class="caret"
        :class="{ open: !folded() }"
        @click.stop="emit('toggle-collapse', node.id)"
      />
      <span class="group-name" :title="nameTip()">{{ node.name || '未分组' }}</span>
      <span class="count" :title="`本组（含子组）${node.total} 条`">{{ node.total }}</span>
      <span class="fill" />

      <!-- 操作按钮浮在右侧，不参与排版 —— 否则一 hover 就把组名挤没 -->
      <div v-if="node.id" class="head-actions">
        <button
          v-if="canAddChild()"
          class="ghost"
          title="在这个组下面新建子组"
          @click.stop="emit('add-subgroup', node.id)"
        >
          ＋
        </button>
        <button class="ghost" title="重命名组" @click.stop="emit('rename-group', node.id)">
          改名
        </button>
        <button
          class="ghost danger"
          title="删除组（子组上提一层，条目回到上一层）"
          @click.stop="emit('remove-group', node.id)"
        >
          删除
        </button>
      </div>
    </div>

    <template v-if="!folded()">
      <div
        v-for="item in node.entries"
        :key="idOf(item)"
        class="entry"
        :class="{
          grouped: node.id !== '',
          active: idOf(item) === state.activeId,
          selected: state.selected.has(idOf(item)),
          dragging: state.dragId === idOf(item),
          'drop-before': state.dragOverId === idOf(item) && state.dragAfter === false,
          'drop-after': state.dragOverId === idOf(item) && state.dragAfter === true
        }"
        :data-id="idOf(item)"
        draggable="false"
        @pointerdown="emit('row-pointerdown', item, $event)"
        @click="emit('row-click', item, $event)"
        @contextmenu.prevent="emit('row-context', item, $event)"
      >
        <slot name="row" :item="item" />
      </div>

      <div v-if="node.children.length > 0" class="g-children" :data-depth="node.depth">
        <GroupTreeNode
          v-for="child in node.children"
          :key="child.id"
          :node="child"
          :state="state"
          :nested="nested"
          :id-of="idOf"
          @toggle-collapse="emit('toggle-collapse', $event)"
          @rename-group="emit('rename-group', $event)"
          @remove-group="emit('remove-group', $event)"
          @add-subgroup="emit('add-subgroup', $event)"
          @row-click="(item, event) => emit('row-click', item, event)"
          @row-context="(item, event) => emit('row-context', item, event)"
          @row-pointerdown="(item, event) => emit('row-pointerdown', item, event)"
        >
          <template #row="{ item }">
            <slot name="row" :item="item" />
          </template>
        </GroupTreeNode>
      </div>
    </template>
  </div>
</template>

<style scoped>
.fill {
  flex: 1;
}

/* 每层缩进 + 一条竖向引导线：层级靠线看，不靠空白猜 */
.g-children {
  margin-left: 10px;
  border-left: 1px solid var(--border);
}

/* 条目行只提供外壳：缩进、选中竖条、拖拽指示线；内容由插槽决定。
   左内边距 26 = 组名的起点（组头 6 + caret 12 + gap 6 = 24）再右 2px：
   条目文字从组名下面开始，才看得出「这条属于上面那个组」。
   以前写 12，比组名还靠左，条目像挂在组的上一级。 */
.entry {
  width: 100%;
  box-sizing: border-box;
  padding: 6px 8px 6px 26px;
  min-width: 0;
  border-left: 2px solid transparent;
  transition: background-color 0.1s linear;
}

.entry:hover {
  background: color-mix(in srgb, var(--accent) 5%, transparent);
}

.entry.active {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  border-left-color: var(--accent);
}

.entry.selected {
  background: color-mix(in srgb, var(--accent) 10%, transparent);
}

.entry.dragging {
  opacity: 0.45;
}

.entry.drop-before {
  box-shadow: inset 0 2px 0 0 var(--accent);
}

.entry.drop-after {
  box-shadow: inset 0 -2px 0 0 var(--accent);
}

/* 组标题：文件树的目录行 —— 平铺、无圆角、左侧竖条标记；操作 hover 才出现 */
.group-head {
  position: relative;
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  padding: 5px 8px 5px 6px;
  min-width: 0;
  border: none;
  border-radius: 0;
  border-top: 1px solid transparent;
  border-bottom: none;
  border-left: 2px solid transparent;
  background: transparent;
  cursor: default;
  user-select: none;
  font-size: 12px;
  color: var(--muted);
  transition: background-color 0.1s linear, border-color 0.1s linear;
}

/* 只有根组之间画分隔线：深层的分隔交给引导线，不然一路横线像表格 */
.group-head.root {
  margin-top: 2px;
  border-top-color: var(--border);
}

.group-head:hover {
  background: color-mix(in srgb, var(--accent) 6%, transparent);
  border-left-color: var(--accent);
}

.group-head.none {
  border-top: 1px dashed var(--border);
  color: var(--hint-text);
}

.group-head.none .group-name {
  color: var(--hint-text);
  font-weight: 500;
}

.group-head.drop-target {
  background: var(--accent-soft);
  box-shadow: inset 0 0 0 1px var(--accent);
}

.group-head .caret {
  width: 12px;
  height: 12px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  color: var(--muted);
  transition: transform 0.12s linear;
}

.group-head .caret::before {
  content: '';
  width: 0;
  height: 0;
  border-left: 4px solid currentColor;
  border-top: 3.5px solid transparent;
  border-bottom: 3.5px solid transparent;
}

.group-head .caret.open {
  transform: rotate(90deg);
}

/* min-width: 0 是关键：没有它 flex 项不肯缩到内容以下，长名字会溢出被硬切 */
.group-head .group-name {
  flex: 0 1 auto;
  min-width: 0;
  font-size: 12px;
  font-weight: 500;
  color: var(--text);
  letter-spacing: 0.02em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 根组加粗、深层正常：一眼分出「总成级」和「零件级」 */
.group-head.root .group-name {
  font-weight: 600;
}

.group-head:not(.root) .group-name {
  color: color-mix(in srgb, var(--text) 88%, var(--muted));
}

.group-head .count {
  flex: none;
  font-size: 11px;
  color: var(--hint-text);
  font-variant-numeric: tabular-nums;
}

.group-head .count::before {
  content: '(';
}

.group-head .count::after {
  content: ')';
}

/* 操作区浮在右侧：只在 hover 时出现，且不占行内空间（名字不被挤走） */
.group-head .head-actions {
  position: absolute;
  right: 4px;
  top: 50%;
  transform: translateY(-50%);
  display: flex;
  align-items: center;
  gap: 2px;
  padding-left: 12px;
  border-radius: 3px;
  background: linear-gradient(
    to right,
    transparent 0,
    color-mix(in srgb, var(--accent) 6%, var(--panel)) 10px
  );
  opacity: 0;
  pointer-events: none;
  transition: opacity 0.1s linear;
}

.group-head:hover .head-actions,
.group-head .head-actions:focus-within {
  opacity: 1;
  pointer-events: auto;
}

.group-head .ghost {
  flex: none;
  border: none;
  background: transparent;
  padding: 0 3px;
  font-size: 11px;
  line-height: 16px;
  color: var(--muted);
  cursor: pointer;
  transition: color 0.1s linear;
}

.group-head .ghost:hover {
  color: var(--accent);
}

.group-head .ghost.danger:hover {
  color: var(--danger, #d93b30);
}
</style>
