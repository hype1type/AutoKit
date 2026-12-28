/**
 * 器件页的纯逻辑：筛选、分组、未挂器件/失效引用拆分。
 *
 * 这些判断都不依赖界面状态，单独成文件是为了能在 jsdom 之外直接测。
 */
import type { DeviceConnRow, DeviceRow, MateRow } from '../api/harness'
import { cloneFunctional, emptyFunctional } from './deviceFunctional'
import { buildPinRows, pinCounts } from './devicePins'

export const DEVICE_CATEGORIES = ['开关', '电机', '传感器', 'ECU', '继电器', '其他']
export const DEVICE_SYSTEMS = ['电源', '灯光', '信号', '底盘', '辅助']

export type DeviceGroupBy = '' | 'category' | 'systemTag'

/** 目录卡片上的就绪状态（与方案 A+ 侧栏的三档一致）。 */
export type DeviceStatus = 'ok' | 'warn' | 'issue'
export type DeviceStatusFilter = '' | DeviceStatus

export interface DeviceStatusInfo {
  status: DeviceStatus
  text: string
}

/**
 * 目录卡片状态：
 * - issue：既没有关联接插件，也没有任何逻辑连接（物理 / 逻辑都为空）；
 * - warn：功能端口未定义，或有端口既没绑孔位也没有逻辑连接；
 * - ok：所有端口都已通过孔位绑定或逻辑连接接通（含功能绑定搭铁点）。
 */
export function deviceStatusOf(row: DeviceConnRow): DeviceStatusInfo {
  const connectors = row.connectors ?? []
  const links = row.links ?? []
  const counts = pinCounts(buildPinRows(row.functional, row.bindings, links))
  if (counts.total === 0) return { status: 'warn', text: '未定义功能端口' }
  if (!connectors.length && !links.length && counts.bound === 0) {
    return { status: 'issue', text: '未建立连接' }
  }
  if (counts.unbound > 0) return { status: 'warn', text: `${counts.unbound} 个端口未连接` }
  return { status: 'ok', text: '已就绪' }
}

export function deviceStatusCounts(rows: DeviceConnRow[]): Record<'all' | DeviceStatus, number> {
  const counts: Record<'all' | DeviceStatus, number> = {
    all: rows.length,
    ok: 0,
    warn: 0,
    issue: 0
  }
  for (const row of rows) counts[deviceStatusOf(row).status] += 1
  return counts
}

export interface DeviceGroup {
  key: string
  label: string
  rows: DeviceConnRow[]
}

export function emptyDevice(): DeviceRow {
  return {
    id: '',
    tag: '',
    name: '',
    category: '',
    systemTag: '',
    location: '',
    coord: '',
    functional: emptyFunctional(),
    symbolId: '',
    remark: ''
  }
}

export function deviceToDraft(row: DeviceConnRow): DeviceRow {
  return {
    id: row.id,
    tag: row.tag,
    name: row.name,
    category: row.category,
    systemTag: row.systemTag,
    location: row.location,
    coord: row.coord,
    functional: row.functional ? cloneFunctional(row.functional) : emptyFunctional(),
    symbolId: row.symbolId ?? '',
    remark: row.remark
  }
}

function searchText(row: DeviceConnRow): string {
  const parts = [
    row.tag,
    row.name,
    row.category,
    row.systemTag,
    row.location,
    row.coord,
    row.remark,
    ...row.connectors.flatMap((item) => [item.harnessCode, item.code, item.name, item.model]),
    ...(row.links ?? []).flatMap((item) => [item.code, item.target, item.remark ?? ''])
  ]
  return parts.join(' ').toLowerCase()
}

export function filterDevices(
  rows: DeviceConnRow[],
  query: string,
  category = '',
  system = '',
  status: DeviceStatusFilter = ''
): DeviceConnRow[] {
  const word = query.trim().toLowerCase()
  return rows.filter((row) => {
    if (category && row.category !== category) return false
    if (system && row.systemTag !== system) return false
    if (status && deviceStatusOf(row).status !== status) return false
    return !word || searchText(row).includes(word)
  })
}

function groupLabel(row: DeviceConnRow, by: Exclude<DeviceGroupBy, ''>): string {
  const value = (by === 'category' ? row.category : row.systemTag).trim()
  if (value) return value
  return by === 'category' ? '未分类' : '未填系统'
}

export function groupDevices(rows: DeviceConnRow[], by: DeviceGroupBy): DeviceGroup[] {
  if (!by) return [{ key: '', label: '', rows }]

  const map = new Map<string, DeviceConnRow[]>()
  for (const row of rows) {
    const label = groupLabel(row, by)
    const bucket = map.get(label)
    if (bucket) bucket.push(row)
    else map.set(label, [row])
  }

  const fallback = by === 'category' ? '未分类' : '未填系统'
  const kind = by === 'category' ? DEVICE_CATEGORIES : DEVICE_SYSTEMS
  const labels = [...map.keys()].sort((a, b) => {
    if (a === fallback) return 1
    if (b === fallback) return -1
    const ia = kind.indexOf(a)
    const ib = kind.indexOf(b)
    if (ia >= 0 && ib >= 0) return ia - ib
    if (ia >= 0) return -1
    if (ib >= 0) return 1
    return a.localeCompare(b, 'zh')
  })

  return labels.map((label) => ({ key: label, label, rows: map.get(label) ?? [] }))
}

/**
 * 没挂器件不等于错（对接件 / 悬空端），但挂着已删器件要单独标出来。
 */
export function splitOrphans(
  orphans: MateRow[],
  devices: DeviceConnRow[]
): { unassigned: MateRow[]; broken: MateRow[] } {
  const ids = new Set(devices.map((item) => item.id))
  const unassigned: MateRow[] = []
  const broken: MateRow[] = []
  for (const item of orphans) {
    const deviceId = (item.deviceId ?? '').trim()
    if (deviceId && !ids.has(deviceId)) broken.push(item)
    else unassigned.push(item)
  }
  return { unassigned, broken }
}

/** 一个器件的接插件按所属线束分组（详情页按线束列出来）。 */
export function groupConnectors(connectors: MateRow[]): {
  harnessId: string
  harnessCode: string
  rows: MateRow[]
}[] {
  const map = new Map<string, { harnessId: string; harnessCode: string; rows: MateRow[] }>()
  for (const item of connectors) {
    const bucket = map.get(item.harnessId)
    if (bucket) bucket.rows.push(item)
    else {
      map.set(item.harnessId, {
        harnessId: item.harnessId,
        harnessCode: item.harnessCode,
        rows: [item]
      })
    }
  }
  return [...map.values()].sort((a, b) => a.harnessCode.localeCompare(b.harnessCode, 'zh'))
}