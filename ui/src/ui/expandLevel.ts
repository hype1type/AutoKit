/**
 * 结构树「展开级别」的纯逻辑：层级夹取、最大深度、按层级生成折叠表。
 *
 * 口径：层级 N = 显示到第 N 层（根节点算第 1 层）。
 * 例如层级 1 只显示根节点，层级 2 展开根节点露出直接子件；叶节点永远没有展开项。
 * BOM 清单与三维线束共用这一套，避免两边对「层级」的理解差一层。
 */

/** 把任意输入夹到 [1, maxLevel]；非法值回落到 1（只有根层可看）。 */
export function clampLevel(level: unknown, maxLevel: number): number {
  const max = Number.isFinite(maxLevel) ? Math.max(1, Math.trunc(maxLevel)) : 1
  const value = Number(level)
  if (!Number.isFinite(value)) return 1
  return Math.min(max, Math.max(1, Math.trunc(value)))
}

/** 树的最大层级（根算第 1 层；空树按 1 层算）。 */
export function maxTreeLevel<T>(
  nodes: readonly T[],
  childrenOf: (node: T) => readonly T[] | undefined
): number {
  let deepest = 0
  walk(nodes, 1)
  return Math.max(1, deepest)

  function walk(list: readonly T[], depth: number) {
    for (const node of list) {
      deepest = Math.max(deepest, depth)
      const children = childrenOf(node) ?? []
      if (children.length > 0) walk(children, depth + 1)
    }
  }
}

/**
 * 按「展开到第 N 层」生成折叠状态表（键是位置路径，和 `visibleTree` / `visibleRows` 一致）。
 *
 * 深度是 0 起算：要露出第 N 层，就展开所有 `depth < N - 1` 且有子项的节点。
 * 不展开的更深节点也会保留在表里（值为 undefined）—— 用户随后手动点开它时按默认收起处理。
 */
export function openToLevel<T>(
  nodes: readonly T[],
  childrenOf: (node: T) => readonly T[] | undefined,
  level: number
): Record<string, boolean> {
  const open: Record<string, boolean> = {}
  const target = Number.isFinite(Number(level)) ? Math.max(1, Math.trunc(Number(level))) : 1
  walk(nodes, 0, '')
  return open

  function walk(list: readonly T[], depth: number, parent: string) {
    list.forEach((node, index) => {
      const path = parent ? `${parent}/${index}` : String(index)
      const children = childrenOf(node) ?? []
      if (children.length === 0) return
      if (depth < target - 1) open[path] = true
      walk(children, depth + 1, path)
    })
  }
}