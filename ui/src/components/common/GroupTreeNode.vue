<!--
  分组树的一个节点：标题行 + 自己的条目 + 递归子组。

  条目行只给外壳（`.entry[data-id]`、拖拽落点 class、缩进），内容由调用方用
  `#row` 插槽画 —— 数据页的条目是「标题 + 时间」两行，模板清单是「名字 + 块数」
  一行，两者只有外层一样。

  为什么必须递归：嵌套之后折叠父组要连带子组一起消失。写成「拍平 + 算缩进」的话，
  折叠得手动过滤一片条目，漏一个就会在收起的组里冒出条目。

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
  return props.state.collapsed[props.node.id] === true
}

function canAddChild(): boolean {
  return props.nested && props.node.id !== '' && props.node.depth < MAX_DEPTH
}
</script>

<template>
  <div class="g-node">
    <div
      v-if="node.id || node.entries.length > 0"
      class="group-head"
      :class="{ none: !node.id, 'drop-target': state.dragOverGroup === node.id }"
      :data-group="node.id"
      :style="{ paddingLeft: `${6 + (node.depth - 1) * 12}px` }"
    >
      <span
        class="caret"
        :class="{ open: !folded() }"
        @click.stop="emit('toggle-collapse', node.id)"
      />
      <span class="group-name">{{ node.name || '未分组' }}</span>
      <span class="count">{{ node.total }}</span>
      <span class="fill" />
      <template v-if="node.id">
        <button
          v-if="canAddChild()"
          class="ghost"
          title="在这个组下面新建子组"
          @click.stop="emit('add-subgroup', node.id)"
        >
          ＋
        </button>
        <button class="ghost" title="重命名组" @click.stop="emit('rename-group', node.id)">
          重命名
        </button>
        <button
          class="ghost danger"
          title="删除组（子组上提一层，条目回到上一层）"
          @click.stop="emit('remove-group', node.id)"
        >
          删除
        </button>
      </template>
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
        :style="{ paddingLeft: `${12 + (node.depth - 1) * 12}px` }"
        draggable="false"
        @pointerdown="emit('row-pointerdown', item, $event)"
        @click="emit('row-click', item, $event)"
        @contextmenu.prevent="emit('row-context', item, $event)"
      >
        <slot name="row" :item="item" />
      </div>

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
    </template>
  </div>
</template>

<style scoped>
.fill {
  flex: 1;
}

/* 条目行只提供外壳：缩进、选中竖条、拖拽指示线；内容由插槽决定 */
.entry {
  width: 100%;
  padding: 6px 10px;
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
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  padding: 5px 8px 5px 6px;
  border: none;
  border-radius: 0;
  border-top: 1px solid var(--border);
  border-left: 2px solid transparent;
  background: transparent;
  cursor: default;
  user-select: none;
  font-size: 12px;
  color: var(--muted);
  transition: background-color 0.1s linear, border-color 0.1s linear;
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

.group-head .group-name {
  font-size: 12px;
  font-weight: 500;
  color: var(--text);
  letter-spacing: 0.02em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.group-head .count {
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

.group-head .ghost {
  flex: none;
  border: none;
  background: transparent;
  padding: 0 4px;
  font-size: 11px;
  color: var(--muted);
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.1s linear, color 0.1s linear;
}

.group-head:hover .ghost {
  opacity: 1;
}

.group-head .ghost:hover {
  color: var(--accent);
}

.group-head .ghost.danger:hover {
  color: var(--danger, #d93b30);
}
</style>
