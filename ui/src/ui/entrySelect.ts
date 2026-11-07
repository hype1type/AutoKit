/**
 * 条目清单的多选集（纯函数）。
 *
 * 以前这套计算写在 `PageView.vue` 的点击处理里：勾一条、全选、Shift 连选，
 * 三份都各自 `new Set(...)` 一遍，写在视图里只能靠手点验证。抽出来之后
 * 「Shift 连选是含头含尾」「全选只认当前页的条目」这些边界都能直接钉住。
 *
 * 一律**不改**传进来的集合：`selected` 是 `ref(new Set())`，原地改不会触发更新。
 */

/** 勾上 / 取消一条。 */
export function togglePick(
  prev: ReadonlySet<string>,
  id: string,
  on: boolean
): Set<string> {
  const next = new Set(prev)
  if (on) next.add(id)
  else next.delete(id)
  return next
}

/**
 * Shift 连选：把 `fromId` 到 `toId` 之间（**含两端**）都勾上。
 *
 * 是在原集合上**加**，不是替换 —— 旧版也是这样：先点几条零散的，再 Shift 拉一段，
 * 前面点的不会掉。
 *
 * 两个 id 有一个不在当前列表里（条目刚被删 / 还没加载完）就返回 `null`：
 * `indexOf` 给 -1 的话，切片会得到一个莫名其妙的范围，界面上会看到「一下全选」。
 * 返回 `null` 而不是空集合 —— 调用方要能区分「范围算出来了但一条没加」和
 * 「这次 Shift 没意义，按普通点击走」。
 */
export function pickRange(
  prev: ReadonlySet<string>,
  ids: readonly string[],
  fromId: string,
  toId: string
): Set<string> | null {
  const from = ids.indexOf(fromId)
  const to = ids.indexOf(toId)
  if (from < 0 || to < 0) return null
  const next = new Set(prev)
  for (let i = Math.min(from, to); i <= Math.max(from, to); i += 1) next.add(ids[i])
  return next
}

/** 全选 / 全不选。 */
export function pickAll(ids: readonly string[], on: boolean): Set<string> {
  return on ? new Set(ids) : new Set<string>()
}

/**
 * 是不是「全选」状态。
 *
 * 空列表不算全选：空列表上那个勾选框必须是空的，否则一条条目都没有的页面上
 * 会显示「已全选」，点一下还会走一遍空删除确认。
 */
export function allPicked(picked: ReadonlySet<string>, ids: readonly string[]): boolean {
  return ids.length > 0 && ids.every((id) => picked.has(id))
}
