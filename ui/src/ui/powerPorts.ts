/**
 * 电源链路的结构化上游端口引用（纯函数）：解析 `器件id:端口id`、列候选端口、给提示。
 *
 * 规则（与后端校验同一套口径）：
 * - 引用格式固定 `器件id:端口id`；器件 / 端口必须存在（不存在挡保存）；
 * - 适合当「电源上游」的端口角色是 供电 / 输出 / 双向；其它角色只提示不硬挡，
 *   因为有人会把开关的公共端、盒体的槽位端口当上游用。
 */

import type { DeviceRow, FunctionalPort } from '../api/harness'

/** 适合作为上游电源的来源端口角色。 */
export const SOURCE_PORT_ROLES = ['supply', 'out', 'bidirectional']

export const PORT_ROLE_LABELS: Record<string, string> = {
  'coil+': '线圈 +',
  'coil-': '线圈 −',
  common: '公共端',
  no: '常开',
  nc: '常闭',
  in: '输入',
  out: '输出',
  supply: '供电',
  load: '负载',
  ground: '地 / 搭铁',
  signal: '信号',
  comm: '通信',
  anode: '阳极 A',
  cathode: '阴极 K',
  bidirectional: '双向'
}

export interface SourcePortRef {
  deviceId: string
  portId: string
}

/** 拆 `器件id:端口id`；格式不对返回 null。 */
export function parsePortRef(raw?: string | null): SourcePortRef | null {
  const text = (raw ?? '').trim()
  const sep = text.indexOf(':')
  if (sep <= 0) return null
  const deviceId = text.slice(0, sep).trim()
  const portId = text.slice(sep + 1).trim()
  return deviceId && portId ? { deviceId, portId } : null
}

/** 组装引用值：`器件id:端口id`。 */
export function formatPortRef(deviceId: string, portId: string): string {
  return `${deviceId.trim()}:${portId.trim()}`
}

export function portRoleLabel(role: string): string {
  const key = (role ?? '').trim()
  return PORT_ROLE_LABELS[key] || key
}

export function isSourceRole(role: string): boolean {
  return SOURCE_PORT_ROLES.includes((role ?? '').trim())
}

function deviceTitle(device: DeviceRow): string {
  return (device.tag || '').trim() || device.id
}

export interface ResolvedSourcePort {
  value: string
  deviceId: string
  deviceTag: string
  deviceName: string
  deviceKind: string
  portId: string
  portName: string
  role: string
  roleLabel: string
  roleOk: boolean
  /** 端口角色当电源上游不合适时的提示（不挡保存）。 */
  warning?: string
}

/** 把一条 `器件id:端口id` 解析成可读信息；引用坏了 / 不存在返回 null（可用 `rawPortRefWarning` 给原因）。 */
export function resolveSourcePort(
  raw: string | null | undefined,
  devices: ReadonlyArray<DeviceRow>
): ResolvedSourcePort | null {
  const ref = parsePortRef(raw)
  if (!ref) return null
  const device = devices.find((item) => item.id === ref.deviceId)
  if (!device) return null
  const port = (device.functional?.ports ?? []).find((item) => item.id === ref.portId)
  if (!port) return null
  return buildResolved(device, port)
}

function buildResolved(device: DeviceRow, port: FunctionalPort): ResolvedSourcePort {
  const role = (port.role || '').trim()
  const roleOk = isSourceRole(role)
  const deviceTag = deviceTitle(device)
  const portName = (port.name || '').trim() || port.id
  const roleLabel = portRoleLabel(role)
  return {
    value: formatPortRef(device.id, port.id),
    deviceId: device.id,
    deviceTag,
    deviceName: (device.name || '').trim(),
    deviceKind: (device.functional?.kind || '').trim(),
    portId: port.id,
    portName,
    role,
    roleLabel,
    roleOk,
    warning: roleOk
      ? undefined
      : `${deviceTag}.${port.id} 的端口角色是「${roleLabel || '未设'}」，不是供电 / 输出端口；确认它真的往外供电`
  }
}

/** 引用本身的格式 / 存在性提示；引用有效返回空串。 */
export function rawPortRefWarning(
  raw: string | null | undefined,
  devices: ReadonlyArray<DeviceRow>
): string {
  const text = (raw ?? '').trim()
  if (!text) return ''
  const ref = parsePortRef(text)
  if (!ref) return `上游端口「${text}」格式不对：应为 器件id:端口id`
  const device = devices.find((item) => item.id === ref.deviceId)
  if (!device) return `上游端口指向不存在的器件：${ref.deviceId}`
  if (!(device.functional?.ports ?? []).some((port) => port.id === ref.portId)) {
    return `上游端口 ${ref.portId} 在器件 ${deviceTitle(device)} 里不存在`
  }
  return ''
}

export interface SourcePortOption extends ResolvedSourcePort {
  /** 下拉里的短标签：`BAT1.B+ 正极`。 */
  label: string
}

/** 所有器件的对外端口，供「上游端口」下拉选择；供电 / 输出端口排前面。 */
export function sourcePortOptions(
  devices: ReadonlyArray<DeviceRow>,
  options: { includeNonSource?: boolean } = {}
): SourcePortOption[] {
  const out: SourcePortOption[] = []
  for (const device of devices) {
    const kind = (device.functional?.kind || '').trim()
    // 没有功能定义、或功能定义里没有端口的器件没有可选端口
    if (!kind) continue
    for (const port of device.functional?.ports ?? []) {
      const resolved = buildResolved(device, port)
      if (!resolved.roleOk && !options.includeNonSource) continue
      out.push({ ...resolved, label: portOptionLabel(resolved) })
    }
  }
  return out.sort((a, b) => {
    if (a.roleOk !== b.roleOk) return a.roleOk ? -1 : 1
    return a.label.localeCompare(b.label, 'zh-Hans-CN')
  })
}

function portOptionLabel(item: ResolvedSourcePort): string {
  const head = `${item.deviceTag}.${item.portId}`
  const name = item.portName && item.portName !== item.portId ? ` ${item.portName}` : ''
  const role = item.roleLabel ? `（${item.roleLabel}）` : ''
  return `${head}${name}${role}`
}

/** 端口引用的显示文案：`BAT1.B+ 正极`；引用坏了原样显示并提示。 */
export function sourcePortLabel(
  raw: string | null | undefined,
  devices: ReadonlyArray<DeviceRow>
): string {
  const text = (raw ?? '').trim()
  if (!text) return ''
  const resolved = resolveSourcePort(text, devices)
  if (!resolved) return text
  return portOptionLabel(resolved)
}