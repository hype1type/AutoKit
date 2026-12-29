/**
 * 接线图「逻辑投影」：把统一端点绑定与显式逻辑导线的物理路径投到单只接插件的图纸上。
 *
 * 这里只做只读派生，不改物理数据，也不改线束图：
 * - 每个孔位 → 绑定的器件端口 / 保险丝 / 搭铁，以及经过它的逻辑导线；
 * - 每条相关的显式逻辑导线 → 在接线图底部画出它的物理实现路径。
 * 线束图仍保持纯物理，逻辑导线只在接线图和逻辑导线页出现。
 */

import type {
  ConnectorRow,
  DeviceRow,
  HarnessDoc,
  LogicalWireRow,
  PinRow,
  PinSetRow,
  PowerDoc
} from '../api/harness'
import { buildEndpointBindings, type EndpointBinding } from './circuitBindings'
import { isBlankLogicalWire } from './logicalWires'
import {
  logicalWirePathSummary,
  type LogicalPathStatus,
  type LogicalPathStep,
  type LogicalWirePath
} from './logicalWirePath'
import { devicePortKey, parseDevicePortKey } from './schematicTopology'

export type ProjectedMarkTone = 'port' | 'fuse' | 'ground' | 'logical' | 'dangling'

export type ProjectedAssociationKind = 'port' | 'fuse' | 'ground' | 'logical'

export interface ProjectedPinAssociation {
  kind: ProjectedAssociationKind
  /** 短标签，画在孔位行旁的小标里：`ECU.A1` / `F01 OUT` / `G1` / `L01`。 */
  label: string
  /** 悬停 / 右侧详情用的完整说明。 */
  detail: string
  dangling: boolean
  wireId?: string
  wireCode?: string
}

export interface ProjectedPinMark {
  pin: string
  associations: ProjectedPinAssociation[]
  /** 小标里的压缩文字（会按图纸列宽截断）。 */
  marker: string
  /** 小标的完整悬停文字。 */
  markerDetail: string
  tone: ProjectedMarkTone
}

export interface ProjectedLogicalWire {
  wireId: string
  code: string
  status: LogicalPathStatus
  summary: string
  fromLabel: string
  toLabel: string
  endpoints: string
  steps: LogicalPathStep[]
  notes: string[]
  /** 该逻辑导线物理路径经过当前接插件的孔号（升序）。 */
  hitPins: string[]
}

export interface SchematicProjection {
  harnessId: string
  connectorId: string
  /** 只有带绑定 / 逻辑关联的孔位才有条目。 */
  pins: Record<string, ProjectedPinMark>
  logicalWires: ProjectedLogicalWire[]
  bindingCount: number
  logicalCount: number
}

export interface SchematicProjectionInput {
  harnessId: string
  connectorId: string
  harness: HarnessDoc | null | undefined
  devices?: readonly DeviceRow[]
  power?: PowerDoc | null
  logicalWires?: readonly LogicalWireRow[]
  logicalPaths?: readonly LogicalWirePath[]
}

function text(value: unknown): string {
  return typeof value === 'string' ? value.trim() : ''
}

function defaultPins(set: PinSetRow): PinRow[] {
  const first = Object.values(set.configs ?? {})[0]
  return Array.isArray(first) ? first : []
}

function pinCompare(a: string, b: string): number {
  const na = Number(a)
  const nb = Number(b)
  if (Number.isFinite(na) && Number.isFinite(nb) && na !== nb) return na - nb
  return a.localeCompare(b, 'zh-Hans-CN', { numeric: true })
}

function emptyPower(): PowerDoc {
  return {
    fuses: [],
    grounds: [],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  }
}

function splitKey(raw: string, prefix: string): string[] {
  if (!raw.startsWith(prefix)) return []
  return raw.slice(prefix.length).split(':')
}

function portLabelOf(
  key: string,
  devices: readonly DeviceRow[]
): { label: string; portId: string; deviceId: string } {
  // 与 parseDevicePortKey 同口径：端口 id 里允许带冒号（旧数据兼容）。
  const parsed = parseDevicePortKey(key)
  const deviceId = text(parsed?.deviceId)
  const portId = text(parsed?.portId)
  if (!deviceId || !portId) return { label: key, portId: '', deviceId: '' }
  const device = devices.find((item) => item.id === deviceId)
  return { label: `${text(device?.tag) || deviceId}.${portId}`, portId, deviceId }
}

function fuseLabelOf(key: string, power: PowerDoc | null | undefined): string {
  const parts = splitKey(key, 'fuse:')
  const fuseId = text(parts[0])
  const terminal = text(parts[1]).toUpperCase() || 'OUT'
  if (!fuseId) return key
  const use = (power?.fuses ?? []).find((item) => item.fuse.id === fuseId)
  return `${text(use?.fuse.code) || fuseId} ${terminal}`
}

