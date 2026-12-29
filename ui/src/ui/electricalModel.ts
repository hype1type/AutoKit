/**
 * 电气连通模型：把线束 / 导线 / 孔位 / 电源 / 器件压成与画布无关的一份连通关系。
 *
 * 这是原理图相关视图的共同数据源：功能分页原理图、器件原理图、A3 图纸 / 泳道、网络表
 * 都只读这一层，不再各自从原始表推一遍。规则：导线端点（接插件孔 / 并接点）连通为一网；
 * 孔上的保险丝 / 接地点也算入同一网；孔绑定的器件功能端口（`devicePort`）是正式电气节点，
 * 孔位绑定 `pin ↔ devicePort` 并网 —— 所以绑定到同一个功能端口的多个孔、以及端口对端口的
 * 物理连接，能在同一张网络里被看见。器件内部导通（开关档位 / 继电器等）不在这里并网，
 * 由 `circuitBindings.ts` 生成、`deviceCircuit.ts` 按条件表达。
 */

import type {
  DeviceFunctional,
  DeviceRow,
  HarnessDoc,
  LogicalWireRow,
  PinRow,
  PinSetRow,
  PowerDoc,
  WireDoc
} from '../api/harness'
import { effectiveBoxFeeds, resolveFuseBoxFeed } from './power'
import { buildDeviceInternalLinks, buildEndpointBindings } from './circuitBindings'
import type { CircuitEndpointKind, EndpointBinding } from './circuitBindings'
import type { CircuitInternalEdge } from './deviceCircuitTypes'
import {
  devicePortKey,
  fuseTerminalKey,
  groundEndpointKey,
  logicalWirePortKeys,
  normalizeFuseTerminal,
  parseDevicePortKey,
  pinEndpointKey,
  spliceEndpointKey
} from './schematicTopology'
import type { FuseTerminal } from './schematicTopology'
export { devicePortKey, fuseTerminalKey, normalizeFuseTerminal } from './schematicTopology'
export type { FuseTerminal } from './schematicTopology'

export type NetKind = 'power' | 'ground' | 'signal'

export interface ElectricalEndpoint {
  key: string
  kind: CircuitEndpointKind
  label: string
  detail: string
  /** 保险丝 / 配电盒等虚拟逻辑端子；真实接插件孔位没有这一项。 */
  terminal?: FuseTerminal
  connectorId?: string
  pin?: string
  signal?: string
  desc?: string
  pinKind?: string
  wire?: number | null
  deviceId?: string
  deviceTag?: string
  devicePort?: string
  netId?: string
}

export interface ElectricalNetWire {
  id: string
  no: string
  color: string
  size: number | null
  from: string
  to: string
}

export interface ElectricalNet {
  id: string
  label: string
  kind: NetKind
  endpoints: ElectricalEndpoint[]
  wires: ElectricalNetWire[]
  connectorIds: string[]
  deviceIds: string[]
  spliceNames: string[]
}

export interface ElectricalConnectorPin {
  no: string
  signal: string
  desc: string
  kind: string
  netId: string
  wireNos: string[]
  fuseCode: string
  fuseTerminal?: FuseTerminal | ''
  groundCode: string
  devicePort: string
  deviceTag: string
}

export interface ElectricalConnector {
  id: string
  code: string
  name: string
  role: string
  model: string
  sheets: string[]
  deviceId: string
  deviceTag: string
  deviceName: string
  category: string
  systemTag: string
  pins: ElectricalConnectorPin[]
}

export interface ElectricalFuse {
  id: string
  code: string
  upstream: string
  /** 结构化上游端口引用（`器件id:端口id`）；填了优先于 `upstream`。 */
  upstreamPort?: string
  ratingMa: number | null
  boxId: string
  boxCode: string
  slot: string
  /** 解析到的盒内馈电 / 虚拟母线代号；空 = 未归属任何馈电。 */
  feedCode?: string
  /** 这一路馈电的上游来源。 */
  feedUpstream?: string
  /** 下游 OUT 网络。保险丝符号 / 下游负载只认这里，避免把进线也当成保险丝下游。 */
  netIds: string[]
  /** 上游 IN 网络（孔位绑定 `fuseTerminal:'IN'` 时出现）。 */
  inNetIds: string[]
}

