/**
 * 显式逻辑导线的物理实现路径推导（纯函数）。
 *
 * 输入是已保存的器件 / 线束 / 物理导线 / 电源主数据，输出每条逻辑导线
 * 在物理图里实际经过的：孔位绑定 → 物理导线 → 并接点 → 配对件 → … → 器件端口。
 *
 * 规则：
 * - 不新增落盘字段，也不改电气并网口径；这里只做只读图搜索。
 * - 节点 key：器件端口 / 保险丝端子 / 搭铁点沿用统一 key；接插件孔位与并接点
 *   按线束限定（接插件 id 只在单条线束内唯一，跨线束必须带线束）。
 * - 边：`buildEndpointBindings` 的 bound 绑定（孔位 ↔ 器件端口 / 保险丝 / 搭铁）、
 *   物理导线、接插件配对（孔号映射优先，否则按同信号名的已用孔）。
 * - 同一端子可能并多根线 / 一个器件端口绑多个孔，图按无向图做 BFS，找最短路径。
 * - 单向配对（只填了一头）按两端物理插合处理，反向也能推导；悬空配对不建边。
 */

import type {
  ConnectorRow,
  DeviceRow,
  HarnessDoc,
  LogicalWireRow,
  PinRow,
  PowerDoc,
  SpliceRow,
  WireDoc
} from '../api/harness'
import { buildEndpointBindings } from './circuitBindings'
import {
  devicePortKey,
  fuseTerminalKey,
  groundEndpointKey
} from './schematicTopology'

export type LogicalPathStatus = 'complete' | 'partial' | 'logical'

export type LogicalPathStepKind = 'port' | 'pin' | 'splice' | 'fuse' | 'ground' | 'wire' | 'mate'

export interface LogicalPathStep {
  kind: LogicalPathStepKind
  key: string
  label: string
  detail: string
  harnessId?: string
  harnessCode?: string
  connectorId?: string
  connectorCode?: string
  pin?: string
  wireId?: string
  wireNo?: string
}

export interface LogicalWirePath {
  wireId: string
  wireCode: string
  status: LogicalPathStatus
  /** 只有 status === 'complete' 时才有完整链路；否则为空，由 notes 说明原因。 */
  steps: LogicalPathStep[]
  wireCount: number
  spliceCount: number
  /** 路径穿过的接插件配对次数（含中间对插件 / 线束间配对）。 */
  mateCount: number
  /** 路径经过的线束 id（去重）。 */
  harnessIds: string[]
  notes: string[]
}

export interface PhysicalPathHarness {
  harness: HarnessDoc
  wires: WireDoc
}

export interface PhysicalPathInput {
  devices: readonly DeviceRow[]
  harnesses: readonly PhysicalPathHarness[]
  power?: PowerDoc | null
}

type EdgeKind = 'binding' | 'wire' | 'mate'

interface BaseEdge {
  kind: EdgeKind
  id: string
  to: string
}

interface BindingEdge extends BaseEdge {
  kind: 'binding'
}

interface WireEdge extends BaseEdge {
  kind: 'wire'
  wireId: string
  wireNo: string
  harnessId: string
  harnessCode: string
}

interface MateEdge extends BaseEdge {
  kind: 'mate'
  by: 'pinMap' | 'signal'
  fromKey: string
  toKey: string
  fromLabel: string
  toLabel: string
  fromHarnessId: string
  fromHarnessCode: string
  toHarnessId: string
  toHarnessCode: string
}

type GraphEdge = BindingEdge | WireEdge | MateEdge

export interface PhysicalPathGraph {
  nodes: Map<string, LogicalPathStep>
  edges: Map<string, GraphEdge[]>
}

interface HarnessIndex {
  id: string
  code: string
  harness: HarnessDoc
  wires: WireDoc
  connectors: Map<string, ConnectorRow>
  pinsByConnector: Map<string, Map<string, PinRow>>
  splices: Map<string, SpliceRow>
}

interface SideRef {
  index: HarnessIndex
  connector: ConnectorRow
  pinNo: string
}

function text(value: unknown): string {
  return typeof value === 'string' ? value.trim() : ''
}

