/** 画板右键菜单的纯工具：菜单项形状 + 贴边翻面。 */

export interface BoardMenuItem {
  id: string
  label: string
  shortcut?: string
  disabled?: boolean
  danger?: boolean
  separator?: boolean
}

export function nodeMenuItems(selectedCount: number, allLocked: boolean): BoardMenuItem[] {
  return [
    {
      id: 'toggle-lock',
      label: `${allLocked ? '解锁' : '锁定'}选中${selectedCount > 1 ? ` (${selectedCount})` : ''}`,
      shortcut: 'Ctrl+L'
    },
    { id: 'center', label: '居中显示' },
    { id: 'copy-code', label: '复制编号' },
    { id: 'node-sep', label: '', separator: true },
    { id: 'clear-selection', label: '取消选择', shortcut: 'Esc' }
  ]
}

export function blankMenuItems(showMinimap: boolean): BoardMenuItem[] {
  return [
    { id: 'select-all', label: '全选', shortcut: 'Ctrl+A' },
    { id: 'open-templates', label: '版面模板…' },
    { id: 'blank-sep', label: '', separator: true },
    { id: 'fit', label: '适应窗口', shortcut: '0' },
    { id: 'toggle-minimap', label: showMinimap ? '隐藏小地图' : '显示小地图' },
    { id: 'clear-selection', label: '取消选择', shortcut: 'Esc' }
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