/**
 * 接插件代号书的纯逻辑：归组、筛选、校验、中文键 JSON 导出 / 最小示例。
 */
import type { ConnectorCodeBook, ConnectorCodeEntry } from '../api/connectorCode'

/** 线束代号前缀（`CA01` / `CA-01` → `CA`）；非字母开头的代号归到空串。 */
export function codePrefix(code: string | undefined): string {
  return (code ?? '').trim().match(/^[A-Za-z]+/)?.[0]?.toUpperCase() ?? ''
}

/** 条目分组键：优先用条目自带的「分组」，留空时按代号前缀自动识别（不区分大小写）。 */
export function entryGroup(entry: { code?: string; group?: string }): string {
  const explicit = (entry.group ?? '').trim()
  if (explicit) return explicit.toUpperCase()
  return codePrefix(entry.code)
}

/** 分组名是不是 `CA` / `EN` 这类代号式写法（可去线束代号册里换中文名）。 */
function isCodeLikeGroup(group: string): boolean {
  return /^[A-Z0-9][A-Z0-9_-]*$/.test(group)
}

/** 代号尾部数字（`CA-01` → 1）；取不到返回最大安全整数，排在最后。 */
function trailingNumber(code: string): number {
  return Number(code.match(/\d+$/)?.[0] ?? Number.MAX_SAFE_INTEGER)
}

/** 用户习惯的线束分组顺序（CA / EN / EO / IP / RF / SO / DR）；其他前缀排在后面。 */
export const PREFIX_ORDER = ['CA', 'EN', 'EO', 'IP', 'RF', 'SO', 'DR'] as const

function prefixRank(prefix: string): number {
  const at = (PREFIX_ORDER as readonly string[]).indexOf(prefix)
  return at >= 0 ? at : PREFIX_ORDER.length
}

/** 排过序的一份副本：先按线束前缀顺序，再按代号里的数字（不动入参）。 */
export function sortedEntries(book: ConnectorCodeBook | null): ConnectorCodeEntry[] {
  return [...(book?.entries ?? [])].sort((a, b) => {
    const pa = entryGroup(a)
    const pb = entryGroup(b)
    const rank = prefixRank(pa) - prefixRank(pb)
    if (rank !== 0) return rank
    // 认不出前缀的（空串 → 归入「未分组」）排在其他分组之后
    if (!pa !== !pb) return pa ? -1 : 1
    if (pa !== pb) return pa.localeCompare(pb)
    const na = trailingNumber(a.code)
    const nb = trailingNumber(b.code)
    if (na !== nb) return na - nb
    return a.code.localeCompare(b.code, 'zh-Hans-CN', { sensitivity: 'base' })
  })
}

/** 当前册里出现过哪些分组（按习惯顺序；含显式「分组」字段）。 */
export function prefixOptions(entries: ConnectorCodeEntry[]): string[] {
  const seen = new Set<string>()
  for (const entry of entries) {
    const group = entryGroup(entry)
    if (group) seen.add(group)
  }
  return [...seen].sort((a, b) => {
    const rank = prefixRank(a) - prefixRank(b)
    return rank !== 0 ? rank : a.localeCompare(b)
  })
}

/** 筛选：`prefix`（分组键）空 = 全部分组；`query` 同时匹配代号 / 分组 / 名称 / 备注。 */
export function filterEntries(
  entries: ConnectorCodeEntry[],
  prefix: string,
  query: string
): ConnectorCodeEntry[] {
  const p = prefix.trim().toUpperCase()
  const q = query.trim().toLowerCase()
  return entries.filter((entry) => {
    if (p && entryGroup(entry) !== p) return false
    if (!q) return true
    return [entry.code ?? '', entryGroup(entry), entry.name ?? '', entry.note ?? '']
      .join(' ')
      .toLowerCase()
      .includes(q)
  })
}

/** 条目里有没有空代号（保存前挡一下）。 */
export function blankCodeOf(entries: ConnectorCodeEntry[]): number {
  return entries.findIndex((entry) => !(entry.code ?? '').trim())
}

/** 一条空条目。 */
export function blankEntry(): ConnectorCodeEntry {
  return { code: '', group: '', name: '', note: '' }
}

/** 新建一册的本地草稿：填好第一条代号再保存才落盘。 */
export function newBookDraft(name = '新公司'): ConnectorCodeBook {
  return { id: '', name, source: '自定义', note: '', entries: [blankEntry()] }
}

