/**
 * 器件原理图模型的内部构造辅助：网络摘要、内部导通规则与连接关系生成。
 * 只被 `deviceCircuit.ts` 使用，外部请从 `deviceCircuit.ts` 导入。
 */

import type { DeviceFunctional, FunctionalPort, LogicalWireRow } from '../api/harness'
import type { ElectricalNet } from './electricalModel'
import { devicePortKey } from './electricalModel'
import { PORT_ROLES } from './deviceFunctional'
import { resolveFeedUpstream } from './power'
import type {
  CircuitBox,
  CircuitBoxFeed,
  CircuitDevice,
  CircuitFuse,
  CircuitGround,
  CircuitInternalEdge,
  CircuitInternalKind,
  CircuitLink,
  CircuitLinkKind,
  CircuitTerminal
} from './deviceCircuitTypes'

export interface DeviceLite {
  id: string
  tag: string
  name: string
  category: string
  functional?: DeviceFunctional
}

export interface NetPortRef {
  key: string
  portId: string
  deviceId: string
  deviceTag: string
  deviceName: string
  portName: string
}

export interface NetSummary {
  net: ElectricalNet
  pins: string[]
  wires: string[]
  ports: NetPortRef[]
  fuseCodes: string[]
  groundCodes: string[]
}

const roleLabel = new Map<string, string>(PORT_ROLES.map((item) => [item.value, item.label]))

export function roleLabelOf(role: string): string {
  return roleLabel.get(role) || ''
}

export function formatRating(ma: number | null): string {
  if (ma === null) return ''
  if (ma >= 1000) return `${ma / 1000}A`
  return `${ma}mA`
}

export function summarizeNet(
  net: ElectricalNet,
  deviceById: Map<string, DeviceLite>,
  portNameByKey: Map<string, string>
): NetSummary {
  const pins: string[] = []
  const wires = net.wires.map((wire) => wire.no)
  const ports: NetPortRef[] = []
  const seenPort = new Set<string>()
  const fuseCodes: string[] = []
  const groundCodes: string[] = []
  for (const endpoint of net.endpoints) {
    if (endpoint.kind === 'pin' && endpoint.label && !pins.includes(endpoint.label)) pins.push(endpoint.label)
    if (endpoint.kind === 'fuse' && endpoint.label && !fuseCodes.includes(endpoint.label)) fuseCodes.push(endpoint.label)
    if (endpoint.kind === 'ground' && endpoint.label && !groundCodes.includes(endpoint.label)) {
      groundCodes.push(endpoint.label)
    }
    if (endpoint.kind === 'devicePort') {
      const deviceId = endpoint.deviceId || endpoint.key.split(':')[1] || ''
      const portId = endpoint.devicePort || endpoint.key.split(':')[2] || ''
      const key = endpoint.key || devicePortKey(deviceId, portId)
      if (seenPort.has(key)) continue
      seenPort.add(key)
      const device = deviceById.get(deviceId)
      const deviceTag = device?.tag || endpoint.deviceTag || deviceId || '器件'
      ports.push({
        key,
        portId,
        deviceId,
        deviceTag,
        deviceName: device?.name || '',
        portName: portNameByKey.get(key) || portId
      })
    }
  }
  return { net, pins, wires, ports, fuseCodes, groundCodes }
}

