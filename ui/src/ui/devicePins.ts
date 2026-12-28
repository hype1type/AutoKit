/**
 * 器件页「引脚与连接」的纯逻辑：端口行、绑定汇总、筛选、文案换算。
 *
 * 图（符号映射图）和表（绑定明细）都吃 `buildPinRows()` 的同一份结果，
 * 避免「图上连了、表里没有」这种两边各算一遍才会出现的错。
 */
import type {
  DeviceBindingRow,
  DeviceFunctional,
  DeviceLinkRow,
  FunctionalPort,
  MateRow
} from '../api/harness'
import { PORT_ROLES, groundPortId } from './deviceFunctional'
import { WIRE_COLOR_CODES } from './harnessWire'

export interface DevicePinRow {
  port: FunctionalPort
  roleText: string
  /** 该端口在孔位表里绑定的全部孔（一个端口可并多个孔）。 */
  bindings: DeviceBindingRow[]
  /** 逻辑连接：显式逻辑导线、电源上游端口、功能绑定的接地点。 */
  links: DeviceLinkRow[]
  primary: DeviceBindingRow | null
  /** 有物理孔位绑定或逻辑连接即为已连接。 */
  bound: boolean
  extraCount: number
}

export type PinFilter = 'all' | 'unbound'

export function roleLabel(role: string): string {
  const key = (role ?? '').trim()
  if (!key) return '未定角色'
  return PORT_ROLES.find((item) => item.value === key)?.label ?? key
}

export function buildPinRows(
  functional: DeviceFunctional | undefined,
  bindings: DeviceBindingRow[] | undefined,
  links: DeviceLinkRow[] | undefined = []
): DevicePinRow[] {
  const list = bindings ?? []
  const linkList = links ?? []
  const groundBound = (functional?.kind ?? '').trim() === 'ground' && !!groundPortId(functional)
  const groundPort = groundBound ? groundPortId(functional) : ''
  return (functional?.ports ?? []).map((port) => {
    const matched = list.filter((item) => item.port === port.id)
    const matchedLinks = linkList.filter((item) => item.port === port.id)
    return {
      port,
      roleText: roleLabel(port.role),
      bindings: matched,
      links: matchedLinks,
      primary: matched[0] ?? null,
      bound:
        matched.length > 0 ||
        matchedLinks.length > 0 ||
        (groundBound && port.id === groundPort),
      extraCount: Math.max(0, matched.length - 1)
    }
  })
}

/** 逻辑连接来源的短标签。 */
export function linkSourceLabel(source: string): string {
  if (source === 'ground') return '搭铁点'
  if (source === 'upstream') return '上游'
  return '逻辑导线'
}

/** 「逻辑导线 W01 → FU1.IN」/「上游 → 保险丝 F01」/「搭铁点 → 接地点 G1」。 */
export function linkLabel(link: DeviceLinkRow): string {
  const arrow = link.direction === 'in' ? '←' : '→'
  const head = link.code ? `${linkSourceLabel(link.source)} ${link.code}` : linkSourceLabel(link.source)
  return `${head} ${arrow} ${link.target || '未命名目标'}`
}

/** 列表里的连接摘要：物理孔位优先，没有物理绑定时给逻辑连接。 */
export function connectionSummary(row: DevicePinRow): string {
  if (row.primary) return bindingLabel(row)
  if (row.links.length) {
    const first = linkLabel(row.links[0])
    return row.links.length > 1 ? `${first} 等 ${row.links.length} 处` : first
  }
  return '未连接'
}

export function filterPinRows(rows: DevicePinRow[], filter: PinFilter): DevicePinRow[] {
  return filter === 'unbound' ? rows.filter((row) => !row.bound) : rows
}

export function pinCounts(rows: DevicePinRow[]): { total: number; bound: number; unbound: number } {
  const bound = rows.filter((row) => row.bound).length
  return { total: rows.length, bound, unbound: rows.length - bound }
}

/** 「CA-01 · 孔 2」，多绑定时带「等 N 处」。 */
export function bindingLabel(row: DevicePinRow): string {
  const primary = row.primary
  if (!primary) return '未绑定'
  const base = `${primary.connectorCode || primary.connectorId} · 孔 ${primary.pin}`
  return row.extraCount > 0 ? `${base} 等 ${row.bindings.length} 处` : base
}

/** 导线颜色简写：`BK 黑` / `BK/W 黑/白`；空色返回空串。 */
export function wireColorText(color: string, color2 = ''): string {
  const main = (color ?? '').trim()
  const second = (color2 ?? '').trim()
  if (!main && !second) return ''
  const codeMain = WIRE_COLOR_CODES[main] ?? main
  const labelMain = main ? `${codeMain} ${main}` : codeMain
  if (!second) return labelMain
  const codeSecond = WIRE_COLOR_CODES[second] ?? second
  return `${codeMain}/${codeSecond} ${main || '?'}/${second}`
}

/** 线径 `mm² × 100` → `1.5`；空给空串。 */
export function gaugeText(gauge: number | null | undefined): string {
  if (gauge === null || gauge === undefined) return ''
  const value = gauge / 100
  return Number.isInteger(value) ? `${value}.0` : String(Math.round(value * 100) / 100)
}

/** 端口对应要跳去的接插件：已绑定按「线束 + 接插件 id」找；未绑定只在唯一接插件时给目标。 */
export function bindingTarget(
  connectors: MateRow[],
  row: DevicePinRow | null
): MateRow | null {
  if (!row) return null
  const primary = row.primary
  if (primary) {
    return (
      connectors.find(
        (item) => item.harnessId === primary.harnessId && item.id === primary.connectorId
      ) ?? null
    )
  }
  return connectors.length === 1 ? connectors[0] : null
}