/**
 * 端子查询页（三栏索引）的纯逻辑：分组 / 类型统计、筛选、分组分段与同组相关条目。
 *
 * 放这里而不是组件里，理由和 `terminalBook.ts` 一样：分组计数、类型排序、筛选漏一条
 * 都不会报错，只会让人在真机上觉得「这个筛选不太准」。只有纯函数能钉住。
 */
import type { TerminalBook, TerminalEntry } from '../api/terminal'
import { sortedEntries, type EntryHit } from './terminalBook'

/** 筛选器里表示「不限制」的取值（分组 / 类型共用）。 */
export const ALL = 'all'

/** 条目没有填分组时归到这一档，保证它还能被筛选到。 */
export const UNGROUPED = '未分组'

/** 类型的展示顺序：常见的四类在前，其余按第一次出现的顺序排在后面。 */
export const KIND_ORDER: readonly string[] = ['电源', '信号', '接地', '总线']

/** 分组色点一共几档（与 `tokens.css` 的 `--tag-tone-*` 对应）。 */
export const GROUP_TONES = 5

export interface GroupStat {
  name: string
  count: number
}

export interface KindStat {
  name: string
  count: number
}

export interface TerminalFilter {
  group: string
  kind: string
}

export interface HitSection {
  name: string
  hits: EntryHit[]
}

/** 一条条目属于哪个分组（空分组归「未分组」）。 */
export function groupNameOf(entry: TerminalEntry): string {
  return (entry.group ?? '').trim() || UNGROUPED
}

/** 一册有哪些分组、各几条，按条目里第一次出现的顺序。 */
export function groupStatsOf(book: TerminalBook | null): GroupStat[] {
  const stats: GroupStat[] = []
  const index = new Map<string, GroupStat>()
  for (const entry of book?.entries ?? []) {
    const name = groupNameOf(entry)
    const stat = index.get(name)
    if (stat) {
      stat.count += 1
    } else {
      const next: GroupStat = { name, count: 1 }
      index.set(name, next)
      stats.push(next)
    }
  }
  return stats
}

/** 某个分组对应的色点档位（0–4，找不到时退回第一档）。 */
export function groupToneOf(name: string, groups: GroupStat[]): number {
  const at = groups.findIndex((group) => group.name === name)
  return (at < 0 ? 0 : at) % GROUP_TONES
}

/** 一册填写了哪些类型、各几条；空类型不计，常见类型排在前面。 */
export function kindStatsOf(book: TerminalBook | null): KindStat[] {
  const stats: KindStat[] = []
  const index = new Map<string, KindStat>()
  for (const entry of book?.entries ?? []) {
    const name = (entry.kind ?? '').trim()
    if (!name) continue
    const stat = index.get(name)
    if (stat) {
      stat.count += 1
    } else {
      const next: KindStat = { name, count: 1 }
      index.set(name, next)
      stats.push(next)
    }
  }
  const order = (name: string): number => {
    const at = KIND_ORDER.indexOf(name)
    return at < 0 ? KIND_ORDER.length : at
  }
  return stats.sort((a, b) => order(a.name) - order(b.name))
}

/** 在检索结果上再套分组 / 类型筛选（筛选为 `ALL` 表示不限制这一项）。 */
export function filterHits(hits: EntryHit[], filter: TerminalFilter): EntryHit[] {
  const groupOn = filter.group !== ALL
  const kindOn = filter.kind !== ALL
  if (!groupOn && !kindOn) return hits
  return hits.filter((hit) => {
    if (groupOn && groupNameOf(hit.entry) !== filter.group) return false
    if (kindOn && (hit.entry.kind ?? '').trim() !== filter.kind) return false
    return true
  })
}

/**
 * 把检索结果按分组归段（空组不出现）。
 *
 * 分组顺序按 `groups`（即一册里第一次出现的顺序），组内保留传入 hits 的顺序
 * （空查询词时是代号顺序）；分组统计万一没覆盖到的命中也会补在最后，不丢条目。
 */
export function sectionHits(hits: EntryHit[], groups: GroupStat[]): HitSection[] {
  const buckets = new Map<string, EntryHit[]>()
  for (const hit of hits) {
    const name = groupNameOf(hit.entry)
    const bucket = buckets.get(name)
    if (bucket) bucket.push(hit)
    else buckets.set(name, [hit])
  }
  const out: HitSection[] = []
  const seen = new Set<string>()
  for (const group of groups) {
    const bucket = buckets.get(group.name)
    if (!bucket?.length) continue
    out.push({ name: group.name, hits: bucket })
    seen.add(group.name)
  }
  for (const [name, bucket] of buckets) {
    if (!seen.has(name) && bucket.length) out.push({ name, hits: bucket })
  }
  return out
}

/** 同一分组里的其他代号（不含选中的那条），按代号自然顺序，取前 `limit` 条。 */
export function siblingEntries(
  book: TerminalBook | null,
  active: TerminalEntry | null,
  limit = 4
): TerminalEntry[] {
  if (!active || limit <= 0) return []
  const group = groupNameOf(active)
  return sortedEntries(book)
    .filter((entry) => entry.code !== active.code && groupNameOf(entry) === group)
    .slice(0, limit)
}