export function buildInternalEdges(
  device: DeviceLite,
  kind: string,
  ports: FunctionalPort[],
  portIds: Set<string>
): CircuitInternalEdge[] {
  if (!kind || ports.length === 0) return []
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
      kind: edgeKind,
      label,
      condition
    })
  }
  const fn: DeviceFunctional | undefined = device.functional
  if (!fn) return []

  if (kind === 'switch') {
    for (const position of fn.positions ?? []) {
      for (const pair of position.closed ?? []) {
        const from = pair[0] || ''
        const to = pair[1] || ''
        add(from, to, 'contact', `${position.name || '档位'}：${from} ↔ ${to}`, position.name || '档位', `${position.id || position.name}:${from}-${to}`)
      }
    }
  } else if (kind === 'relay') {
    for (const link of fn.links ?? []) {
      const relay = link.id || 'K'
      add(link.coilA, link.coilB, 'coil', `线圈 ${link.coilA} ↔ ${link.coilB}`, '线圈得电', `${relay}:coil`)
      add(link.common, link.no, 'contact', `常开 ${link.common} ↔ ${link.no}`, '线圈得电时闭合', `${relay}:no`)
      add(link.common, link.nc, 'contact', `常闭 ${link.common} ↔ ${link.nc}`, '线圈失电时闭合', `${relay}:nc`)
    }
  } else if (kind === 'fuse') {
    const inPort = ports.find((port) => port.role === 'in') || ports[0]
    const outPort = ports.find((port) => port.role === 'out') || ports.find((port) => port.id !== inPort?.id)
    if (inPort && outPort) {
      add(inPort.id, outPort.id, 'path', `${inPort.id} ↔ ${outPort.id} 熔断通路`, '正常时导通，过流熔断', 'path')
    }
  } else if (kind === 'diode') {
    const anode = ports.find((port) => port.role === 'anode') || ports[0]
    const cathode = ports.find((port) => port.role === 'cathode') || ports.find((port) => port.id !== anode?.id)
    if (anode && cathode) add(anode.id, cathode.id, 'diode', `${anode.id} → ${cathode.id} 正向导通`, '正向偏置', 'diode')
  }
  return edges
}

