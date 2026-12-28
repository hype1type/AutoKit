/**
 * 显式逻辑导线页的纯规则：校验提示、端点文案与筛选。
 *
 * 保存时的最终校验仍在后端 `logical_wire_problems`（它是门）；这里只把同一套
 * 规则提前投影到界面，让每一行在点保存前就能看见哪一端没选、哪一对连重了。
 */
import type { LogicalWireRow } from '../api/harness'

export interface LogicalPortLike {
  id: string
  name?: string
  role?: string
}

export interface LogicalDeviceLike {
  id: string
  tag?: string
  name?: string
  functional?: { ports?: LogicalPortLike[] } | null
}

export interface LogicalWireFilter {
  query?: string
  /** 只看起点或终点落在这台器件上的导线。 */
  deviceId?: string
  onlyIssues?: boolean
}

export interface LogicalWireViewRow {
  wire: LogicalWireRow
  index: number
  issues: string[]
}

function text(value: unknown): string {
  return typeof value === 'string' ? value.trim() : ''
}

/** 四个端点字段都空 = 新加的空行；后端保存时会直接丢掉，不当作错误。 */
export function isBlankLogicalWire(wire: LogicalWireRow): boolean {
  return (
    text(wire.fromDevice) === '' &&
    text(wire.fromPort) === '' &&
    text(wire.toDevice) === '' &&
    text(wire.toPort) === ''
  )
}

export function logicalDeviceLabel(device: LogicalDeviceLike): string {
  const tag = text(device.tag) || text(device.id)
  const name = text(device.name)
  return name ? `${tag} · ${name}` : tag
}

export function logicalDeviceOptionLabel(device: LogicalDeviceLike): string {
  const tag = text(device.tag) || text(device.id)
  const name = text(device.name)
  return name ? `${tag} · ${name}` : tag
}

export function logicalPortOptionLabel(port: LogicalPortLike): string {
  const id = text(port.id)
  const name = text(port.name)
  return name && name !== id ? `${id} · ${name}` : id
}

/** 器件下拉候选：已不存在但被导线引用的当前值也保留，便于看见失效引用。 */
export function logicalDeviceOptions(
  devices: readonly LogicalDeviceLike[],
  current = ''
): Array<{ value: string; label: string }> {
  const sorted = [...devices].sort((a, b) =>
    (text(a.tag) || a.id).localeCompare(text(b.tag) || b.id, 'zh-Hans-CN')
  )
  const out = sorted.map((device) => ({
    value: device.id,
    label: logicalDeviceOptionLabel(device)
  }))
  if (current && !out.some((item) => item.value === current)) {
    out.unshift({ value: current, label: `${current}（器件已不存在）` })
  }
  return out
}

/** 端口下拉候选：同样保留已不存在的当前值，保存时才由后端拒绝。 */
export function logicalPortOptions(
  devices: readonly LogicalDeviceLike[],
  deviceId: string,
  current = ''
): Array<{ value: string; label: string }> {
  const device = devices.find((item) => item.id === deviceId)
  const out = (device?.functional?.ports ?? []).map((port) => ({
    value: port.id,
    label: logicalPortOptionLabel(port)
  }))
  if (current && !out.some((item) => item.value === current)) {
    out.unshift({ value: current, label: `${current}（端口不存在）` })
  }
  if (!deviceId) return current ? [{ value: current, label: current }] : []
  return out
}

export function logicalWireLabel(wire: LogicalWireRow, index: number): string {
  return text(wire.code) || text(wire.id) || `第 ${index + 1} 条`
}

/** 端点展示：`A1 · 电源.KL30 · B+`，不存在时也如实写出来，不装作能画。 */
export function logicalEndpointText(
  deviceId: string,
  portId: string,
  devices: readonly LogicalDeviceLike[]
): string {
  const id = text(deviceId)
  const port = text(portId)
  if (!id) return '未选器件'
  const device = devices.find((item) => item.id === id)
  if (!device) return `${id}（器件已不存在）`
  const label = logicalDeviceLabel(device)
  if (!port) return `${label} · 未选端口`
  const found = (device.functional?.ports ?? []).find((item) => item.id === port)
  if (!found) return `${label}.${port}（端口不存在）`
  return `${label}.${logicalPortOptionLabel(found)}`
}

