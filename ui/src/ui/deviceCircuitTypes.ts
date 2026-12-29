/**
 * 器件级原理图模型的数据类型。
 *
 * 这一层把「器件功能端口」当成正式节点：物理网络仍由 `buildElectricalModel` 的并查集决定，
 * 内部导通（开关档位 / 继电器 / 保险丝 / 二极管）只表达「满足条件时这两个端口会通」。
 */

import type { NetKind } from './electricalModel'

export type CircuitLinkKind = 'wire' | 'logical' | 'supply' | 'ground' | 'internal'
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
  /** `fuseBox` 端口绑定的配电盒槽位（正整数，空 = 未指定）。 */
  slot?: string
  /** 该槽位实际占用的保险丝（没找到留空）。 */
  slotFuseId?: string
  slotFuseCode?: string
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
  /** 规范化端口 key（`port:<deviceId>:<portId>`），供跨视图复用同一端点口径。 */
  fromKey: string
  toKey: string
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
  /** `fuseBox` 器件功能里填的配电盒 id。 */
  boxId?: string
  /** 实际解析到、确实存在的绑定盒 id（绑定失效时留空）。 */
  boundBoxId?: string
  /** `fuse` 器件功能里填的电源页保险丝 id。 */
  fuseId?: string
  /** 实际解析到、确实存在的绑定保险丝（绑定失效时留空）。 */
  boundFuseId?: string
  /** `ground` 器件功能里填的电源页接地点 id。 */
  groundId?: string
  /** 实际解析到、确实存在的绑定接地点（绑定失效时留空）。 */
  boundGroundId?: string
  boundGroundCode?: string
  boundGroundPlace?: string
  boundGroundKind?: string
  boundFuseCode?: string
  boundFuseRating?: string
  boundFuseBoxCode?: string
  boundFuseSlot?: string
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

export interface CircuitBoxFeed {
  code: string
  upstream: string
  upstreamLabel: string
  /** 显式结构化上游端口引用（`器件id:端口id`）。 */
  upstreamPort?: string
  /** 上游解析方式：显式端口 / 退回文字标签。 */
  sourceKind?: 'port' | 'label'
  sourcePortKey?: string
  sourcePortLabel?: string
  sourcePortDeviceId?: string
  sourcePortDeviceTag?: string
  sourcePortId?: string
  /** 上游来源类型（常量 / 保险丝 / 盒体 / 认不出）与跨盒引用到的盒 id。 */
  upstreamKind?: 'constant' | 'fuse' | 'box' | 'unknown'
  upstreamBoxId?: string
  upstreamBoxCode?: string
  upstreamFuseId?: string
  upstreamFuseCode?: string
  /** 落在这路盒内母线上的保险丝 id。 */
  fuseIds: string[]
}

export interface CircuitBox {
  id: string
  code: string
  name: string
  /** 盒内多路馈电 / 虚拟母线；每路独立，绝不把 BAT / IG / ACC 并成一根。 */
  feeds: CircuitBoxFeed[]
  /** 在盒里但对不上任何馈电的保险丝：只提示，不静默并到别的母线。 */
  unmatchedFuseIds: string[]
  /** 绑定这只盒的配电盒器件（一只盒最多一台器件）。 */
  deviceId?: string
  deviceTag?: string
}

export interface CircuitFuse {
  id: string
  code: string
  upstream: string
  upstreamLabel: string
  /** 显式结构化上游端口引用（`器件id:端口id`）。 */
  upstreamPort?: string
  /**
   * 上游最终解析方式（优先级）：
   * `port` 保险丝自带显式端口 → `slot` fuseBox 槽位端口 → `feed-port` 盒内馈电显式端口
   * → `net` 同网 supply 源端口兜底 → `label` 文字标签。
   */
  upstreamSourceKind?: 'port' | 'slot' | 'feed-port' | 'net' | 'label'
  /** 解析到的来源端口节点（用于画显式电源边）；文字标签时为空。 */
  upstreamSourceKey?: string
  upstreamSourceLabel?: string
  upstreamSourceDeviceId?: string
  upstreamSourceDeviceTag?: string
  upstreamSourcePortId?: string
  /** 槽位端口与盒内馈电上游来源不同等只提示说明。 */
  upstreamNote?: string
  rating: string
  boxCode: string
  slot: string
  /** 所属配电盒 id（空 = 未进盒）。 */
  boxId?: string
  /** 解析到的盒内馈电代号 / 上游；空 = 未归属任何馈电。 */
  feedCode?: string
  feedUpstream?: string
  /** 这个馈电上游的可读标签（如「上游保险丝 F01（FB-1）」）；由调用方解析。 */
  feedUpstreamLabel?: string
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
  /** 配电盒及其多路馈电 / 虚拟母线。 */
  boxes: CircuitBox[]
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