export function buildCircuitLinks(input: {
  netSummaries: NetSummary[]
  devices: CircuitDevice[]
  fuses: CircuitFuse[]
  grounds: CircuitGround[]
  logicalWires?: LogicalWireRow[]
}): CircuitLink[] {
  const { netSummaries, devices, fuses, grounds, logicalWires = [] } = input
  const links: CircuitLink[] = []
  const usedLogical = new Set<string>()
  const pairKey = (aDevice: string, aPort: string, bDevice: string, bPort: string): string => {
    const a = `${aDevice}.${aPort}`
    const b = `${bDevice}.${bPort}`
    return a <= b ? `${a}|${b}` : `${b}|${a}`
  }
  const logicalByPair = new Map<string, LogicalWireRow>()
  for (const wire of logicalWires) {
    if (!wire.fromDevice || !wire.fromPort || !wire.toDevice || !wire.toPort) continue
    logicalByPair.set(pairKey(wire.fromDevice, wire.fromPort, wire.toDevice, wire.toPort), wire)
  }
  const logicalLabel = (wire: LogicalWireRow): string => wire.code || wire.id
  const logicalTerminal = (
    deviceId: string,
    portId: string
  ): CircuitTerminal => {
    const device = devices.find((item) => item.id === deviceId)
    const tag = device?.tag || deviceId || '器件'
    return {
      key: devicePortKey(deviceId, portId),
      label: `${tag}.${portId}`,
      kind: 'port',
      deviceId,
      deviceTag: tag,
      portId
    }
  }
  let linkSeq = 0
  const pushLink = (
    kind: CircuitLinkKind,
    from: CircuitTerminal,
    to: CircuitTerminal,
    label: string,
    detail: string,
    extra: { netId?: string; netLabel?: string; wires?: string[]; pins?: string[] } = {}
  ) => {
    linkSeq += 1
    links.push({
      id: `link-${linkSeq}`,
      kind,
      from,
      to,
      label,
      detail,
      netId: extra.netId || '',
      netLabel: extra.netLabel || '',
      wires: extra.wires || [],
      pins: extra.pins || []
    })
  }

  // 物理网络里端口与端口之间的连接
  for (const summary of netSummaries) {
    const ports = summary.ports
    if (ports.length < 2) continue
    for (let i = 0; i < ports.length; i += 1) {
      for (let j = i + 1; j < ports.length; j += 1) {
        const a = ports[i]
        const b = ports[j]
        const from: CircuitTerminal = { key: a.key, label: `${a.deviceTag}.${a.portId}`, kind: 'port', deviceId: a.deviceId, deviceTag: a.deviceTag, portId: a.portId }
        const to: CircuitTerminal = { key: b.key, label: `${b.deviceTag}.${b.portId}`, kind: 'port', deviceId: b.deviceId, deviceTag: b.deviceTag, portId: b.portId }
        const key = pairKey(a.deviceId, a.portId, b.deviceId, b.portId)
        const explicit = logicalByPair.get(key)
        if (explicit) {
          usedLogical.add(key)
          pushLink(
            'logical',
            from,
            to,
            `${logicalLabel(explicit)}：${a.deviceTag}.${a.portId} ↔ ${b.deviceTag}.${b.portId}`,
            [explicit.remark || '显式逻辑导线', `网络 ${summary.net.label}`].filter(Boolean).join(' · '),
            { netId: summary.net.id, netLabel: summary.net.label, wires: summary.wires, pins: summary.pins }
          )
          continue
        }
        pushLink(
          'wire',
          from,
          to,
          `${a.deviceTag}.${a.portId} ↔ ${b.deviceTag}.${b.portId}`,
          summary.pins.length ? `孔位 ${summary.pins.join('、')}` : '同一物理网络',
          { netId: summary.net.id, netLabel: summary.net.label, wires: summary.wires, pins: summary.pins }
        )
      }
    }
  }

  // 显式逻辑导线但两端没出现在同一网络里（老数据 / 未并网兜底），仍画出来
  for (const [key, wire] of logicalByPair) {
    if (usedLogical.has(key)) continue
    pushLink(
      'logical',
      logicalTerminal(wire.fromDevice, wire.fromPort),
      logicalTerminal(wire.toDevice, wire.toPort),
      `${logicalLabel(wire)}：${wire.fromDevice}.${wire.fromPort} ↔ ${wire.toDevice}.${wire.toPort}`,
      wire.remark || '显式逻辑导线（端口尚未并网）',
      {}
    )
  }

  // 电源轨（盒内馈电实际跟随的上一级）→ 保险丝 IN → 下游网络 / 端口
  for (const fuse of fuses) {
    const supplyRaw = (fuse.feedUpstream || fuse.upstream || '').trim() || 'unknown'
    const supplyLabel = fuse.upstreamSourceLabel || (fuse.feedUpstream
      ? fuse.feedUpstreamLabel || fuse.feedUpstream
      : fuse.upstreamLabel)
    const boxText = fuse.boxCode
      ? `${fuse.boxCode}${fuse.slot ? ` / ${fuse.slot}` : ''}`
      : ''
    const feedText = fuse.boxCode && fuse.feedCode ? `馈电 ${fuse.feedCode}` : ''
    const sourceTerminal: CircuitTerminal = fuse.upstreamSourceKey
      ? {
          key: fuse.upstreamSourceKey,
          label: supplyLabel,
          kind: 'port',
          deviceId: fuse.upstreamSourceDeviceId,
          deviceTag: fuse.upstreamSourceDeviceTag,
          portId: fuse.upstreamSourcePortId
        }
      : { key: `rail:${supplyRaw}`, label: supplyLabel, kind: 'rail' }
    pushLink(
      'supply',
      sourceTerminal,
      { key: `fuse:${fuse.id}:in`, label: `${fuse.code} IN`, kind: 'fuse' },
      `${supplyLabel} → ${fuse.code}`,
      [fuse.rating, boxText, feedText, fuse.upstreamNote].filter(Boolean).join(' · ') || '保险丝上游',
      { netId: '', netLabel: '' }
    )
    if (fuse.downstream.length === 0) {
      pushLink(
        'supply',
        { key: `fuse:${fuse.id}:out`, label: `${fuse.code} OUT`, kind: 'fuse' },
        { key: `net:none:${fuse.id}`, label: '未连接下游', kind: 'net' },
        `${fuse.code} → 未连接下游`,
        '这个保险丝还没有孔位挂在它下面',
        { netId: '', netLabel: '' }
      )
    }
    for (const downstream of fuse.downstream) {
      const baseExtra = {
        netId: downstream.netId,
        netLabel: downstream.netLabel,
        pins: downstream.pins
      }
      if (downstream.ports.length === 0) {
        pushLink(
          'supply',
          { key: `fuse:${fuse.id}:out`, label: `${fuse.code} OUT`, kind: 'fuse' },
          { key: `net:${downstream.netId}`, label: downstream.netLabel, kind: 'net' },
          `${fuse.code} → ${downstream.netLabel}`,
          downstream.pins.length ? `孔位 ${downstream.pins.join('、')}（尚未绑定器件端口）` : '尚未绑定器件端口',
          baseExtra
        )
        continue
      }
      for (const port of downstream.ports) {
        pushLink(
          'supply',
          { key: `fuse:${fuse.id}:out`, label: `${fuse.code} OUT`, kind: 'fuse' },
          { key: port.key, label: port.label, kind: 'port', deviceId: port.deviceId, deviceTag: port.deviceTag, portId: port.portId },
          `${fuse.code} → ${port.label}`,
          `${downstream.netLabel}${downstream.pins.length ? ` · 孔位 ${downstream.pins.join('、')}` : ''}`,
          baseExtra
        )
      }
    }
  }

  // 端口 → 搭铁
  for (const ground of grounds) {
    for (const use of ground.uses) {
      if (use.ports.length === 0) continue
      for (const port of use.ports) {
        pushLink(
          'ground',
          { key: port.key, label: port.label, kind: 'port', deviceId: port.deviceId, deviceTag: port.deviceTag, portId: port.portId },
          { key: `ground:${ground.id}`, label: ground.code, kind: 'ground' },
          `${port.label} → ${ground.code}`,
          [use.netLabel, use.pins.length ? `孔位 ${use.pins.join('、')}` : '', ground.place].filter(Boolean).join(' · '),
          { netId: use.netId, netLabel: use.netLabel, pins: use.pins }
        )
      }
    }
  }

  // 器件内部导通（开关档位 / 继电器 / 保险丝 / 二极管）
  for (const device of devices) {
    for (const edge of device.internalEdges) {
      const fromPort = device.ports.find((port) => port.id === edge.from)
      const toPort = device.ports.find((port) => port.id === edge.to)
      if (!fromPort || !toPort) continue
      pushLink(
        'internal',
        { key: fromPort.key, label: fromPort.label, kind: 'port', deviceId: device.id, deviceTag: device.tag, portId: fromPort.id },
        { key: toPort.key, label: toPort.label, kind: 'port', deviceId: device.id, deviceTag: device.tag, portId: toPort.id },
        edge.label,
        edge.condition,
        {}
      )
    }
  }

  return links
}

