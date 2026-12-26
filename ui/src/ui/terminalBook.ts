/**
 * 端子代号书的纯逻辑：条目 → 规则、排序、筛选、检索。
 *
 * 放在这里而不是组件里，理由和 `signalRules.ts` 一样：这几段是「算错不报错、
 * 只表现为看起来差一点」的部分（排序乱一格、筛选漏一条），只有纯函数才钉得住。
 */
import {
  BUILTIN_RULES,
  type SignalRule,
  normSignal
} from './signalRules'
import type { TerminalBook, TerminalEntry } from '../api/terminal'

/**
 * 一册的条目 → 规则表，**后面接上内置 DIN 兜底**。
 *
 * 这就是用户要的「不严格」：先认自己的那册，认不出再按内置 DIN 认。
 * 顺序即优先级（`matchSignal` 先命中先返回），所以当前册要排在前面；
 * 代号重复的内置条目要剔掉，否则下拉里同一个代号出现两行、含义还不一样。
 */
export function rulesOf(book: TerminalBook | null): SignalRule[] {
  if (!book) return BUILTIN_RULES
  const own: SignalRule[] = book.entries.map((entry) => ({
    code: entry.code,
    standard: (entry.group ?? '').trim() || book.name?.trim() || book.id,
    aliases: entry.aliases ?? [],
    desc: (entry.name ?? '').trim(),
    kind: entry.kind || undefined,
    dir: entry.dir || undefined,
    // 磁盘上是 mm²（1.5），规则表里是 mm²×100（150）—— 孔位表的线径列认后者
    wire: typeof entry.wire === 'number' && entry.wire > 0 ? Math.round(entry.wire * 100) : null,
    note: entry.note || undefined
  }))
  const seen = new Set(own.map((r) => normSignal(r.code)))
  const fallback = BUILTIN_RULES.filter((r) => !seen.has(normSignal(r.code)))
  return [...own, ...fallback]
}

/** 某一册里有哪些分组，按条目顺序出现（下拉里分段用）。 */
export function groupNamesOf(book: TerminalBook | null): string[] {
  const out: string[] = []
  for (const entry of book?.entries ?? []) {
    const group = (entry.group ?? '').trim()
    if (!group || out.includes(group)) continue
    out.push(group)
  }
  return out
}

/**
 * 代号的自然排法：`1 < 2 < 7 < 15 < 15a < 30 < 77A`。
 *
 * 纯字典序会把 `15` 排到 `2` 前面（看着像没排序），按数字段比才像人排的。
 */
export function compareCode(a: string, b: string): number {
  const sa = String(a ?? '')
  const sb = String(b ?? '')
  const pa = sa.match(/^(\d*)(.*)$/)
  const pb = sb.match(/^(\d*)(.*)$/)
  const na = pa?.[1] ? Number(pa[1]) : Number.POSITIVE_INFINITY
  const nb = pb?.[1] ? Number(pb[1]) : Number.POSITIVE_INFINITY
  if (na !== nb) return na - nb
  return (pa?.[2] ?? sa).localeCompare(pb?.[2] ?? sb, 'zh-Hans-CN', { numeric: true })
}

/** 排过序的一份副本（不动入参：那是 store 里缓存的那份）。 */
export function sortedEntries(book: TerminalBook | null): TerminalEntry[] {
  return [...(book?.entries ?? [])].sort((a, b) => compareCode(a.code, b.code))
}

/** 检索命中的方式：`code` 正名 / `alias` 别名 / `name` 功能名里带这几个字。 */
export type HitHow = 'code' | 'alias' | 'name'

export interface EntryHit {
  entry: TerminalEntry
  how: HitHow
  /** 命中的那个写法（别名命中时是那个别名）。 */
  hit: string
}

/**
 * 在**一册**里检索（查询页用）。空的查询词返回全部（按代号排好）。
 *
 * 三种命中都算：代号、别名、功能名。功能名走「包含」—— 人是拿着一句「常电」
 * 来找代号，不是拿完整的功能名来的。
 */
export function searchEntries(book: TerminalBook | null, query: string): EntryHit[] {
  const list = sortedEntries(book)
  const raw = String(query ?? '').trim()
  if (!raw) return list.map((entry) => ({ entry, how: 'code', hit: entry.code ?? '' }))
  const key = normSignal(raw)
  const lower = raw.toLowerCase()
  const out: EntryHit[] = []
  for (const entry of list) {
    const code = String(entry.code ?? '')
    if (normSignal(code) === key) {
      out.push({ entry, how: 'code', hit: code })
      continue
    }
    const aliases = (entry.aliases ?? []).filter((a): a is string => typeof a === 'string')
    const alias = aliases.find((a) => normSignal(a) === key)
    if (alias) {
      out.push({ entry, how: 'alias', hit: alias })
      continue
    }
    if (
      String(entry.name ?? '').toLowerCase().includes(lower) ||
      code.toLowerCase().includes(lower) ||
      aliases.some((a) => a.toLowerCase().includes(lower))
    ) {
      out.push({ entry, how: 'name', hit: entry.name ?? code })
    }
  }
  return out
}

/** 条目里有没有写这个空白（保存前挡一下用；键重复由后端兜底报）。 */
export function blankCodeOf(entries: TerminalEntry[]): number {
  return entries.findIndex((e) => !(e.code ?? '').trim())
}

/** 一份新条目的出厂样子：复制字段比手写少漏。 */
export function blankEntry(group = ''): TerminalEntry {
  return { code: '', name: '', aliases: [], group, kind: '', dir: '', wire: null, note: '' }
}

/** 新建一册的本地草稿：先不落盘，填好第一条代号后点保存才生成文件。 */
export function newBookDraft(name = '新公司'): TerminalBook {
  return { id: '', name, source: '自定义', note: '', entries: [blankEntry()] }
}

/** 最小可导入示例（设置页「复制最小示例」与格式文档共用）。 */
export function minimalBookJson(): string {
  return JSON.stringify(
    {
      名称: 'XX 公司端子代号表',
      条目: [
        {
          代号: '30',
          名称: '常电电源',
          别名: ['KL30', 'B+'],
          分组: 'DIN 72552',
          类型: '电源',
          方向: '入',
          线径: 1.5,
          备注: '蓄电池正极直连'
        }
      ]
    },
    null,
    2
  )
}

/** 用户可编辑 / 外部导入共用的磁盘 JSON 格式（中文键，与 terminal-codes/*.json 一致）。 */
export function bookToJson(book: TerminalBook): string {
  return JSON.stringify(
    {
      格式版本: 1,
      id: book.id,
      名称: book.name ?? book.id,
      来源: book.source ?? '',
      备注: book.note ?? '',
      条目: (book.entries ?? []).map((entry) => ({
        代号: entry.code ?? '',
        名称: entry.name ?? '',
        别名: entry.aliases ?? [],
        分组: entry.group ?? '',
        类型: entry.kind ?? '',
        方向: entry.dir ?? '',
        线径: typeof entry.wire === 'number' ? entry.wire : null,
        备注: entry.note ?? ''
      }))
    },
    null,
    2
  )
}