/**
 * 右键菜单该摆哪儿（纯函数）。
 *
 * 菜单是 `position: fixed` 的，不受列表滚动影响，但会**溢出窗口**：点最下面一条
 * 条目时，菜单从上往下排会被窗口底边裁掉一半（用户正好在找的那几项不见了）。
 * 所以按指针位置估一个尺寸，放不下就往反方向翻。
 *
 * 单独提出来是因为这段算法以前有两份（目录页、数据页），两边还都不一样：
 * 一处只在超底边时上翻，另一处连右边都不管。
 */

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
 * - 往下放不下、往上放得下 → 翻到指针上方（`clientY - height`）；
 * - 两边都放不下（窗口比菜单还矮）→ 贴底边，至少保证最后几项能看见；
 * - 右边同理：往左收，收不了就贴左边。
 */
export function placeMenu(
  pointer: { x: number; y: number },
  size: MenuSize,
  viewport: Viewport
): { x: number; y: number } {
  const maxX = viewport.width - size.width - EDGE
  const maxY = viewport.height - size.height - EDGE
  const x = Math.max(EDGE, Math.min(pointer.x, maxX))
  let y = pointer.y
  if (y > maxY) y = Math.max(EDGE, pointer.y - size.height)
  if (y > maxY) y = Math.max(EDGE, maxY)
  return { x, y }
}
