/** 整束电气原理图纯模型：元件 + 导线 + 归属线 + 网络 + 校核问题；图纸与泳道共用。 */

import type {
  ConnectorRow,
  DeviceFunctional,
  DeviceRow,
  HarnessDoc,
  LogicalWireRow,
  PinRow,
  PinSetRow,
  PowerDoc,
  SpliceRow,
  WireDoc,
  WireRow
} from '../api/harness'

import type { ElectricalModel, NetKind } from './electricalModel'
import { buildElectricalModel } from './electricalModel'
import { functionalBlockHeight, functionalKindLabel, functionalProblems, groundPortId } from './deviceFunctional'
import { devicePortKey, logicalWireDeviceIds, logicalWirePortKeys } from './schematicTopology'
import { isSourceRole, parsePortRef, portRoleLabel } from './powerPorts'
import { resolveDeviceSymbol } from './deviceSymbols'
import { countSplicePorts, spliceBusHeight, type SplicePortCounts } from './schematicBoardSplice'
import { buildBoardPages, type BoardPageIndex } from './schematicPaging'
import type { SymbolDef } from './symbolLibrary'
import { classifyDevice, type SymbolKind } from './schematicSymbols'
import {
  BOARD_CONN_W,
  BOARD_DEVICE_W,
  BOARD_FUSE_H,
  BOARD_FUSE_W,
  BOARD_GROUND_H,
  BOARD_GROUND_W,
  BOARD_SPLICE_W,
  connKey,
  deviceKey,
  connectorHeight,
  fuseKey,
  groundKey,
  spliceKey
} from './schematicBoardKeys'

export type BoardView = 'sheet' | 'lanes' | 'blocks'
/** A3 图纸布局预设：标准横向 / 四区模块（旧版独立「模块」视图并入 A3 后保留的版面键）。 */
export type SheetLayoutPreset = 'standard' | 'blocks'
export type BoardNodeKind = 'connector' | 'device' | 'splice' | 'fuse' | 'ground'

export interface BoardPinRow {
  pin: string
  signal: string
  desc: string
  kind: string
  fuse: string
  ground: string
  /** 2.2：孔绑定的器件功能端口（`K1·86`）。 */
  bind?: string
}

export interface BoardNode {
  key: string
  kind: BoardNodeKind
  id: string
  code: string
  name: string
  sub: string
  width: number
  height: number
  rows: BoardPinRow[]
  rating: string
  detail: string
  order: number
  /** 接插件图纸元信息（1.4）：角色 / 视角 / 孔号起始 / 锁扣 / 盲堵与预留数。 */
  connectorMeta?: {
    role: string
    viewSide: string
    pinStart: string
    latch: string
    cavities: number
    blank: number
    reserved: number
  }
  /** 2.1：挂载器件（用于标准电气符号）与归类结果。 */
  device?: {
    tag: string
    name: string
    category: string
    systemTag: string
  }
  /** 2.2：器件对外功能定义（继电器联动 / 开关档位 / 配电盒端口）。 */
  functional?: DeviceFunctional
  /** 2.2：功能端口 → 绑定孔位标签（`X1·3`），用于在功能回路块里标出接到哪。 */
  portBinds?: Record<string, string[]>
  symbol?: SymbolKind
  /** 器件显式选择的符号库符号（空 = 没选 / 失效，按 `symbol` 自动画）。 */
  symbolDef?: SymbolDef
  /** 2.3：接插件声明的所在图页（`图号/页次`），用于分区与跨页引用。 */
  sheets?: string[]
  /** 方案 A：并接点两侧端口数（入线走左侧、出线走右侧），节点高度按端口数展开。 */
  splicePorts?: SplicePortCounts
}

export interface BoardEnd {
  nodeKey: string
  pin?: string
}

export interface BoardWire {
  id: string
  no: string
  size: number | null
  color: string
  color2: string
  from: BoardEnd
  to: BoardEnd
  lengthMm: number | null
  remark: string
}

export interface BoardLinkLogical {
  /** 显式逻辑导线 id（`lw-0001`）；旧数据缺失时退回显示编号。 */
  wireId: string
  code: string
  remark: string
  fromDevice: string
  fromPort: string
  toDevice: string
  toPort: string
  fromTag: string
  toTag: string
}

export interface BoardLink {
  id: string
  kind: 'supply' | 'ground' | 'logical'
  from: BoardEnd
  to: BoardEnd
  label: string
  /** 显式逻辑导线元数据；检查器详情 / 跳转编辑与端点标注使用。 */
  logical?: BoardLinkLogical
}

export interface BoardNet {
  id: string
  label: string
  /** 与电气连通模型一致：电源 / 搭铁 / 信号，不在视图层重复判断。 */
  kind: NetKind
  wires: string[]
  nodes: string[]
  signals: string[]
}

export interface BoardIssue {
  id: string
  severity: 'error' | 'warn'
  title: string
  detail: string
  targetKind: 'wire' | 'node'
  target: string
}

