/**
 * 反查页的显示规则（纯函数，可单测；组件只管画）。
 *
 * 判断的规则一条都不在这里：命中哪些、图页是什么、位置在哪，全是后端建索引时
 * 算好的（`harness/sheets.rs`）。前端只做两件事：按分类过滤、把图页写成中文。
 *
 * 为什么过滤放前端：索引一次取全量（现在几条线束），打字时不该再走一次 IPC ——
 * 每一次 IPC 都要把全部线束的导线从盘上重读一遍。
 */

import type { IndexEntryRow } from '../api/harness'

/** 反查的四个分类，顺序就是界面上标签的顺序。 */
export const INDEX_KINDS = ['接插件', '导线', '器件', '图纸'] as const

/** 一个图页引用拆开的样子。 */
export interface SheetParts {
  code: string
  page: string
}

/**
 * 拆 `HX-0101-00/2`。图号空返回 `null` —— 这种要让人看见写错了，不能静默当成空。
 */
export function parseSheet(raw: string): SheetParts | null {
  const text = raw.trim()
  if (!text) return null
  const at = text.indexOf('/')
  if (at < 0) return { code: text, page: '' }
  const code = text.slice(0, at).trim()
  if (!code) return null
  return { code, page: text.slice(at + 1).trim() }
}

/** 拼回去。页次空就只留图号 —— 同一个意思不留两种写法。 */
export function joinSheet(code: string, page: string): string {
  const head = code.trim()
  const tail = page.trim()
  return tail ? `${head}/${tail}` : head
}

/**
 * 图页的中文写法：`HX-0101-00 第 2 页`；整张图就只写图号。
 * 解析不了原样返回（把证据吞掉，人就不知道该怎么改）。
 */
export function sheetText(raw: string): string {
  const parts = parseSheet(raw)
  if (!parts) return raw.trim()
  return parts.page ? `${parts.code} 第 ${parts.page} 页` : parts.code
}

/** 一个对象标了几张图时显示成一行；一张没标就说清楚，别显示成空白。 */
export function sheetsText(sheets: string[]): string {
  const list = sheets.map((item) => item.trim()).filter(Boolean)
  return list.length ? list.join('、') : '未标图页'
}

/**
 * 按关键词过滤。`query` 大小写不敏感（后端拼的 `search` 已经是小写）。
 *
 * 多关键词按**全部命中**算（空格分隔）：「hx-0101 kl30」是缩小范围，不是并集。
 */
export function filterEntries(
  entries: IndexEntryRow[],
  query: string,
  kind = ''
): IndexEntryRow[] {
  const words = query
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
  return entries.filter((entry) => {
    if (kind && entry.kind !== kind) return false
    if (!words.length) return true
    return words.every((word) => entry.search.includes(word))
  })
}

/** 每个分类有几条（标签上显示数量；0 条也留着，否则标签会跳来跳去）。 */
export function kindCounts(entries: IndexEntryRow[]): Record<string, number> {
  const counts: Record<string, number> = {}
  for (const kind of INDEX_KINDS) counts[kind] = 0
  for (const entry of entries) {
    counts[entry.kind] = (counts[entry.kind] ?? 0) + 1
  }
  return counts
}

/**
 * 这一行在图上有没有着落：没有图页的行要标出来。
 *
 * 不标的话，一张「哪儿都搜不到」的清单看起来和正常的一样 —— 反查的价值就在
 * 「它在哪张图上」，这一列空着就是这件事没做完。
 */
export function entryTone(entry: IndexEntryRow): 'ok' | 'muted' {
  return entry.sheets.length ? 'ok' : 'muted'
}
