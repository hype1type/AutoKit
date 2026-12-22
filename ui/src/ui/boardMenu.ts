/** 画板右键菜单的纯工具：按「选中节点 / 空白」生成共用菜单项。 */
import { Aim, Close, CopyDocument, Lock, Unlock } from '@element-plus/icons-vue'

import type { ContextMenuRow } from './contextMenu'

export function nodeMenuItems(selectedCount: number, allLocked: boolean): ContextMenuRow[] {
  return [
    {
      kind: 'toggle-lock',
      label: `${allLocked ? '解锁' : '锁定'}选中${selectedCount > 1 ? ` (${selectedCount})` : ''}`,
      icon: allLocked ? Unlock : Lock,
      hint: 'Ctrl+L'
    },
    { kind: 'center', label: '居中显示', icon: Aim },
    { kind: 'copy-code', label: '复制编号', icon: CopyDocument },
    { separator: true },
    { kind: 'clear-selection', label: '取消选择', icon: Close, hint: 'Esc' }
  ]
}

export function blankMenuItems(showMinimap: boolean): ContextMenuRow[] {
  return [
    { kind: 'select-all', label: '全选', hint: 'Ctrl+A' },
    { kind: 'open-templates', label: '版面模板…' },
    { separator: true },
    { kind: 'fit', label: '适应窗口', hint: '0' },
    { kind: 'toggle-minimap', label: showMinimap ? '隐藏小地图' : '显示小地图' },
    { kind: 'clear-selection', label: '取消选择', hint: 'Esc' }
  ]
}

export function clampMenuPosition(
  x: number,
  y: number,
  menuWidth: number,
  menuHeight: number,
  viewportWidth: number,
  viewportHeight: number,
  gap = 4
): { x: number; y: number } {
  return {
    x: Math.max(gap, Math.min(x, viewportWidth - menuWidth - gap)),
    y: Math.max(gap, Math.min(y, viewportHeight - menuHeight - gap))
  }
}