export interface BoardModel {
  harnessId: string
  harnessCode: string
  harnessName: string
  nodes: BoardNode[]
  wires: BoardWire[]
  links: BoardLink[]
  nets: BoardNet[]
  issues: BoardIssue[]
  pinIndex: Record<string, BoardPinRow & { connector: string; connectorKey: string; connectorCode: string }>
  /** 2.3：按接插件 `sheets` 分页后的页表与跨页引用。 */
  pageIndex: BoardPageIndex
}

export interface BoardInput {
  harness: HarnessDoc
  wires: WireDoc
  power: PowerDoc
  devices: DeviceRow[]
  /** 符号库（内置 + 自定义）：用于解析器件上显式指定的 `symbolId`。 */
  symbols?: SymbolDef[]
  /** 已算好的统一电气连通模型；不传时内部只算一次，避免各视图各推一遍。 */
  electrical?: ElectricalModel
  /** 显式逻辑导线（`electrical` 未带时兜底）；画成 `logical` 归属线。 */
  logicalWires?: LogicalWireRow[]
}

function defaultPins(set: PinSetRow): PinRow[] {
  const configs = set.configs ?? {}
  const first = Object.values(configs)[0]
  return Array.isArray(first) ? first : []
}

function endpoint(connector: string, pin: string, node: string): BoardEnd | null {
  const text = (node ?? '').trim()
  if (text) {
    if (text.startsWith('gnd:')) {
      const id = text.slice(4).trim()
      return id ? { nodeKey: groundKey(id) } : null
    }
    if (text.startsWith('fuse:')) {
      const rest = text.slice(5)
      const at = rest.indexOf(':')
      if (at <= 0) return null
      const id = rest.slice(0, at).trim()
      const terminal = rest.slice(at + 1).trim()
      if (id === '' || (terminal !== 'IN' && terminal !== 'OUT')) return null
      return { nodeKey: fuseKey(id) }
    }
    if (text.startsWith('port:')) {
      const rest = text.slice(5)
      const at = rest.indexOf(':')
      if (at <= 0 || at === rest.length - 1) return null
      return { nodeKey: deviceKey(rest.slice(0, at).trim()), pin: rest.slice(at + 1).trim() }
    }
    return { nodeKey: spliceKey(text) }
  }
  if (connector && pin) return { nodeKey: connKey(connector), pin }
  return null
}

export function sizeLabel(size: number | null): string {
  return size === null ? '?' : `${(size / 100).toFixed(size % 10 === 0 ? 1 : 2)}`
}

function wireEndKey(end: BoardEnd): string {
  return end.pin ? `${end.nodeKey}#${end.pin}` : end.nodeKey
}

/**
 * 把统一电气连通模型投影成画板用的网络：
 * 只保留本图实际画了导线的网络，节点 / 信号仍按画板端点收拢，
 * 但“哪些导线是一网”只由 `ElectricalModel` 决定。
 */
function boardNetsFromElectrical(
  electrical: ElectricalModel,
  wires: BoardWire[],
  pinSignals: Record<string, string>
): BoardNet[] {
  const wireMap = new Map(wires.map((wire) => [wire.id, wire]))
  const nets: BoardNet[] = []
  for (const net of electrical.nets) {
    const netWires = net.wires
      .map((wire) => wireMap.get(wire.id))
      .filter((wire): wire is BoardWire => Boolean(wire))
    if (netWires.length === 0) continue
    const nodes: string[] = []
    const signals: string[] = []
    const addNode = (key: string): void => {
      if (key && !nodes.includes(key)) nodes.push(key)
    }
    const addSignal = (signal: string): void => {
      if (signal && !signals.includes(signal)) signals.push(signal)
    }
    for (const wire of netWires) {
      for (const end of [wire.from, wire.to]) {
        addNode(end.nodeKey)
        addSignal(pinSignals[wireEndKey(end)] ?? '')
      }
    }
    nets.push({
      id: net.id,
      label: net.label,
      kind: net.kind,
      wires: netWires.map((wire) => wire.id),
      nodes,
      signals
    })
  }
  return nets
}

