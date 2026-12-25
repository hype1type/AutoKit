import { computed, ref } from 'vue'
import { ElMessage } from 'element-plus'

import type { BoardNode } from '../ui/schematicBoard'
import type { ContextMenuRow } from '../ui/contextMenu'
import { blankMenuItems, nodeMenuItems } from '../ui/boardMenu'
import { copyText } from '../ui/clipboard'
import type { BoardPoint } from '../ui/schematicBoardLayout'

/**
 * 原理图画板的右键菜单：节点菜单（锁定 / 居中 / 复制编号）与空白菜单。
 * 菜单只负责发动作，具体的版面 / 锁定 / 模板能力从视图传进来。
 */
export function useBoardContextMenu(options: {
  nodeMap: () => Map<string, BoardNode>
  isNetTable: () => boolean
  selectedNodeKeys: () => string[]
  lockedSet: () => Set<string>
  showMinimap: () => boolean
  onSetNodeSelection: (keys: string[], primary?: string) => void
  onToggleLock: (keys: string[]) => void
  onSelectAll: () => void
  onClearSelection: () => void
  nodeCenter: (key: string) => BoardPoint | null
  onCenterPoint: (point: BoardPoint) => void
  onFit: () => void
  onToggleMinimap: () => void
  onOpenTemplates: () => void
}) {
  const contextMenu = ref<{ x: number; y: number; nodeKey: string } | null>(null)

  function openNodeContextMenu(event: MouseEvent, key: string): void {
    if (options.isNetTable()) return
    event.preventDefault()
    event.stopPropagation()
    if (!options.selectedNodeKeys().includes(key)) options.onSetNodeSelection([key], key)
    contextMenu.value = { x: event.clientX, y: event.clientY, nodeKey: key }
  }

  function openBlankContextMenu(event: MouseEvent): void {
    if (options.isNetTable()) return
    event.preventDefault()
    contextMenu.value = { x: event.clientX, y: event.clientY, nodeKey: '' }
  }

  const contextItems = computed<ContextMenuRow[]>(() => {
    const menu = contextMenu.value
    if (!menu) return []
    if (menu.nodeKey) {
      const keys = options.selectedNodeKeys().includes(menu.nodeKey)
        ? options.selectedNodeKeys()
        : [menu.nodeKey]
      const allLocked = keys.length > 0 && keys.every((key) => options.lockedSet().has(key))
      return nodeMenuItems(keys.length, allLocked)
    }
    return blankMenuItems(options.showMinimap())
  })

  function onContextPick(id: string): void {
    const menu = contextMenu.value
    contextMenu.value = null
    if (!menu) return
    if (id === 'toggle-lock') {
      const keys = options.selectedNodeKeys().includes(menu.nodeKey)
        ? options.selectedNodeKeys()
        : [menu.nodeKey]
      options.onToggleLock(keys)
      return
    }
    if (id === 'center' && menu.nodeKey) {
      const center = options.nodeCenter(menu.nodeKey)
      if (center) options.onCenterPoint(center)
      return
    }
    if (id === 'copy-code' && menu.nodeKey) {
      const node = options.nodeMap().get(menu.nodeKey)
      const text = node ? [node.code, node.name].filter(Boolean).join(' ') : menu.nodeKey
      void copyText(text).then((ok) => {
        if (ok) ElMessage.success(`已复制：${text}`)
        else ElMessage.warning('复制失败，请手动复制编号')
      })
      return
    }
    if (id === 'select-all') options.onSelectAll()
    else if (id === 'open-templates') options.onOpenTemplates()
    else if (id === 'fit') options.onFit()
    else if (id === 'toggle-minimap') options.onToggleMinimap()
    else if (id === 'clear-selection') options.onClearSelection()
  }

  return {
    contextMenu,
    contextItems,
    openNodeContextMenu,
    openBlankContextMenu,
    onContextPick
  }
}