function groundLabelOf(key: string, power: PowerDoc | null | undefined): string {
  const id = text(splitKey(key, 'ground:')[0])
  if (!id) return key
  const use = (power?.grounds ?? []).find((item) => item.ground.id === id)
  return text(use?.ground.code) || id
}

function bindingAssociation(
  binding: EndpointBinding,
  devices: readonly DeviceRow[],
  power: PowerDoc | null | undefined
): ProjectedPinAssociation {
  if (binding.kind === 'pin-device-port') {
    const info = portLabelOf(binding.toKey, devices)
    return {
      kind: 'port',
      label: info.label,
      detail: `孔位绑定器件端口 · ${binding.detail}`,
      dangling: binding.status === 'dangling'
    }
  }
  if (binding.kind === 'pin-fuse') {
    return {
      kind: 'fuse',
      label: fuseLabelOf(binding.toKey, power),
      detail: `孔位绑定保险丝 · ${binding.detail}`,
      dangling: binding.status === 'dangling'
    }
  }
  return {
    kind: 'ground',
    label: groundLabelOf(binding.toKey, power),
    detail: `孔位绑定搭铁点 · ${binding.detail}`,
    dangling: binding.status === 'dangling'
  }
}

function endpointPortKey(wire: LogicalWireRow, side: 'from' | 'to'): string {
  const device = text(side === 'from' ? wire.fromDevice : wire.toDevice)
  const port = text(side === 'from' ? wire.fromPort : wire.toPort)
  return device && port ? devicePortKey(device, port) : ''
}

function logicalEndpointLabel(
  wire: LogicalWireRow,
  side: 'from' | 'to',
  devices: readonly DeviceRow[]
): string {
  const deviceId = text(side === 'from' ? wire.fromDevice : wire.toDevice)
  const portId = text(side === 'from' ? wire.fromPort : wire.toPort)
  if (!deviceId && !portId) return '未选'
  const device = devices.find((item) => item.id === deviceId)
  const tag = text(device?.tag) || deviceId || '未选器件'
  return portId ? `${tag}.${portId}` : tag
}

function logicalWireOfPath(
  wire: LogicalWireRow,
  path: LogicalWirePath,
  hitPins: string[],
  devices: readonly DeviceRow[]
): ProjectedLogicalWire {
  const code = text(wire.code) || text(path.wireCode) || text(wire.id)
  const fromLabel = logicalEndpointLabel(wire, 'from', devices)
  const toLabel = logicalEndpointLabel(wire, 'to', devices)
  const steps = path.steps
  const first = steps[0]?.label || fromLabel
  const last = steps[steps.length - 1]?.label || toLabel
  return {
    wireId: text(wire.id) || path.wireId,
    code,
    status: path.status,
    summary: logicalWirePathSummary(path),
    fromLabel,
    toLabel,
    endpoints: `${first} → ${last}`,
    steps,
    notes: path.notes,
    hitPins
  }
}

/**
 * 生成当前接插件图纸的逻辑投影。
 *
 * `logicalPaths` 必须和 `logicalWires` 同源（已由 `deriveLogicalWirePaths` 推导）；
 * 缺路径的导线不会强行显示，避免把读取失败误报成「仅逻辑连接」。
 */
