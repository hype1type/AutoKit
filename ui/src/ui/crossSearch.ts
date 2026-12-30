/**
 * 跨库搜索的合并规则（纯函数，可单测；对话框只管取数和画）。
 *
 * 为什么是**前端聚合**而不是一个后端命令：线束索引要读盘（导线是分片的），
 * 每次敲字都到后端重建一遍，就是几百毫秒一次打字延迟 —— 反查页（§17 第 6 条）
 * 就是为了躲这个才把索引一次给全量。所以：
 *
 * - 目录 / 数据页：走 `find_all`（321 个编号现算是毫秒级，不动它）；
 * - 接插件库 / 线束：打开对话框时各取一次快照，之后在本地过滤。
 *
 * 两边都用同一套词法（`query.ts`：空格=且、中文逗号=或），所以结果能拼在一起。
 * 拼的时候**精确命中排最前**：搜 `W0001` 时想要的是一根线，不是「名字里带 W0001
 * 的三十条规格」。
 */

import type { PartRow } from '../api/connectorLibrary'
import type { IndexEntryRow } from '../api/harness'
import type { FindHit } from '../api/search'
import { matchesQuery } from './query'

/** 命中来自哪个库。 */
export type CrossKind = 'catalog' | 'page' | 'connector_library' | 'harness'

/**
 * 一条跨库命中。
 *
 * `page` 和 `entry` 沿用旧 finder 的含义（页面名 / 条目 id），线束类借用它们放
 * 「线束 id / 接插件 id」—— 这样 `FindHit` 不必多一套字段，跳转逻辑按 `kind` 分派。
 */
export interface CrossHit {
  kind: CrossKind
  /** 线束命中的子类：接插件 / 导线 / 器件 / 图纸；其它库为空。 */
  sub: string
  page: string
  entry: string
  title: string
  field: string
  line: string
  /** 线束命中：点一行要打开的那条束。 */
  harnessId?: string
  /** 线束命中：要选中的接插件（图纸 / 导线 / 器件条目为空）。 */
  connector?: string
}

/** 后端命中（目录 / 数据页）→ 统一的形状。 */
export function fromFind(hit: FindHit): CrossHit {
  return {
    kind: hit.kind,
    sub: '',
    page: hit.page,
    entry: hit.entry,
    title: hit.title,
    field: hit.field,
    line: hit.line
  }
}

/** 接插件物料的搜索串：件号 / 名称 / 分组 / 类别 / 系列 / 备注 / 显式适配。 */
export function connectorLibraryText(part: PartRow): string {
  return [part.code, part.name, part.group, part.kind, part.series, part.remark, part.fits.join(' ')]
    .filter((piece) => piece && piece.trim())
    .join(' ')
}

/** 线径区间写成 `0.5-1.5 mm²`（存的是 mm² × 100）。 */
export function wireRange(lo: number | null, hi: number | null): string {
  const text = (value: number) => (value / 100).toFixed(value % 10 === 0 ? 1 : 2)
  if (lo != null && hi != null) return `${text(lo)}-${text(hi)} mm²`
  if (lo != null) return `≥${text(lo)} mm²`
  if (hi != null) return `≤${text(hi)} mm²`
  return ''
}

/** 一行接插件物料的摘要（结果表的「详情」那列）。 */
export function partLine(part: PartRow): string {
  const pieces = [part.kind, part.series, part.cavities ? `${part.cavities} 孔` : '']
  const wire = wireRange(part.wireLo, part.wireHi)
  if (wire) pieces.push(wire)
  if (part.fits.length) pieces.push(`适配 ${part.fits.join('/')}`)
  return pieces.filter(Boolean).join(' · ')
}

/** 接插件库命中的行。 */
export function connectorLibraryHits(parts: PartRow[], groups: string[][]): CrossHit[] {
  if (!groups.length) return []
  return parts
    .filter((part) => matchesQuery(connectorLibraryText(part), groups))
    .map((part) => ({
      kind: 'connector_library' as const,
      sub: '',
      page: '',
      entry: part.code,
      title: part.name || part.code,
      field: `接插件·${part.kind}`,
      line: partLine(part)
    }))
}

