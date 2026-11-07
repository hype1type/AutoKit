/**
 * 标准件目录页的纯逻辑（从 `CatalogView.vue` 抽出来的）。
 *
 * 这里只放「给定数据算出结果」的规则：选型夹里一行拼成什么型号、列表按什么过滤、
 * ↑↓ 该跳到哪一条、右键并组时到底并哪几个编号。这些规则以前全埋在视图里，
 * 只能靠手点验证；抽出来之后由 `tests/catalogPick.test.ts` 钉住。
 *
 * 三条容易出错的地方（都写过用例）：
 *  - 型号是「编号 + 三段代号**去空白**拼起来」，不是四段之间加空格；
 *  - ↑↓ 到顶 / 到底就停住，**不循环**（旧版也不循环，循环会让人找不到自己停在哪）；
 *  - 并组的目标是「当前行 + 选型夹里除自己以外的」，选型夹空着时只有自己一条。
 */
import type { CatalogRow, PickOption } from '../api/catalog'

/** 选型夹里的一条：编号 + 三段代号（旧版 `Pick`）。 */
export interface PickItem {
  code: string
  name: string
  size: string
  material: string
  surface: string
}

/** 列表上那排「全部 / 缺图 / 选型」筛子。 */
export type CatalogFilter = 'all' | 'missing' | 'picked'

/** 右键菜单的菜单项。 */
export type RowMenuKind =
  | 'pick'
  | 'merge'
  | 'split'
  | 'auto'
  | 'edit'
  | 'copy'
  | 'preview'
  | 'share'
  | 'dedupe'

/** 完整型号：编号 + 规格 + 机械性能 + 表面处理（旧版 `Pick::model`）。 */
export function modelOf(item: PickItem): string {
  return `${item.code}${item.size.trim()}${item.material.trim()}${item.surface.trim()}`
}

/**
 * 复制清单的文本：一行一个「完整型号<Tab>产品名称」。
 *
 * 制表符是给 Excel 用的（粘进去正好两列）；分隔必须是 CRLF，Windows 记事本按 LF
 * 会把整段显示成一行。
 */
export function pickListText(items: readonly PickItem[]): string {
  return items.map((item) => `${modelOf(item)}\t${item.name}`).join('\r\n')
}

/** 列表筛选：先按类别，再按「缺图 / 选型」，两者可以叠加。 */
export function filterRows(
  rows: readonly CatalogRow[],
  options: {
    category?: string | null
    filter?: CatalogFilter
    picked?: ReadonlySet<string>
  } = {}
): CatalogRow[] {
  const category = options.category ?? null
  const filter = options.filter ?? 'all'
  const picked = options.picked ?? new Set<string>()
  let list = rows.slice()
  if (category) list = list.filter((row) => row.category === category)
  if (filter === 'missing') return list.filter((row) => row.slots.some((on) => !on))
  if (filter === 'picked') return list.filter((row) => picked.has(row.code))
  return list
}

/** 缺图条数：三个槽位里只要有一个没挂就算。 */
export function missingCountOf(rows: readonly CatalogRow[]): number {
  return rows.filter((row) => row.slots.some((on) => !on)).length
}

/**
 * 换过数据目录之后，选型夹里可能留着已经不存在的编号 —— 丢掉它们，顺序不变。
 *
 * 用 `Set` 而不是 `rows.some(...)`：选型夹可能有几十条、目录上千条，
 * 每条都去线性找一遍没必要。
 */
export function prunePicks(
  picks: readonly PickItem[],
  rows: readonly CatalogRow[]
): PickItem[] {
  const alive = new Set(rows.map((row) => row.code))
  return picks.filter((item) => alive.has(item.code))
}

/** 并组 / 拆组的目标：当前行 + 选型夹里勾上的（旧版是把勾选的并成一组）。 */
export function groupTargets(row: CatalogRow, pickedCodes: readonly string[]): string[] {
  const picked = pickedCodes.filter((code) => code !== row.code)
  return picked.length > 0 ? [row.code, ...picked] : [row.code]
}

/**
 * ↑↓ 从 `active` 挪 `delta` 条之后该选中谁。
 *
 * 当前这条不在筛选结果里（搜索把它筛掉了）时，按「在列表前面」处理：
 * 按 ↓ 落到第一条，按 ↑ 也停在第一条（和旧版一致，不会出现「跳到最后一条」这种意外）。
 */
export function neighborCode(
  rows: readonly CatalogRow[],
  active: string,
  delta: number
): string | null {
  if (rows.length === 0) return null
  const current = rows.findIndex((row) => row.code === active)
  const next = Math.min(Math.max(0, (current < 0 ? -1 : current) + delta), rows.length - 1)
  return rows[next]?.code ?? null
}

/**
 * 选型夹一格的候选：按打了的字过滤（旧版「记得开头一个 T」也能缩下去）。
 *
 * 只认大写、只认「包含」：实际代号都是大写字母数字，用户不会为了搜大小写切换输入法。
 */
export function suggestOptions(
  options: readonly PickOption[],
  query: string,
  limit = 60
): PickOption[] {
  const typed = query.trim().toUpperCase()
  const list = options.filter((option) => {
    if (!typed) return true
    return (
      option.value.toUpperCase().includes(typed) || option.note.toUpperCase().includes(typed)
    )
  })
  return list.slice(0, limit)
}