export function buildSchematicProjection(
  input: SchematicProjectionInput
): SchematicProjection | null {
  const harness = input.harness
  const connectorId = text(input.connectorId)
  const harnessId = text(input.harnessId) || text(harness?.id)
  if (!harness || !harnessId || !connectorId) return null
  const connector: ConnectorRow | undefined = (harness.connectors ?? []).find(
    (item) => item.id === connectorId
  )
  if (!connector) return null
  const pinSet = (harness.pins ?? []).find((set) => set.connector === connectorId)
  const pinRows = pinSet ? defaultPins(pinSet) : []
  const devices = input.devices ?? []
  const logicalWires = (input.logicalWires ?? []).filter((wire) => !isBlankLogicalWire(wire))
  const pathsByWire = new Map<string, LogicalWirePath>()
  for (const path of input.logicalPaths ?? []) {
    const id = text(path.wireId)
    if (id && !pathsByWire.has(id)) pathsByWire.set(id, path)
  }

  const bindings = buildEndpointBindings({
    harness,
    power: input.power ?? emptyPower(),
    devices: [...devices]
  })
  const bindingsByPin = new Map<string, EndpointBinding[]>()
  /** 当前接插件孔位 → 对应器件端口；只收 bound 绑定，供逻辑导线关联用。 */
  const portToPins = new Map<string, string[]>()
  for (const binding of bindings) {
    if (binding.fromKind !== 'pin') continue
    const parts = splitKey(binding.fromKey, 'pin:')
    if (parts.length < 2) continue
    const pinNo = text(parts[parts.length - 1])
    const pinConnector = text(parts.slice(0, -1).join(':'))
    if (!pinNo || pinConnector !== connectorId) continue
    const list = bindingsByPin.get(pinNo) ?? []
    list.push(binding)
    bindingsByPin.set(pinNo, list)
    if (binding.kind === 'pin-device-port' && binding.status === 'bound') {
      const pins = portToPins.get(binding.toKey) ?? []
      if (!pins.includes(pinNo)) pins.push(pinNo)
      portToPins.set(binding.toKey, pins)
    }
  }

  const projectedLogical: ProjectedLogicalWire[] = []
  for (const wire of logicalWires) {
    const wireId = text(wire.id)
    if (!wireId) continue
    const path = pathsByWire.get(wireId)
    if (!path) continue
    const hits = new Set<string>()
    for (const step of path.steps) {
      if (
        step.kind === 'pin' &&
        step.harnessId === harnessId &&
        step.connectorId === connectorId &&
        text(step.pin)
      ) {
        hits.add(text(step.pin))
      }
    }
    // 物理路径没贯通（partial / logical）时 steps 为空，但端点端口仍可能就绑在本接插件孔位上；
    // 这时也要把逻辑导线挂到该孔位和底部投影里，让人看到「它为什么还没贯通」。
    for (const key of [endpointPortKey(wire, 'from'), endpointPortKey(wire, 'to')]) {
      if (!key) continue
      for (const pinNo of portToPins.get(key) ?? []) hits.add(pinNo)
    }
    if (hits.size === 0) continue
    const hitPins = [...hits].sort(pinCompare)
    projectedLogical.push(logicalWireOfPath(wire, path, hitPins, devices))
  }

  const logicalByPin = new Map<string, ProjectedLogicalWire[]>()
  for (const logical of projectedLogical) {
    for (const pinNo of logical.hitPins) {
      const list = logicalByPin.get(pinNo) ?? []
      list.push(logical)
      logicalByPin.set(pinNo, list)
    }
  }

  const pins: Record<string, ProjectedPinMark> = {}
  let bindingCount = 0
  for (const row of pinRows) {
    const pinNo = text(row.no)
    if (!pinNo) continue
    const associations: ProjectedPinAssociation[] = []
    const matchingBindings = bindingsByPin.get(pinNo) ?? []
    for (const binding of matchingBindings) {
      // 电源主数据没读出来时，不把保险丝 / 搭铁绑定误报成「已失效」。
      if (
        input.power == null &&
        (binding.kind === 'pin-fuse' || binding.kind === 'pin-ground')
      ) {
        continue
      }
      associations.push(bindingAssociation(binding, devices, input.power))
    }
    const pinLogical = logicalByPin.get(pinNo) ?? []
    for (const logical of pinLogical) {
      associations.push({
        kind: 'logical',
        label: logical.code,
        detail: `逻辑导线 ${logical.code} · ${logical.summary} · ${logical.endpoints}`,
        dangling: false,
        wireId: logical.wireId,
        wireCode: logical.code
      })
    }
    if (associations.length === 0) continue
    bindingCount += associations.some((item) => item.kind !== 'logical') ? 1 : 0
    const bindingAssoc = associations.filter((item) => item.kind !== 'logical')
    const logicalAssoc = associations.filter((item) => item.kind === 'logical')
    let marker = bindingAssoc[0]?.label ?? ''
    if (bindingAssoc.length > 1) marker = `${marker} +${bindingAssoc.length - 1}`
    if (logicalAssoc.length > 0) {
      const logicalPart = logicalAssoc.length > 1
        ? `${logicalAssoc[0].label} +${logicalAssoc.length - 1}`
        : logicalAssoc[0].label
      marker = marker ? `${marker} · ${logicalPart}` : logicalPart
    }
    const hasDangling = associations.some((item) => item.dangling)
    const tone: ProjectedMarkTone = hasDangling
      ? 'dangling'
      : logicalAssoc.length > 0
        ? 'logical'
        : (bindingAssoc[0]?.kind as ProjectedMarkTone) || 'port'
    pins[pinNo] = {
      pin: pinNo,
      associations,
      marker,
      markerDetail: associations.map((item) => item.detail).join('\n'),
      tone
    }
  }

  return {
    harnessId,
    connectorId,
    pins,
    logicalWires: projectedLogical,
    bindingCount,
    logicalCount: projectedLogical.length
  }
}

/** 逻辑导线卡片的状态文案（与逻辑导线页共用同一口径）。 */
export function projectedPathSummary(path: ProjectedLogicalWire): string {
  return path.summary
}

/** 当前接插件是否有任何逻辑投影内容（孔位绑定标记或逻辑导线路径）。 */
export function projectionHasContent(projection: SchematicProjection | null | undefined): boolean {
  if (!projection) return false
  return Object.keys(projection.pins).length > 0 || projection.logicalWires.length > 0
}

/** 读取某孔位的逻辑关联（没有返回 null）。 */
export function pinProjectionOf(
  projection: SchematicProjection | null | undefined,
  pinNo: string
): ProjectedPinMark | null {
  if (!projection || !pinNo) return null
  return projection.pins[pinNo] ?? null
}
