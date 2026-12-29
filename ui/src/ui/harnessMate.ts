/**
 * 配对与全路径的显示规则（纯函数，可单测；组件只管画）。
 *
 * 只有「怎么写给人看」这一件事，一条判断规则都不在这里：
 * 配对状态是后端算的（`MateState`），路径是后端追的（`trace_terminal`）。
 * 前端再推一遍就会出现「界面说已配对、导出的清单说单向」——两边都对不上时，
 * 人不知道该信哪个。
 */

import type { MateRow, TraceDoc, TraceHopRow } from '../api/harness'

/** 配对下拉里的一行：**编号在前**（图纸上认的是 `HX-0101.C02`），线束在后区分。 */
export function mateOptionLabel(row: MateRow): string {
  const code = row.code.trim() || row.id
  const harness = row.harnessCode.trim()
  return harness ? `${code} · 线束 ${harness}` : code
}

/** 配对件那句话：已配对显示对方在哪条线束，没配就别装成配对成功。 */
export function mateText(row: MateRow): string {
  switch (row.state) {
    case '已配对':
      return row.mateCode || '（对方没编号）'
    case '单向':
      return `${row.mateCode || '对方'}（只填了一头）`
    case '悬空':
      return '配对件不在任何线束里'
    default:
      return '未配对'
  }
}

/**
 * 状态的严重程度，决定用什么颜色。
 *
 * `单向` 是黄的不是红的：现实里常常只有一头有数据，它不是错，只是追不到底。
 * `悬空` 才是红的 —— 那条线束被删了，配对是坏的。
 */
export function mateTone(state: string): 'ok' | 'warn' | 'bad' | 'muted' {
  switch (state) {
    case '已配对':
      return 'ok'
    case '单向':
      return 'warn'
    case '悬空':
      return 'bad'
    default:
      return 'muted'
  }
}

/** 接插件用途：显式区分终端接插件 / 线束对线束的中间对接 / 悬空端。 */
export interface ConnectorPurposeInfo {
  key: 'device' | 'inline' | 'open'
  label: string
}

/**
 * 用途不新增落盘字段，从现有字段派生：
 * - 挂了器件 → 器件端；
 * - 没挂器件但填了配对件 → 中间对接；
 * - 两样都空 → 未挂器件（悬空端）。
 */
export function connectorPurpose(
  row: Pick<MateRow, 'deviceId' | 'mate'>
): ConnectorPurposeInfo {
  if ((row.deviceId ?? '').trim()) return { key: 'device', label: '器件端' }
  if ((row.mate ?? '').trim()) return { key: 'inline', label: '中间对接' }
  return { key: 'open', label: '未挂器件' }
}

/** 一条配对关系（互指只出现一次；单向 / 悬空 / 自指也保留，`b` 可能为空）。 */
export interface MatePairView {
  id: string
  state: string
  /** 双方都没挂器件且互指 = 线束对线束的中间对接。 */
  inline: boolean
  a: MateRow
  b: MateRow | null
  /** 两端填过的映射里优先取非空的一侧；空 = 按 1-1 / 信号名。 */
  pinMap: string
}

function mateTargetKey(mate: string): string {
  const raw = (mate ?? '').trim()
  if (!raw) return ''
  const at = raw.indexOf('/')
  if (at <= 0 || at === raw.length - 1) return ''
  const harness = raw.slice(0, at).trim()
  const connector = raw.slice(at + 1).trim()
  return harness && connector ? `${harness}/${connector}` : ''
}

/**
 * 把全部接插件按配对关系收成一对一对。
 *
 * 输入应当是全局接插件索引（`harnessCatalog()`）：配对是跨线束的，只看本束会
 * 把对方误判成悬空。互指只输出一次，顺序按两端 key 排好，界面不用再排序。
 */
export function connectorPairs(rows: MateRow[]): MatePairView[] {
  const byKey = new Map<string, MateRow>()
  for (const row of rows) byKey.set(row.key, row)
  const seen = new Set<string>()
  const pairs: MatePairView[] = []
  const sorted = [...rows].sort((left, right) => left.key.localeCompare(right.key))

  for (const row of sorted) {
    const raw = (row.mate ?? '').trim()
    if (!raw) continue
    const targetKey = mateTargetKey(raw)
    const target = targetKey ? byKey.get(targetKey) : undefined
    if (!target || targetKey === row.key) {
      pairs.push({
        id: `${targetKey === row.key ? 'self' : 'missing'}:${row.key}`,
        state: row.state || '悬空',
        inline: false,
        a: row,
        b: null,
        pinMap: row.pinMap.trim()
      })
      continue
    }
    const id = [row.key, target.key].sort().join('|')
    if (seen.has(id)) continue
    seen.add(id)
    const a = row.key <= target.key ? row : target
    const b = a === row ? target : row
    const state = row.state || '未配对'
    pairs.push({
      id,
      state,
      inline:
        state === '已配对' &&
        !(a.deviceId ?? '').trim() &&
        !(b.deviceId ?? '').trim(),
      a,
      b,
      pinMap: a.pinMap.trim() || b.pinMap.trim()
    })
  }

  return pairs
}

/** 对接关系写成一句话：`HX-0101.C01 ↔ HX-0102.C02`。 */
export function matePairLabel(pair: MatePairView): string {
  const left = mateOptionLabel(pair.a)
  if (!pair.b) return `${left} → ${pair.a.mate || '未填配对件'}`
  return `${left} ↔ ${mateOptionLabel(pair.b)}`
}

/** 孔号映射给表里显示：空就是 1-1（不写不等于没有对应关系）。 */
export function pinMapText(row: Pick<MateRow, 'pinMap'>): string {
  return row.pinMap.trim() || '1-1'
}

/** 一站写成一句话：`HX-0101.C02 孔 1 KL30`。 */
export function hopText(hop: TraceHopRow): string {
  const parts = [hop.connector]
  parts.push(`孔 ${hop.pin}`)
  const signal = hop.signal.trim()
  parts.push(signal || '（无端子代号）')
  return parts.join(' ')
}

/** 这一站是怎么过来的：导线带来的写线号，穿过配对件的写明「配对」。 */
export function hopVia(hop: TraceHopRow): string {
  if (hop.viaMate) return '配对'
  return hop.wire.trim() ? `导线 ${hop.wire}` : '起点'
}

/** 路径跨了几条线束（不是几站）。 */
export function harnessCount(trace: TraceDoc): number {
  return new Set(trace.hops.map((hop) => hop.harness)).size
}

/**
 * 一句话概括，用于按钮旁边那行小字。
 *
 * 断了要**照样说清楚**：`4 站 / 跨 2 条线束 · 在 XX 断了`。
 * 只写站数会让人以为追到底了。
 */
export function traceSummary(trace: TraceDoc): string {
  if (!trace.hops.length) return trace.notes[0] ?? '这根端子没有可追的路径'
  const head = `${trace.hops.length} 站 / 跨 ${harnessCount(trace)} 条线束`
  if (!trace.notes.length) return head
  return `${head} · ${trace.notes[0]}`
}
