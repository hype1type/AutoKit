/**
 * 统一电路端点绑定与器件内部导通。
 *
 * 器件功能端口、接插件孔位、保险丝端子、搭铁点都是“电路端点”，
 * 但存储仍然分开：器件端口在 devices.json，物理孔位在线束孔位表，
 * 保险丝 / 搭铁在 power.json。这里只生成只读的绑定关系，
 * 让电气连通模型、器件原理图和后续图纸投影共用同一套口径。
 */

import type {
  DeviceFunctional,
  DeviceRow,
  HarnessDoc,
  PinRow,
  PinSetRow,
  PowerDoc
} from '../api/harness'
import type { CircuitInternalEdge, CircuitInternalKind } from './deviceCircuitTypes'
import {
  devicePortKey,
  fuseTerminalKey,
  groundEndpointKey,
  normalizeFuseTerminal,
  pinEndpointKey
} from './schematicTopology'

export type CircuitEndpointKind = 'pin' | 'splice' | 'fuse' | 'ground' | 'devicePort'

export type EndpointBindingKind =
  | 'pin-device-port'
  | 'pin-fuse'
  | 'pin-ground'
  | 'fuse-device-port'
  | 'ground-device-port'

export type EndpointBindingStatus = 'bound' | 'dangling'

export type EndpointBindingIssue = 'missing-device' | 'missing-port' | 'missing-fuse' | 'missing-ground'

export interface EndpointBinding {
  id: string
  kind: EndpointBindingKind
  fromKey: string
  fromKind: CircuitEndpointKind
  toKey: string
  toKind: CircuitEndpointKind
  status: EndpointBindingStatus
  /** 悬空原因；`status === 'bound'` 时为空。 */
  reason?: EndpointBindingIssue
  detail: string
}

export interface EndpointBindingInput {
  harness: HarnessDoc
  power: PowerDoc
  devices: DeviceRow[]
}

function defaultPins(set: PinSetRow): PinRow[] {
  const first = Object.values(set.configs ?? {})[0]
  return Array.isArray(first) ? first : []
}

function makeBinding(
  kind: EndpointBindingKind,
  fromKey: string,
  fromKind: CircuitEndpointKind,
  toKey: string,
  toKind: CircuitEndpointKind,
  status: EndpointBindingStatus,
  detail: string,
  reason?: EndpointBindingIssue
): EndpointBinding {
  return {
    id: `${kind}:${fromKey}->${toKey}`,
    kind,
    fromKey,
    fromKind,
    toKey,
    toKind,
    status,
    ...(reason ? { reason } : {}),
    detail
  }
}

/**
 * 生成孔位 / 器件端口 / 保险丝 / 搭铁之间的显式绑定。
 *
 * 只回答“谁绑到谁、目标还在不在”，不在这里并网；并网由电气模型消费这组绑定。
 * `dangling` 表示引用还能保存，但目标器件端口 / 保险丝 / 接地点已不存在。
 */