export function buildBoardModel(input: BoardInput): BoardModel {
  const { harness, wires: wireDoc, power, devices, symbols = [] } = input
  const logicalWires = input.electrical?.logicalWires ?? input.logicalWires ?? []
  const electrical =
    input.electrical ?? buildElectricalModel({ harness, wires: wireDoc, power, devices, logicalWires })
  const deviceMap = new Map(devices.map((item) => [item.id, item]))
  const pinMap = new Map<string, PinRow>()
  const pinConnector = new Map<string, string>()
  for (const set of harness.pins) {
    for (const pin of defaultPins(set)) {
      const key = `${set.connector}:${pin.no}`
      pinMap.set(key, pin)
      pinConnector.set(key, set.connector)
    }
  }

  // 先把所有导线的端点收齐，决定哪些接插件 / 并接点真的需要画在图上。
  const rawWires: { row: WireRow; from: BoardEnd; to: BoardEnd }[] = []
  const issues: BoardIssue[] = []
  for (const row of wireDoc.wires) {
    const from = endpoint(row.fromConnector, row.fromPin, row.fromNode)
    const to = endpoint(row.toConnector, row.toPin, row.toNode)
    if (from === null || to === null) {
      issues.push({
        id: `wire:${row.id}:endpoint`,
        severity: 'error',
        title: '导线端点没填完整',
        detail: `${row.no || row.id} 缺少起点或终点，画不到原理图上`,
        targetKind: 'wire',
        target: row.id
      })
      continue
    }
    rawWires.push({ row, from, to })
    if (row.wire === null) {
      issues.push({
        id: `wire:${row.id}:size`,
        severity: 'warn',
        title: '导线缺线径',
        detail: `${row.no || row.id} 没有填线径`,
        targetKind: 'wire',
        target: row.id
      })
    }
    if (!row.no.trim()) {
      issues.push({
        id: `wire:${row.id}:no`,
        severity: 'warn',
        title: '导线缺线号',
        detail: `${row.id} 还没有线号`,
        targetKind: 'wire',
        target: row.id
      })
    }
  }

  const connectorIds: string[] = []
  const spliceIds: string[] = []
  const addUnique = (list: string[], value: string) => {
    if (value && !list.includes(value)) list.push(value)
  }
  const directGroundIds: string[] = []
  const directFuseIds: string[] = []
  const directPortDeviceIds = new Set<string>()
  for (const item of rawWires) {
    for (const end of [item.from, item.to]) {
      if (end.nodeKey.startsWith('conn:')) addUnique(connectorIds, end.nodeKey.slice(5))
      else if (end.nodeKey.startsWith('node:')) addUnique(spliceIds, end.nodeKey.slice(5))
      else if (end.nodeKey.startsWith('ground:')) addUnique(directGroundIds, end.nodeKey.slice(7))
      else if (end.nodeKey.startsWith('fuse:')) addUnique(directFuseIds, end.nodeKey.slice(5))
      else if (end.nodeKey.startsWith('device:')) directPortDeviceIds.add(end.nodeKey.slice(7))
    }
  }
  // 显式逻辑导线落在孔位上的器件：即使这个接插件没有普通导线，也要画出来承载归属线。
  const logicalPairs = new Set<string>()
  for (const wire of logicalWires) {
    const ports = logicalWirePortKeys(wire)
    logicalPairs.add(ports.from)
    logicalPairs.add(ports.to)
  }
  if (logicalPairs.size > 0) {
    for (const set of harness.pins) {
      if (logicalPairs.size === 0) break
      for (const pin of defaultPins(set)) {
        if (pin.deviceId && pin.devicePort && logicalPairs.has(devicePortKey(pin.deviceId, pin.devicePort))) {
          addUnique(connectorIds, set.connector)
        }
      }
    }
  }

  // 方案 A 总线柱：导线终点落在并接点 = 入线（左端口），起点落在并接点 = 出线（右端口）。
  const splicePortCounts = countSplicePorts(spliceIds, rawWires)

  const connectorMap = new Map(harness.connectors.map((item: ConnectorRow) => [item.id, item]))
  const spliceMap = new Map(wireDoc.splices.map((item: SpliceRow) => [item.id, item]))
  const fuseMap = new Map(power.fuses.map((item) => [item.fuse.id, item]))
  const groundMap = new Map(power.grounds.map((item) => [item.ground.id, item]))

  // 孔上的保险丝 / 接地引用：只为本束真正引用的点建符号。
  const fuseRefs: string[] = []
  const groundRefs: string[] = []
  for (const connId of connectorIds) {
    const set = harness.pins.find((item) => item.connector === connId)
    const pins = set ? defaultPins(set) : []
    for (const pin of pins) {
      const wireKey = `${connId}:${pin.no}`
      const wired = rawWires.some(
        (item) =>
          (item.from.nodeKey === connKey(connId) && item.from.pin === pin.no) ||
          (item.to.nodeKey === connKey(connId) && item.to.pin === pin.no)
      )
      const linked = Boolean(pin.fuse || pin.ground)
      if (!wired && !linked) continue
      if (pin.fuse && fuseMap.has(pin.fuse)) addUnique(fuseRefs, pin.fuse)
      if (pin.ground && groundMap.has(pin.ground)) addUnique(groundRefs, pin.ground)
      pinConnector.set(wireKey, connId)
    }
  }

  // 物理导线直接落在搭铁点 / 保险丝端子上：也把这些点画成节点，别让整根线在图上消失。
  for (const id of directGroundIds) {
    if (groundMap.has(id)) addUnique(groundRefs, id)
  }
  for (const id of directFuseIds) {
    if (fuseMap.has(id)) addUnique(fuseRefs, id)
  }

  // 绑定电源页真实保险丝的保险丝器件：只要它落在本束（端口绑了本束孔位，或经显式逻辑导线
  // 连到本束器件），就把那条保险丝也画成节点，供显式逻辑导线按 fuseId 落点。
  // 不再按「器件位号 == 保险丝编号」猜。
  const boardDeviceIds = new Set<string>()
  const addDevice = (id: string): boolean => {
    const text = (id || '').trim()
    if (!text || boardDeviceIds.has(text) || !deviceMap.has(text)) return false
    boardDeviceIds.add(text)
    return true
  }
  // 物理导线直接落在器件端口上：即使该器件已挂了接插件，也要为直接落点画出器件卡片。
  for (const id of directPortDeviceIds) addDevice(id)
  for (const connId of connectorIds) {
    const set = harness.pins.find((item) => item.connector === connId)
    for (const pin of set ? defaultPins(set) : []) {
      if (pin.deviceId) addDevice(pin.deviceId)
    }
  }
  // 没有接插件的板子：显式逻辑导线的两端器件也要上板，否则整张图什么都画不出来。
  for (const id of logicalWireDeviceIds(logicalWires)) addDevice(id)
  let expanded = true
  while (expanded) {
    expanded = false
    for (const id of [...boardDeviceIds]) {
      const device = deviceMap.get(id)
      const fn = device?.functional
      if (fn?.kind === 'fuse') {
        const fuse = fuseMap.get((fn.fuseId ?? '').trim())?.fuse
        if (!fuse) continue
        const explicit = parsePortRef(fuse.upstreamPort)
        if (explicit && addDevice(explicit.deviceId)) expanded = true
        if (fuse.boxId) {
          const boxDevice = devices.find(
            (item) => item.functional?.kind === 'fuseBox' && (item.functional.boxId ?? '').trim() === fuse.boxId
          )
          if (boxDevice && addDevice(boxDevice.id)) expanded = true
        }
      }
    }
    for (const fuseId of fuseRefs) {
      const fuse = fuseMap.get(fuseId)?.fuse
      if (!fuse) continue
      const explicit = parsePortRef(fuse.upstreamPort)
      if (explicit && addDevice(explicit.deviceId)) expanded = true
      if (fuse.boxId) {
        const boxDevice = devices.find(
          (item) => item.functional?.kind === 'fuseBox' && (item.functional.boxId ?? '').trim() === fuse.boxId
        )
        if (boxDevice && addDevice(boxDevice.id)) expanded = true
      }
    }
  }
  for (const device of devices) {
    const fn = device.functional
    if (fn?.kind === 'fuse') {
      const fuseId = (fn.fuseId ?? '').trim()
      if (!fuseId || !fuseMap.has(fuseId) || !boardDeviceIds.has(device.id)) continue
      addUnique(fuseRefs, fuseId)
    } else if (fn?.kind === 'ground') {
      const groundId = (fn.groundId ?? '').trim()
      if (!groundId || !groundMap.has(groundId) || !boardDeviceIds.has(device.id)) continue
      addUnique(groundRefs, groundId)
    }
  }

  // 2.2：按器件汇总「功能端口 → 接插件孔位」，让功能回路块能标出每个端口接到哪。
  const portBinds = new Map<string, Record<string, string[]>>()
  for (const set of harness.pins) {
    const code = connectorMap.get(set.connector)?.code || set.connector
    for (const pin of defaultPins(set)) {
      if (!pin.deviceId || !pin.devicePort) continue
      const byPort = portBinds.get(pin.deviceId) ?? {}
      const list = byPort[pin.devicePort] ?? []
      const label = `${code}·${pin.no}`
      if (!list.includes(label)) list.push(label)
      byPort[pin.devicePort] = list
      portBinds.set(pin.deviceId, byPort)
    }
  }

  const nodes: BoardNode[] = []
  let order = 0
  for (const id of fuseRefs) {
    const use = fuseMap.get(id)!
    const fuse = use.fuse
    const rating = fuse.ratingMa === null ? '额定未填' : `${Math.round(fuse.ratingMa / 100) / 10} A`
    const box = fuse.boxId ? (power.boxes ?? []).find((item) => item.id === fuse.boxId) : undefined
    const placement = box
      ? `${box.code || box.id}${fuse.slot ? ` · 槽 ${fuse.slot}` : ''}`
      : fuse.place || ''
    const sourceRef = parsePortRef(fuse.upstreamPort)
    const sourceDevice = sourceRef ? deviceMap.get(sourceRef.deviceId) : undefined
    const sourceText = sourceDevice
      ? `端口 ${sourceDevice.tag || sourceDevice.id}.${sourceRef?.portId || ''}`
      : ''
    nodes.push({
      key: fuseKey(id),
      kind: 'fuse',
      id,
      code: fuse.code || '保险丝',
      name: sourceText || (use.sourceText && use.sourceText !== '未填' ? use.sourceText : fuse.upstream || '电源'),
      sub: `${rating}${fuse.kind ? ` · ${fuse.kind}` : ''}`,
      width: BOARD_FUSE_W,
      height: BOARD_FUSE_H,
      rows: [],
      rating,
      detail: [placement, fuse.remark].filter(Boolean).join(' · '),
      order: order++,
      symbol: 'fuse'
    })
  }
  for (const id of connectorIds) {
    const connector = connectorMap.get(id)
    const rows: BoardPinRow[] = []
    const pins = (() => {
      const set = harness.pins.find((item) => item.connector === id)
      return set ? defaultPins(set) : []
    })()
    for (const pin of pins) {
      const wired = rawWires.some(
        (item) =>
          (item.from.nodeKey === connKey(id) && item.from.pin === pin.no) ||
          (item.to.nodeKey === connKey(id) && item.to.pin === pin.no)
      )
      const bound = Boolean(pin.deviceId || pin.devicePort)
      if (!wired && !pin.fuse && !pin.ground && !bound) continue
      const boundDevice = pin.deviceId ? deviceMap.get(pin.deviceId) : undefined
      const bind = pin.deviceId || pin.devicePort
        ? `${boundDevice?.tag || pin.deviceId}·${pin.devicePort || '?'}`
        : ''
      rows.push({
        pin: pin.no,
        signal: pin.signal || '',
        desc: pin.desc || pin.remark || '',
        kind: pin.kind || '',
        fuse: pin.fuse || '',
        ground: pin.ground || '',
        bind
      })
    }
    if (rows.length === 0) {
      rows.push({ pin: '', signal: '未接线', desc: '', kind: '', fuse: '', ground: '', bind: '' })
    }
    const device = connector?.deviceId ? deviceMap.get(connector.deviceId) : undefined
    nodes.push({
      key: connKey(id),
      kind: 'connector',
      id,
      code: connector?.code || id,
      name: connector?.name || '',
      sub: device ? `${device.tag} ${device.name}`.trim() : connector?.model || '',
      width: BOARD_CONN_W,
      height: connectorHeight(rows.length, functionalBlockHeight(device?.functional)),
      rows,
      rating: '',
      detail: [connector?.role, connector?.model, device ? `挂载 ${device.tag} ${device.name}` : '']
        .filter(Boolean)
        .join(' · '),
      order: order++,
      connectorMeta: connector
        ? {
            role: connector.role || '',
            viewSide: connector.viewSide || '',
            pinStart: connector.pinStart || '',
            latch: connector.latch || '',
            cavities: connector.cavities || pins.length,
            blank: pins.filter((pin) => pin.state === '空置').length,
            reserved: pins.filter((pin) => pin.state === '预留').length
          }
        : undefined,
      device: device
        ? {
            tag: device.tag || '',
            name: device.name || '',
            category: device.category || '',
            systemTag: device.systemTag || ''
          }
        : undefined,
      functional: device?.functional?.kind ? device.functional : undefined,
      portBinds: device ? portBinds.get(device.id) : undefined,
      symbol: device ? classifyDevice(device) || 'load' : 'connector',
      symbolDef: device ? resolveDeviceSymbol(device.symbolId, device, symbols).symbol ?? undefined : undefined,
      sheets: connector?.sheets ? [...connector.sheets] : []
    })
  }
  // 独立器件节点：没有挂载接插件的器件（电源 / 开关 / 继电器 / 搭铁点器件等）
  // 直接画成器件卡片，显式逻辑导线才有落点；挂了接插件的器件仍由接插件承载，避免同器件画两遍。
  const hostedDeviceIds = new Set<string>()
  for (const id of connectorIds) {
    const deviceId = connectorMap.get(id)?.deviceId
    if (deviceId) hostedDeviceIds.add(deviceId)
  }
  const standaloneDeviceIds = [...boardDeviceIds].filter(
    (id) => !hostedDeviceIds.has(id) || directPortDeviceIds.has(id)
  )
  for (const id of standaloneDeviceIds) {
    const device = deviceMap.get(id)
    if (!device) continue
    const fn = device.functional
    const ports = fn?.ports ?? []
    const rows: BoardPinRow[] = ports.length > 0
      ? ports.map((port) => ({
          pin: port.id,
          signal: port.name || port.id,
          desc: port.role ? portRoleLabel(port.role) : '',
          kind: port.role === 'ground' ? '接地' : isSourceRole(port.role) ? '电源' : '',
          fuse: '',
          ground: '',
          bind: (portBinds.get(id)?.[port.id] ?? []).join(' / ')
        }))
      : [{ pin: '', signal: '未定义功能端口', desc: '', kind: '', fuse: '', ground: '', bind: '' }]
    nodes.push({
      key: deviceKey(device.id),
      kind: 'device',
      id: device.id,
      code: device.tag || device.id,
      name: device.name || '',
      sub: fn?.kind ? functionalKindLabel(fn.kind) : device.category || '',
      width: BOARD_DEVICE_W,
      height: connectorHeight(rows.length),
      rows,
      rating: '',
      detail: [device.category, device.systemTag, fn?.kind ? functionalKindLabel(fn.kind) : '']
        .filter(Boolean)
        .join(' · '),
      order: order++,
      device: {
        tag: device.tag || '',
        name: device.name || '',
        category: device.category || '',
        systemTag: device.systemTag || ''
      },
      functional: fn?.kind ? fn : undefined,
      portBinds: portBinds.get(id),
      symbol: classifyDevice(device) || 'load',
      symbolDef: resolveDeviceSymbol(device.symbolId, device, symbols).symbol ?? undefined
    })
  }
  // 供电上游器件引用（用于补独立器件到保险丝的 supply 边）
  for (const id of spliceIds) {
    const name = spliceMap.get(id)?.name || id
    const splicePorts = splicePortCounts.get(id) ?? { inCount: 0, outCount: 0 }
    nodes.push({
      key: spliceKey(id),
      kind: 'splice',
      id,
      code: name,
      name: '并接点',
      sub: '',
      width: BOARD_SPLICE_W,
      height: spliceBusHeight(splicePorts.inCount, splicePorts.outCount),
      rows: [],
      rating: '',
      detail: '几根线在这里是通的',
      order: order++,
      symbol: 'connector',
      splicePorts
    })
  }
  for (const id of groundRefs) {
    const use = groundMap.get(id)!
    const ground = use.ground
    nodes.push({
      key: groundKey(id),
      kind: 'ground',
      id,
      code: ground.code || '搭铁',
      name: ground.kind || '搭铁',
      sub: ground.mount || '',
      width: BOARD_GROUND_W,
      height: BOARD_GROUND_H,
      rows: [],
      rating: '',
      detail: ground.place || ground.remark || '',
      order: order++,
      symbol: 'ground'
    })
  }

  const nodeMap = new Map(nodes.map((node) => [node.key, node]))

  const boardWires: BoardWire[] = rawWires
    .filter((item) => nodeMap.has(item.from.nodeKey) && nodeMap.has(item.to.nodeKey))
    .map(({ row, from, to }) => ({
      id: row.id,
      no: row.no || '—',
      size: row.wire,
      color: row.color || '',
      color2: row.color2 || '',
      from,
      to,
      lengthMm: row.lengthMm,
      remark: row.remark || ''
    }))

  const links: BoardLink[] = []
  for (const connId of connectorIds) {
    const set = harness.pins.find((item) => item.connector === connId)
    const pins = set ? defaultPins(set) : []
    for (const pin of pins) {
      const to: BoardEnd = { nodeKey: connKey(connId), pin: pin.no }
      if (pin.fuse && nodeMap.has(fuseKey(pin.fuse))) {
        links.push({
          id: `supply:${pin.fuse}:${connId}:${pin.no}`,
          kind: 'supply',
          from: { nodeKey: fuseKey(pin.fuse) },
          to,
          label: pin.signal || (pin.fuseTerminal === 'IN' ? '保险丝进线' : '供电')
        })
      }
      if (pin.ground && nodeMap.has(groundKey(pin.ground))) {
        links.push({
          id: `ground:${pin.ground}:${connId}:${pin.no}`,
          kind: 'ground',
          from: to,
          to: { nodeKey: groundKey(pin.ground) },
          label: pin.signal || '搭铁'
        })
      }
    }
  }

  // 显式电源边：保险丝的上游端口（显式 upstreamPort 或 fuseBox 槽位端口）绑了孔位时，
  // 从那个孔所在的接插件节点直接拉一条 supply 到保险丝，电源 → 保险丝不再只是文字标签。
  for (const use of fuseMap.values()) {
    const fuse = use.fuse
    if (!nodeMap.has(fuseKey(fuse.id))) continue
    let sourceDeviceId = ''
    let sourcePortId = ''
    let sourceTag = ''
    const explicit = parsePortRef(fuse.upstreamPort)
    if (explicit) {
      const device = deviceMap.get(explicit.deviceId)
      const port = device?.functional?.ports?.find((item) => item.id === explicit.portId)
      if (device && port) {
        sourceDeviceId = device.id
        sourcePortId = port.id
        sourceTag = `上游端口 ${device.tag || device.id}.${port.id}`
      }
    }
    if (!sourceDeviceId && fuse.boxId && fuse.slot) {
      const slot = fuse.slot.trim()
      const boxDevice = devices.find(
        (item) => item.functional?.kind === 'fuseBox' && (item.functional.boxId ?? '').trim() === fuse.boxId
      )
      const slotPort = boxDevice?.functional?.ports?.find((port) => (port.slot ?? '').trim() === slot)
      if (boxDevice && slotPort) {
        sourceDeviceId = boxDevice.id
        sourcePortId = slotPort.id
        sourceTag = `槽位端口 ${boxDevice.tag || boxDevice.id}.${slotPort.id}（槽 ${slot}）`
      }
    }
    if (!sourceDeviceId || !sourcePortId) continue
    let sourceEnd: BoardEnd | null = null
    for (const set of harness.pins) {
      if (!nodeMap.has(connKey(set.connector))) continue
      for (const pin of defaultPins(set)) {
        if (pin.deviceId === sourceDeviceId && pin.devicePort === sourcePortId) {
          sourceEnd = { nodeKey: connKey(set.connector), pin: pin.no }
          break
        }
      }
      if (sourceEnd) break
    }
    if (!sourceEnd) {
      const deviceNode = nodeMap.get(deviceKey(sourceDeviceId))
      if (deviceNode) sourceEnd = { nodeKey: deviceNode.key, pin: sourcePortId }
    }
    if (!sourceEnd) continue
    const fuseNode = nodeMap.get(fuseKey(fuse.id))
    links.push({
      id: `supply-src:${fuse.id}`,
      kind: 'supply',
      from: sourceEnd,
      to: { nodeKey: fuseKey(fuse.id) },
      label: sourceTag || fuseNode?.code || '电源'
    })
  }

  // 显式逻辑导线：器件功能端口 → 画板节点。
  // 优先落到端口绑定的接插件节点；保险丝 / 配电盒类器件再退到对应保险丝节点。
  const logicalEnd = (deviceId: string, portId: string): BoardEnd | null => {
    for (const set of harness.pins) {
      if (!nodeMap.has(connKey(set.connector))) continue
      for (const pin of defaultPins(set)) {
        if (pin.deviceId === deviceId && pin.devicePort === portId) {
          return { nodeKey: connKey(set.connector), pin: pin.no }
        }
      }
    }
    const device = deviceMap.get(deviceId)
    const fn = device?.functional
    if (!fn) return null
    if (fn.kind === 'fuseBox' && fn.boxId) {
      for (const node of nodes) {
        if (node.kind !== 'fuse') continue
        const fuse = fuseMap.get(node.id)?.fuse
        if (!fuse || fuse.boxId !== fn.boxId) continue
        if (fuse.slot === portId || fuse.code === portId || fuse.id === portId) {
          return { nodeKey: node.key }
        }
      }
    }
    if (fn.kind === 'fuse') {
      const fuseId = (fn.fuseId ?? '').trim()
      if (!fuseId) return null
      const hit = nodeMap.get(fuseKey(fuseId))
      if (hit) return { nodeKey: hit.key }
    }
    if (fn.kind === 'ground' && portId === groundPortId(fn)) {
      const groundId = (fn.groundId ?? '').trim()
      if (!groundId) return null
      const hit = nodeMap.get(groundKey(groundId))
      if (hit) return { nodeKey: hit.key }
    }
    const standalone = nodeMap.get(deviceKey(deviceId))
    if (standalone) return { nodeKey: standalone.key, pin: portId }
    return null
  }
  const missingEndpointHint = (side: string, deviceId: string, portId: string): string => {
    const device = deviceMap.get(deviceId)
    const tag = device?.tag || deviceId || '器件'
    const fn = device?.functional
    if (fn?.kind === 'fuse') {
      const fuseId = (fn.fuseId ?? '').trim()
      if (!fuseId) return `${side}保险丝器件 ${tag} 还没绑定电源页保险丝（未绑定仅算原理图示意）`
      if (!fuseMap.has(fuseId)) return `${side}保险丝器件 ${tag} 绑定的保险丝已不存在`
    }
    if (fn?.kind === 'ground' && portId === groundPortId(fn)) {
      const groundId = (fn.groundId ?? '').trim()
      if (!groundId) return `${side}搭铁点器件 ${tag} 还没绑定电源页接地点（未绑定仅算原理图示意）`
      if (!groundMap.has(groundId)) return `${side}搭铁点器件 ${tag} 绑定的接地点已不存在`
    }
    return `${side} ${tag}.${portId || '?'} 没有绑定本束可画的接插件孔 / 保险丝 / 搭铁点节点`
  }
  for (const wire of logicalWires) {
    const from = logicalEnd(wire.fromDevice, wire.fromPort)
    const to = logicalEnd(wire.toDevice, wire.toPort)
    const code = (wire.code || wire.id || '').trim() || '显式导线'
    if (!from || !to) {
      const details: string[] = []
      if (!from) details.push(missingEndpointHint('起点', wire.fromDevice, wire.fromPort))
      if (!to) details.push(missingEndpointHint('终点', wire.toDevice, wire.toPort))
      issues.push({
        id: `logical:${wire.id || code}:endpoint`,
        severity: 'warn',
        title: '显式导线端点没落到图上',
        detail: `${code}：${details.join('；')}；A3 图纸与泳道里暂不绘制这条线`,
        targetKind: 'node',
        target: from?.nodeKey ?? to?.nodeKey ?? ''
      })
      continue
    }
    links.push({
      id: `logical:${wire.id || code}`,
      kind: 'logical',
      from,
      to,
      label: wire.remark ? `${code} · ${wire.remark}` : code,
      logical: {
        wireId: wire.id || code,
        code,
        remark: wire.remark || '',
        fromDevice: wire.fromDevice || '',
        fromPort: wire.fromPort || '',
        toDevice: wire.toDevice || '',
        toPort: wire.toPort || '',
        fromTag: deviceMap.get(wire.fromDevice)?.tag || '',
        toTag: deviceMap.get(wire.toDevice)?.tag || ''
      }
    })
  }

  // 2.2 功能回路校验：绑定悬空、功能定义自相矛盾、器件功能端口没绑孔。
  const boundPorts = new Map<string, Set<string>>()
  for (const set of harness.pins) {
    for (const pin of defaultPins(set)) {
      if (!pin.deviceId && !pin.devicePort) continue
      const key = connKey(set.connector)
      if (!nodeMap.has(key)) continue
      if (!pin.deviceId) {
        issues.push({
          id: `func:${set.connector}:${pin.no}:nodevice`,
          severity: 'error',
          title: '功能端口没选器件',
          detail: `${set.connector} ${pin.no} 号孔填了功能端口 ${pin.devicePort}，但没选器件`,
          targetKind: 'node',
          target: key
        })
        continue
      }
      const dev = deviceMap.get(pin.deviceId)
      if (!dev) {
        issues.push({
          id: `func:${set.connector}:${pin.no}:missing`,
          severity: 'error',
          title: '绑定的器件不存在',
          detail: `${set.connector} ${pin.no} 号孔绑定的器件已删除或改号`,
          targetKind: 'node',
          target: key
        })
        continue
      }
      if (!pin.devicePort) {
        issues.push({
          id: `func:${set.connector}:${pin.no}:noport`,
          severity: 'warn',
          title: '绑定了器件但没填功能端口',
          detail: `${set.connector} ${pin.no} 号孔选了器件 ${dev.tag}，功能端口为空`,
          targetKind: 'node',
          target: key
        })
        continue
      }
      if (!(dev.functional?.ports ?? []).some((port) => port.id === pin.devicePort)) {
        issues.push({
          id: `func:${set.connector}:${pin.no}:unknown`,
          severity: 'error',
          title: '功能端口不存在',
          detail: `${dev.tag} 的功能定义里没有端口 ${pin.devicePort}`,
          targetKind: 'node',
          target: key
        })
        continue
      }
      const bucket = boundPorts.get(dev.id) ?? new Set<string>()
      bucket.add(pin.devicePort)
      boundPorts.set(dev.id, bucket)
    }
  }
  for (const device of devices) {
    const functional = device.functional
    if (!functional?.kind) continue
    const host = connectorIds.find((id) => connectorMap.get(id)?.deviceId === device.id)
    const target = host
      ? connKey(host)
      : nodeMap.has(deviceKey(device.id))
        ? deviceKey(device.id)
        : device.id
    for (const [index, problem] of functionalProblems(functional).entries()) {
      issues.push({
        id: `func:${device.id}:def:${index}`,
        severity: 'error',
        title: `${device.tag} 功能定义有问题`,
        detail: problem,
        targetKind: 'node',
        target
      })
    }
    const bound = boundPorts.get(device.id) ?? new Set<string>()
    const groundId = functional.kind === 'ground' ? (functional.groundId ?? '').trim() : ''
    const groundFallback =
      functional.kind === 'ground' && !!groundId && groundMap.has(groundId)
      ? groundPortId(functional)
      : ''
    for (const port of functional.ports ?? []) {
      if (bound.has(port.id) || port.id === groundFallback) continue
      issues.push({
        id: `func:${device.id}:port:${port.id}`,
        severity: 'warn',
        title: '功能端口还没绑定孔位',
        detail: `${device.tag} 的端口 ${port.id}${port.name ? `（${port.name}）` : ''} 没有孔位指向它`,
        targetKind: 'node',
        target
      })
    }
  }

  const pinIndex: BoardModel['pinIndex'] = {}
  for (const node of nodes) {
    if (node.kind !== 'connector') continue
    for (const row of node.rows) {
      if (!row.pin) continue
      pinIndex[`${node.key}#${row.pin}`] = {
        ...row,
        connector: node.id,
        connectorKey: node.key,
        connectorCode: node.code
      }
    }
  }

  // 连通分量来自统一电气模型：视图只投影，不再自己并查集算一遍。
  const pinSignals: Record<string, string> = {}
  for (const key of Object.keys(pinIndex)) pinSignals[key] = pinIndex[key].signal
  const nets: BoardNet[] = boardNetsFromElectrical(electrical, boardWires, pinSignals)
  const pageIndex = buildBoardPages(
    nodes,
    [
      ...boardWires.map((wire) => ({ id: wire.id, no: wire.no, from: wire.from, to: wire.to })),
      ...links.map((link) => ({ id: link.id, no: link.label, from: link.from, to: link.to }))
    ]
  )

  return {
    harnessId: harness.id,
    harnessCode: harness.code,
    harnessName: harness.name,
    nodes,
    wires: boardWires,
    links,
    nets,
    issues,
    pinIndex,
    pageIndex
  }
}