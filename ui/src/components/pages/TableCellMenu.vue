<script setup lang="ts">
/**
 * 表格单元格 / 表头 的右键菜单（从 `EntryTable.vue` 拆出来）。
 *
 * 只负责把当前上下文翻译成共用菜单项并发 `act(kind)`：插入行、删列这些动作要改草稿，
 * 只有页面那边拿得到。定位、遮罩、键盘与样式统一由 `ContextMenu` 处理。
 */
import { computed } from 'vue'
import {
  Back,
  Bottom,
  CopyDocument,
  Delete,
  DocumentAdd,
  DocumentCopy,
  Right,
  Setting,
  Top
} from '@element-plus/icons-vue'

import type { ContextMenuRow } from '../../ui/contextMenu'
import ContextMenu from '../common/ContextMenu.vue'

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

const items = computed<ContextMenuRow[]>(() => {
  const rows: ContextMenuRow[] = [
    { kind: 'copy', label: '复制选中区域（Tab 分隔）', icon: CopyDocument }
  ]
  if (props.editable) {
    rows.push(
      { kind: 'paste', label: '粘贴（从 Excel 复制一片）', icon: DocumentAdd },
      { section: '填充' },
      { kind: 'fill-copy', label: '向下填充（复制）', icon: Bottom },
      { kind: 'fill-series', label: '向下填充（递增）', icon: Bottom },
      { section: '行' },
      {
        kind: 'insert-above',
        label: props.rowIndex >= 0 ? '在上面插一行' : '在末尾加一行',
        icon: Top
      }
    )
    if (props.rowIndex >= 0) {
      rows.push(
        { kind: 'insert-below', label: '在下面插一行', icon: Bottom },
        { kind: 'duplicate', label: '复制这一行', icon: DocumentCopy },
        { kind: 'delete-row', label: '删除这一行', icon: Delete, danger: true }
      )
    }
  } else {
    rows.push(
      { section: '行 / 列' },
      { hintText: '切到「编辑」才能插入 / 删除行列' }
    )
  }
  if (props.editable && props.openColumns) {
    rows.push(
      { section: '列' },
      {
        kind: 'insert-left',
        label: props.colKey ? '左边插一列…' : '在末尾加一列…',
        icon: Back
      }
    )
    if (props.colKey) {
      rows.push(
        { kind: 'insert-right', label: '右边插一列…', icon: Right },
        { kind: 'edit-column', label: '设置这一列…', icon: Setting },
        { kind: 'delete-column', label: '删除这一列…', icon: Delete, danger: true }
      )
    }
  }
  return rows
})

function onPick(kind: string): void {
  emit('act', kind as CellMenuKind)
}
</script>

<template>
  <ContextMenu
    :open="true"
    :x="x"
    :y="y"
    :items="items"
    :width="236"
    @pick="onPick"
    @close="emit('close')"
  />
</template>