export function buildEndpointBindings(input: EndpointBindingInput): EndpointBinding[] {
  const { harness, power, devices } = input
  const bindings: EndpointBinding[] = []
  const connectorMap = new Map(harness.connectors.map((item) => [item.id, item]))
  const deviceMap = new Map(devices.map((item) => [item.id, item]))
  const fuseMap = new Map(power.fuses.map((item) => [item.fuse.id, item.fuse]))
  const groundMap = new Map(power.grounds.map((item) => [item.ground.id, item.ground]))

  for (const set of harness.pins) {
    const connector = connectorMap.get(set.connector)
    const connectorLabel = connector?.code || set.connector
    for (const row of defaultPins(set)) {
      const pinKey = pinEndpointKey(set.connector, row.no)
      const pinLabel = `${connectorLabel}.${row.no}`
      if (row.deviceId && row.devicePort) {
        const device = deviceMap.get(row.deviceId)
        const portExists = !!device?.functional?.ports?.some((port) => port.id === row.devicePort)
        const toKey = devicePortKey(row.deviceId, row.devicePort)
        const status = device && portExists ? 'bound' : 'dangling'
        const detail = !device
          ? `${pinLabel} 指向不存在的器件 ${row.deviceId}`
          : !portExists
            ? `${pinLabel} 指向 ${device.tag || device.id} 上不存在的端口 ${row.devicePort}`
            : `${pinLabel} ↔ ${device.tag || device.id}.${row.devicePort}`
        bindings.push(
          makeBinding(
            'pin-device-port',
            pinKey,
            'pin',
            toKey,
            'devicePort',
            status,
            detail,
            !device ? 'missing-device' : !portExists ? 'missing-port' : undefined
          )
        )
      }
      if (row.fuse) {
        const fuse = fuseMap.get(row.fuse)
        const terminal = normalizeFuseTerminal(row.fuseTerminal)
        const toKey = fuseTerminalKey(row.fuse, terminal)
        bindings.push(
          makeBinding(
            'pin-fuse',
            pinKey,
            'pin',
            toKey,
            'fuse',
            fuse ? 'bound' : 'dangling',
            fuse
              ? `${pinLabel} ↔ ${fuse.code || fuse.id} ${terminal}`
              : `${pinLabel} 指向不存在的保险丝 ${row.fuse}`,
            fuse ? undefined : 'missing-fuse'
          )
        )
      }
      if (row.ground) {
        const ground = groundMap.get(row.ground)
        const toKey = groundEndpointKey(row.ground)
        bindings.push(
          makeBinding(
            'pin-ground',
            pinKey,
            'pin',
            toKey,
            'ground',
            ground ? 'bound' : 'dangling',
            ground
              ? `${pinLabel} ↔ ${ground.code || ground.id}`
              : `${pinLabel} 指向不存在的接地点 ${row.ground}`,
            ground ? undefined : 'missing-ground'
          )
        )
      }
    }
  }

  for (const device of devices) {
    const fn = device.functional
    if (!fn) continue
    const tag = device.tag || device.id
    if (fn.kind === 'fuse') {
      const fuseId = (fn.fuseId ?? '').trim()
      if (!fuseId) continue
      const fuse = fuseMap.get(fuseId)
      const ports = fn.ports ?? []
      const inPort = ports.find((port) => (port.role ?? '').trim() === 'in') || ports[0]
      const outPort =
        ports.find((port) => (port.role ?? '').trim() === 'out') ||
        ports.find((port) => port.id !== inPort?.id)
      for (const [port, terminal] of [
        [inPort, 'IN'],
        [outPort, 'OUT']
      ] as const) {
        if (!port?.id) continue
        const fromKey = devicePortKey(device.id, port.id)
        const toKey = fuseTerminalKey(fuseId, terminal)
        bindings.push(
          makeBinding(
            'fuse-device-port',
            fromKey,
            'devicePort',
            toKey,
            'fuse',
            fuse ? 'bound' : 'dangling',
            fuse
              ? `${tag}.${port.id} ↔ ${fuse.code || fuse.id} ${terminal}`
              : `${tag}.${port.id} 指向不存在的保险丝 ${fuseId}`,
            fuse ? undefined : 'missing-fuse'
          )
        )
      }
    }
    if (fn.kind === 'ground') {
      const groundId = (fn.groundId ?? '').trim()
      if (!groundId) continue
      const ground = groundMap.get(groundId)
      const ports = fn.ports ?? []
      const groundPort = ports.find((port) => (port.role ?? '').trim() === 'ground') || ports[0]
      if (!groundPort?.id) continue
      const fromKey = devicePortKey(device.id, groundPort.id)
      const toKey = groundEndpointKey(groundId)
      bindings.push(
        makeBinding(
          'ground-device-port',
          fromKey,
          'devicePort',
          toKey,
          'ground',
          ground ? 'bound' : 'dangling',
          ground
            ? `${tag}.${groundPort.id} ↔ ${ground.code || ground.id}`
            : `${tag}.${groundPort.id} 指向不存在的接地点 ${groundId}`,
          ground ? undefined : 'missing-ground'
        )
      )
    }
  }

  return bindings
}

/** 生成一个器件的内部导通边；端口不存在时跳过，不产生悬空边。 */
export function buildDeviceInternalLinks(device: DeviceRow): CircuitInternalEdge[] {
  const fn: DeviceFunctional | undefined = device.functional
  if (!fn || !fn.kind) return []
  const ports = fn.ports ?? []
  if (ports.length === 0) return []
  const portIds = new Set(ports.map((port) => port.id))
  const edges: CircuitInternalEdge[] = []
  const add = (
    from: string,
    to: string,
    edgeKind: CircuitInternalKind,
    label: string,
    condition: string,
    suffix?: string
  ) => {
    if (!from || !to || !portIds.has(from) || !portIds.has(to)) return
    edges.push({
      id: `${device.id}:${edgeKind}:${suffix || `${from}-${to}`}`,
      deviceId: device.id,
      from,
      to,
      fromKey: devicePortKey(device.id, from),
      toKey: devicePortKey(device.id, to),
      kind: edgeKind,
      label,
      condition
    })
  }

  if (fn.kind === 'switch') {
    for (const position of fn.positions ?? []) {
      for (const pair of position.closed ?? []) {
        const from = pair[0] || ''
        const to = pair[1] || ''
        add(
          from,
          to,
          'contact',
          `${position.name || '档位'}：${from} ↔ ${to}`,
          position.name || '档位',
          `${position.id || position.name}:${from}-${to}`
        )
      }
    }
  } else if (fn.kind === 'relay') {
    for (const link of fn.links ?? []) {
      const relay = link.id || 'K'
      add(link.coilA, link.coilB, 'coil', `线圈 ${link.coilA} ↔ ${link.coilB}`, '线圈得电', `${relay}:coil`)
      add(link.common, link.no, 'contact', `常开 ${link.common} ↔ ${link.no}`, '线圈得电时闭合', `${relay}:no`)
      add(link.common, link.nc, 'contact', `常闭 ${link.common} ↔ ${link.nc}`, '线圈失电时闭合', `${relay}:nc`)
    }
  } else if (fn.kind === 'fuse') {
    const inPort = ports.find((port) => port.role === 'in') || ports[0]
    const outPort = ports.find((port) => port.role === 'out') || ports.find((port) => port.id !== inPort?.id)
    if (inPort && outPort) {
      add(inPort.id, outPort.id, 'path', `${inPort.id} ↔ ${outPort.id} 熔断通路`, '正常时导通，过流熔断', 'path')
    }
  } else if (fn.kind === 'diode') {
    const anode = ports.find((port) => port.role === 'anode') || ports[0]
    const cathode = ports.find((port) => port.role === 'cathode') || ports.find((port) => port.id !== anode?.id)
    if (anode && cathode) add(anode.id, cathode.id, 'diode', `${anode.id} → ${cathode.id} 正向导通`, '正向偏置', 'diode')
  }
  return edges
}