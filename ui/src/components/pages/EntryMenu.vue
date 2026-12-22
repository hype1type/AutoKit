<script setup lang="ts">
/**
 * 条目行的右键菜单。
 *
 * 结构：头部（条目名 + 多选计数）+ 分区 + 子菜单（复制 / 归入分组）+ 快捷键提示。
 * 只负责把动作翻译成共用 `ContextMenu` 的菜单项，点下去要干什么全部 emit 回
 * `PageView`（查看 / 编辑 / 复制 / 导出 / 删除都要动草稿和落盘，这里拿不到）。
 */
import { computed } from 'vue'
import {
  Clock,
  CopyDocument,
  Delete,
  Download,
  EditPen,
  FolderOpened,
  Plus,
  View
} from '@element-plus/icons-vue'

import type { Entry } from '../../api/pages'
import type { GroupTreeNode } from '../../ui/groupTree'
import type { ContextMenuHeader, ContextMenuRow } from '../../ui/contextMenu'
import ContextMenu from '../common/ContextMenu.vue'

const props = defineProps<{
  /** 菜单开着的位置；`null` 表示没开。 */
  menu: { entry: Entry; x: number; y: number } | null
  /** 分组树（未分组那项不要，组菜单里单独处理）。 */
  groups: GroupTreeNode<Entry>[]
  /** 右键这条现在在哪个组（id，空串 = 未分组）。 */
  currentGroup: string
  /** 多选时的条数；0/1 表示单条。 */
  selectedCount: number
}>()

const emit = defineEmits<{
  (e: 'act', kind: string): void
  (e: 'close'): void
}>()

/** 组树拍平成子菜单项。空组也列 —— 归组本来就可以先归再填。 */
const groupItems = computed<ContextMenuRow[]>(() => {
  const out: ContextMenuRow[] = []
  const walk = (nodes: GroupTreeNode<Entry>[]) => {
    for (const node of nodes) {
      if (node.id === '') continue
      out.push({
        kind: `group:${node.id}`,
        label: node.name,
        checked: node.id === props.currentGroup,
        disabled: node.id === props.currentGroup
      })
      walk(node.children)
    }
  }
  walk(props.groups)
  return out
})

const items = computed<ContextMenuRow[]>(() => {
  const multi = props.selectedCount > 1
  const groupChildren: ContextMenuRow[] = [...groupItems.value]
  if (props.currentGroup) groupChildren.push({ kind: 'group:', label: '移出分组' })
  if (groupItems.value.length > 0) groupChildren.push({ separator: true })
  groupChildren.push({ kind: 'new-group', label: '新建组…', icon: Plus })

  return [
    { kind: 'view', label: '查看', icon: View, hint: 'Enter' },
    { kind: 'edit', label: '编辑', icon: EditPen, hint: 'F2' },
    { separator: true },
    {
      kind: 'copy',
      label: '复制',
      icon: CopyDocument,
      children: [
        { kind: 'copy-title', label: '复制标题' },
        { kind: 'copy-json', label: '复制为 JSON' },
        { kind: 'duplicate', label: '创建副本' }
      ]
    },
    { kind: 'group', label: '归入分组', icon: FolderOpened, children: groupChildren },
    { kind: 'export', label: '导出这一条…', icon: Download },
    { kind: 'history', label: '历史记录…', icon: Clock },
    { separator: true },
    {
      kind: 'delete',
      label: multi ? `删除所选的 ${props.selectedCount} 条` : '删除…',
      icon: Delete,
      danger: true
    }
  ]
})

const header = computed<ContextMenuHeader | null>(() => {
  if (!props.menu) return null
  const badge = props.selectedCount > 1 ? `已选 ${props.selectedCount} 条` : undefined
  return {
    title: props.menu.entry.标题 || '（无标题）',
    ...(badge ? { badge } : {})
  }
})
</script>

<template>
  <ContextMenu
    :open="Boolean(menu)"
    :x="menu?.x ?? 0"
    :y="menu?.y ?? 0"
    :items="items"
    :header="header"
    :width="250"
    :sub-width="196"
    @pick="emit('act', $event)"
    @close="emit('close')"
  />
</template>