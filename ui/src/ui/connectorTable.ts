/**
 * 接插件结果表的纯转换：一条 `ParsedConnector` → 表格里那一行要显示的字。
 *
 * 只做取值和判定，不碰 DOM、不碰 store —— 「哪一列取哪个字段」「认不出时结论怎么写」
 * 都能被单测钉住，改列的时候不会牵动视图。
 *
 * 分段（segments）原样带出去：展开区要按原顺序铺碎片，前端不重排、不合并。
 */
import type { ConnectorSegment, ParsedConnector } from '../api/connector'

/** 表头。列的顺序在这里定，宽度在 `ConnectorTable.vue` 的 grid 里定，两处要一起改。 */
export const CONNECTOR_COLUMNS = ['#', '型号', '类型', '结论', '段'] as const

/** 三种结论：端子 / 护套 / 待确认（认不出）。`cls` 对应 CSS 配色。 */
export const CONNECTOR_KINDS: Record<string, { text: string; cls: string }> = {
  term: { text: '端子', cls: 'term' },
  housing: { text: '护套', cls: 'housing' }
}

const UNKNOWN = { text: '待确认', cls: 'unknown' }

/** 筛选档位。`all` 之外都按 `kind` 分。 */
export const CONNECTOR_FILTERS = ['all', 'unknown', 'term', 'housing'] as const
export type ConnectorFilter = (typeof CONNECTOR_FILTERS)[number]

export interface ConnectorRow {
  /** 行的稳定 key：解析结果按下标定位，展开状态跟着它不会错位。 */
  key: string
  index: number
  /** 归一化后的型号；空串时退回原文。 */
  model: string
  kindText: string
  kindClass: string
  /** 一句话结论；认不出时是短理由（`分类号 9 没对上`）。 */
  conclusion: string
  /** 认不出（整条降级，行染红）。 */
  bad: boolean
  okCount: number
  totalCount: number
  /** 后端给的 0~100，只用来判断「够不够格自动归类」。 */
  confidence: number
  /** 低于 60：段命中数字标红 —— 人工复核。 */
  lowConfidence: boolean
  segments: ConnectorSegment[]
  notes: string[]
  specKey: string
}

/**
 * 认不出时的短结论。
 *
 * 后端没给 `title`（它只在认出来时才有），但 `notes` 是一整句长理由，
 * 塞不进一行。这里用「第一个没对上的段」拼一句：`分类号 9 没对上`。
 * 开头就不是已知产品代号的那种，整串是一段 `未识别`，说法换成一句更直的。
 */
export function conclusionOf(item: ParsedConnector): string {
  if (item.title) return item.title
  const bad = item.segments.find((segment) => !segment.ok)
  if (!bad) return '（没有结论）'
  if (bad.field === '未识别' || !bad.field) return '开头不是已知产品代号'
  return `${bad.field} ${bad.text || '—'} 没对上`
}

export function connectorRowOf(item: ParsedConnector, index: number): ConnectorRow {
  const kind = CONNECTOR_KINDS[item.kind] ?? UNKNOWN
  const okCount = item.segments.filter((segment) => segment.ok).length
  return {
    key: `${index}-${item.normalized}`,
    index,
    model: item.normalized || item.input || '（空）',
    kindText: kind.text,
    kindClass: kind.cls,
    conclusion: conclusionOf(item),
    bad: item.kind === 'unknown',
    okCount,
    totalCount: item.segments.length,
    confidence: item.confidence,
    lowConfidence: item.confidence < 60,
    segments: item.segments,
    notes: item.notes,
    specKey: item.specKey
  }
}

export function connectorRowsOf(items: readonly ParsedConnector[]): ConnectorRow[] {
  return items.map((item, index) => connectorRowOf(item, index))
}

export interface ConnectorCounts {
  all: number
  term: number
  housing: number
  unknown: number
}

export function countsOf(rows: readonly ConnectorRow[]): ConnectorCounts {
  const counts: ConnectorCounts = { all: rows.length, term: 0, housing: 0, unknown: 0 }
  for (const row of rows) {
    if (row.kindClass === 'term') counts.term++
    else if (row.kindClass === 'housing') counts.housing++
    else counts.unknown++
  }
  return counts
}

export function matchesFilter(row: ConnectorRow, filter: ConnectorFilter): boolean {
  return filter === 'all' || row.kindClass === filter
}

/** 结果头那行统计：`8 条 · 认得出 6 条`。 */
export function summaryOf(counts: ConnectorCounts): string {
  return `${counts.all} 条 · 认得出 ${counts.all - counts.unknown} 条`
}
