/**
 * 表格的**视图层**：排序 / 筛选 / 列显隐 / 冻结列（纯函数）。
 *
 * 这几件事都只影响「怎么看」，不碰「存什么」：
 * 排序、筛选算出来的是一串**行下标**交给表格按序渲染，行的真实存放顺序一动不动
 * （否则用户点一下表头排序，保存时行顺序就被改掉了）。
 */

import type { ColumnDef, TableRow } from '../api/pages'

/** 一列上的筛选：包含这段文字（不区分大小写）。空串 = 不筛。 */
export interface TableView {
  sortKey: string
  sortDir: 'asc' | 'desc'
  /** 列键 → 要包含的文字。 */
  filters: Record<string, string>
  /** 不显示的列。 */
  hidden: string[]
  /** 固定在左侧的列（行键列永远固定，不必写在这里）。 */
  frozen: string[]
}

export function emptyView(): TableView {
  return { sortKey: '', sortDir: 'asc', filters: {}, hidden: [], frozen: [] }
}

/** 一串文本看起来是不是数（允许 `-`、小数点、末尾单位不参与比较）。 */
export function numericOf(text: string): number | null {
  const raw = (text ?? '').trim()
  if (!raw) return null
  // 「5mm」「0.5~1」这类先取第一个数：排序时按数值比，比按字典序靠谱
  const match = raw.match(/-?\d+(?:\.\d+)?/)
  if (!match) return null
  // 整串除了数字、符号、单位之外还有字母的话，仍按数值排（标准件表里全是这种）
  const value = Number(match[0])
  return Number.isFinite(value) ? value : null
}

function cellText(row: TableRow, key: string): string {
  const value = row[key]
  return value == null ? '' : String(value)
}

/** 一行的键值（用于筛选提示里报「哪一行」）。 */
export function rowLabel(row: TableRow, keyColumn: string, fallbackIndex: number): string {
  const text = keyColumn ? cellText(row, keyColumn) : ''
  return text || `第 ${fallbackIndex + 1} 行`
}

/**
 * 现在该按什么顺序画这些行。
 *
 * 返回的是**行下标**（原始顺序里的位置）：筛选先做，排序后做。
 * 下标保持不变，所以编辑仍然写回真实的那一行。
 */
export function visibleRowOrder(rows: TableRow[], columns: ColumnDef[], view: TableView): number[] {
  const known = new Set(columns.map((column) => column.键))
  const filters = Object.entries(view.filters).filter(
    ([key, text]) => known.has(key) && text.trim() !== ''
  )
  const order: number[] = []
  for (let index = 0; index < rows.length; index += 1) {
    const row = rows[index]
    let keep = true
    for (const [key, text] of filters) {
      const needle = text.trim().toLowerCase()
      if (!cellText(row, key).toLowerCase().includes(needle)) {
        keep = false
        break
      }
    }
    if (keep) order.push(index)
  }
  if (!view.sortKey || !known.has(view.sortKey)) return order
  const key = view.sortKey
  const dir = view.sortDir === 'desc' ? -1 : 1
  order.sort((a, b) => {
    const left = cellText(rows[a], key)
    const right = cellText(rows[b], key)
    const leftNumber = numericOf(left)
    const rightNumber = numericOf(right)
    // 两边都是数就按数值比（1.10 与 1.9 的字典序是错的）；否则按中文/字母比
    if (leftNumber !== null && rightNumber !== null) {
      if (leftNumber === rightNumber) return (a - b) * dir
      return (leftNumber - rightNumber) * dir
    }
    // 空值永远沉底，正序倒序都不该跑到最上面挡住数据
    if (left === '' || right === '') {
      if (left === '' && right === '') return a - b
      return left === '' ? 1 : -1
    }
    const byText = left.localeCompare(right, 'zh-Hans-CN', { numeric: true })
    return byText === 0 ? (a - b) * dir : byText * dir
  })
  return order
}

/** 筛选掉了多少行（提示条用）。 */
export function filteredOutCount(rows: TableRow[], columns: ColumnDef[], view: TableView): number {
  return rows.length - visibleRowOrder(rows, columns, view).length
}

/** 真正要画的列：去掉隐藏的；冻结集合 = 行键列 + 用户冻结的。 */
export function shownColumns(
  columns: ColumnDef[],
  view: TableView,
  keyColumn: string
): { columns: ColumnDef[]; frozen: string[] } {
  const hidden = new Set(view.hidden)
  const shown = columns.filter((column) => !hidden.has(column.键))
  const frozen = new Set<string>(view.frozen.filter((key) => shown.some((c) => c.键 === key)))
  if (keyColumn) frozen.add(keyColumn)
  return { columns: shown, frozen: [...frozen] }
}

/** 视图里有没有生效的排序 / 筛选（决定工具条上要不要亮小圆点）。 */
export function viewIsActive(view: TableView): boolean {
  return Boolean(view.sortKey) || Object.values(view.filters).some((text) => text.trim() !== '')
}