export interface ElectricalGround {
  id: string
  code: string
  place: string
  kind: string
  netIds: string[]
}

export interface ElectricalDevice {
  id: string
  tag: string
  name: string
  category: string
  systemTag: string
  functional?: DeviceFunctional
}

export interface ElectricalBoxFeed {
  code: string
  upstream: string
  /** 结构化上游端口引用（`器件id:端口id`）；填了优先于 `upstream`。 */
  upstreamPort?: string
}

export interface ElectricalBox {
  id: string
  code: string
  name: string
  /** 旧版单路进线，保留兼容；多路以 `feeds` 为准。 */
  supply: string
  feeds?: ElectricalBoxFeed[]
  /** 槽位总数；0 / 缺省 = 未设置，不枚举空槽。 */
  slotCount?: number
}

export interface ElectricalModel {
  harnessId: string
  harnessCode: string
  harnessName: string
  nets: ElectricalNet[]
  connectors: ElectricalConnector[]
  devices: ElectricalDevice[]
  fuses: ElectricalFuse[]
  grounds: ElectricalGround[]
  boxes: ElectricalBox[]
  /** 原理图显式逻辑导线（已在连通关系里把这些端口并网）。 */
  logicalWires?: LogicalWireRow[]
  /** 孔位 / 器件端口 / 保险丝 / 搭铁之间的显式绑定（含悬空状态）。 */
  bindings: EndpointBinding[]
  /** 器件内部导通（开关档位 / 继电器 / 保险丝 / 二极管），不直接并入物理网络。 */
  internalLinks: CircuitInternalEdge[]
  /**
   * 当前线束直接挂接 / 绑定的器件 id：接插件上的 deviceId + 孔位表配置的 deviceId。
   * 手动构造的模型可省略；`buildDeviceCircuit` 在按线束筛选时以本字段为准。
   */
  harnessDeviceIds?: string[]
}

export interface ElectricalInput {
  harness: HarnessDoc
  wires: WireDoc
  power: PowerDoc
  devices: DeviceRow[]
  /** 显式逻辑导线：两端器件端口直接并网，并在器件原理图里单独画成显式连线。 */
  logicalWires?: LogicalWireRow[]
}

function defaultPins(set: PinSetRow): PinRow[] {
  const first = Object.values(set.configs ?? {})[0]
  return Array.isArray(first) ? first : []
}