/** 按代号查当前册里的一条（接插件弹窗选号后回填名称用）。 */
export function findCodeEntry(
  entries: ConnectorCodeEntry[],
  code: string
): ConnectorCodeEntry | undefined {
  const key = code.trim().toLowerCase()
  if (!key) return undefined
  return entries.find((entry) => (entry.code ?? '').trim().toLowerCase() === key)
}

/** 接插件代号按「分组」分好的一组（大选择器左侧分类用）。 */
export interface ConnectorCodeGroup {
  /** 分组键：显式「分组」字段，或按代号前缀自动识别的 `CA`；认不出归到 `其他`。 */
  prefix: string
  /** 组名（线束代号册里的名称，如 `发动机舱线束`；自定义分组为空）。 */
  name: string
  /** 完整展示名（`CA 发动机舱线束` / `SO 线束` / `未分组` / 自定义分组名）。 */
  label: string
  entries: ConnectorCodeEntry[]
  /** 自定义分组名（不是 `CA` 这类代号式写法），左栏直接显示名字。 */
  custom?: boolean
}

export interface HarnessLabelSource {
  code: string
  name?: string
}

function harnessNameOf(prefix: string, harnessEntries: HarnessLabelSource[]): string {
  if (prefix === '其他') return '未分组'
  const harness = harnessEntries.find(
    (item) => (item.code ?? '').trim().toUpperCase() === prefix
  )
  return (harness?.name ?? '').trim()
}

/** 一条线束分组的展示名：优先线束代号册里的名称，缺了退回 `XX 线束`。 */
export function codeGroupLabel(prefix: string, harnessEntries: HarnessLabelSource[] = []): string {
  if (prefix === '其他') return '未分组'
  const harnessName = harnessNameOf(prefix, harnessEntries)
  return harnessName ? `${prefix} ${harnessName}` : `${prefix} 线束`
}

/**
 * 把接插件代号册整理成按「分组」排列的固定顺序：
 * 分组优先读条目的 `group`，没写就按代号前缀自动识别（`CA01` / `CA-01` → `CA`）；
 * CA / EN / EO / IP / RF / SO / DR 在前，其他分组按字母序排在后面；
 * 认不出分组的归到 `其他`（未分组）。组内按代号尾部数字排序。
 */
export function codeGroups(
  entries: ConnectorCodeEntry[],
  harnessEntries: HarnessLabelSource[] = []
): ConnectorCodeGroup[] {
  const groups = new Map<string, ConnectorCodeEntry[]>()
  for (const entry of sortedEntries({ id: '', entries })) {
    const key = entryGroup(entry) || '其他'
    const list = groups.get(key)
    if (list) list.push(entry)
    else groups.set(key, [entry])
  }
  return [...groups.entries()].map(([prefix, list]) => {
    if (prefix === '其他') {
      return { prefix, name: '未分组', label: '未分组', entries: list }
    }
    if (!isCodeLikeGroup(prefix)) {
      return { prefix, name: '', label: prefix, entries: list, custom: true }
    }
    const label = codeGroupLabel(prefix, harnessEntries)
    const name = harnessNameOf(prefix, harnessEntries) || '线束'
    return { prefix, name, label, entries: list }
  })
}

/** 最小可导入示例（设置页「复制最小示例」用）。 */
export function minimalBookJson(): string {
  return JSON.stringify(
    {
      名称: 'XX 公司接插件代号表',
      条目: [
        { 代号: 'CA-01', 分组: 'CA', 名称: '接仪表线束 1 线束连接器', 备注: '' },
        { 代号: 'EN01', 名称: '发动机控制模块线束连接器', 备注: '' }
      ]
    },
    null,
    2
  )
}

/** 导出成磁盘同款中文键 JSON（能直接再导入）。 */
export function bookToJson(book: ConnectorCodeBook): string {
  return JSON.stringify(
    {
      格式版本: 1,
      id: book.id,
      名称: book.name ?? book.id,
      来源: book.source ?? '',
      备注: book.note ?? '',
      条目: (book.entries ?? []).map((entry) => ({
        代号: entry.code ?? '',
        分组: entry.group ?? '',
        名称: entry.name ?? '',
        备注: entry.note ?? ''
      }))
    },
    null,
    2
  )
}