/**
 * 右键菜单的共用模型与摆位（纯函数）。
 *
 * 菜单是 `position: fixed` 的，不受列表滚动影响，但会**溢出窗口**：点最下面一条
 * 条目时，菜单从上往下排会被窗口底边裁掉一半（用户正好在找的那几项不见了）。
 * 所以按指针位置估一个尺寸，放不下就往反方向翻。
 *
 * 单独提出来是因为这段算法以前有多份（目录页、数据页、画板各一份），
 * 各处口径还不一样：有的只管底边，有的连右边都不管。
 */
import type { Component } from 'vue'

export interface ContextMenuHeader {
  title: string
  badge?: string
}

export interface ContextMenuAction {
  kind: string
  label: string
  icon?: Component
  /** 快捷键或补充提示；中文提示文案也走这里。 */
  hint?: string
  danger?: boolean
  disabled?: boolean
  checked?: boolean
  /** 子菜单项；分隔线、分区标题也允许出现在子菜单里。 */
  children?: ContextMenuRow[]
}

export interface ContextMenuSeparator {
  separator: true
}

export interface ContextMenuSection {
  section: string
}

export interface ContextMenuHint {
  hintText: string
}

export type ContextMenuRow =
  | ContextMenuAction
  | ContextMenuSeparator
  | ContextMenuSection
  | ContextMenuHint

export function isContextMenuAction(row: ContextMenuRow): row is ContextMenuAction {
  return !('separator' in row) && !('section' in row) && !('hintText' in row)
}

export interface MenuSize {
  width: number
  height: number
}

export interface Viewport {
  width: number
  height: number
}

/** 菜单与窗口边缘至少留这么多像素，免得贴着边看不清。 */
const EDGE = 8

/**
 * 算菜单左上角该放在哪儿。
 *
 * 不管右/下哪边放不下，都只往回收刚好够放下的距离 —— 菜单始终贴着鼠标，
 * 不再整块翻到鼠标上方（条目在窗口底部时，那样会看起来跟鼠标完全脱节）。
 * 窗口比菜单还小时贴边，至少保证菜单头能看见。
 */
export function placeMenu(
  pointer: { x: number; y: number },
  size: MenuSize,
  viewport: Viewport
): { x: number; y: number } {
  const maxX = viewport.width - size.width - EDGE
  const maxY = viewport.height - size.height - EDGE
  const x = Math.max(EDGE, Math.min(pointer.x, maxX))
  const y = Math.max(EDGE, Math.min(pointer.y, maxY))
  return { x, y }
}

/** 按方案 A 的尺寸估算菜单高度，只用于贴边翻转，误差不影响交互。 */
export function estimateMenuHeight(rows: readonly ContextMenuRow[], header = false): number {
  let height = 12 // 上下内边距 6px × 2
  if (header) height += 39
  for (const row of rows) {
    if ('separator' in row) height += 11
    else if ('section' in row) height += 28
    else if ('hintText' in row) height += 30
    else height += 30
  }
  return Math.max(40, height)
}