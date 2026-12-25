/**
 * 器件级原理图模型的数据类型。
 *
 * 这一层把「器件功能端口」当成正式节点：物理网络仍由 `buildElectricalModel` 的并查集决定，
 * 内部导通（开关档位 / 继电器 / 保险丝 / 二极管）只表达「满足条件时这两个端口会通」。
 */

import type { NetKind } from './electricalModel'

export type CircuitLinkKind = 'wire' | 'supply' | 'ground' | 'internal'
export type CircuitTerminalKind = 'port' | 'fuse' | 'rail' | 'ground' | 'net'
export type CircuitInternalKind = 'contact' | 'coil' | 'path' | 'diode'

export interface CircuitTerminal {
  key: string
  label: string
  kind: CircuitTerminalKind
  deviceId?: string
  deviceTag?: string
  portId?: string
}

export interface CircuitPortPeer {
  key: string
  label: string
  deviceId: string
  deviceTag: string
  portId: string
  portName: string
}

export interface CircuitPort {
  id: string
  key: string
  label: string
  name: string
  role: string
  roleLabel: string
  netId: string
  netLabel: string
  netKind: NetKind | ''
  pins: string[]
  wires: string[]
  fuseCodes: string[]
  groundCodes: string[]
  peers: CircuitPortPeer[]
  bound: boolean
  connected: boolean
}

export interface CircuitInternalEdge {
  id: string
  deviceId: string
  from: string
  to: string
  kind: CircuitInternalKind
  label: string
  condition: string
}

export interface CircuitDevice {
  id: string
  tag: string
  name: string
  category: string
  functionalKind: string
  functionalLabel: string
  ports: CircuitPort[]
  internalEdges: CircuitInternalEdge[]
  boundCount: number
  connectedCount: number
}

export interface CircuitNetPort {
  key: string
  label: string
  deviceId: string
  deviceTag: string
  portId: string
  portName: string
}

export interface CircuitNet {
  id: string
  label: string
  kind: NetKind
  pins: string[]
  wires: string[]
  ports: CircuitNetPort[]
  fuseCodes: string[]
  groundCodes: string[]
}

export interface CircuitFuseDownstream {
  netId: string
  netLabel: string
  netKind: NetKind
  pins: string[]
  ports: CircuitNetPort[]
}

export interface CircuitFuse {
  id: string
  code: string
  upstream: string
  upstreamLabel: string
  rating: string
  boxCode: string
  slot: string
  /** 绑在保险丝 IN 虚拟端子上的物理孔位 / 导线（蓄电池进线或上一级保险丝）。 */
  inPins: string[]
  inWires: string[]
  downstream: CircuitFuseDownstream[]
}

export interface CircuitGroundUse {
  netId: string
  netLabel: string
  netKind: NetKind
  pins: string[]
  ports: CircuitNetPort[]
}

export interface CircuitGround {
  id: string
  code: string
  place: string
  kind: string
  uses: CircuitGroundUse[]
}

export interface CircuitRail {
  id: string
  label: string
  sourceDevices: { deviceId: string; deviceTag: string; deviceName: string; portLabel: string }[]
  fuseIds: string[]
}

export interface CircuitLink {
  id: string
  kind: CircuitLinkKind
  from: CircuitTerminal
  to: CircuitTerminal
  label: string
  detail: string
  netId: string
  netLabel: string
  wires: string[]
  pins: string[]
}

export interface CircuitIssue {
  id: string
  severity: 'warn' | 'error'
  title: string
  detail: string
  deviceId?: string
}

export interface DeviceCircuitModel {
  harnessLabel: string
  devices: CircuitDevice[]
  fuses: CircuitFuse[]
  grounds: CircuitGround[]
  rails: CircuitRail[]
  nets: CircuitNet[]
  links: CircuitLink[]
  issues: CircuitIssue[]
  stats: {
    devices: number
    ports: number
    boundPorts: number
    connectedPorts: number
    externalLinks: number
    internalEdges: number
    fuses: number
    grounds: number
    issues: number
  }
}