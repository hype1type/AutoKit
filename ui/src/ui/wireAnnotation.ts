/**
 * 导线标注与降级规则（2.4 / 0.2 AN-01～AN-05）。
 *
 * 完整型 `W0001 0.75 R KL30`：线号 → 截面积（两位小数）→ 颜色代号（双色 R/W）→ 信号名。
 * 空间不够按级降：
 * - L0 完整
 * - L1 省信号名
 * - L2 只留线号（其余查导线表）
 * - L3 指向导线表行号 `→WT-n`
 * 线号本身永不截断；截面积固定两位小数。
 */

import { WIRE_COLOR_CODES } from './harnessWire'

export interface WireAnnotationSource {
  no: string
  /** 截面积 ×100 的整数；null = 未填。 */
  size: number | null
  color: string
  color2?: string
  signal?: string
  /** 导线表行号（1 起），用于 L3 降级。 */
  tableRow?: number
}

export interface WireAnnotationLevels {
  /** L0 完整型。 */
  full: string
  /** L1 省信号名。 */
  short: string
  /** L2 只留线号。 */
  wireOnly: string
  /** L3 指向导线表行号。 */
  tableRef: string
  /** 线号是否缺号（DRC 提示用，不拿临时编号顶）。 */
  missingNo: boolean
}

/** AN-03：截面积固定两位小数；未知写 `?`。 */
export function wireSizeText(size: number | null): string {
  if (size === null || !Number.isFinite(size)) return '?'
  return (size / 100).toFixed(2)
}

/** AN-02：图面颜色代号；未知 `?`；双色 `R/W`。 */
export function wireColorCode(color: string, color2 = ''): string {
  const code = (value: string): string => {
    const key = value.trim()
    if (key === '') return ''
    if (key.startsWith('#') || key === '?' || /^[A-Z]{1,2}$/.test(key)) return key
    return WIRE_COLOR_CODES[key] ?? '?'
  }
  const parts = [code(color), code(color2)].filter((item) => item !== '')
  return parts.length > 0 ? parts.join('/') : '?'
}

/** 生成 L0～L3 四档标注文本。 */
export function buildWireAnnotation(source: WireAnnotationSource): WireAnnotationLevels {
  const no = (source.no ?? '').trim()
  const missingNo = no === '' || no === '—'
  const wireNo = missingNo ? '（缺线号）' : no
  const size = wireSizeText(source.size)
  const code = wireColorCode(source.color, source.color2 ?? '')
  const signal = (source.signal ?? '').trim()
  const short = `${wireNo} ${size} ${code}`
  const full = signal !== '' ? `${short} ${signal}` : short
  const tableRow = source.tableRow !== undefined && source.tableRow > 0 ? source.tableRow : 0
  return {
    full,
    short,
    wireOnly: wireNo,
    tableRef: tableRow > 0 ? `→WT-${tableRow}` : wireNo,
    missingNo
  }
}

/** 估算图面文本像素宽：中文按 1 个字宽、西文/数字按 0.56 个字宽（偏保守）。 */
export function annotationWidth(text: string, fontPx = 10): number {
  let units = 0
  for (const ch of text) {
    const code = ch.codePointAt(0) ?? 0
    units += code > 0x2e80 ? 1 : 0.56
  }
  return units * fontPx
}

/** 图面标签拆成两行：第一行线号，第二行规格 / 颜色 / 信号；没有后续信息时保持一行。 */
export function wireLabelLines(text: string): string[] {
  const trimmed = text.trim()
  const match = trimmed.match(/^(\S+)\s+(.+)$/s)
  return match ? [match[1], match[2].trim()] : [trimmed]
}

/** 标签外框尺寸（路由避让与边组件共用同一份口径，避免实际文字框和避让框不一致）。 */
export function wireLabelSize(
  text: string,
  fontPx = 10
): { width: number; height: number; lines: string[] } {
  const lines = wireLabelLines(text)
  const width = Math.max(30, ...lines.map((line) => annotationWidth(line, fontPx) + 12))
  return { width, height: lines.length > 1 ? 28 : 18, lines }
}

/** AN-05：按可用宽度选最高等级；仍放不下就落到导线表行号。 */
export function fitWireAnnotation(levels: WireAnnotationLevels, maxWidth: number, fontPx = 10): string {
  if (annotationWidth(levels.full, fontPx) <= maxWidth) return levels.full
  if (annotationWidth(levels.short, fontPx) <= maxWidth) return levels.short
  if (annotationWidth(levels.wireOnly, fontPx) <= maxWidth) return levels.wireOnly
  return levels.tableRef
}

/** 按最大宽度截断信号名（只允许尾部省略号，线号与截面积不动）。 */
export function truncateSignal(text: string, maxWidth: number, fontPx = 10): string {
  if (annotationWidth(text, fontPx) <= maxWidth) return text
  let out = ''
  for (const ch of text) {
    if (annotationWidth(`${out}${ch}…`, fontPx) > maxWidth) break
    out += ch
  }
  return out === '' ? '…' : `${out}…`
}