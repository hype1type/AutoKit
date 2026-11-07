/**
 * 表格的**剪贴板与填充**（纯函数）。
 *
 * 标准件的尺寸表基本都是「从 Excel 里复制一片粘进来」或「一列等差序列拖下来」，
 * 这两种操作以前都只能一格一格敲。这里的函数只算**值**，不动 Vue 状态：
 * 输入 = 现有行 + 粘贴的矩阵 + 起点，输出 = 新行数组 + 落了多少格。
 */

import type { TableRow } from '../api/pages'

/**
 * 把剪贴板里的文本拆成矩阵。
 *
 * Excel / WPS 复制出来是 Tab 分隔、CRLF 换行；记事本里常是「一行一个值」。
 * 一行里没有 Tab 时整行算一列 —— 这样竖着粘一列数字也能用。
 */
export function parseMatrix(text: string): string[][] {
  const raw = (text ?? '').replace(/\r\n/g, '\n').replace(/\r/g, '\n')
  if (raw.trim() === '') return []
  const lines = raw.replace(/\n+$/, '').split('\n')
  return lines.map((line) => line.split('\t'))
}

export interface PasteResult {
  /** 新的行数组（原来的行不被改动）。 */
  rows: TableRow[]
  /** 粘了多少格。 */
  pasted: number
  /** 超出列数、被丢掉的格数（表格列不够又没法加列时）。 */
  skipped: number
  /** 为此追加了几行。 */
  addedRows: number
}

/**
 * 从 `(startRow, startCol)` 开始，把矩阵盖到表上。
 *
 * - 行不够就**追加空行**（从 Excel 粘 50 行进来不用先手动加 50 行）；
 * - 列不够就丢掉多出来的格并在 `skipped` 里报数（加列要用户确认，不在这里做）。
 */
export function pasteMatrix(
  rows: TableRow[],
  columnKeys: string[],
  startRow: number,
  startCol: number,
  matrix: string[][]
): PasteResult {
  const next = rows.map((row) => ({ ...row }))
  let pasted = 0
  let skipped = 0
  let addedRows = 0
  const rowStart = Math.max(0, startRow)
  const colStart = Math.max(0, startCol)
  for (let r = 0; r < matrix.length; r += 1) {
    const line = matrix[r]
    const target = rowStart + r
    while (next.length <= target) {
      next.push({})
      addedRows += 1
    }
    for (let c = 0; c < line.length; c += 1) {
      const key = columnKeys[colStart + c]
      if (!key) {
        skipped += 1
        continue
      }
      next[target][key] = line[c]
      pasted += 1
    }
  }
  return { rows: next, pasted, skipped, addedRows }
}

/** 一列里出现过的最大小数位数（决定序列补零的样式）。 */
function decimalsOf(values: string[]): number {
  let max = 0
  for (const value of values) {
    const match = (value ?? '').trim().match(/^-?\d+(?:\.(\d+))?$/)
    if (match?.[1]) max = Math.max(max, match[1].length)
  }
  return max
}

/** 一个数的小数位数（先按 6 位收敛，避免 0.30000000000000004 这种浮点尾巴）。 */
function decimalsOfNumber(value: number): number {
  const text = value.toFixed(6).replace(/0+$/, '').replace(/\.$/, '')
  const dot = text.indexOf('.')
  return dot < 0 ? 0 : text.length - dot - 1
}

/**
 * 由已有值推算下面要填的序列。
 *
 * - `copy`：原样重复最后一个值；
 * - `series`：都是数字就按**差值**递增（两个值看差值，多个值看首尾平均差值），
 *   不是数字就退化成复制 —— 比弹一个「不是数字，无法填充」的框有用。
 *
 * 返回 `count` 个值。
 */
export function fillValues(values: string[], count: number, mode: 'copy' | 'series'): string[] {
  if (count <= 0) return []
  const source = values.map((value) => (value == null ? '' : String(value)))
  const last = source[source.length - 1] ?? ''
  if (mode === 'copy' || source.length === 0) return Array.from({ length: count }, () => last)

  const numbers = source.map((value) => {
    const text = value.trim()
    return /^-?\d+(?:\.\d+)?$/.test(text) ? Number(text) : null
  })
  if (numbers.some((value) => value === null)) {
    return Array.from({ length: count }, () => last)
  }
  const nums = numbers as number[]
  // 只给了一个值：按步长 1 递增（1 → 2,3,4）；给两个以上：按平均步长
  const step =
    nums.length >= 2 ? (nums[nums.length - 1] - nums[0]) / (nums.length - 1) : 1
  // 小数位数取「源数据」与「步长」里更细的那个：1.2/1.4 步长 0.2 → 1.6，不是 1.60
  const decimals = Math.max(decimalsOf(source), decimalsOfNumber(step))
  const base = nums[nums.length - 1]
  return Array.from({ length: count }, (_, index) => (base + step * (index + 1)).toFixed(decimals))
}

/**
 * 把「向下填充」算成新的行数组。
 *
 * `fromRow`..`toRow`（含）是目标区域，取 `seedRow` 那一行的 `columnKeys` 值当种子。
 * 目标行不够就追加 —— 和粘贴一样，不用先手动加行。
 *
 * `series` 模式会**连同上面一行**一起看：上面是 1.2、种子是 1.4，那就按步长 0.2 续
 * （只拿种子一个值推，永远只能 +1，等于没用）。
 */
export function fillDown(
  rows: TableRow[],
  columnKeys: string[],
  seedRow: number,
  fromRow: number,
  toRow: number,
  mode: 'copy' | 'series'
): { rows: TableRow[]; filled: number; addedRows: number } {
  const next = rows.map((row) => ({ ...row }))
  const seed = next[seedRow]
  if (!seed) return { rows: next, filled: 0, addedRows: 0 }
  const start = Math.max(seedRow + 1, fromRow)
  const end = Math.max(start, toRow)
  let addedRows = 0
  let filled = 0
  const previous = seedRow > 0 ? next[seedRow - 1] : undefined
  // 每一列各自算序列：有上一行就带上它算步长
  const perColumn = columnKeys.map((key) => {
    const seedValue = seed[key] == null ? '' : String(seed[key])
    const history = previous ? [previous[key] == null ? '' : String(previous[key]), seedValue] : [seedValue]
    return fillValues(history, end - start + 1, mode)
  })
  while (next.length <= end) {
    next.push({})
    addedRows += 1
  }
  for (let rowIndex = start; rowIndex <= end; rowIndex += 1) {
    columnKeys.forEach((key, columnIndex) => {
      next[rowIndex][key] = perColumn[columnIndex][rowIndex - start]
      filled += 1
    })
  }
  return { rows: next, filled, addedRows }
}
