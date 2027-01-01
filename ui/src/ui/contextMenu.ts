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

/** 触摸（长按）菜单与触点之间的间隙：别让菜单压在手指下面，也避开圆角外的透明区。 */
export const TOUCH_MENU_GAP = 16

/**
 * 触摸端（长按）菜单摆位。
 *
 * 没鼠标指针可贴，所以以触点为基准把菜单让开一段：
 * - 水平方向以触点居中，左右夹在窗口内；
 * - 竖直方向优先放触点下方 gap 处（手指通常按在条目上半部，菜单跟着往下露）；
 *   下方放不下就翻到触点上方 gap 处；上下都放不下就贴着空间更大的一侧收进窗口。
 *
 * 关键点：触点绝不能落在菜单左上圆角外的透明像素上 —— 那里会命中菜单遮罩，
 * 抬手 / 原生长按右键一到就把刚弹出来的菜单关掉（上半屏高发）。
 */
export function placeTouchMenu(
  pointer: { x: number; y: number },
  size: MenuSize,
  viewport: Viewport,
  gap = TOUCH_MENU_GAP
): { x: number; y: number } {
  const maxX = Math.max(EDGE, viewport.width - size.width - EDGE)
  const maxY = Math.max(EDGE, viewport.height - size.height - EDGE)
  const x = Math.round(Math.max(EDGE, Math.min(pointer.x - size.width / 2, maxX)))
  const below = pointer.y + gap
  const above = pointer.y - gap - size.height
  let y: number
  if (below <= maxY) y = Math.max(EDGE, below)
  else if (above >= EDGE) y = above
  else y = Math.min(Math.max(EDGE, below), maxY)
  return { x, y: Math.round(y) }
}

/** 菜单最多还会展开几列子菜单（根菜单的 children 算第 1 列，更深层的 children 累加）。 */
export function submenuDepth(rows: readonly ContextMenuRow[]): number {
  let depth = 0
  for (const row of rows) {
    if (!isContextMenuAction(row) || !row.children || row.children.length === 0) continue
    depth = Math.max(depth, 1 + submenuDepth(row.children))
  }
  return depth
}

/**
 * 子菜单纵向展开方向：靠下的菜单项把子菜单底边对齐父项底部（向上展开），
 * 否则子菜单会顺着最后一条目继续往下排、超出窗口底边。
 */
export function submenuOpensUp(index: number, rowCount: number): boolean {
  if (rowCount <= 0) return false
  return index >= Math.ceil(rowCount * 0.55)
}

/**
 * 有多级子菜单时，把根菜单横向挪开一点，保证至少一侧能放下整串子菜单。
 * 只挪到刚好不越界的位置，并优先贴近原本的摆位；实在放不下时原样返回。
 */
export function fitMenuForSubmenus(
  x: number,
  width: number,
  cascade: number,
  viewportWidth: number
): number {
  if (cascade <= 0) return x
  const maxX = Math.max(EDGE, viewportWidth - width - EDGE)
  const clamped = Math.max(EDGE, Math.min(x, maxX))
  const leftRoom = clamped - EDGE
  const rightRoom = viewportWidth - EDGE - (clamped + width)
  if (leftRoom >= cascade || rightRoom >= cascade) return clamped
  // 根菜单放在 cascade 右侧（左开）或左侧（右开），取离原位最近的那个合法位置。
  const leftX = cascade + EDGE
  const rightX = viewportWidth - EDGE - width - cascade
  const candidates: number[] = []
  if (leftX >= EDGE && leftX <= maxX) candidates.push(leftX)
  if (rightX >= EDGE && rightX <= maxX) candidates.push(rightX)
  if (candidates.length === 0) return clamped
  return candidates.reduce((best, value) =>
    Math.abs(value - clamped) < Math.abs(best - clamped) ? value : best
  )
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