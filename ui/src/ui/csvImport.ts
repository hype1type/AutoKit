/**
 * CSV → 表格行的对齐规则（纯函数，从 `PageView.vue` 的 `doImportCsv` 里抽出来）。
 *
 * 这段规则以前埋在视图的 `await openDialog` 与 `markDirty` 之间，只能靠手工导一份
 * 文件看结果。抽出来之后由 `tests/csvImport.test.ts` 钉住，涉及三条约定：
 *
 *  1. **首行认表头**：按「表头文字」或「列键」对到现有列；一个都对不上就当成纯数据，
 *     按列顺序灌（中文 Excel 常把表头删掉再导出）。
 *  2. **比表宽就自动加列**：只在模板开了「列不固定」时；新列的键优先取 CSV 表头，
 *     没有表头就叫 `新列N`，重名往后缀数字。
 *  3. **对不上的表头留空**，不硬塞到别的列里 —— 塞错列比留空难发现得多。
 */
import type { ColumnDef, TableRow } from '../api/pages'

export interface CsvImportPlan {
  /** 需要追加到表格末尾的新列（模板不允许改列时恒为空）。 */
  addColumns: ColumnDef[]
  /** 要追加到表格末尾的行（键已按目标列铺满，值全为字符串）。 */
  rows: TableRow[]
  /** 首行是不是被当成表头用了。 */
  looksLikeHeader: boolean
  /** 表头里有几列没对上（`looksLikeHeader` 为 false 时恒为 0）。 */
  unmatched: number
}

/** 表头文字 → 列键。表头写的是 `对边 / s max` 这种多段时用空格连（与 core 一致）。 */
export function columnTitleMap(columns: readonly ColumnDef[]): Map<string, string> {
  const map = new Map<string, string>()
  for (const column of columns) {
    const title = (column.表头 ?? []).join(' ').trim()
    if (title) map.set(title, column.键)
    map.set(column.键, column.键)
  }
  return map
}

/** `base`、`base2`、`base3`… 里第一个没被占用的名字。 */
function uniqueName(base: string, taken: Set<string>): string {
  if (!taken.has(base) && base) return base
  let index = 2
  while (taken.has(`${base}${index}`)) index += 1
  return `${base}${index}`
}

function isBlankRow(line: readonly unknown[]): boolean {
  return line.every((cell) => String(cell ?? '').trim() === '')
}

/**
 * 把 `grid`（`parseCsv` 的结果）规划成「要在现有表上追加哪些列和行」。
 *
 * 不改入参：现有列、现有行都只读，返回的是增量。
 */
export function planCsvImport(
  grid: readonly (readonly unknown[])[],
  columns: readonly ColumnDef[],
  options: { allowNewColumns: boolean }
): CsvImportPlan {
  if (grid.length === 0) {
    return { addColumns: [], rows: [], looksLikeHeader: false, unmatched: 0 }
  }

  const header = (grid[0] ?? []).map((cell) => String(cell ?? '').trim())
  const byTitle = columnTitleMap(columns)
  const looksLikeHeader = header.some((cell) => byTitle.has(cell))
  const body = looksLikeHeader ? grid.slice(1) : grid

  // 表头可能比数据宽（尾部列全空），也可能比数据窄，取两者最大的
  const headerWidth = looksLikeHeader ? header.length : 0
  const bodyWidth = body.reduce((max, line) => Math.max(max, line.length), 0)
  const width = Math.max(headerWidth, bodyWidth)

  const addColumns: ColumnDef[] = []
  if (options.allowNewColumns) {
    const taken = new Set(columns.map((column) => column.键))
    for (let index = columns.length; index < width; index += 1) {
      // 只有首行确实是表头时才拿它当列名；否则那是数据，不能拿来命名
      const wanted = looksLikeHeader && header[index] ? header[index] : `新列${index + 1}`
      const key = uniqueName(wanted, taken)
      taken.add(key)
      addColumns.push({ 键: key, 表头: [key], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 })
      byTitle.set(key, key)
    }
  }

  const allKeys = [...columns.map((column) => column.键), ...addColumns.map((column) => column.键)]
  // 表头 → 列键；对不上的列给空串，后面跳过（不塞到别的列里）
  //
  // 超出原有列数的表头一律落到**这一次新建的那一列**上：CSV 里出现两个同名表头时
  // （「规格」写了两遍），不能都塞给第一列 —— 那样第二列的数据会不声不响地丢。
  const order: string[] = looksLikeHeader
    ? header.map((title, index) =>
        index < columns.length ? (byTitle.get(title) ?? '') : (addColumns[index - columns.length]?.键 ?? '')
      )
    : allKeys

  const rows: TableRow[] = []
  for (const line of body) {
    if (isBlankRow(line)) continue
    const row: TableRow = {}
    for (const key of allKeys) row[key] = ''
    line.forEach((cell, index) => {
      const key = order[index]
      if (!key) return
      row[key] = cell == null ? '' : String(cell)
    })
    rows.push(row)
  }

  const unmatched = looksLikeHeader ? order.filter((key) => !key).length : 0
  return { addColumns, rows, looksLikeHeader, unmatched }
}

/**
 * 表格行 → CSV 文本（反向：把系统里的表交给 WPS）。
 *
 * 表头取列的显示名（`表头` 多段用空格连，与导入时的对法一致），没有就用键；
 * 值里含逗号 / 引号 / 换行时加引号并把引号翻倍 —— 就是 RFC 4180 那一套。
 * 带 BOM：WPS / Excel 打开 UTF-8 中文 CSV 不加 BOM 会花屏。
 */
export function toCsv(columns: readonly ColumnDef[], rows: readonly TableRow[]): string {
  const escape = (value: unknown): string => {
    const text = value == null ? '' : String(value)
    return /[",\r\n]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text
  }
  const head = columns.map((column) => escape((column.表头 ?? []).join(' ').trim() || column.键))
  const body = rows.map((row) => columns.map((column) => escape(row[column.键])))
  return `\ufeff${[head, ...body].map((line) => line.join(',')).join('\r\n')}\r\n`
}