type UpstreamBox = { id: string; code: string; name?: string; feeds?: Array<{ code: string; upstream: string; upstreamPort?: string }> }
type UpstreamFuse = { id: string; code: string; boxId?: string; place?: string }

/** 一路盒内馈电的电路节点：把上游内部 id 翻成人能读的来源。 */
export function makeCircuitBoxFeed(
  code: string,
  upstream: string,
  boxes: ReadonlyArray<UpstreamBox>,
  fuses: ReadonlyArray<UpstreamFuse>,
  upstreamPort = ''
): CircuitBoxFeed {
  const info = resolveFeedUpstream(upstream, boxes, fuses)
  return {
    code,
    upstream,
    upstreamPort: (upstreamPort ?? '').trim(),
    upstreamLabel: info.label,
    upstreamKind: info.kind,
    upstreamBoxId: info.boxId,
    upstreamBoxCode: info.boxCode,
    upstreamFuseId: info.fuseId,
    upstreamFuseCode: info.fuseCode,
    fuseIds: []
  }
}

/** 配电盒 / 盒内多路馈电（虚拟母线）节点；`unmatchedFuseIds` 由调用方挂上。 */
export function buildCircuitBoxes(
  rawBoxes: ReadonlyArray<UpstreamBox>,
  fuses: ReadonlyArray<UpstreamFuse>
): CircuitBox[] {
  return rawBoxes.map((box) => ({
    id: box.id,
    code: box.code || box.id,
    name: box.name || '',
    feeds: (box.feeds ?? []).map((feed) =>
      makeCircuitBoxFeed(feed.code, feed.upstream, rawBoxes, fuses, feed.upstreamPort ?? '')
    ),
    unmatchedFuseIds: []
  }))
}