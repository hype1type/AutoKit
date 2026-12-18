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