function defaultPins(set: { configs?: Record<string, PinRow[]> }): PinRow[] {
  const first = Object.values(set.configs ?? {})[0]
  return Array.isArray(first) ? first : []
}

function graphPinKey(harnessId: string, connectorId: string, pinNo: string): string {
  return `pin|${harnessId}|${connectorId}|${pinNo}`
}

function graphSpliceKey(harnessId: string, spliceId: string): string {
  return `splice|${harnessId}|${spliceId}`
}

function connectorCodeOf(harnessCode: string, connector?: ConnectorRow, fallbackId = ''): string {
  const raw = text(connector?.code) || fallbackId
  if (!raw) return harnessCode
  const h = text(harnessCode)
  if (!h || raw.startsWith(`${h}.`)) return raw
  return `${h}.${raw}`
}

function parseMateTarget(mate: string): { harnessId: string; connectorId: string } | null {
  const raw = text(mate)
  const at = raw.indexOf('/')
  if (at <= 0 || at === raw.length - 1) return null
  const harnessId = text(raw.slice(0, at))
  const connectorId = text(raw.slice(at + 1))
  return harnessId && connectorId ? { harnessId, connectorId } : null
}

/** 解析 `1-2,2-1` 孔号映射；格式不对的片段忽略，最终以保存时校验为准。 */
function parsePinMap(raw: string): Array<[string, string]> {
  const out: Array<[string, string]> = []
  for (const part of text(raw).split(',')) {
    const item = part.trim()
    if (!item) continue
    const at = item.indexOf('-')
    if (at <= 0 || at === item.length - 1) continue
    const from = item.slice(0, at).trim()
    const to = item.slice(at + 1).trim()
    if (from && to) out.push([from, to])
  }
  return out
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

function endpointMetaForPort(devices: readonly DeviceRow[], deviceId: string, portId: string): LogicalPathStep {
  const key = devicePortKey(deviceId, portId)
  const device = devices.find((item) => item.id === deviceId)
  const port = device?.functional?.ports?.find((item) => item.id === portId)
  const tag = text(device?.tag) || deviceId
  return {
    kind: 'port',
    key,
    label: `${tag}.${portId}`,
    detail: [text(device?.name), port && text(port.name) && text(port.name) !== portId ? text(port.name) : '']
      .filter(Boolean)
      .join(' · ') || '器件端口'
  }
}

/**
 * 从器件 / 线束 / 物理图构建只读图。
 *
 * 不依赖组件，可在逻辑导线页、测试或后续图纸投影里复用同一份推导结果。
 */
export function buildPhysicalPathGraph(input: PhysicalPathInput): PhysicalPathGraph {
  const nodes = new Map<string, LogicalPathStep>()
  const edges = new Map<string, GraphEdge[]>()
  const power = input.power ?? emptyPower()
  const devices = input.devices ?? []

  const putNode = (step: LogicalPathStep): string => {
    if (!nodes.has(step.key)) nodes.set(step.key, step)
    return step.key
  }
  const addEdge = (from: string, edge: GraphEdge): void => {
    const list = edges.get(from) ?? []
    list.push(edge)
    edges.set(from, list)
  }
  const addUndirected = (a: string, b: string, make: (to: string) => GraphEdge): void => {
    if (!a || !b || a === b) return
    addEdge(a, make(b))
    addEdge(b, make(a))
  }

  const harnessIndex = new Map<string, HarnessIndex>()
  for (const entry of input.harnesses ?? []) {
    const harness = entry.harness
    const id = text(harness.id)
    if (!id) continue
    const connectors = new Map<string, ConnectorRow>()
    for (const connector of harness.connectors ?? []) {
      if (text(connector.id)) connectors.set(connector.id, connector)
    }
    const pinsByConnector = new Map<string, Map<string, PinRow>>()
    for (const set of harness.pins ?? []) {
      const map = pinsByConnector.get(set.connector) ?? new Map<string, PinRow>()
      for (const row of defaultPins(set)) {
        if (text(row.no)) map.set(row.no, row)
      }
      pinsByConnector.set(set.connector, map)
    }
    const splices = new Map<string, SpliceRow>()
    for (const splice of entry.wires?.splices ?? []) {
      if (text(splice.id)) splices.set(splice.id, splice)
    }
    harnessIndex.set(id, {
      id,
      code: text(harness.code) || id,
      harness,
      wires: entry.wires ?? { wires: [], splices: [], stats: {} as WireDoc['stats'], history: [] },
      connectors,
      pinsByConnector,
      splices
    })
  }

  // 器件功能端口先全部入图，保证逻辑导线端点能拿到稳定标签。
  for (const device of devices) {
    for (const port of device.functional?.ports ?? []) {
      if (!text(device.id) || !text(port.id)) continue
      putNode(endpointMetaForPort(devices, device.id, port.id))
    }
  }

  // 保险丝 IN/OUT 与接地点：项目级主数据。
  for (const use of power.fuses ?? []) {
    const fuse = use.fuse
    const fuseId = text(fuse?.id)
    if (!fuseId) continue
    for (const terminal of ['IN', 'OUT'] as const) {
      putNode({
        kind: 'fuse',
        key: fuseTerminalKey(fuseId, terminal),
        label: `保险丝 ${text(fuse.code) || fuseId} ${terminal}`,
        detail: text(fuse.upstream) || '保险丝端子'
      })
    }
  }
  for (const use of power.grounds ?? []) {
    const ground = use.ground
    const groundId = text(ground?.id)
    if (!groundId) continue
    putNode({
      kind: 'ground',
      key: groundEndpointKey(groundId),
      label: `搭铁 ${text(ground.code) || groundId}`,
      detail: text(ground.place) || '接地点'
    })
  }

  const ensurePortNode = (deviceId: string, portId: string): string =>
    putNode(endpointMetaForPort(devices, deviceId, portId))

  const ensureFuseNode = (fuseId: string, terminal: 'IN' | 'OUT'): string => {
    const key = fuseTerminalKey(fuseId, terminal)
    if (!nodes.has(key)) {
      putNode({
        kind: 'fuse',
        key,
        label: `保险丝 ${fuseId} ${terminal}`,
        detail: '保险丝端子'
      })
    }
    return key
  }

  const ensureGroundNode = (groundId: string): string => {
    const key = groundEndpointKey(groundId)
    if (!nodes.has(key)) {
      putNode({
        kind: 'ground',
        key,
        label: `搭铁 ${groundId}`,
        detail: '接地点'
      })
    }
    return key
  }

  const ensurePinNode = (harnessId: string, connectorId: string, pinNo: string): string => {
    const key = graphPinKey(harnessId, connectorId, pinNo)
    if (nodes.has(key)) return key
    const index = harnessIndex.get(harnessId)
    const connector = index?.connectors.get(connectorId)
    const row = index?.pinsByConnector.get(connectorId)?.get(pinNo)
    const harnessCode = index?.code || harnessId
    const connectorCode = connectorCodeOf(harnessCode, connector, connectorId)
    putNode({
      kind: 'pin',
      key,
      label: `${connectorCode}.${pinNo}`,
      detail: [text(row?.signal), text(row?.desc)].filter(Boolean).join(' · ') || '接插件孔',
      harnessId,
      harnessCode,
      connectorId,
      connectorCode: text(connector?.code) || connectorId,
      pin: pinNo
    })
    return key
  }

  const ensureSpliceNode = (harnessId: string, spliceId: string): string => {
    const key = graphSpliceKey(harnessId, spliceId)
    if (nodes.has(key)) return key
    const index = harnessIndex.get(harnessId)
    const splice = index?.splices.get(spliceId)
    const harnessCode = index?.code || harnessId
    putNode({
      kind: 'splice',
      key,
      label: `并接点 ${text(splice?.name) || spliceId}`,
      detail: harnessCode,
      harnessId,
      harnessCode
    })
    return key
  }

  // 所有孔位先入图；没有导线的孔位不会产生边，不会被当成“已连通”。
  for (const index of harnessIndex.values()) {
    for (const [connectorId, pins] of index.pinsByConnector) {
      for (const pinNo of pins.keys()) ensurePinNode(index.id, connectorId, pinNo)
    }
  }

  const normalizeCanonical = (key: string): string => {
    const raw = text(key)
    if (!raw) return ''
    if (raw.startsWith('port:')) {
      const rest = raw.slice(5)
      const at = rest.indexOf(':')
      if (at <= 0 || at === rest.length - 1) return ''
      return ensurePortNode(rest.slice(0, at), rest.slice(at + 1))
    }
    if (raw.startsWith('fuse:')) {
      const rest = raw.slice(5)
      const at = rest.lastIndexOf(':')
      if (at <= 0) return ensureFuseNode(rest, 'OUT')
      const id = rest.slice(0, at)
      const side = rest.slice(at + 1).toUpperCase()
      if (side !== 'IN' && side !== 'OUT') return ''
      return ensureFuseNode(id, side)
    }
    if (raw.startsWith('ground:')) {
      const id = raw.slice(7)
      return id ? ensureGroundNode(id) : ''
    }
    return ''
  }

  // 1) 端点绑定：孔位 ↔ 器件端口 / 保险丝 / 搭铁（只用 bound 绑定，悬空不建边）。
  const bindingSeen = new Set<string>()
  for (const index of harnessIndex.values()) {
    const bindings = buildEndpointBindings({
      harness: index.harness,
      power,
      devices: [...devices]
    })
    for (const binding of bindings) {
      if (binding.status !== 'bound') continue
      const resolve = (key: string, kind: string): string => {
        if (kind === 'pin') {
          if (!key.startsWith('pin:')) return ''
          const rest = key.slice(4)
          const at = rest.lastIndexOf(':')
          if (at <= 0) return ''
          const connectorId = rest.slice(0, at)
          const pinNo = rest.slice(at + 1)
          if (!index.pinsByConnector.get(connectorId)?.has(pinNo)) return ''
          return ensurePinNode(index.id, connectorId, pinNo)
        }
        return normalizeCanonical(key)
      }
      const a = resolve(binding.fromKey, binding.fromKind)
      const b = resolve(binding.toKey, binding.toKind)
      if (!a || !b || a === b) continue
      const pairKey = [a, b].sort().join('|')
      if (bindingSeen.has(pairKey)) continue
      bindingSeen.add(pairKey)
      addUndirected(a, b, (to) => ({
        kind: 'binding',
        id: `binding:${pairKey}`,
        to
      }))
    }
  }

  // 2) 物理导线：端点规则与 electricalModel 一致。
  const wireNode = (index: HarnessIndex, connectorId: string, pinNo: string, node: string): string => {
    const raw = text(node)
    if (raw) {
      if (raw.startsWith('gnd:')) {
        const id = text(raw.slice(4))
        return id ? ensureGroundNode(id) : ''
      }
      if (raw.startsWith('port:')) {
        const rest = raw.slice(5)
        const at = rest.indexOf(':')
        if (at <= 0 || at === rest.length - 1) return ''
        return ensurePortNode(rest.slice(0, at), rest.slice(at + 1))
      }
      if (raw.startsWith('fuse:')) {
        const rest = raw.slice(5)
        const at = rest.lastIndexOf(':')
        if (at <= 0) return ensureFuseNode(rest, 'OUT')
        const id = rest.slice(0, at)
        const terminal = rest.slice(at + 1).toUpperCase()
        if (terminal !== 'IN' && terminal !== 'OUT') return ''
        return ensureFuseNode(id, terminal)
      }
      return ensureSpliceNode(index.id, raw)
    }
    if (text(connectorId) && text(pinNo)) {
      return ensurePinNode(index.id, connectorId, pinNo)
    }
    return ''
  }

  for (const index of harnessIndex.values()) {
    for (const wire of index.wires.wires ?? []) {
      const a = wireNode(index, wire.fromConnector, wire.fromPin, wire.fromNode)
      const b = wireNode(index, wire.toConnector, wire.toPin, wire.toNode)
      if (!a || !b || a === b) continue
      const wireId = text(wire.id) || `wire-${index.id}-${text(wire.no)}`
      const wireNo = text(wire.no) || wireId
      addUndirected(a, b, (to) => ({
        kind: 'wire',
        id: `wire:${index.id}:${wireId}`,
        to,
        wireId,
        wireNo,
        harnessId: index.id,
        harnessCode: index.code
      }))
    }
  }

  // 3) 接插件配对：孔号映射优先；没映射的已用孔按信号名匹配。
  //    配对是物理插合，按无向边处理；单向只填一头时反向也可推导。
  const mateSeen = new Set<string>()
  const pairProcessed = new Set<string>()
  const pairKeyOf = (h1: string, c1: string, h2: string, c2: string): string =>
    [`${h1}/${c1}`, `${h2}/${c2}`].sort().join('|')

  const addMateEdge = (a: SideRef, b: SideRef, by: 'pinMap' | 'signal'): void => {
    const fromKey = ensurePinNode(a.index.id, a.connector.id, a.pinNo)
    const toKey = ensurePinNode(b.index.id, b.connector.id, b.pinNo)
    if (!fromKey || !toKey || fromKey === toKey) return
    const directionKey = `${fromKey}>${toKey}`
    if (mateSeen.has(directionKey) || mateSeen.has(`${toKey}>${fromKey}`)) return
    mateSeen.add(directionKey)
    const fromConnector = connectorCodeOf(a.index.code, a.connector, a.connector.id)
    const toConnector = connectorCodeOf(b.index.code, b.connector, b.connector.id)
    const fromLabel = `${fromConnector}.${a.pinNo}`
    const toLabel = `${toConnector}.${b.pinNo}`
    const payload = {
      kind: 'mate' as const,
      id: `mate:${fromKey}>${toKey}`,
      by,
      fromKey,
      toKey,
      fromLabel,
      toLabel,
      fromHarnessId: a.index.id,
      fromHarnessCode: a.index.code,
      toHarnessId: b.index.id,
      toHarnessCode: b.index.code
    }
    addEdge(fromKey, { ...payload, to: toKey })
    addEdge(toKey, { ...payload, to: fromKey })
  }

  const processPair = (indexA: HarnessIndex, connectorA: ConnectorRow, targetHarnessId: string, targetConnectorId: string): void => {
    const indexB = harnessIndex.get(targetHarnessId)
    const connectorB = indexB?.connectors.get(targetConnectorId)
    if (!indexB || !connectorB) return
    if (indexA.id === indexB.id && connectorA.id === connectorB.id) return
    const pairKey = pairKeyOf(indexA.id, connectorA.id, indexB.id, connectorB.id)
    if (pairProcessed.has(pairKey)) return
    pairProcessed.add(pairKey)

    const pinsA = indexA.pinsByConnector.get(connectorA.id) ?? new Map<string, PinRow>()
    const pinsB = indexB.pinsByConnector.get(connectorB.id) ?? new Map<string, PinRow>()
    const mappedA = new Set<string>()
    const mappedB = new Set<string>()

    // 本地孔号映射：Connector.pinMap 表示「本端孔 -> 对方孔」。
    for (const [fromPin, toPin] of parsePinMap(connectorA.pinMap)) {
      if (!pinsA.has(fromPin) || !pinsB.has(toPin)) continue
      mappedA.add(fromPin)
      mappedB.add(toPin)
      addMateEdge(
        { index: indexA, connector: connectorA, pinNo: fromPin },
        { index: indexB, connector: connectorB, pinNo: toPin },
        'pinMap'
      )
    }
    for (const [fromPin, toPin] of parsePinMap(connectorB.pinMap)) {
      if (!pinsB.has(fromPin) || !pinsA.has(toPin)) continue
      mappedB.add(fromPin)
      mappedA.add(toPin)
      addMateEdge(
        { index: indexB, connector: connectorB, pinNo: fromPin },
        { index: indexA, connector: connectorA, pinNo: toPin },
        'pinMap'
      )
    }

    // 信号名兜底：只给没有显式映射的孔配对；对方孔必须是「已用」孔。
    const pinRef = (index: HarnessIndex, connector: ConnectorRow, pinNo: string): SideRef => ({
      index,
      connector,
      pinNo
    })
    for (const [pinNo, row] of pinsA) {
      if (mappedA.has(pinNo)) continue
      const signal = text(row.signal)
      if (!signal) continue
      for (const [otherPin, otherRow] of pinsB) {
        if (mappedB.has(otherPin)) continue
        if (text(otherRow.state) !== '已用') continue
        if (text(otherRow.signal) !== signal) continue
        addMateEdge(pinRef(indexA, connectorA, pinNo), pinRef(indexB, connectorB, otherPin), 'signal')
      }
    }
    for (const [pinNo, row] of pinsB) {
      if (mappedB.has(pinNo)) continue
      const signal = text(row.signal)
      if (!signal) continue
      for (const [otherPin, otherRow] of pinsA) {
        if (mappedA.has(otherPin)) continue
        if (text(otherRow.state) !== '已用') continue
        if (text(otherRow.signal) !== signal) continue
        addMateEdge(pinRef(indexB, connectorB, pinNo), pinRef(indexA, connectorA, otherPin), 'signal')
      }
    }
  }

  for (const index of harnessIndex.values()) {
    for (const connector of index.connectors.values()) {
      const target = parseMateTarget(connector.mate)
      if (!target) continue
      processPair(index, connector, target.harnessId, target.connectorId)
    }
  }

  return { nodes, edges }
}

interface ParentLink {
  from: string
  edge: GraphEdge
}

function findPath(graph: PhysicalPathGraph, start: string, goal: string): Array<{ nodeKey: string; edge: GraphEdge | null }> | null {
  if (!graph.nodes.has(start) || !graph.nodes.has(goal)) return null
  if (start === goal) return [{ nodeKey: start, edge: null }]
  const visited = new Set<string>([start])
  const parent = new Map<string, ParentLink>()
  const queue: string[] = [start]
  let head = 0
  let found = false
  while (head < queue.length) {
    const current = queue[head++]
    for (const edge of graph.edges.get(current) ?? []) {
      if (visited.has(edge.to)) continue
      visited.add(edge.to)
      parent.set(edge.to, { from: current, edge })
      if (edge.to === goal) {
        found = true
        break
      }
      queue.push(edge.to)
    }
    if (found) break
  }
  if (!found) return null
  const chain: Array<{ nodeKey: string; edge: GraphEdge | null }> = []
  let cursor = goal
  while (cursor !== start) {
    const link = parent.get(cursor)
    if (!link) return null
    chain.push({ nodeKey: cursor, edge: link.edge })
    cursor = link.from
  }
  chain.push({ nodeKey: start, edge: null })
  chain.reverse()
  return chain
}

function edgeStep(
  edge: GraphEdge,
  currentKey: string,
  nextKey: string,
  graph: PhysicalPathGraph,
  at: number
): LogicalPathStep | null {
  if (edge.kind === 'binding') return null
  const fromMeta = graph.nodes.get(currentKey)
  const toMeta = graph.nodes.get(nextKey)
  if (edge.kind === 'wire') {
    return {
      kind: 'wire',
      key: `${edge.id}:${at}`,
      label: `导线 ${edge.wireNo || edge.wireId}`,
      detail: `${edge.harnessCode} · ${fromMeta?.label || currentKey} → ${toMeta?.label || nextKey}`,
      harnessId: edge.harnessId,
      harnessCode: edge.harnessCode,
      wireId: edge.wireId,
      wireNo: edge.wireNo
    }
  }
  const forward = currentKey === edge.fromKey
  const a = forward ? edge.fromLabel : edge.toLabel
  const b = forward ? edge.toLabel : edge.fromLabel
  return {
    kind: 'mate',
    key: `${edge.id}:${forward ? 'f' : 'r'}:${at}`,
    label: `配对 ${a} ↔ ${b}`,
    detail: `${edge.by === 'pinMap' ? '按孔号映射' : '按信号名匹配'} · ${a} ↔ ${b}`,
    harnessId: forward ? edge.fromHarnessId : edge.toHarnessId,
    harnessCode: forward ? edge.fromHarnessCode : edge.toHarnessCode
  }
}

/**
 * 推导一条显式逻辑导线的物理实现路径。
 *
 * status：
 * - `complete`：找到物理链路，steps 为按方向排列的端口 / 孔位 / 导线 / 并接点 / 配对件 / 保险丝 / 搭铁；
 * - `partial`：两端各自都有物理连接，但物理图里不连通；
 * - `logical`：至少一端还没绑定任何物理孔位 / 保险丝 / 搭铁点 / 导线，只有逻辑连接。
 */
export function deriveLogicalWirePath(
  wire: LogicalWireRow,
  graph: PhysicalPathGraph
): LogicalWirePath {
  const wireId = text(wire.id)
  const wireCode = text(wire.code) || wireId || '显式导线'
  const base: LogicalWirePath = {
    wireId,
    wireCode,
    status: 'logical',
    steps: [],
    wireCount: 0,
    spliceCount: 0,
    mateCount: 0,
    harnessIds: [],
    notes: []
  }
  const fromDevice = text(wire.fromDevice)
  const fromPort = text(wire.fromPort)
  const toDevice = text(wire.toDevice)
  const toPort = text(wire.toPort)
  if (!fromDevice || !fromPort || !toDevice || !toPort) {
    base.notes.push('起点或终点还没选完器件端口')
    return base
  }
  const start = devicePortKey(fromDevice, fromPort)
  const goal = devicePortKey(toDevice, toPort)
  if (start === goal) {
    base.notes.push('两端是同一个器件端口')
    return base
  }
  const startNode = graph.nodes.get(start)
  const goalNode = graph.nodes.get(goal)
  const startLabel = startNode?.label || `${fromDevice}.${fromPort}`
  const goalLabel = goalNode?.label || `${toDevice}.${toPort}`

  const chain = findPath(graph, start, goal)
  if (chain) {
    const steps: LogicalPathStep[] = []
    chain.forEach((item, index) => {
      const meta = graph.nodes.get(item.nodeKey)
      if (!meta) return
      if (index > 0 && item.edge) {
        const prev = chain[index - 1]
        const step = edgeStep(item.edge, prev.nodeKey, item.nodeKey, graph, index)
        if (step) steps.push(step)
      }
      steps.push({ ...meta })
    })
    return {
      ...base,
      status: 'complete',
      steps,
      wireCount: steps.filter((step) => step.kind === 'wire').length,
      spliceCount: steps.filter((step) => step.kind === 'splice').length,
      mateCount: steps.filter((step) => step.kind === 'mate').length,
      harnessIds: [...new Set(steps.map((step) => step.harnessId).filter((id): id is string => Boolean(id)))]
    }
  }

  const startDegree = graph.edges.get(start)?.length ?? 0
  const goalDegree = graph.edges.get(goal)?.length ?? 0
  const notes: string[] = []
  if (!startNode) notes.push(`起点 ${startLabel} 在器件功能定义里不存在`)
  else if (startDegree === 0) {
    notes.push(`起点 ${startLabel} 没有绑定物理孔位 / 保险丝 / 搭铁点，也没有物理导线直接落到该端口`)
  }
  if (!goalNode) notes.push(`终点 ${goalLabel} 在器件功能定义里不存在`)
  else if (goalDegree === 0) {
    notes.push(`终点 ${goalLabel} 没有绑定物理孔位 / 保险丝 / 搭铁点，也没有物理导线直接落到该端口`)
  }
  if (startNode && goalNode && startDegree > 0 && goalDegree > 0) {
    base.status = 'partial'
    notes.push(
      `起点 ${startLabel} 与终点 ${goalLabel} 各自都有物理连接，但物理图里不连通：检查中间是否缺导线、并接点，或配对件的孔号映射 / 信号名没对上`
    )
  }
  base.notes = notes
  return base
}

export function deriveLogicalWirePaths(
  wires: readonly LogicalWireRow[],
  graph: PhysicalPathGraph
): LogicalWirePath[] {
  return wires.map((wire) => deriveLogicalWirePath(wire, graph))
}

/** 路径汇总：给界面一行小字，同时也是测试的稳定断言入口。 */
export function logicalWirePathSummary(path: LogicalWirePath): string {
  if (path.status === 'complete') {
    const parts = [
      `${path.wireCount} 根导线`,
      `${path.spliceCount} 个并接点`,
      `${path.mateCount} 对配对`
    ]
    if (path.harnessIds.length > 1) parts.push(`跨 ${path.harnessIds.length} 条线束`)
    return `物理贯通 · ${parts.join(' · ')}`
  }
  if (path.status === 'partial') return '物理图不连通'
  return '仅逻辑连接'
}
