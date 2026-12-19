/** 整束电气原理图纯模型：元件 + 导线 + 归属线 + 网络 + 校核问题；图纸与泳道共用。 */

import type {
  ConnectorRow,
  DeviceRow,
  HarnessDoc,
  PinRow,
  PinSetRow,
  PowerDoc,
  SpliceRow,
  WireDoc,
  WireRow
} from '../api/harness'

import { buildBoardNets } from './schematicBoardNets'
import {
  BOARD_CONN_W,
  BOARD_FUSE_H,
  BOARD_FUSE_W,
  BOARD_GROUND_H,
  BOARD_GROUND_W,
  BOARD_SPLICE_H,
  BOARD_SPLICE_W,
  connKey,
  connectorHeight,
  fuseKey,
  groundKey,
  spliceKey
} from './schematicBoardKeys'

export type BoardView = 'sheet' | 'lanes' | 'blocks'
export type BoardNodeKind = 'connector' | 'splice' | 'fuse' | 'ground'

export interface BoardPinRow {
  pin: string
  signal: string
  desc: string
  kind: string
  fuse: string
  ground: string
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

export interface BoardLink {
  id: string
  kind: 'supply' | 'ground'
  from: BoardEnd
  to: BoardEnd
  label: string
}

export interface BoardNet {
  id: string
  label: string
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
}

export interface BoardInput {
  harness: HarnessDoc
  wires: WireDoc
  power: PowerDoc
  devices: DeviceRow[]
}

function defaultPins(set: PinSetRow): PinRow[] {
  const configs = set.configs ?? {}
  const first = Object.values(configs)[0]
  return Array.isArray(first) ? first : []
}

function endpoint(connector: string, pin: string, node: string): BoardEnd | null {
  if (node) return { nodeKey: spliceKey(node) }
  if (connector && pin) return { nodeKey: connKey(connector), pin }
  return null
}

export function sizeLabel(size: number | null): string {
  return size === null ? '?' : `${(size / 100).toFixed(size % 10 === 0 ? 1 : 2)}`
}

export function buildBoardModel(input: BoardInput): BoardModel {
  const { harness, wires: wireDoc, power, devices } = input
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
  for (const item of rawWires) {
    for (const end of [item.from, item.to]) {
      if (end.nodeKey.startsWith('conn:')) addUnique(connectorIds, end.nodeKey.slice(5))
      else if (end.nodeKey.startsWith('node:')) addUnique(spliceIds, end.nodeKey.slice(5))
    }
  }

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

  const nodes: BoardNode[] = []
  let order = 0
  for (const id of fuseRefs) {
    const use = fuseMap.get(id)!
    const fuse = use.fuse
    const rating = fuse.ratingMa === null ? '额定未填' : `${Math.round(fuse.ratingMa / 100) / 10} A`
    nodes.push({
      key: fuseKey(id),
      kind: 'fuse',
      id,
      code: fuse.code || '保险丝',
      name: use.sourceText && use.sourceText !== '未填' ? use.sourceText : fuse.upstream || '电源',
      sub: `${rating}${fuse.kind ? ` · ${fuse.kind}` : ''}`,
      width: BOARD_FUSE_W,
      height: BOARD_FUSE_H,
      rows: [],
      rating,
      detail: fuse.place || fuse.remark || '',
      order: order++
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
      if (!wired && !pin.fuse && !pin.ground) continue
      rows.push({
        pin: pin.no,
        signal: pin.signal || '',
        desc: pin.desc || pin.remark || '',
        kind: pin.kind || '',
        fuse: pin.fuse || '',
        ground: pin.ground || ''
      })
    }
    if (rows.length === 0) rows.push({ pin: '', signal: '未接线', desc: '', kind: '', fuse: '', ground: '' })
    const device = connector?.deviceId ? deviceMap.get(connector.deviceId) : undefined
    nodes.push({
      key: connKey(id),
      kind: 'connector',
      id,
      code: connector?.code || id,
      name: connector?.name || '',
      sub: device ? `${device.tag} ${device.name}`.trim() : connector?.model || '',
      width: BOARD_CONN_W,
      height: connectorHeight(rows.length),
      rows,
      rating: '',
      detail: [connector?.role, connector?.model, device ? `挂载 ${device.tag} ${device.name}` : '']
        .filter(Boolean)
        .join(' · '),
      order: order++
    })
  }
  for (const id of spliceIds) {
    const name = spliceMap.get(id)?.name || id
    nodes.push({
      key: spliceKey(id),
      kind: 'splice',
      id,
      code: name,
      name: '并接点',
      sub: '',
      width: BOARD_SPLICE_W,
      height: BOARD_SPLICE_H,
      rows: [],
      rating: '',
      detail: '几根线在这里是通的',
      order: order++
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
      order: order++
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
          label: pin.signal || '供电'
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

  // 连通分量 = 网络：导线把孔 / 并接点连在一起，同一分量里的线共享高亮。
  const pinSignals: Record<string, string> = {}
  for (const [key, pin] of Object.entries(pinIndex)) pinSignals[key] = pin.signal
  const nets: BoardNet[] = buildBoardNets(boardWires, links, nodes, pinSignals)

  return {
    harnessId: harness.id,
    harnessCode: harness.code,
    harnessName: harness.name,
    nodes,
    wires: boardWires,
    links,
    nets,
    issues,
    pinIndex
  }
}