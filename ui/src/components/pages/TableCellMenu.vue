<script setup lang="ts">
/**
 * 表格单元格 / 表头 的右键菜单（从 `EntryTable.vue` 拆出来）。
 *
 * 只发 `act(kind)`：插入行、删列这些动作要改草稿，只有页面那边拿得到。
 * 菜单用 teleport 挂到 body：表格本身是 `overflow:auto`，挂在里面会被裁掉。
 */
export type CellMenuKind =
  | 'copy'
  | 'paste'
  | 'fill-copy'
  | 'fill-series'
  | 'insert-above'
  | 'insert-below'
  | 'duplicate'
  | 'delete-row'
  | 'insert-left'
  | 'insert-right'
  | 'edit-column'
  | 'delete-column'

const props = defineProps<{
  x: number
  y: number
  /** 右键点的行（-1 = 表格空白处 / 表头）。 */
  rowIndex: number
  /** 右键点的列键（空串 = 没点在列上）。 */
  colKey: string
  editable: boolean
  openColumns: boolean
}>()

const emit = defineEmits<{
  (e: 'act', kind: CellMenuKind): void
  (e: 'close'): void
}>()

function act(kind: CellMenuKind) {
  emit('act', kind)
}
</script>

<template>
  <teleport to="body">
    <div class="ctx-mask" @click="emit('close')" @contextmenu.prevent="emit('close')" />
    <ul class="ctx" :style="{ left: `${props.x}px`, top: `${props.y}px` }">
      <li @click="act('copy')">复制选中区域（Tab 分隔）</li>
      <template v-if="editable">
        <li @click="act('paste')">粘贴（从 Excel 复制一片）</li>
        <li class="sep group">填充</li>
        <li @click="act('fill-copy')">向下填充（复制）</li>
        <li @click="act('fill-series')">向下填充（递增）</li>
        <li class="sep group">行</li>
        <li @click="act('insert-above')">
          {{ rowIndex >= 0 ? '在上面插一行' : '在末尾加一行' }}
        </li>
        <li v-if="rowIndex >= 0" @click="act('insert-below')">在下面插一行</li>
        <li v-if="rowIndex >= 0" @click="act('duplicate')">复制这一行</li>
        <li v-if="rowIndex >= 0" class="danger" @click="act('delete-row')">删除这一行</li>
      </template>
      <template v-else>
        <li class="sep group">行 / 列</li>
        <li class="hint-item">切到「编辑」才能插入 / 删除行列</li>
      </template>
      <template v-if="editable && openColumns">
        <li class="sep group">列</li>
        <li @click="act('insert-left')">{{ colKey ? '左边插一列…' : '在末尾加一列…' }}</li>
        <li v-if="colKey" @click="act('insert-right')">右边插一列…</li>
        <li v-if="colKey" @click="act('edit-column')">设置这一列…</li>
        <li v-if="colKey" class="danger" @click="act('delete-column')">删除这一列…</li>
      </template>
    </ul>
  </teleport>
</template>

<style scoped>
.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}

.ctx {
  position: fixed;
  z-index: 4001;
  margin: 0;
  padding: 4px;
  min-width: 168px;
  list-style: none;
  background: var(--el-bg-color-overlay);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  box-shadow: var(--el-box-shadow);
  font-size: 12.5px;
}

.ctx li {
  padding: 6px 10px;
  border-radius: 3px;
  cursor: pointer;
  color: var(--text);
}

.ctx li:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.ctx li.hint-item {
  font-size: 11px;
  color: var(--hint-text);
  cursor: default;
}

.ctx li.hint-item:hover {
  background: transparent;
}

.ctx li.group {
  padding: 4px 10px 2px;
  font-size: 10px;
  color: var(--hint-text);
  letter-spacing: 0.08em;
  cursor: default;
}

.ctx li.group:hover {
  background: transparent;
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--border);
  cursor: default;
}

.ctx li.danger {
  color: var(--danger);
}

.ctx li.danger:hover {
  background: var(--card-bg-duplicate);
}
</style>