export function buildElectricalModel(input: ElectricalInput): ElectricalModel {
  const { harness, wires: wireDoc, power, devices } = input
  const connectorMap = new Map(harness.connectors.map((item) => [item.id, item]))
  const spliceMap = new Map(wireDoc.splices.map((item) => [item.id, item]))
  const deviceMap = new Map(devices.map((item) => [item.id, item]))
  const fuseMap = new Map(power.fuses.map((item) => [item.fuse.id, item.fuse]))
  const groundMap = new Map(power.grounds.map((item) => [item.ground.id, item.ground]))

  const pinMeta = new Map<string, { connector: string; row: PinRow }>()
  for (const set of harness.pins) {
    for (const row of defaultPins(set)) pinMeta.set(pinEndpointKey(set.connector, row.no), { connector: set.connector, row })
  }
  const portMeta = new Map<string, { device?: DeviceRow; portId: string; name: string; role: string }>()
  for (const device of devices) {
    for (const port of device.functional?.ports ?? []) {
      portMeta.set(devicePortKey(device.id, port.id), {
        device,
        portId: port.id,
        name: port.name || port.id,
        role: port.role || ''
      })
    }
  }
  for (const { row } of pinMeta.values()) {
    if (!row.deviceId || !row.devicePort) continue
    const key = devicePortKey(row.deviceId, row.devicePort)
    if (!portMeta.has(key)) {
      portMeta.set(key, {
        device: deviceMap.get(row.deviceId),
        portId: row.devicePort,
        name: row.devicePort,
        role: ''
      })
    }
  }

  const parent = new Map<string, string>()
  const find = (key: string): string => {
    let cur = key
    while (parent.has(cur) && parent.get(cur) !== cur) cur = parent.get(cur)!
    return cur
  }
  const union = (a: string, b: string): void => {
    if (!a || !b) return
    if (!parent.has(a)) parent.set(a, a)
    if (!parent.has(b)) parent.set(b, b)
    const ra = find(a)
    const rb = find(b)
    if (ra !== rb) parent.set(ra, rb)
  }

  const touched = new Set<string>()
  const touch = (key: string): string => {
    if (key && !parent.has(key)) parent.set(key, key)
    if (key) touched.add(key)
    return key
  }

  // 所有端点绑定先在只读层算出来：器件端口 ↔ 孔位 / 保险丝 / 搭铁，
  // 这里只负责按绑定并网，图纸与校验都读同一组 `bindings`。
  const bindings = buildEndpointBindings({ harness, power, devices })
  const internalLinks = devices.flatMap((device) => buildDeviceInternalLinks(device))
  const applyBinding = (binding: EndpointBinding): void => {
    touch(binding.fromKey)
    touch(binding.toKey)
    union(binding.fromKey, binding.toKey)
  }

  // 保险丝 / 搭铁器件绑定电源页主数据：和以前一样，目标主数据不存在时不并网，
  // 但绑定仍保留为 dangling，供器件原理图与图纸提示。
  for (const binding of bindings) {
    if (binding.kind !== 'fuse-device-port' && binding.kind !== 'ground-device-port') continue
    if (binding.status !== 'bound') continue
    applyBinding(binding)
  }

  // 显式逻辑导线：两端都是已定义的器件端口时，直接并网并留下 touched，
  // 这样即使端口没绑孔位，也会形成一条可被器件原理图看到的连接。
  for (const wire of input.logicalWires ?? []) {
    const ports = logicalWirePortKeys(wire)
    const a = ports.from
    const b = ports.to
    if (!portMeta.has(a) || !portMeta.has(b)) continue
    touch(a)
    touch(b)
    union(a, b)
  }

  const endKey = (connector: string, pin: string, node: string): string => {
    const text = (node ?? '').trim()
    if (text) {
      // 物理导线的“非孔位”端点可能带外部前缀（搭铁 / 器件端口 / 保险丝端子），
      // 统一归一成和绑定层相同的端点 key，才能和孔位绑定并到同一个网络里。
      if (text.startsWith('gnd:')) {
        const id = text.slice(4).trim()
        return id ? groundEndpointKey(id) : ''
      }
      if (text.startsWith('port:')) {
        const rest = text.slice(5)
        const at = rest.indexOf(':')
        if (at <= 0 || at === rest.length - 1) return text
        const deviceId = rest.slice(0, at).trim()
        const portId = rest.slice(at + 1).trim()
        if (deviceId === '' || portId === '') return text
        return devicePortKey(deviceId, portId)
      }
      if (text.startsWith('fuse:')) {
        const rest = text.slice(5)
        const at = rest.indexOf(':')
        if (at <= 0 || at === rest.length - 1) return text
        const id = rest.slice(0, at).trim()
        const terminal = rest.slice(at + 1).trim()
        if (id === '' || (terminal !== 'IN' && terminal !== 'OUT')) return text
        return fuseTerminalKey(id, normalizeFuseTerminal(terminal))
      }
      return spliceEndpointKey(text)
    }
    if (connector && pin) return pinEndpointKey(connector, pin)
    return ''
  }

  for (const wire of wireDoc.wires) {
    const a = touch(endKey(wire.fromConnector, wire.fromPin, wire.fromNode))
    const b = touch(endKey(wire.toConnector, wire.toPin, wire.toNode))
    if (a && b) union(a, b)
  }
  // 孔位绑定（器件端口 / 保险丝 / 搭铁）在物理导线之后再并网；顺序与旧实现一致，
  // 悬空引用也照样保留端点，让检查器能看到“孔位指向已不存在的目标”。
  for (const binding of bindings) {
    if (binding.kind === 'fuse-device-port' || binding.kind === 'ground-device-port') continue
    applyBinding(binding)
  }

  const wireNoByEndpoint = new Map<string, string[]>()
  for (const wire of wireDoc.wires) {
    for (const key of [endKey(wire.fromConnector, wire.fromPin, wire.fromNode), endKey(wire.toConnector, wire.toPin, wire.toNode)]) {
      if (!key) continue
      const list = wireNoByEndpoint.get(key) ?? []
      if (wire.no && !list.includes(wire.no)) list.push(wire.no)
      wireNoByEndpoint.set(key, list)
    }
  }

  const endpointOf = (key: string): ElectricalEndpoint => {
    const pin = pinMeta.get(key)
    if (pin) {
      const connector = connectorMap.get(pin.connector)
      const code = connector?.code || pin.connector
      const device = pin.row.deviceId ? deviceMap.get(pin.row.deviceId) : undefined
      return {
        key,
        kind: 'pin',
        label: `${code}.${pin.row.no}`,
        detail: pin.row.desc || pin.row.signal || '',
        connectorId: pin.connector,
        pin: pin.row.no,
        signal: pin.row.signal || '',
        desc: pin.row.desc || '',
        pinKind: pin.row.kind || '',
        wire: pin.row.wire,
        deviceId: pin.row.deviceId || '',
        deviceTag: device?.tag || '',
        devicePort: pin.row.devicePort || ''
      }
    }
    if (key.startsWith('splice:')) {
      const id = key.slice(7)
      return { key, kind: 'splice', label: spliceMap.get(id)?.name || id, detail: '并接点' }
    }
    if (key.startsWith('fuse:')) {
      const rest = key.slice(5)
      const sep = rest.lastIndexOf(':')
      let id = rest
      let terminal: FuseTerminal = 'OUT'
      if (sep > 0) {
        const side = rest.slice(sep + 1).toUpperCase()
        if (side === 'IN' || side === 'OUT') {
          id = rest.slice(0, sep)
          terminal = side
        }
      }
      const fuse = fuseMap.get(id)
      const code = fuse?.code || id
      return {
        key,
        kind: 'fuse',
        label: terminal === 'IN' ? `${code} IN` : code,
        detail: fuse?.upstream || '保险丝',
        terminal
      }
    }
    if (key.startsWith('ground:')) {
      const id = key.slice(7)
      const ground = groundMap.get(id)
      return { key, kind: 'ground', label: ground?.code || id, detail: ground?.place || '接地点' }
    }
    if (key.startsWith('port:')) {
      const meta = portMeta.get(key)
      const device = meta?.device
      return {
        key,
        kind: 'devicePort',
        label: `${device?.tag || meta?.device?.id || parseDevicePortKey(key)?.deviceId || '器件'}.${meta?.portId || parseDevicePortKey(key)?.portId || ''}`,
        detail: [device?.name, meta?.name && meta.name !== meta.portId ? meta.name : ''].filter(Boolean).join(' · ') || meta?.role || '器件端口',
        deviceId: device?.id || parseDevicePortKey(key)?.deviceId || '',
        deviceTag: device?.tag || '',
        devicePort: meta?.portId || parseDevicePortKey(key)?.portId || ''
      }
    }
    return { key, kind: 'splice', label: key, detail: '' }
  }

  const groups = new Map<string, string[]>()
  for (const key of touched) {
    const root = find(key)
    const list = groups.get(root) ?? []
    list.push(key)
    groups.set(root, list)
  }

  const nets: ElectricalNet[] = []
  for (const keys of groups.values()) {
    const endpoints = keys.map(endpointOf)
    const pins = endpoints.filter((item) => item.kind === 'pin')
    const splices = endpoints.filter((item) => item.kind === 'splice')
    const fuses = endpoints.filter((item) => item.kind === 'fuse')
    const grounds = endpoints.filter((item) => item.kind === 'ground')
    const devicePorts = endpoints.filter((item) => item.kind === 'devicePort')
    const spliceNames = splices.map((item) => item.label)
    const signals: string[] = []
    for (const pin of pins) {
      if (pin.signal && !signals.includes(pin.signal)) signals.push(pin.signal)
    }
    const label =
      spliceNames[0] ||
      fuses[0]?.label ||
      grounds[0]?.label ||
      signals[0] ||
      devicePorts[0]?.label ||
      `网络 ${nets.length + 1}`
    const portRoles = devicePorts.map((item) => portMeta.get(item.key)?.role || '')
    const isGround =
      grounds.length > 0 ||
      pins.some((pin) => (pin.pinKind || '').includes('接地')) ||
      portRoles.includes('ground')
    const isPower =
      fuses.length > 0 ||
      pins.some((pin) => (pin.pinKind || '').includes('电源')) ||
      portRoles.includes('supply')
    const kind: NetKind = isGround ? 'ground' : isPower ? 'power' : 'signal'
    const connectorIds: string[] = []
    const deviceIds: string[] = []
    for (const pin of pins) {
      if (pin.connectorId && !connectorIds.includes(pin.connectorId)) connectorIds.push(pin.connectorId)
      if (pin.deviceId && !deviceIds.includes(pin.deviceId)) deviceIds.push(pin.deviceId)
    }
    for (const port of devicePorts) {
      const deviceId = port.deviceId || parseDevicePortKey(port.key)?.deviceId || ''
      if (deviceId && !deviceIds.includes(deviceId)) deviceIds.push(deviceId)
    }
    const wireList: ElectricalNetWire[] = []
    for (const wire of wireDoc.wires) {
      const a = endKey(wire.fromConnector, wire.fromPin, wire.fromNode)
      const b = endKey(wire.toConnector, wire.toPin, wire.toNode)
      if (!a || !b || find(a) !== find(keys[0])) continue
      wireList.push({
        id: wire.id,
        no: wire.no || wire.id,
        color: wire.color || '',
        size: wire.wire === null ? null : wire.wire / 100,
        from: endpointOf(a).label,
        to: endpointOf(b).label
      })
    }
    nets.push({
      id: '',
      label,
      kind,
      endpoints,
      wires: wireList,
      connectorIds,
      deviceIds,
      spliceNames
    })
  }

  const kindOrder: Record<NetKind, number> = { power: 0, ground: 1, signal: 2 }
  nets.sort((a, b) => kindOrder[a.kind] - kindOrder[b.kind] || a.label.localeCompare(b.label, 'zh-Hans-CN'))
  const netIdByKey = new Map<string, string>()
  nets.forEach((net, index) => {
    net.id = `net-${index + 1}`
    for (const endpoint of net.endpoints) {
      endpoint.netId = net.id
      netIdByKey.set(endpoint.key, net.id)
    }
  })

  const connectors: ElectricalConnector[] = harness.connectors.map((connector) => {
    const device = connector.deviceId ? deviceMap.get(connector.deviceId) : undefined
    const set = harness.pins.find((item) => item.connector === connector.id)
    const pins: ElectricalConnectorPin[] = (set ? defaultPins(set) : []).map((row) => {
      const key = pinEndpointKey(connector.id, row.no)
      return {
        no: row.no,
        signal: row.signal || '',
        desc: row.desc || row.remark || '',
        kind: row.kind || '',
        netId: netIdByKey.get(key) || '',
        wireNos: wireNoByEndpoint.get(key) ?? [],
        fuseCode: row.fuse ? fuseMap.get(row.fuse)?.code || row.fuse : '',
        fuseTerminal: row.fuse ? normalizeFuseTerminal(row.fuseTerminal) : '',
        groundCode: row.ground ? groundMap.get(row.ground)?.code || row.ground : '',
        devicePort: row.devicePort || '',
        deviceTag: row.deviceId ? deviceMap.get(row.deviceId)?.tag || '' : ''
      }
    })
    return {
      id: connector.id,
      code: connector.code || connector.id,
      name: connector.name || '',
      role: connector.role || '',
      model: connector.model || '',
      sheets: [...(connector.sheets ?? [])],
      deviceId: connector.deviceId || '',
      deviceTag: device?.tag || '',
      deviceName: device?.name || '',
      category: device?.category || '',
      systemTag: device?.systemTag || '',
      pins
    }
  })

  const netIdsOf = (predicate: (endpoint: ElectricalEndpoint) => boolean): string[] => {
    const out: string[] = []
    for (const net of nets) {
      if (net.endpoints.some(predicate) && !out.includes(net.id)) out.push(net.id)
    }
    return out
  }

  const fuses: ElectricalFuse[] = power.fuses.map((use) => {
    const box = (power.boxes ?? []).find((item) => item.id === use.fuse.boxId) ?? null
    const feed = resolveFuseBoxFeed(use.fuse, box)
    return {
      id: use.fuse.id,
      code: use.fuse.code || use.fuse.id,
      upstream: use.fuse.upstream || '',
      upstreamPort: use.fuse.upstreamPort || '',
      ratingMa: use.fuse.ratingMa,
      boxId: use.fuse.boxId || '',
      boxCode: box?.code || '',
      slot: use.fuse.slot || '',
      feedCode: feed?.code || '',
      feedUpstream: feed?.upstream || '',
      netIds: netIdsOf(
        (endpoint) =>
          endpoint.kind === 'fuse' && endpoint.key === fuseTerminalKey(use.fuse.id, 'OUT')
      ),
      inNetIds: netIdsOf(
        (endpoint) =>
          endpoint.kind === 'fuse' && endpoint.key === fuseTerminalKey(use.fuse.id, 'IN')
      )
    }
  })

  const boxes: ElectricalBox[] = (power.boxes ?? []).map((box) => ({
    id: box.id,
    code: box.code || '',
    name: box.name || '',
    supply: box.supply || '',
    feeds: effectiveBoxFeeds(box),
    slotCount: box.slotCount ?? 0
  }))

  const grounds: ElectricalGround[] = power.grounds.map((use) => ({
    id: use.ground.id,
    code: use.ground.code || use.ground.id,
    place: use.ground.place || '',
    kind: use.ground.kind || '',
    netIds: netIdsOf((endpoint) => endpoint.key === groundEndpointKey(use.ground.id))
  }))

  const harnessDeviceIds: string[] = []
  const addHarnessDevice = (id: string | undefined) => {
    const text = (id ?? '').trim()
    if (text && !harnessDeviceIds.includes(text)) harnessDeviceIds.push(text)
  }
  for (const connector of harness.connectors) addHarnessDevice(connector.deviceId)
  for (const { row } of pinMeta.values()) addHarnessDevice(row.deviceId)

  return {
    harnessId: harness.id,
    harnessCode: harness.code || harness.id,
    harnessName: harness.name || '',
    nets,
    connectors,
    devices: devices.map((item) => ({
      id: item.id,
      tag: item.tag || '',
      name: item.name || '',
      category: item.category || '',
      systemTag: item.systemTag || '',
      functional: item.functional
    })),
    fuses,
    grounds,
    boxes,
    logicalWires: (input.logicalWires ?? []).map((wire) => ({ ...wire })),
    bindings,
    internalLinks,
    harnessDeviceIds
  }
}