/** 线束命中的行。`search` 是后端拼好的小写串（§17 第 7 条），这里不再拼。 */
export function harnessHits(entries: IndexEntryRow[], groups: string[][]): CrossHit[] {
  if (!groups.length) return []
  return entries
    .filter((entry) => matchesQuery(entry.search, groups))
    .map((entry) => ({
      kind: 'harness' as const,
      sub: entry.kind,
      page: entry.harnessId,
      entry: entry.connector || entry.title,
      title: entry.title,
      field: `线束·${entry.kind}`,
      line: entry.subtitle || entry.place || entry.sheets.join('，'),
      harnessId: entry.harnessId,
      connector: entry.connector
    }))
}

/** 类别顺序：越靠前越「像答案」（搜编号时目录/接插件比数据页正文更像）。 */
const KIND_ORDER: Record<CrossKind, number> = { catalog: 0, connector_library: 1, harness: 2, page: 3 }

/**
 * 命中与词的贴合度：0 = 整串相等，1 = 前缀，2 = 只是包含。
 *
 * 只拿 `entry` / `title` 比，不拿正文 —— 正文里「包含」是最弱的那种命中。
 */
function rank(hit: CrossHit, terms: string[]): number {
  const heads = [hit.entry.trim().toLowerCase(), hit.title.trim().toLowerCase()].filter(Boolean)
  if (terms.some((term) => heads.includes(term))) return 0
  if (terms.some((term) => heads.some((head) => head.startsWith(term)))) return 1
  return 2
}

/**
 * 合并去重 + 排序 + 截断。
 *
 * 稳定的 `sort` 很关键：同一档里要保留各库自己的顺序（目录按编号、线束按线束号），
 * 否则每次敲字结果都在跳。
 */
export function mergeHits(
  sources: CrossHit[][],
  groups: string[][],
  limit = 200
): CrossHit[] {
  const terms = [...new Set(groups.flat())]
  const seen = new Set<string>()
  const all: CrossHit[] = []
  for (const source of sources) {
    for (const hit of source) {
      const key = `${hit.kind}|${hit.sub}|${hit.page}|${hit.entry}|${hit.title}`
      if (seen.has(key)) continue
      seen.add(key)
      all.push(hit)
    }
  }
  all.sort((a, b) => {
    const byRank = rank(a, terms) - rank(b, terms)
    if (byRank !== 0) return byRank
    return KIND_ORDER[a.kind] - KIND_ORDER[b.kind]
  })
  return all.slice(0, limit)
}

/** 结果行左边那个小标签。 */
export function hitLabel(hit: CrossHit): string {
  if (hit.kind === 'catalog') return '目录'
  if (hit.kind === 'page') return '数据页'
  if (hit.kind === 'connector_library') return '接插件'
  return hit.sub || '线束'
}

/** 跳转目标（找不到去处的返回 null）。 */
export interface HitTarget {
  tool: string
  code?: string
  pageName?: string
  entryId?: string
  harnessId?: string
  connector?: string
  search?: string
}

/**
 * 点一行去哪儿。
 *
 * - 接插件：线束视图，**并选中它**（跳过去没选中等于没跳）；
 * - 导线 / 图纸 / 器件：反查页并把关键词填成它 —— 这三类都没有「单条详情」，
 *   硬跳线束会让落到第一条接插件上，人以为数据错了；
 * - 接插件物料：接插件库选中那个件号。
 */
export function hitTarget(hit: CrossHit): HitTarget | null {
  if (hit.kind === 'catalog') return { tool: 'catalog', code: hit.entry }
  if (hit.kind === 'page') {
    return { tool: `page:${hit.page}`, pageName: hit.page, entryId: hit.entry }
  }
  if (hit.kind === 'connector_library') return { tool: 'connector_library', code: hit.entry }
  if (hit.sub === '接插件' && hit.harnessId) {
    return { tool: 'harness', harnessId: hit.harnessId, connector: hit.connector }
  }
  return { tool: 'index', search: hit.title }
}

/** 状态栏那句「已跳到哪」。 */
export function hitStatus(hit: CrossHit): string {
  if (hit.kind === 'catalog') return `已跳到标准件目录：${hit.entry}`
  if (hit.kind === 'page') return `已跳到数据页「${hit.page}」：${hit.title}`
  if (hit.kind === 'connector_library') return `已跳到接插件库：${hit.entry}`
  if (hit.sub === '接插件') return `已打开线束并选中 ${hit.title}`
  return `已在反查页筛「${hit.title}」`
}
