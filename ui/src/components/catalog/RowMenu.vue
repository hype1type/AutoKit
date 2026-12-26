<script setup lang="ts">
/**
 * 目录列表的右键菜单。
 *
 * 只有「显示哪几项」和坐标是它自己的事；每一项点下去要干什么全部 emit 回
 * `CatalogView`（它才拿得到选型夹、分组接口和正在看的那一条）。
 * 外观 / 定位 / 遮罩统一走共用 `ContextMenu`。
 */
import { computed } from 'vue'
import {
  Check,
  Close,
  CollectionTag,
  CopyDocument,
  EditPen,
  Files,
  FolderOpened,
  Picture,
  Refresh,
  Share
} from '@element-plus/icons-vue'

import type { CatalogRow } from '../../api/catalog'
import type { RowMenuKind } from '../../ui/catalogPick'
import type { ContextMenuRow } from '../../ui/contextMenu'
import ContextMenu from '../common/ContextMenu.vue'

const props = withDefaults(defineProps<{
  /** 菜单开着的位置；`null` 表示没开。 */
  menu: { row: CatalogRow; x: number; y: number } | null
  /** 右键这一条是否已在选型夹里。 */
  picked: boolean
  pickedCount: number
  /** Android 没有独立大图窗口：传 false 时不显示「看大图」。 */
  showPreview?: boolean
}>(), { showPreview: true })

const emit = defineEmits<{
  (e: 'act', kind: RowMenuKind): void
  (e: 'close'): void
}>()

const items = computed<ContextMenuRow[]>(() => [
  {
    kind: 'pick',
    label: props.picked ? '移出选型夹' : '加入选型夹',
    icon: props.picked ? Close : Check
  },
  { kind: 'copy', label: '复制编号', icon: CopyDocument },
  { separator: true },
  ...(props.showPreview === false
    ? []
    : [{ kind: 'preview', label: '看大图', icon: Picture }]),
  { kind: 'edit', label: '编辑目录条目…', icon: EditPen },
  { separator: true },
  {
    kind: 'merge',
    label: `并成一组${props.pickedCount > 1 ? `（含选型 ${props.pickedCount} 条）` : ''}`,
    icon: FolderOpened
  },
  { kind: 'split', label: '各自拆成单条', icon: Files },
  { kind: 'auto', label: '恢复按页次自动分组', icon: Refresh },
  { separator: true },
  { kind: 'share', label: '组共用…', icon: Share },
  { kind: 'dedupe', label: '组内去重…', icon: CollectionTag }
])

function onPick(kind: string): void {
  emit('act', kind as RowMenuKind)
}
</script>

<template>
  <ContextMenu
    :open="Boolean(menu)"
    :x="menu?.x ?? 0"
    :y="menu?.y ?? 0"
    :items="items"
    :width="230"
    @pick="onPick"
    @close="emit('close')"
  />
</template>