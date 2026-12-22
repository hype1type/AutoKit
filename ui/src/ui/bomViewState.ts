/**
 * BOM 块的「当前看法」：结构 / 汇总 / 路径，以及结构树的折叠状态。
 *
 * 这些是纯界面状态，不写进条目数据（换个人打开不该被别人的折叠状态影响）。
 * 但导出 PDF 时纸面是重新挂一份只读 `BomField` 画的 —— 它拿不到界面上那个
 * 实例的 `ref`，不共享就会永远按「结构页 + 全展开」出稿，出现
 * 「屏幕选了汇总，PDF 却是结构」「屏幕没展开，PDF 全展开」。
 *
 * 这里按页面 / 条目 / 块键存最近一次界面状态：界面实例负责写，打印实例只读。
 * 键里同时带页名与块键，同一个条目里有两个 BOM 块也不会串。
 */
export type BomView = 'tree' | 'summary' | 'path'

export interface BomViewSnapshot {
  view: BomView
  /** 位置路径 → 是否展开（和 `ui/bom.ts` 的 `visibleTree` 用同一把键）。 */
  open: Record<string, boolean>
}

const states = new Map<string, BomViewSnapshot>()

export function bomStateKey(pageName: string, entryId: string, blockKey: string): string {
  return `${pageName}\u0001${entryId}\u0001${blockKey}`
}

export function rememberBomViewState(key: string, snapshot: BomViewSnapshot): void {
  states.set(key, { view: snapshot.view, open: { ...snapshot.open } })
}

/** 取一份副本：打印组件之后不会改动这里存的状态。 */
export function bomViewStateOf(key: string): BomViewSnapshot | undefined {
  const saved = states.get(key)
  if (!saved) return undefined
  return { view: saved.view, open: { ...saved.open } }
}

/** 测试用：清掉跨用例留下的界面状态。 */
export function clearBomViewStates(): void {
  states.clear()
}