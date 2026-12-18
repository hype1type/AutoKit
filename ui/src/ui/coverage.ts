/**
 * 资料进度（方案 D 工作台）的纯逻辑：分组状态、筛选计数、校核文件匹配。
 *
 * 口径与旧版 CoverageView 完全一致：
 *  - 一组的某一栏「有没有」= `slotHave[i] > 0`（同组借用算有图）；
 *  - 搜索词沿用 `ui/query.ts` 的「空格=且，中文逗号=或」；
 *  - 校核文件按组（= 一页）一份，`CheckOverview.group` 就是组键 `group.key`。
 */
import type { CheckOverview } from '../api/checks'
import type { CoverageBoard, GroupCoverage } from '../api/parser'
import { matchesQuery, parseQuery } from './query'

export type CoverageFilter = 'all' | 'partial' | 'empty' | 'tech' | 'spec' | 'part'

/** 一组的「有没有」：组里有图的条数 > 0 就算这一栏有了。 */
export function hasSlot(group: GroupCoverage, index: number): boolean {
  return (group.slotHave[index] ?? 0) > 0
}

export interface GroupGap {
  kind: 'ok' | 'partial' | 'empty'
  /** 缺的栏位下标（0 标准件 / 1 技术条件 / 2 规格）。 */
  missing: number[]
}

export function groupGap(group: GroupCoverage): GroupGap {
  const len = group.slotHave.length
  const missing: number[] = []
  for (let i = 0; i < len; i++) {
    if (!hasSlot(group, i)) missing.push(i)
  }
  if (missing.length === 0) return { kind: 'ok', missing }
  if (missing.length === len) return { kind: 'empty', missing }
  return { kind: 'partial', missing }
}

/** 某一组满不满足筛选条件（不含关键词）。 */
export function matchCoverageFilter(group: GroupCoverage, filter: CoverageFilter): boolean {
  switch (filter) {
    case 'all':
      return true
    case 'partial':
      return groupGap(group).kind !== 'ok'
    case 'empty':
      return groupGap(group).kind === 'empty'
    case 'tech':
      return !hasSlot(group, 1)
    case 'spec':
      return !hasSlot(group, 2)
    case 'part':
      return !hasSlot(group, 0)
  }
}

/** 筛选 + 关键词后的分组列表（保持后端给的页次顺序）。 */
export function filterCoverageGroups(
  groups: readonly GroupCoverage[],
  filter: CoverageFilter,
  keyword: string
): GroupCoverage[] {
  const query = parseQuery(keyword)
  return groups.filter((group) => {
    if (!matchCoverageFilter(group, filter)) return false
    if (query.length === 0) return true
    return matchesQuery(`${group.title} ${group.codes.join(' ')}`, query)
  })
}

export interface CoverageCounts {
  all: number
  partial: number
  empty: number
  tech: number
  spec: number
  part: number
}

export function coverageCounts(groups: readonly GroupCoverage[]): CoverageCounts {
  return {
    all: groups.length,
    partial: groups.filter((g) => groupGap(g).kind !== 'ok').length,
    empty: groups.filter((g) => groupGap(g).kind === 'empty').length,
    tech: groups.filter((g) => !hasSlot(g, 1)).length,
    spec: groups.filter((g) => !hasSlot(g, 2)).length,
    part: groups.filter((g) => !hasSlot(g, 0)).length
  }
}

export interface CoverageSummary {
  total: number
  any: number
  missing: number
  percent: number
  /** 所有编号 × 三栏里还空着的栏位总数。 */
  gapSlots: number
  /** 三栏齐全的分组数 / 待补分组数 / 一张都没挂的分组数。 */
  completeGroups: number
  partialGroups: number
  emptyGroups: number
}

export function coverageSummary(
  board: CoverageBoard | null | undefined,
  groups: readonly GroupCoverage[]
): CoverageSummary {
  if (!board) {
    return {
      total: 0,
      any: 0,
      missing: 0,
      percent: 0,
      gapSlots: 0,
      completeGroups: 0,
      partialGroups: 0,
      emptyGroups: 0
    }
  }
  const slotTotal = board.total * board.slotHave.length
  const haveTotal = board.slotHave.reduce((n, v) => n + v, 0)
  const gaps = groups.map((g) => groupGap(g))
  return {
    total: board.total,
    any: board.any,
    missing: board.missing,
    percent: Math.round(board.ratio * 100),
    gapSlots: Math.max(0, slotTotal - haveTotal),
    completeGroups: gaps.filter((g) => g.kind === 'ok').length,
    partialGroups: gaps.filter((g) => g.kind !== 'ok').length,
    emptyGroups: gaps.filter((g) => g.kind === 'empty').length
  }
}

/** 找到当前分组对应的校核总览行：优先按组键，退到品种编号。 */
export function findCheckRow(
  group: GroupCoverage | null | undefined,
  overview: readonly CheckOverview[]
): CheckOverview | null {
  if (!group) return null
  return (
    overview.find((row) => row.group === group.key) ??
    overview.find((row) => group.codes.includes(row.variety)) ??
    null
  )
}

export interface CheckSummary {
  total: number
  have: number
  missing: number
  percent: number
}

export function summarizeChecks(overview: readonly CheckOverview[]): CheckSummary {
  const total = overview.length
  const have = overview.filter((row) => row.hasFile).length
  return {
    total,
    have,
    missing: total - have,
    percent: total === 0 ? 0 : Math.round((have / total) * 100)
  }
}

/** 校核抽屉里的行：缺的排前面，再按组键排序，支持「只看缺的」+ 搜索。 */
export function filterCheckOverview(
  overview: readonly CheckOverview[],
  onlyMissing: boolean,
  keyword: string
): CheckOverview[] {
  const query = parseQuery(keyword)
  return overview
    .filter((row) => !onlyMissing || !row.hasFile)
    .filter((row) => query.length === 0 || matchesQuery(`${row.variety} ${row.group} ${row.name}`, query))
    .slice()
    .sort((a, b) => Number(a.hasFile) - Number(b.hasFile) || a.group.localeCompare(b.group))
}