/**
 * 每行一份问题清单（与后端 `logical_wire_problems` 同口径）：
 * 两端器件 / 端口必须存在、不能自己连自己、不能重复连同一对端口（方向不参与判重）。
 */
export function logicalWireIssues(
  wires: readonly LogicalWireRow[],
  devices: readonly LogicalDeviceLike[]
): string[][] {
  const deviceMap = new Map(devices.map((device) => [device.id, device]))
  const seen = new Map<string, number>()
  return wires.map((wire, index) => {
    if (isBlankLogicalWire(wire)) return []
    const label = logicalWireLabel(wire, index)
    const out: string[] = []
    let endpointBad = false
    const sides: Array<[string, string, string]> = [
      ['起点', text(wire.fromDevice), text(wire.fromPort)],
      ['终点', text(wire.toDevice), text(wire.toPort)]
    ]
    for (const [side, deviceId, portId] of sides) {
      const device = deviceMap.get(deviceId)
      if (!device) {
        out.push(`逻辑导线 ${label} 的${side}器件不存在：${deviceId || '（空）'}`)
        endpointBad = true
        continue
      }
      const ports = device.functional?.ports ?? []
      if (!portId || !ports.some((port) => port.id === portId)) {
        out.push(
          `逻辑导线 ${label} 的${side}端口 ${portId || '（空）'} 在器件 ${text(device.tag) || device.id} 里不存在`
        )
        endpointBad = true
      }
    }
    if (wire.fromDevice === wire.toDevice && wire.fromPort === wire.toPort) {
      out.push(`逻辑导线 ${label} 两端是同一个器件端口`)
      return out
    }
    if (endpointBad) return out
    const a = `${wire.fromDevice}.${wire.fromPort}`
    const b = `${wire.toDevice}.${wire.toPort}`
    const key = a <= b ? `${a}|${b}` : `${b}|${a}`
    if (seen.has(key)) {
      out.push(`逻辑导线 ${label} 重复连接了同一对端口（${a} ↔ ${b}）`)
    } else {
      seen.set(key, index)
    }
    return out
  })
}

export function logicalWireProblems(
  wires: readonly LogicalWireRow[],
  devices: readonly LogicalDeviceLike[]
): string[] {
  return logicalWireIssues(wires, devices).flat()
}

function wireSearchText(
  wire: LogicalWireRow,
  devices: readonly LogicalDeviceLike[]
): string {
  return [
    text(wire.code),
    text(wire.id),
    text(wire.remark),
    logicalEndpointText(wire.fromDevice, wire.fromPort, devices),
    logicalEndpointText(wire.toDevice, wire.toPort, devices)
  ]
    .join(' ')
    .toLowerCase()
}

/** 页面筛选：保留原下标（删除 / 编辑要落回草稿原数组）。 */
export function filterLogicalWires(
  wires: readonly LogicalWireRow[],
  devices: readonly LogicalDeviceLike[],
  issues: readonly string[][],
  filter: LogicalWireFilter
): LogicalWireViewRow[] {
  const query = text(filter.query).toLowerCase()
  const deviceId = text(filter.deviceId)
  const out: LogicalWireViewRow[] = []
  wires.forEach((wire, index) => {
    const rowIssues = issues[index] ?? []
    if (filter.onlyIssues && rowIssues.length === 0) return
    if (
      deviceId &&
      wire.fromDevice !== deviceId &&
      wire.toDevice !== deviceId
    ) {
      return
    }
    if (query && !wireSearchText(wire, devices).includes(query)) return
    out.push({ wire, index, issues: rowIssues })
  })
  return out
}