/**
 * 原理图式线束图模型（新画板引擎）：
 *
 * - 接插件按原理图风格画成「表头 + 全孔位表」，不折叠空置孔；每个孔标线号 / 端子代号 / 线色；
 * - 走向树节点、并接点、搭铁、悬空端统一成可移动节点，位置由自动布局 + 人工覆盖（持久化）合成；
 * - 树边自动正交 / 直连走线，粗细按断面；端子线仍从孔位汇到汇总线再并入总线；
 * - 每根导线有真实走线几何：从孔位出发，经束中心线到另一端；并接点沿同一电气网络追踪到全部终点。
 *
 * 老的 `buildBoard` 只作为「自动布局初始位置」的来源，不在新图层里渲染。
 */
import type {
  ConnectorRow,
  GroundRow,
  PinRow,
  PinSetRow,
  TreeDoc,
  TreeSegmentRow,
  WireRow
} from '../../api/harness'
import { externalEndpointLabel, isExternalEndpoint } from '../harnessWire'

import { buildBoard, type BoardScope, type BoardSource } from './boardModel'
import { readFlow } from './boardFlow'
import { assignBranchSides, type RouteSide } from './branchSides'
import { bundleDia, trunkWidth } from './boardMetrics'
import { pinsOfSet } from './pinTable'
import {
  pathTouchesBoxes,
  routeAvoidingBoxes,
  type OrthoBox,
  type OrthoEscape,
  type OrthoPoint
} from '../orthoRoute'
import {
  defaultBundlePortId,
  isBundlePortLinkTarget,
  normalizeBundlePortRows,
  type BundlePortRow,
  type BundlePortSide
} from './bundlePorts'
import { BOARD_CONN_PAD, BOARD_CONN_W, BOARD_HEADER_H, BOARD_ROW_H } from '../schematicBoardKeys'
import type { HarnessViewMode } from './harnessViewMode'

export interface SchematicPoint {
  x: number
  y: number
}

export interface SchematicPin {
  no: string
  state: string
  signal: string
  desc: string
  kind: string
  dir: string
  wire: number | null
  terminal: string
  wireNo: string
  wireId: string
  color: string
  color2: string
  used: boolean
  hit: boolean
  /** 孔位出线口（符号边缘）与汇总线坐标（世界坐标）。 */
  x: number
  y: number
  railX: number
  railY: number
}

export type SchematicExitSide = 'left' | 'right' | 'up' | 'down'

export type SchematicLeadSide = 'left' | 'right'

export interface SchematicHouse {
  id: string
  key: string
  treeNodeId: string
  code: string
  name: string
  model: string
  cavities: number
  role: string
  gender: 'male' | 'female' | null
  latch: string
  pinMap: string
  pins: SchematicPin[]
  /** 左上角（兼容原检查器 x/y）。 */
  x: number
  y: number
  w: number
  h: number
  cx: number
  cy: number
  headerH: number
  rowH: number
  /** 横放时的原始尺寸（线束图画板固定横放，不再旋转符号）。 */
  naturalW: number
  naturalH: number
  /** 出线方向：按接入方向自动在左 / 右 / 上 / 下里选，也允许手动覆盖。 */
  exitSide: SchematicExitSide
  /** 左 / 右出线时汇线在左 / 右侧；上 / 下出线时仅保留兼容字段。 */
  leadSide: SchematicLeadSide
  railX: number
  portX: number
  portY: number
  hit: boolean[] | null
  only: boolean
}

export interface SchematicBranch {
  id: string
  key: string
  treeNodeId: string
  kind: string
  name: string
  short: string
  remark: string
  x: number
  y: number
  w: number
  h: number
  pass: number
  own: number
  along: number
  up: { id: string; mm: number | null } | null
  downs: { id: string; mm: number | null }[]
  devices: string[]
}

export interface SchematicSplice {
  id: string
  key: string
  name: string
  x: number
  y: number
  labelY: number
  incoming: number
  outgoing: number
  gain: number
  at: string
  placed: boolean
  anchorNodeId: string
  w: number
  h: number
}

export interface SchematicGround {
  key: string
  id: string
  ref: string
  code: string
  name: string
  place: string
  kind: string
  x: number
  y: number
  w: number
  h: number
}

export interface SchematicFloat {
  key: string
  id: string
  wireId: string
  side: 'from' | 'to'
  label: string
  x: number
  y: number
  w: number
  h: number
}

export interface SchematicBundlePort {
  /** 独立命名空间：port-xxxx。 */
  id: string
  key: string
  connectorId: string
  connectorKey: string
  name: string
  side: BundlePortSide
  offset: number
  /** 默认出线口：跟随接插件出线方向，不可手动删除。 */
  auto: boolean
  x: number
  y: number
  /** 图纸绘制关系：只指向可见的分支点 / 并接点 key。 */
  links: string[]
}

export interface SchematicBundlePortLink {
  id: string
  portId: string
  portKey: string
  connectorKey: string
  targetKey: string
  points: SchematicPoint[]
  mid: SchematicPoint
}

export interface SchematicNodeSummary {
  key: string
  kind: 'connector' | 'branch' | 'splice' | 'ground' | 'float'
  id: string
  treeNodeId: string
  x: number
  y: number
  w: number
  h: number
  cx: number
  cy: number
  label: string
  sub: string
}

export interface SchematicEdgeLabel {
  x: number
  y: number
  text: string
}

export interface SchematicEdge {
  id: string
  fromKey: string
  toKey: string
  points: SchematicPoint[]
  mid: SchematicPoint
  x1: number
  x2: number
  y: number
  wires: number
  diaMm: number | null
  width: number
  unknown: number
  lenMm: number | null
  label: SchematicEdgeLabel | null
}

export type SchematicEndKind = 'pin' | 'splice' | 'ground' | 'tree' | 'float'

export interface SchematicWireEnd {
  kind: SchematicEndKind
  /** 端点所在图元 key（house:/splice:/ground:/branch:/float:）。 */
  nodeKey: string
  label: string
  connectorId: string
  pinNo: string
  x: number
  y: number
}

export interface SchematicWirePath {
  id: string
  wireId: string
  no: string
  color: string
  color2: string
  wire: number | null
  points: SchematicPoint[]
  from: SchematicWireEnd
  to: SchematicWireEnd
  usedSegments: string[]
  labelAt: SchematicPoint
}

export interface HarnessSchematicBoard {
  houses: SchematicHouse[]
  branches: SchematicBranch[]
  splices: SchematicSplice[]
  grounds: SchematicGround[]
  floats: SchematicFloat[]
  /** 线束图 / 布局层出线口；不进入孔位表、导线端点或电气统计。 */
  bundlePorts: SchematicBundlePort[]
  bundlePortLinks: SchematicBundlePortLink[]
  nodes: SchematicNodeSummary[]
  edges: SchematicEdge[]
  /** 兼容原工作台字段：与 edges 同源。 */
  runs: SchematicEdge[]
  wirePaths: SchematicWirePath[]
  wireById: Map<string, SchematicWirePath>
  /** 构建时的视图模式：原理图式线束图 / 紧凑束线图。 */
  viewMode: HarnessViewMode
  bounds: { x1: number; y1: number; x2: number; y2: number }
  trunk: { x1: number; x2: number; y: number }
  forks: []
  bridges: []
  sideBranches: []
  stems: []
  segments: []
}

export interface HarnessBoardLayout {
  positions?: Record<string, SchematicPoint>
  spliceAnchors?: Record<string, string>
  /** 人工指定/切换的出线方向覆盖（接插件 key → 方向）；缺省为自动判定。 */
  exits?: Record<string, SchematicExitSide>
  /** 图纸层出线口（默认出线口只在有改名 / 连线等定制时落盘，额外出线口始终落盘）。 */
  bundlePorts?: BundlePortRow[]
}

export interface SchematicBuildOptions {
  scope?: BoardScope
  positions?: Record<string, SchematicPoint>
  spliceAnchors?: Record<string, string>
  exits?: Record<string, SchematicExitSide>
  bundlePorts?: BundlePortRow[]
  grounds?: GroundRow[]
  linkStyle?: 'elbow' | 'diagonal'
  /** 默认 schematic（接插件全孔位表 + 端子线）；bundle 只画接插件简图与束线。 */
  viewMode?: HarnessViewMode
}

export function harnessBoardLayoutKey(harnessId: string): string {
  return `harness-board-layout-v2:${harnessId}`
}

export function normalizeHarnessBoardLayout(raw: unknown): HarnessBoardLayout {
  if (raw === null || typeof raw !== 'object') return {}
  const data = raw as { positions?: unknown; spliceAnchors?: unknown }
  const positions: Record<string, SchematicPoint> = {}
  if (data.positions !== null && typeof data.positions === 'object') {
    for (const [key, value] of Object.entries(data.positions as Record<string, unknown>)) {
      if (value === null || typeof value !== 'object') continue
      const x = Number((value as { x?: unknown }).x)
      const y = Number((value as { y?: unknown }).y)
      if (!Number.isFinite(x) || !Number.isFinite(y)) continue
      positions[key] = { x, y }
    }
  }
  const spliceAnchors: Record<string, string> = {}
  if (data.spliceAnchors !== null && typeof data.spliceAnchors === 'object') {
    for (const [key, value] of Object.entries(data.spliceAnchors as Record<string, unknown>)) {
      if (typeof value === 'string') spliceAnchors[key] = value
    }
  }
  const exits: Record<string, SchematicExitSide> = {}
  const rawExits = (raw as { exits?: unknown }).exits
  if (rawExits !== null && typeof rawExits === 'object') {
    for (const [key, value] of Object.entries(rawExits as Record<string, unknown>)) {
      if (value === 'left' || value === 'right' || value === 'up' || value === 'down') {
        exits[key] = value
      }
    }
  }
  const bundlePorts = normalizeBundlePortRows((raw as { bundlePorts?: unknown }).bundlePorts)
  const result: HarnessBoardLayout = { positions, spliceAnchors }
  if (Object.keys(exits).length > 0) result.exits = exits
  if (bundlePorts.length > 0) result.bundlePorts = bundlePorts
  return result
}

// 接插件尺寸与原理图接插件共用同一套常量，保证线束图 / 原理图外观一致。
const CONNECTOR_W = BOARD_CONN_W
const CONNECTOR_HEADER_H = BOARD_HEADER_H
const CONNECTOR_ROW_H = BOARD_ROW_H
const CONNECTOR_PAD_BOTTOM = BOARD_CONN_PAD
const CONNECTOR_RAIL_SIDE = 78
const CONNECTOR_RAIL_VERTICAL = 68
/** 上 / 下出线时孔位端点沿卡片顶 / 底边的内侧留白与间距计算（方案 B）。 */
const CONNECTOR_EDGE_PAD = 34
const SPLICE_W = 88
const SPLICE_H = 38
const GROUND_W = 100
const GROUND_H = 38
const FLOAT_W = 86
const FLOAT_H = 30
export const BRANCH_SIZE = 24
/** 束线视图的接插件简图尺寸：紧凑卡片，只放编号 / 型号和孔号格。 */
const BUNDLE_CONN_W = 176
const BUNDLE_CONN_HEADER_H = 34
const BUNDLE_CONN_ROW_H = 18
const BUNDLE_CONN_PAD = 8

function bundleConnectorHeight(pinCount: number): number {
  const cols = pinCount > 2 ? 2 : 1
  const rows = Math.max(1, Math.ceil(Math.max(1, pinCount) / cols))
  return BUNDLE_CONN_HEADER_H + rows * BUNDLE_CONN_ROW_H + BUNDLE_CONN_PAD
}

function sortPinNo<T extends { no: string }>(rows: T[]): T[] {
  const keyOf = (no: string): [string, number] => {
    const m = /^([^\d]*)(\d+)$/.exec(no.trim())
    if (m === null) return [no, 0]
    return [m[1], Number(m[2])]
  }
  return [...rows].sort((a, b) => {
    const ka = keyOf(a.no)
    const kb = keyOf(b.no)
    if (ka[0] !== kb[0]) return ka[0] < kb[0] ? -1 : 1
    return ka[1] - kb[1]
  })
}

function clip(text: string, max = 12): string {
  const value = (text ?? '').trim()
  return value.length > max ? `${value.slice(0, max - 1)}…` : value
}

function shortBranchName(name: string, id: string): string {
  const text = (name ?? '').trim()
  if (text !== '') {
    const stripped = text.replace(/^分支点\s*/u, '').trim()
    if (stripped !== '') return stripped.slice(0, 2)
    return text.slice(0, 2)
  }
  return id.slice(-2).toUpperCase()
}

function samePoint(a: SchematicPoint, b: SchematicPoint): boolean {
  return Math.abs(a.x - b.x) < 0.01 && Math.abs(a.y - b.y) < 0.01
}

function pushPoint(path: SchematicPoint[], point: SchematicPoint): void {
  if (path.length === 0 || !samePoint(path[path.length - 1], point)) {
    path.push({ x: Math.round(point.x * 10) / 10, y: Math.round(point.y * 10) / 10 })
  }
}

function simplifyPoints(points: SchematicPoint[]): SchematicPoint[] {
  const dedup: SchematicPoint[] = []
  for (const point of points) pushPoint(dedup, point)
  if (dedup.length <= 2) return dedup
  const out: SchematicPoint[] = [dedup[0]]
  for (let i = 1; i < dedup.length - 1; i += 1) {
    const a = out[out.length - 1]
    const b = dedup[i]
    const c = dedup[i + 1]
    const cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
    const collinear = Math.abs(cross) < 0.05
    if (!collinear) {
      out.push(b)
      continue
    }
    // 同一直线上且方向一致时丢掉中间点；折返（比如并接点引线）则保留。
    const dot = (b.x - a.x) * (c.x - b.x) + (b.y - a.y) * (c.y - b.y)
    if (dot < 0) out.push(b)
  }
  out.push(dedup[dedup.length - 1])
  return out
}

/**
 * 图纸层出线口连线：按出线口方向伸出一小段，再正交折到分支点 / 并接点中心。
 * 连线统一避开接插件符号矩形；目标在接插件背面时走一个贴边小拐线，而不是横穿卡片被遮挡。
 */
function bundlePortLinkPoints(
  port: { x: number; y: number; side: BundlePortSide },
  target: { x: number; y: number },
  obstacles: OrthoBox[] = [],
  targetSide?: RouteSide
): SchematicPoint[] {
  const stub = 16
  const dx = port.side === 'left' ? -1 : port.side === 'right' ? 1 : 0
  const dy = port.side === 'up' ? -1 : port.side === 'down' ? 1 : 0
  const lead = { x: port.x + dx * stub, y: port.y + dy * stub }
  const routed = routeFromStub(lead, target, port.side, obstacles, targetSide)
  if (routed !== null) {
    return simplifyPoints([{ x: port.x, y: port.y }, ...routed])
  }
  const raw: SchematicPoint[] =
    port.side === 'left' || port.side === 'right'
      ? [
          { x: port.x, y: port.y },
          lead,
          { x: target.x, y: lead.y },
          { x: target.x, y: target.y }
        ]
      : [
          { x: port.x, y: port.y },
          lead,
          { x: lead.x, y: target.y },
          { x: target.x, y: target.y }
        ]
  return simplifyPoints(raw)
}

function midpointAlong(points: SchematicPoint[]): SchematicPoint {
  if (points.length === 0) return { x: 0, y: 0 }
  if (points.length === 1) return points[0]
  let total = 0
  for (let i = 1; i < points.length; i += 1) {
    total += Math.hypot(points[i].x - points[i - 1].x, points[i].y - points[i - 1].y)
  }
  let remain = total / 2
  for (let i = 1; i < points.length; i += 1) {
    const seg = Math.hypot(points[i].x - points[i - 1].x, points[i].y - points[i - 1].y)
    if (remain <= seg && seg > 0.001) {
      const t = remain / seg
      return {
        x: points[i - 1].x + (points[i].x - points[i - 1].x) * t,
        y: points[i - 1].y + (points[i].y - points[i - 1].y) * t
      }
    }
    remain -= seg
  }
  return points[points.length - 1]
}

function reversePoints(points: SchematicPoint[]): SchematicPoint[] {
  return [...points].reverse().map((point) => ({ ...point }))
}

function buildPins(
  connector: ConnectorRow,
  set: PinSetRow | undefined,
  wires: WireRow[],
  featureValue: string
): SchematicPin[] {
  let rows: PinRow[] = pinsOfSet(set)
  if (rows.length === 0) {
    rows = Array.from({ length: Math.max(1, connector.cavities) }, (_, i) => ({
      no: String(i + 1),
      state: '空置',
      signal: '',
      code: '',
      desc: '',
      descSrc: '',
      kind: '',
      dir: '',
      currentMa: null,
      wire: null,
      terminal: '',
      fuse: '',
      ground: '',
      deviceId: '',
      devicePort: '',
      remark: ''
    }))
  }
  const byNo = new Map(rows.map((row) => [row.no, row]))
  for (const wire of wires) {
    if (wire.fromConnector === connector.id && wire.fromPin !== '' && !byNo.has(wire.fromPin)) {
      byNo.set(wire.fromPin, {
        no: wire.fromPin,
        state: '已用',
        signal: '',
        code: '',
        desc: '',
        descSrc: '',
        kind: '',
        dir: '',
        currentMa: null,
        wire: wire.wire,
        terminal: '',
        fuse: '',
        ground: '',
        deviceId: '',
        devicePort: '',
        remark: ''
      })
    }
    if (wire.toConnector === connector.id && wire.toPin !== '' && !byNo.has(wire.toPin)) {
      byNo.set(wire.toPin, {
        no: wire.toPin,
        state: '已用',
        signal: '',
        code: '',
        desc: '',
        descSrc: '',
        kind: '',
        dir: '',
        currentMa: null,
        wire: wire.wire,
        terminal: '',
        fuse: '',
        ground: '',
        deviceId: '',
        devicePort: '',
        remark: ''
      })
    }
  }
  const sorted = sortPinNo([...byNo.values()])
  const hitOn = featureValue !== ''
  return sorted.map((row) => {
    let hitWire: WireRow | null = null
    for (const wire of wires) {
      if (wire.fromConnector === connector.id && wire.fromPin === row.no) {
        hitWire = wire
        break
      }
      if (wire.toConnector === connector.id && wire.toPin === row.no) {
        hitWire = wire
        break
      }
    }
    const signal = row.signal ?? ''
    const desc = row.desc ?? ''
    const featureHit =
      hitOn && (signal !== '' ? signal : desc) === featureValue
    const used = hitWire !== null || row.state === '已用'
    return {
      no: row.no,
      state: row.state || (used ? '已用' : '空置'),
      signal,
      desc,
      kind: row.kind ?? '',
      dir: row.dir ?? '',
      wire: hitWire?.wire ?? row.wire ?? null,
      terminal: row.terminal ?? '',
      wireNo: hitWire !== null ? hitWire.no || hitWire.id : '',
      wireId: hitWire?.id ?? '',
      color: hitWire?.color ?? '',
      color2: hitWire?.color2 ?? '',
      used,
      hit: !hitOn || featureHit,
      x: 0,
      y: 0,
      railX: 0,
      railY: 0
    }
  })
}

function computeVisibility(source: BoardSource, scope: BoardScope): {
  allowedConnectorIds: Set<string> | null
  visibleNodeIds: Set<string>
  visibleSegmentIds: Set<string>
} {
  const allNodes = new Set(source.tree.nodes.map((node) => node.id))
  const allSegs = new Set(source.tree.segments.map((seg) => seg.id))
  if (scope.kind === 'all') {
    return { allowedConnectorIds: null, visibleNodeIds: allNodes, visibleSegmentIds: allSegs }
  }
  if (scope.kind === 'branch') {
    const head = source.tree.segments.find((seg) => seg.id === scope.segment)
    if (head === undefined) {
      return { allowedConnectorIds: new Set(), visibleNodeIds: new Set(), visibleSegmentIds: new Set() }
    }
    const kids = new Map<string, TreeSegmentRow[]>()
    for (const seg of source.tree.segments) {
      const list = kids.get(seg.from) ?? []
      list.push(seg)
      kids.set(seg.from, list)
    }
    const subtree = new Set<string>()
    const queue = [head.to]
    while (queue.length > 0) {
      const id = queue.shift() as string
      if (subtree.has(id)) continue
      subtree.add(id)
      for (const kid of kids.get(id) ?? []) queue.push(kid.to)
    }
    const visibleNodeIds = new Set([head.from, ...subtree])
    const visibleSegmentIds = new Set([
      head.id,
      ...source.tree.segments.filter((seg) => subtree.has(seg.from)).map((seg) => seg.id)
    ])
    const allowedConnectorIds = new Set(
      source.tree.nodes
        .filter((node) => node.kind === '接插件' && visibleNodeIds.has(node.id) && node.connector !== '')
        .map((node) => node.connector)
    )
    return { allowedConnectorIds, visibleNodeIds, visibleSegmentIds }
  }
  // feature: only 时只留命名中的接插件；否则全部结构保留，仅把不相关孔淡显。
  if (scope.only === true) {
    const matched = new Set<string>()
    const hit = scope.value
    const wireAt = new Map<string, string>()
    for (const wire of source.wires) {
      if (wire.fromConnector !== '' && wire.fromPin !== '') {
        wireAt.set(`${wire.fromConnector}\u0001${wire.fromPin}`, wire.id)
      }
      if (wire.toConnector !== '' && wire.toPin !== '') {
        wireAt.set(`${wire.toConnector}\u0001${wire.toPin}`, wire.id)
      }
    }
    for (const set of source.pins) {
      for (const row of pinsOfSet(set)) {
        const key = row.signal !== '' ? row.signal : row.desc
        if (key === hit) {
          matched.add(set.connector)
        }
      }
    }
    // 命中的接插件若没有孔位表，也保持整台可见，避免空图。
    if (matched.size > 0) {
      const nodeConnector = new Map<string, string>()
      for (const node of source.tree.nodes) {
        if (node.kind === '接插件' && node.connector !== '') nodeConnector.set(node.id, node.connector)
      }
      const visibleNodeIds = new Set<string>()
      const visibleSegmentIds = new Set<string>()
      const parentSeg = new Map<string, TreeSegmentRow>()
      for (const seg of source.tree.segments) parentSeg.set(seg.to, seg)
      const includeNode = (id: string): void => {
        let cur = id
        let guard = source.tree.nodes.length + 2
        while (cur !== '' && guard > 0) {
          guard -= 1
          if (visibleNodeIds.has(cur)) break
          visibleNodeIds.add(cur)
          const parent = parentSeg.get(cur)
          if (parent === undefined) break
          visibleSegmentIds.add(parent.id)
          cur = parent.from
        }
      }
      for (const node of source.tree.nodes) {
        if (node.kind === '接插件' && matched.has(node.connector)) includeNode(node.id)
      }
      const keepConnectors = new Set(matched)
      return { allowedConnectorIds: keepConnectors, visibleNodeIds, visibleSegmentIds }
    }
    return { allowedConnectorIds: null, visibleNodeIds: allNodes, visibleSegmentIds: allSegs }
  }
  return { allowedConnectorIds: null, visibleNodeIds: allNodes, visibleSegmentIds: allSegs }
}

function stubOffsetOf(side: SchematicExitSide | undefined, stub: number): SchematicPoint {
  if (side === 'left') return { x: -stub, y: 0 }
  if (side === 'right') return { x: stub, y: 0 }
  if (side === 'up') return { x: 0, y: -stub }
  if (side === 'down') return { x: 0, y: stub }
  return { x: 0, y: 0 }
}

function routePolyline(
  a: { x: number; y: number; side?: SchematicExitSide },
  b: { x: number; y: number; side?: SchematicExitSide },
  style: 'elbow' | 'diagonal'
): SchematicPoint[] {
  if (style === 'diagonal') {
    return simplifyPoints([{ x: a.x, y: a.y }, { x: b.x, y: b.y }])
  }
  const points: SchematicPoint[] = []
  pushPoint(points, { x: a.x, y: a.y })
  const offA = stubOffsetOf(a.side, 14)
  const offB = stubOffsetOf(b.side, 14)
  const sa = { x: a.x + offA.x, y: a.y + offA.y }
  pushPoint(points, sa)
  const sb = { x: b.x + offB.x, y: b.y + offB.y }
  if (Math.abs(sa.y - sb.y) < 0.5) {
    pushPoint(points, sb)
  } else if (Math.abs(sa.x - sb.x) < 0.5) {
    pushPoint(points, { x: sa.x, y: sb.y })
  } else {
    const midX = (sa.x + sb.x) / 2
    pushPoint(points, { x: midX, y: sa.y })
    pushPoint(points, { x: midX, y: sb.y })
    pushPoint(points, sb)
  }
  pushPoint(points, { x: b.x, y: b.y })
  return simplifyPoints(points)
}

const ROUTE_STUB = 14
const ROUTE_CLEARANCE = 10
const ROUTE_BEND_PENALTY = 80

function escapeOfSide(side?: SchematicExitSide | BundlePortSide): OrthoEscape | undefined {
  if (side === 'left') return { axis: 'h', dir: -1 }
  if (side === 'right') return { axis: 'h', dir: 1 }
  if (side === 'up') return { axis: 'v', dir: -1 }
  if (side === 'down') return { axis: 'v', dir: 1 }
  return undefined
}

/**
 * 从出线短桩外侧起步做正交避障：
 * - 网格 A* 的每一步结果都会校验「不穿、不贴边、不擦角」，只有首尾点允许落在卡片边界；
 * - 优先沿短桩法线方向继续向外，目标在接插件背面时允许先垂直拐出，但不允许掉头回穿；
 * - 网格无解时改用画布外圈候选，仍然保证不碰接插件矩形。
 */
function routeFromStub(
  lead: SchematicPoint,
  target: SchematicPoint,
  side: SchematicExitSide | undefined,
  obstacles: OrthoBox[],
  targetSide?: SchematicExitSide
): OrthoPoint[] | null {
  const escape = escapeOfSide(side)
  const offB = stubOffsetOf(targetSide, ROUTE_STUB)
  const goal = targetSide ? { x: target.x + offB.x, y: target.y + offB.y } : target
  const preferred: 'h' | 'v' =
    escape?.axis ??
    (Math.abs(goal.x - lead.x) >= Math.abs(goal.y - lead.y) ? 'h' : 'v')
  const routed = routeAvoidingBoxes(lead, goal, obstacles, {
    clearance: ROUTE_CLEARANCE,
    bendPenalty: ROUTE_BEND_PENALTY,
    startAxis: preferred,
    escape,
    maxBends: 4
  })
  if (routed === null) return null
  return targetSide ? simplifyPoints([...routed, target]) : routed
}

interface SchematicPortPoint {
  x: number
  y: number
  side?: SchematicExitSide
}

/**
 * 束级正交避障走线：保留树拓扑语义，但让折线绕开其它接插件矩形。
 * - 带出线侧的端口先向外伸 14px 短桩，保证从汇总口垂直引出；
 * - 中间段交给正交可见性网格 A*（拐弯有代价，优先长直线、少拐弯）；
 * - 找不到路时退回原来的中点折线，绝不把线弄丢。
 */
function routeAvoiding(
  a: SchematicPortPoint,
  b: SchematicPortPoint,
  style: 'elbow' | 'diagonal',
  obstacles: OrthoBox[]
): SchematicPoint[] {
  if (style === 'diagonal') {
    const direct = simplifyPoints([{ x: a.x, y: a.y }, { x: b.x, y: b.y }])
    // 斜线直连只有在完全不碰任何接插件矩形时才允许；一旦会碰就退回正交避障。
    if (!pathTouchesBoxes(direct, obstacles)) return direct
  }
  const offA = stubOffsetOf(a.side, ROUTE_STUB)
  const offB = stubOffsetOf(b.side, ROUTE_STUB)
  const sa = { x: a.x + offA.x, y: a.y + offA.y }
  const sb = { x: b.x + offB.x, y: b.y + offB.y }
  const escape = escapeOfSide(a.side)
  const routed = routeAvoidingBoxes(sa, sb, obstacles, {
    clearance: ROUTE_CLEARANCE,
    bendPenalty: ROUTE_BEND_PENALTY,
    startAxis: escape?.axis,
    escape,
    maxBends: 4
  })
  const middle = routed ?? routeAvoidingBoxes(a, b, obstacles, { clearance: ROUTE_CLEARANCE, escape, maxBends: 4 })
  const points = simplifyPoints([{ x: a.x, y: a.y }, ...(middle ?? routePolyline(sa, sb, 'elbow')), { x: b.x, y: b.y }])
  // 极端重叠布局下宁可保留最短兜底，也不额外制造新的穿卡路径；正常布局均由上面的避障保证。
  return points
}

export function buildHarnessSchematicBoard(
  source: BoardSource,
  options: SchematicBuildOptions = {}
): HarnessSchematicBoard {
  const scope = options.scope ?? { kind: 'all' }
  const style = options.linkStyle ?? 'elbow'
  const viewMode: HarnessViewMode = options.viewMode === 'bundle' ? 'bundle' : 'schematic'
  const bundleView = viewMode === 'bundle'
  const railSide = bundleView ? 0 : CONNECTOR_RAIL_SIDE
  const railVertical = bundleView ? 0 : CONNECTOR_RAIL_VERTICAL
  const featureValue = scope.kind === 'feature' ? scope.value : ''
  const oldBoard = buildBoard(source, scope)
  const visibility = computeVisibility(source, scope)
  const treeNodeById = new Map(source.tree.nodes.map((node) => [node.id, node]))
  const connectorById = new Map(source.connectors.map((connector) => [connector.id, connector]))
  const pinSetByConnector = new Map(source.pins.map((set) => [set.connector, set]))
  const flow = readFlow(source)
  const spliceInfoById = flow.splices
  const spliceRowsById = new Map((source.splices ?? []).map((row) => [row.id, row]))

  const connectorNodeId = new Map<string, string>()
  for (const node of source.tree.nodes) {
    if (node.kind !== '接插件' || node.connector === '') continue
    if (!connectorNodeId.has(node.connector)) connectorNodeId.set(node.connector, node.id)
  }

  const treeNodeKey = (nodeId: string): string => {
    const node = treeNodeById.get(nodeId)
    if (node === undefined) return ''
    if (node.kind === '接插件' && node.connector !== '' && connectorById.has(node.connector)) {
      return `house:${node.connector}`
    }
    return `branch:${node.id}`
  }

  // ── 接插件（原理图符号）────────────────────────────────────────────
  const houses: SchematicHouse[] = []
  const visibleConnectorIds = new Set<string>()
  for (const connector of source.connectors) {
    if (visibility.allowedConnectorIds !== null && !visibility.allowedConnectorIds.has(connector.id)) {
      continue
    }
    // 分支范围只显示落在可见树节点里的接插件；总图保留所有接插件。
    if (scope.kind === 'branch') {
      const inTree = source.tree.nodes.some(
        (node) =>
          node.kind === '接插件' &&
          node.connector === connector.id &&
          visibility.visibleNodeIds.has(node.id)
      )
      if (!inTree) continue
    }
    const pins = buildPins(connector, pinSetByConnector.get(connector.id), source.wires, featureValue)
    const rows = Math.max(1, pins.length)
    const naturalW = bundleView ? BUNDLE_CONN_W : CONNECTOR_W
    const headerH = bundleView ? BUNDLE_CONN_HEADER_H : CONNECTOR_HEADER_H
    const rowH = bundleView ? BUNDLE_CONN_ROW_H : CONNECTOR_ROW_H
    const h = bundleView
      ? bundleConnectorHeight(pins.length)
      : CONNECTOR_HEADER_H + CONNECTOR_PAD_BOTTOM + rows * CONNECTOR_ROW_H
    const hitOn = featureValue !== ''
    const hit = hitOn ? pins.map((pin) => pin.hit) : null
    const gender: 'male' | 'female' | null =
      connector.role === '插头' || connector.role === '公头' || connector.role === '公'
        ? 'male'
        : connector.role === '插座' || connector.role === '母头' || connector.role === '母'
          ? 'female'
          : null
    houses.push({
      id: connector.id,
      key: `house:${connector.id}`,
      treeNodeId: connectorNodeId.get(connector.id) ?? '',
      code: connector.code || connector.model || connector.id,
      name: connector.name ?? '',
      model: connector.model ?? '',
      cavities: connector.cavities,
      role: connector.role ?? '',
      gender,
      latch: connector.latch ?? '',
      pinMap: connector.pinMap ?? '',
      pins,
      x: 0,
      y: 0,
      w: naturalW,
      h,
      cx: 0,
      cy: 0,
      headerH,
      rowH,
      naturalW,
      naturalH: h,
      exitSide: 'right',
      leadSide: 'right',
      railX: 0,
      portX: 0,
      portY: 0,
      hit,
      only: scope.kind === 'feature' && scope.only === true
    })
    visibleConnectorIds.add(connector.id)
  }
  const houseById = new Map(houses.map((house) => [house.id, house]))
  const houseByKey = new Map(houses.map((house) => [house.key, house]))

  // ── 分支 / 过孔 / 固定点等树节点 ─────────────────────────────────
  const branches: SchematicBranch[] = []
  const branchByTreeNodeId = new Map<string, SchematicBranch>()
  const branchByKey = new Map<string, SchematicBranch>()
  const nodeByIdForBranch = new Map<string, TreeSegmentRow[]>()
  const parentSegmentOf = new Map<string, TreeSegmentRow>()
  for (const seg of source.tree.segments) {
    const list = nodeByIdForBranch.get(seg.from) ?? []
    list.push(seg)
    nodeByIdForBranch.set(seg.from, list)
    parentSegmentOf.set(seg.to, seg)
  }
  for (const node of source.tree.nodes) {
    if (!visibility.visibleNodeIds.has(node.id)) continue
    if (node.kind === '接插件') continue
    if (!nodeByIdForBranch.has(node.id) && !parentSegmentOf.has(node.id)) continue
    const parentSeg = parentSegmentOf.get(node.id)
    const downSegs = nodeByIdForBranch.get(node.id) ?? []
    const own = downSegs.reduce((sum, seg) => {
      const target = treeNodeById.get(seg.to)
      const isLeafConnector =
        target?.kind === '接插件' ||
        (target !== undefined && (nodeByIdForBranch.get(target.id) ?? []).length === 0)
      return sum + (isLeafConnector ? flow.segFlow.get(seg.id) ?? 0 : 0)
    }, 0)
    const along = downSegs.reduce((sum, seg) => {
      const target = treeNodeById.get(seg.to)
      const isLeafConnector =
        target?.kind === '接插件' ||
        (target !== undefined && (nodeByIdForBranch.get(target.id) ?? []).length === 0)
      return sum + (isLeafConnector ? 0 : flow.segFlow.get(seg.id) ?? 0)
    }, 0)
    const pass = parentSeg ? flow.segFlow.get(parentSeg.id) ?? 0 : own + along
    const branch: SchematicBranch = {
      id: node.id,
      key: `branch:${node.id}`,
      treeNodeId: node.id,
      kind: node.kind,
      name: node.name || node.id,
      short: shortBranchName(node.name, node.id),
      remark: node.remark ?? '',
      x: 0,
      y: 0,
      w: BRANCH_SIZE,
      h: BRANCH_SIZE,
      pass,
      own,
      along,
      up: parentSeg ? { id: parentSeg.id, mm: parentSeg.lengthMm ?? null } : null,
      downs: downSegs.map((seg) => ({ id: seg.id, mm: seg.lengthMm ?? null })),
      devices: downSegs
        .map((seg) => {
          const target = treeNodeById.get(seg.to)
          if (target?.kind !== '接插件') return ''
          return connectorById.get(target.connector)?.code ?? ''
        })
        .filter((code) => code !== '')
    }
    branches.push(branch)
    branchByTreeNodeId.set(node.id, branch)
    branchByKey.set(branch.key, branch)
  }

  // ── 节点尺寸与初始位置（来自旧自动布局提示，再做避让）──────────────
  const houseHint = new Map<string, SchematicPoint>()
  for (const oldHouse of oldBoard.houses) {
    houseHint.set(`house:${oldHouse.id}`, {
      x: oldHouse.x + oldHouse.w / 2,
      y: oldHouse.y + oldHouse.h / 2
    })
  }
  const branchHint = new Map<string, SchematicPoint>()
  for (const oldBranch of oldBoard.branches) {
    branchHint.set(`branch:${oldBranch.id}`, { x: oldBranch.x, y: oldBranch.y })
  }
  const spliceHint = new Map<string, SchematicPoint>()
  for (const oldSplice of oldBoard.splices) {
    if (oldSplice.placed) {
      spliceHint.set(`splice:${oldSplice.id}`, { x: oldSplice.x, y: oldSplice.y })
    }
  }

  const LAYOUT_SCALE = 1.6
  const scaled = (point: SchematicPoint): SchematicPoint => ({
    x: point.x * LAYOUT_SCALE,
    y: point.y * LAYOUT_SCALE
  })

  // 1) 接插件与分支点提示坐标
  let maxX = 0
  let maxY = 0
  let hintCount = 0
  for (const house of houses) {
    const hint = houseHint.get(house.key)
    if (hint !== undefined) {
      const p = scaled(hint)
      house.cx = p.x
      house.cy = p.y
      maxX = Math.max(maxX, p.x)
      maxY = Math.max(maxY, p.y)
      hintCount += 1
    }
  }
  for (const branch of branches) {
    const hint = branchHint.get(branch.key)
    if (hint !== undefined) {
      const p = scaled(hint)
      branch.x = p.x
      branch.y = p.y
      maxX = Math.max(maxX, p.x)
      maxY = Math.max(maxY, p.y)
      hintCount += 1
    }
  }
  if (hintCount === 0) {
    // 没有任何旧提示：接插件按网格铺开，分支点取邻接点均值。
    let col = 0
    for (const house of houses) {
      house.cx = (col % 3) * 240 + 120
      house.cy = Math.floor(col / 3) * 190 + 100
      maxX = Math.max(maxX, house.cx)
      maxY = Math.max(maxY, house.cy)
      col += 1
    }
  }
  // 没有旧提示的接插件（比如树外接插件）：排在右侧。
  let orphan = 0
  for (const house of houses) {
    if (house.cx !== 0 || house.cy !== 0) continue
    house.cx = maxX + 240 + (orphan % 3) * 230
    house.cy = 100 + Math.floor(orphan / 3) * 190
    orphan += 1
  }

  // 2) 分支点缺位置时，对可见邻居做几轮平均。
  const neighborCenters = (branch: SchematicBranch): SchematicPoint[] => {
    const out: SchematicPoint[] = []
    for (const seg of source.tree.segments) {
      if (!visibility.visibleSegmentIds.has(seg.id)) continue
      let other = ''
      if (seg.from === branch.treeNodeId) other = seg.to
      else if (seg.to === branch.treeNodeId) other = seg.from
      if (other === '') continue
      const otherNode = treeNodeById.get(other)
      if (otherNode === undefined) continue
      if (otherNode.kind === '接插件') {
        const h = houseById.get(otherNode.connector)
        if (h !== undefined) out.push({ x: h.cx, y: h.cy })
      } else {
        const b = branchByTreeNodeId.get(other)
        if (b !== undefined && (b.x !== 0 || b.y !== 0)) out.push({ x: b.x, y: b.y })
      }
    }
    return out
  }
  for (let pass = 0; pass < 12; pass += 1) {
    let changed = false
    for (const branch of branches) {
      if (branch.x !== 0 || branch.y !== 0) continue
      const neighbors = neighborCenters(branch)
      if (neighbors.length === 0) continue
      branch.x = neighbors.reduce((sum, p) => sum + p.x, 0) / neighbors.length
      branch.y = neighbors.reduce((sum, p) => sum + p.y, 0) / neighbors.length
      changed = true
    }
    if (!changed) break
  }
  for (const branch of branches) {
    if (branch.x === 0 && branch.y === 0) {
      branch.x = maxX * 0.5
      branch.y = maxY * 0.5
    }
  }

  // 3) 并接点位置（先给接插件 / 分支点，再给并接点）
  const spliceAnchors = options.spliceAnchors ?? {}
  const spliceAnchorNodeId = new Map<string, string>()
  const spliceAnchorCount = new Map<string, number>()
  const splices: SchematicSplice[] = []
  for (const info of spliceInfoById.values()) {
    const override = spliceAnchors[info.id]
    const anchorNodeId = override !== undefined && override !== '' ? override : info.anchor
    spliceAnchorNodeId.set(info.id, anchorNodeId)
    const anchorKey = anchorNodeId !== '' ? treeNodeKey(anchorNodeId) : ''
    const anchorHouse = anchorKey !== '' ? houseByKey.get(anchorKey) : undefined
    const anchorBranch = anchorKey !== '' ? branchByKey.get(anchorKey) : undefined
    const anchorPoint: SchematicPoint | null = anchorHouse
      ? { x: anchorHouse.cx, y: anchorHouse.cy }
      : anchorBranch
        ? { x: anchorBranch.x, y: anchorBranch.y }
        : null
    const anchorNode = treeNodeById.get(anchorNodeId)
    let at = ''
    if (anchorNode !== undefined) {
      if (anchorNode.kind === '接插件') {
        at = connectorById.get(anchorNode.connector)?.code ?? anchorNode.connector
      } else {
        at = anchorNode.name || anchorNode.id
      }
    }
    let x = 0
    let y = 0
    const hint = spliceHint.get(info.id)
    const useOverridePlacement = override !== undefined && override !== info.anchor
    if (!useOverridePlacement && hint !== undefined) {
      const p = scaled(hint)
      x = p.x
      y = p.y
    } else if (anchorPoint !== null) {
      const index = spliceAnchorCount.get(anchorKey) ?? 0
      spliceAnchorCount.set(anchorKey, index + 1)
      x = anchorPoint.x + 36 + index * 106
      y = anchorPoint.y + 96
    } else {
      // 没有可靠锚点也画出来：就近找一台接插件落位，避免静默消失。
      const first = houses[0]
      x = (first?.cx ?? 0) + 80
      y = (first?.cy ?? 0) + 120
    }
    splices.push({
      id: info.id,
      key: `splice:${info.id}`,
      name: info.name || spliceRowsById.get(info.id)?.name || info.id,
      x,
      y,
      labelY: y - SPLICE_H / 2 - 8,
      incoming: info.incoming,
      outgoing: info.outgoing,
      gain: info.outgoing - info.incoming,
      at,
      placed: anchorKey !== '',
      anchorNodeId,
      w: SPLICE_W,
      h: SPLICE_H
    })
  }
  const spliceById = new Map(splices.map((item) => [item.id, item]))
  const spliceByKey = new Map(splices.map((item) => [item.key, item]))

  // ── 搭铁 / 悬空端（从导线端点反推）────────────────────────────────
  const wireRefs = (wire: WireRow, side: 'from' | 'to'): { conn: string; pin: string; node: string } => ({
    conn: side === 'from' ? wire.fromConnector : wire.toConnector,
    pin: side === 'from' ? wire.fromPin : wire.toPin,
    node: side === 'from' ? wire.fromNode : wire.toNode
  })
  const rawCenterOf = (ref: { conn: string; pin: string; node: string }): SchematicPoint | null => {
    if (ref.conn !== '') {
      const house = houseById.get(ref.conn)
      return house ? { x: house.cx, y: house.cy } : null
    }
    if (ref.node === '') return null
    if (spliceById.has(ref.node)) {
      const sp = spliceById.get(ref.node) as SchematicSplice
      return { x: sp.x, y: sp.y }
    }
    if (branchByTreeNodeId.has(ref.node)) {
      const b = branchByTreeNodeId.get(ref.node) as SchematicBranch
      return { x: b.x, y: b.y }
    }
    return null
  }
  const wireIsUsable = (wire: WireRow): boolean => {
    const from = wireRefs(wire, 'from')
    const to = wireRefs(wire, 'to')
    for (const ref of [from, to]) {
      if (ref.conn !== '') {
        if (!visibleConnectorIds.has(ref.conn)) return false
        continue
      }
      if (ref.node === '') continue
      if (spliceById.has(ref.node)) continue
      if (isExternalEndpoint(ref.node)) continue
      if (treeNodeById.has(ref.node)) {
        if (!visibility.visibleNodeIds.has(ref.node)) return false
        if (!branchByTreeNodeId.has(ref.node)) {
          // 接插件节点已经由 connector 分支处理；如果这里还找不到，说明被过滤。
          const node = treeNodeById.get(ref.node)
          if (node?.kind === '接插件') return false
        }
      }
    }
    return true
  }
  const usableWires = source.wires.filter(wireIsUsable)

  const groundAnchors = new Map<string, SchematicPoint[]>()
  for (const wire of usableWires) {
    for (const side of ['from', 'to'] as const) {
      const ref = wireRefs(wire, side)
      if (ref.conn !== '' || !ref.node.startsWith('gnd:')) continue
      const groundRef = ref.node.slice('gnd:'.length) || 'G'
      const other = rawCenterOf(wireRefs(wire, side === 'from' ? 'to' : 'from'))
      const list = groundAnchors.get(groundRef) ?? []
      if (other !== null) list.push(other)
      groundAnchors.set(groundRef, list)
    }
  }
  const groundRows = options.grounds ?? []
  const grounds: SchematicGround[] = []
  const groundByRef = new Map<string, SchematicGround>()
  const groundByKey = new Map<string, SchematicGround>()
  let groundIndex = 0
  for (const [ref, anchors] of groundAnchors) {
    const row = groundRows.find((item) => item.code === ref || item.id === ref)
    const ax = anchors.length > 0 ? anchors.reduce((s, p) => s + p.x, 0) / anchors.length : maxX + 160
    const ay = anchors.length > 0 ? anchors.reduce((s, p) => s + p.y, 0) / anchors.length : 100
    const ground: SchematicGround = {
      key: `ground:${ref}`,
      id: row?.id ?? ref,
      ref,
      code: row?.code ?? ref,
      name: row?.place ?? '',
      place: row?.place ?? '',
      kind: row?.kind ?? '',
      x: ax + 80 + (groundIndex % 2) * 60,
      y: ay + 110 + Math.floor(groundIndex / 2) * 34,
      w: GROUND_W,
      h: GROUND_H
    }
    grounds.push(ground)
    groundByRef.set(ref, ground)
    groundByKey.set(ground.key, ground)
    groundIndex += 1
  }

  // 悬空 / 未识别端点：每一根线每一侧一个节点。
  const floats: SchematicFloat[] = []
  const floatByKey = new Map<string, SchematicFloat>()
  let floatIndex = 0
  for (const wire of usableWires) {
    for (const side of ['from', 'to'] as const) {
      const ref = wireRefs(wire, side)
      if (ref.conn !== '') continue
      if (ref.node !== '') {
        if (spliceById.has(ref.node)) continue
        if (ref.node.startsWith('gnd:')) continue
        if (branchByTreeNodeId.has(ref.node)) continue
        // 接插件树节点应有接头，否则视为悬空；但仍按未知端点显示。
        if (treeNodeById.get(ref.node)?.kind === '接插件') continue
      }
      const key = `float:${wire.id}:${side}`
      if (floatByKey.has(key)) continue
      const other = rawCenterOf(wireRefs(wire, side === 'from' ? 'to' : 'from'))
      const bx = other?.x ?? maxX + 200
      const by = other?.y ?? 100
      const label = ref.node !== '' ? clip(externalEndpointLabel(ref.node) || ref.node, 18) : '悬空'
      const node: SchematicFloat = {
        key,
        id: `${wire.id}:${side}`,
        wireId: wire.id,
        side,
        label,
        x: bx + (side === 'from' ? -72 : 72) + (floatIndex % 2) * 12,
        y: by + 92 + (floatIndex % 3) * 26,
        w: FLOAT_W,
        h: FLOAT_H
      }
      floats.push(node)
      floatByKey.set(key, node)
      floatIndex += 1
    }
  }

  // 树邻接关系（决定接插件出线方向 / 走线成本用）。
  const keyOfTreeNodeId = (nodeId: string): string => {
    const node = treeNodeById.get(nodeId)
    if (node === undefined) return ''
    if (node.kind === '接插件' && node.connector !== '') {
      return houseById.has(node.connector) ? `house:${node.connector}` : ''
    }
    return branchByTreeNodeId.has(node.id) ? `branch:${node.id}` : ''
  }
  const adjacencyOfTree = new Map<string, string[]>()
  const addNeighbor = (a: string, b: string): void => {
    if (a === '' || b === '') return
    const list = adjacencyOfTree.get(a) ?? []
    list.push(b)
    adjacencyOfTree.set(a, list)
  }
  const visibleSegments = source.tree.segments.filter(
    (seg) => visibility.visibleSegmentIds.has(seg.id)
  )
  for (const seg of visibleSegments) {
    const fromKey = keyOfTreeNodeId(seg.from)
    const toKey = keyOfTreeNodeId(seg.to)
    addNeighbor(fromKey, toKey)
    addNeighbor(toKey, fromKey)
  }
  const treeCenterOf = (key: string): SchematicPoint | null => {
    const house = houseByKey.get(key)
    if (house !== undefined) return { x: house.cx, y: house.cy }
    const branch = branchByKey.get(key)
    if (branch !== undefined) return { x: branch.x, y: branch.y }
    return null
  }
  const oldExitOf = (house: SchematicHouse): SchematicExitSide => {
    const old = oldBoard.houses.find((item) => item.id === house.id)
    const side = old?.side
    return side === 'left' || side === 'right' || side === 'up' || side === 'down' ? side : 'right'
  }
  const EXIT_DIRS: SchematicExitSide[] = ['left', 'right', 'up', 'down']
  // 方案 B：卡片尺寸与内容排布四向完全一致，只有出线端点与汇总线随方向变化。
  const candidatePortOf = (house: SchematicHouse, dir: SchematicExitSide): SchematicPoint => {
    if (dir === 'left') return { x: house.cx - house.naturalW / 2 - railSide, y: house.cy }
    if (dir === 'right') return { x: house.cx + house.naturalW / 2 + railSide, y: house.cy }
    if (dir === 'up') return { x: house.cx, y: house.cy - house.naturalH / 2 - railVertical }
    return { x: house.cx, y: house.cy + house.naturalH / 2 + railVertical }
  }
  const leadBoxOf = (
    house: SchematicHouse,
    dir: SchematicExitSide
  ): { x1: number; y1: number; x2: number; y2: number } => {
    const cx = house.cx
    const cy = house.cy
    const nw = house.naturalW
    const nh = house.naturalH
    if (dir === 'left' || dir === 'right') {
      return {
        x1: dir === 'left' ? cx - nw / 2 - railSide : cx - nw / 2,
        y1: cy - nh / 2,
        x2: dir === 'left' ? cx + nw / 2 : cx + nw / 2 + railSide,
        y2: cy + nh / 2
      }
    }
    return {
      x1: cx - nw / 2,
      y1: dir === 'up' ? cy - nh / 2 - railVertical : cy - nh / 2,
      x2: cx + nw / 2,
      y2: dir === 'up' ? cy + nh / 2 : cy + nh / 2 + railVertical
    }
  }
  const overlapsOtherHouse = (box: { x1: number; y1: number; x2: number; y2: number }, self: SchematicHouse): number => {
    let area = 0
    for (const other of houses) {
      if (other.key === self.key) continue
      const ox1 = other.cx - other.w / 2
      const ox2 = other.cx + other.w / 2
      const oy1 = other.cy - other.h / 2
      const oy2 = other.cy + other.h / 2
      const w = Math.min(box.x2, ox2) - Math.max(box.x1, ox1)
      const h = Math.min(box.y2, oy2) - Math.max(box.y1, oy1)
      if (w > 0 && h > 0) area += w * h
    }
    return area
  }
  const chooseLeadSide = (house: SchematicHouse, dir: SchematicExitSide): SchematicLeadSide => {
    if (dir === 'left' || dir === 'right') return dir
    // 上 / 下出线：卡片不旋转，仅端点移到顶 / 底边；leadSide 供单线端点标注等兼容使用。
    const neighbors = adjacencyOfTree.get(house.key) ?? []
    let dx = 0
    for (const key of neighbors) {
      const c = treeCenterOf(key)
      if (c !== null) dx += c.x - house.cx
    }
    return dx < -0.5 ? 'left' : 'right'
  }
  // 按邻居位置评估四向走线代价：距离 + 穿邻居代价 + 汇总线/标注区重叠代价，选总代价最小的方向。
  const chooseExitSide = (house: SchematicHouse): SchematicExitSide => {
    const manual = options.exits?.[house.key]
    if (manual === 'left' || manual === 'right' || manual === 'up' || manual === 'down') return manual
    const neighbors = (adjacencyOfTree.get(house.key) ?? [])
      .map((key) => treeCenterOf(key))
      .filter((point): point is SchematicPoint => point !== null)
    const oldSide = oldExitOf(house)
    const ordered: SchematicExitSide[] = [oldSide, ...EXIT_DIRS.filter((dir) => dir !== oldSide)]
    let best = ordered[0]
    let bestCost = Infinity
    for (const dir of ordered) {
      const port = candidatePortOf(house, dir)
      let cost = 0
      for (const neighbor of neighbors) {
        cost += Math.abs(port.x - neighbor.x) + Math.abs(port.y - neighbor.y)
      }
      if (neighbors.length === 0 && (dir === 'up' || dir === 'down')) cost += 40
      if (!bundleView && (dir === 'up' || dir === 'down')) cost += 18
      const roleBox = leadBoxOf(house, dir)
      cost += overlapsOtherHouse(roleBox, house) * 1.5
      // 端口正好落进别的接插件里，基本不能选。
      for (const other of houses) {
        if (other.key === house.key) continue
        const inside =
          port.x > other.cx - other.w / 2 && port.x < other.cx + other.w / 2 &&
          port.y > other.cy - other.h / 2 && port.y < other.cy + other.h / 2
        if (inside) cost += 1200
      }
      if (cost < bestCost - 1e-6) {
        best = dir
        bestCost = cost
      }
    }
    return best
  }
  const applyOrientation = (house: SchematicHouse, dir: SchematicExitSide): void => {
    house.exitSide = dir
    // 方案 B：四向共用同一张卡片，包围盒始终为自然尺寸，不旋转宽高。
    house.w = house.naturalW
    house.h = house.naturalH
  }
  // 自动布局前先按初始位置定一轮方向，让碰撞避让把接插件实体、汇总线与标注区一起算进去。
  const initialExits = new Map<string, SchematicExitSide>()
  for (const house of houses) {
    initialExits.set(house.key, chooseExitSide(house))
  }
  for (const house of houses) {
    applyOrientation(house, initialExits.get(house.key) ?? 'right')
    house.leadSide = chooseLeadSide(house, house.exitSide)
  }

  // 4) 自动避让：节点框两两不重叠（人工覆盖的位置在之后覆盖，不受此步影响）。
  interface BoxNode {
    cx: number
    cy: number
    w: number
    h: number
    weight: number
    /** 盒子中心相对节点真实中心的偏移（接插件把出线侧汇总线/标注区一起纳入避让）。 */
    biasX: number
    biasY: number
    ref:
      | { kind: 'house'; item: SchematicHouse }
      | { kind: 'branch'; item: SchematicBranch }
      | { kind: 'splice'; item: SchematicSplice }
      | { kind: 'ground'; item: SchematicGround }
      | { kind: 'float'; item: SchematicFloat }
  }
  const boxes: BoxNode[] = [
    ...houses.map((item) => {
      // 避让框把汇总线一起包进去：左 / 右出线加左右侧汇总线，上 / 下出线加顶 / 底汇总线。
      const sideExit = item.exitSide === 'left' || item.exitSide === 'right'
      const extraX = sideExit ? railSide : 0
      const biasX = sideExit ? (item.exitSide === 'left' ? -extraX / 2 : extraX / 2) : 0
      const extraY = sideExit ? 0 : railVertical
      const biasY = sideExit ? 0 : item.exitSide === 'up' ? -extraY / 2 : extraY / 2
      return {
        cx: item.cx + biasX,
        cy: item.cy + biasY,
        w: item.w + extraX,
        h: item.h + extraY,
        weight: 1,
        biasX,
        biasY,
        ref: { kind: 'house' as const, item }
      }
    }),
    ...branches.map((item) => ({ cx: item.x, cy: item.y, w: item.w, h: item.h, weight: 0.35, biasX: 0, biasY: 0, ref: { kind: 'branch' as const, item } })),
    ...splices.map((item) => ({ cx: item.x, cy: item.y, w: item.w, h: item.h, weight: 0.9, biasX: 0, biasY: 0, ref: { kind: 'splice' as const, item } })),
    ...grounds.map((item) => ({ cx: item.x, cy: item.y, w: item.w, h: item.h, weight: 0.8, biasX: 0, biasY: 0, ref: { kind: 'ground' as const, item } })),
    ...floats.map((item) => ({ cx: item.x, cy: item.y, w: item.w, h: item.h, weight: 0.8, biasX: 0, biasY: 0, ref: { kind: 'float' as const, item } }))
  ]
  for (let iter = 0; iter < 48; iter += 1) {
    let moved = false
    for (let i = 0; i < boxes.length; i += 1) {
      for (let j = i + 1; j < boxes.length; j += 1) {
        const a = boxes[i]
        const b = boxes[j]
        if (a.ref.kind === 'branch' && b.ref.kind === 'branch') continue
        const pad = 26
        let dx = b.cx - a.cx
        let dy = b.cy - a.cy
        if (Math.abs(dx) < 0.001 && Math.abs(dy) < 0.001) {
          dx = (i % 2 === 0 ? 1 : -1) * 0.1
          dy = 0.1
        }
        const overlapX = (a.w + b.w) / 2 + pad - Math.abs(dx)
        const overlapY = (a.h + b.h) / 2 + pad - Math.abs(dy)
        if (overlapX <= 0 || overlapY <= 0) continue
        const totalWeight = a.weight + b.weight
        const shift = (magnitude: number, sign: number, axis: 'x' | 'y'): void => {
          const amount = magnitude + 0.2
          const da = (amount * a.weight) / totalWeight
          const db = (amount * b.weight) / totalWeight
          if (axis === 'x') {
            a.cx -= sign * da
            b.cx += sign * db
          } else {
            a.cy -= sign * da
            b.cy += sign * db
          }
        }
        if (overlapX < overlapY) shift(overlapX, dx >= 0 ? 1 : -1, 'x')
        else shift(overlapY, dy >= 0 ? 1 : -1, 'y')
        moved = true
      }
    }
    if (!moved) break
  }
  for (const box of boxes) {
    const ref = box.ref
    if (ref.kind === 'house') {
      ref.item.cx = box.cx - box.biasX
      ref.item.cy = box.cy - box.biasY
    } else if (ref.kind === 'branch') {
      ref.item.x = box.cx
      ref.item.y = box.cy
    } else {
      ref.item.x = box.cx
      ref.item.y = box.cy
    }
  }

  // 5) 应用人工位置覆盖（落盘恢复的坐标，不参与避让）。
  const overrides = options.positions ?? {}
  for (const key of Object.keys(overrides)) {
    const point = overrides[key]
    if (!point || !Number.isFinite(point.x) || !Number.isFinite(point.y)) continue
    const house = houseByKey.get(key)
    if (house) {
      house.cx = point.x
      house.cy = point.y
      continue
    }
    const branch = branchByKey.get(key)
    if (branch) {
      branch.x = point.x
      branch.y = point.y
      continue
    }
    const splice = spliceByKey.get(key)
    if (splice) {
      splice.x = point.x
      splice.y = point.y
      splice.labelY = point.y - splice.h / 2 - 8
      continue
    }
    const ground = groundByKey.get(key)
    if (ground) {
      ground.x = point.x
      ground.y = point.y
      continue
    }
    const float = floatByKey.get(key)
    if (float) {
      float.x = point.x
      float.y = point.y
    }
  }
  // ── 树边（原理图正交走线）────────────────────────────────────────────
  const visibleEdgeByKey = new Map<string, SchematicEdge>()
  const findTreeNodeKey = (nodeId: string): string => {
    const node = treeNodeById.get(nodeId)
    if (node === undefined) return ''
    if (node.kind === '接插件' && node.connector !== '') {
      return houseById.has(node.connector) ? `house:${node.connector}` : ''
    }
    return branchByTreeNodeId.has(node.id) ? `branch:${node.id}` : ''
  }
  const portOfKey = (key: string): { x: number; y: number; side?: SchematicExitSide } | null => {
    const house = houseByKey.get(key)
    if (house !== undefined) return { x: house.portX, y: house.portY, side: house.exitSide }
    const branch = branchByKey.get(key)
    if (branch !== undefined) return { x: branch.x, y: branch.y }
    const splice = spliceByKey.get(key)
    if (splice !== undefined) return { x: splice.x, y: splice.y }
    const ground = groundByKey.get(key)
    if (ground !== undefined) return { x: ground.x, y: ground.y }
    const float = floatByKey.get(key)
    if (float !== undefined) return { x: float.x, y: float.y }
    return null
  }

  // 位置（含人工覆盖）最终确定后，重新判定出线方向，并按方向决定端子线端点与汇总线位置：
  // - 左 / 右出线：卡片横放，孔位端点位于左 / 右边缘，端子线水平收至左 / 右侧竖汇总线；
  // - 上 / 下出线：卡片尺寸、6 行内容与文字方向完全不变，只有彩色端点沿顶 / 底边缘分布，
  //   端子线竖直收至顶 / 底部横汇总线（方案 B）。
  for (let pass = 0; pass < 4; pass += 1) {
    let changed = false
    for (const house of houses) {
      const dir = chooseExitSide(house)
      if (dir !== house.exitSide) changed = true
      applyOrientation(house, dir)
      house.leadSide = chooseLeadSide(house, dir)
      house.x = house.cx - house.w / 2
      house.y = house.cy - house.h / 2
    }
    if (!changed) break
  }
  // 朝向稳定后，按最终方向统一计算孔位端点、汇总线与端口坐标。
  for (const house of houses) {
    const dir = house.exitSide
    if (bundleView) {
      // 束线图：出线口直接贴在接插件简图边缘中点；孔号格仅作识别，不再计算端子线 / 汇总线。
      const port = candidatePortOf(house, dir)
      house.portX = port.x
      house.portY = port.y
      house.railX = port.x
      const count = house.pins.length
      const cols = count > 2 ? 2 : 1
      const cellW = (house.w - 16) / cols
      for (let i = 0; i < count; i += 1) {
        const pin = house.pins[i]
        const col = i % cols
        const row = Math.floor(i / cols)
        pin.x = house.x + 8 + col * cellW + cellW / 2
        pin.y = house.y + house.headerH + row * house.rowH + house.rowH / 2
        pin.railX = port.x
        pin.railY = port.y
      }
      continue
    }
    if (dir === 'up' || dir === 'down') {
      const edgeY = dir === 'up' ? house.y : house.y + house.h
      const railY = dir === 'up' ? house.y - CONNECTOR_RAIL_VERTICAL : house.y + house.h + CONNECTOR_RAIL_VERTICAL
      const count = house.pins.length
      for (let i = 0; i < count; i += 1) {
        const pin = house.pins[i]
        // 方案 B：6 个端点沿卡片顶 / 底边均布，空置孔也占自己的位置（仅不接线）。
        const wx =
          count <= 1
            ? house.cx
            : house.x + CONNECTOR_EDGE_PAD + (i * (house.w - CONNECTOR_EDGE_PAD * 2)) / (count - 1)
        pin.x = wx
        pin.y = edgeY
        pin.railX = wx
        pin.railY = railY
      }
      house.railX = house.cx
      house.portX = house.cx
      house.portY = railY
    } else {
      const railX = dir === 'left' ? house.x - CONNECTOR_RAIL_SIDE : house.x + house.w + CONNECTOR_RAIL_SIDE
      house.railX = railX
      const usedYs: number[] = []
      for (let i = 0; i < house.pins.length; i += 1) {
        const pin = house.pins[i]
        const rowY = house.y + house.headerH + i * house.rowH + house.rowH / 2
        pin.y = rowY
        pin.railY = rowY
        pin.x = dir === 'left' ? house.x : house.x + house.w
        pin.railX = railX
        if (pin.used) usedYs.push(rowY)
      }
      house.portX = railX
      house.portY = usedYs.length > 0 ? (Math.min(...usedYs) + Math.max(...usedYs)) / 2 : house.y + house.h / 2
    }
  }

  const obstaclesExcept = (...keys: string[]): OrthoBox[] =>
    houseObstacles.filter((item) => !keys.includes(item.key)).map((item) => item.box)

  const railLeadPoints = (house: SchematicHouse, pin: SchematicPin): SchematicPoint[] => [
    { x: pin.railX, y: pin.railY },
    { x: house.portX, y: house.portY }
  ]
  // 避障障碍：最终朝向 / 尺寸确定后的接插件实体矩形。
  // 端点接插件也保留为障碍：出线短桩从符号外侧起步，正常直连不受影响；
  // 目标在接插件背面时会沿符号外缘拐一小段，避免横穿卡片被接插件遮挡。
  const houseObstacles: { key: string; box: OrthoBox }[] = houses.map((house) => ({
    key: house.key,
    box: { x1: house.x, y1: house.y, x2: house.x + house.w, y2: house.y + house.h }
  }))

  // ── 出线口（图纸 / 布局层，不进电气模型） ─────────────────────────────
  const bundlePorts: SchematicBundlePort[] = []
  const bundlePortLinks: SchematicBundlePortLink[] = []
  const linkTargets = new Map<string, SchematicPoint>()
  for (const branch of branches) linkTargets.set(branch.key, { x: branch.x, y: branch.y })
  for (const splice of splices) linkTargets.set(splice.key, { x: splice.x, y: splice.y })
  const portRows = options.bundlePorts ?? []
  const pendingBundleLinks: {
    id: string
    port: SchematicBundlePort
    houseKey: string
    targetKey: string
    target: SchematicPoint
  }[] = []
  for (const house of houses) {
    const houseRows = portRows.filter((row) => row.connector === house.id)
    const defaultId = defaultBundlePortId(house.id)
    const defaultRow = houseRows.find((row) => row.id === defaultId)
    const entries: { id: string; auto: boolean; row?: BundlePortRow }[] = [{ id: defaultId, auto: true, row: defaultRow }]
    for (const row of houseRows) {
      if (row.id === defaultId) continue
      entries.push({ id: row.id, auto: false, row })
    }
    for (const entry of entries) {
      const row = entry.row
      const side: BundlePortSide = entry.auto ? house.exitSide : (row?.side ?? house.exitSide)
      const offset = entry.auto ? 0 : Math.max(-400, Math.min(400, Math.round(row?.offset ?? 0)))
      let x = house.portX
      let y = house.portY
      if (!entry.auto) {
        if (side === 'left' || side === 'right') {
          x = side === 'left' ? house.x : house.x + house.w
          y = Math.max(house.y + 8, Math.min(house.y + house.h - 8, house.cy + offset))
        } else {
          x = Math.max(house.x + 8, Math.min(house.x + house.w - 8, house.cx + offset))
          y = side === 'up' ? house.y : house.y + house.h
        }
      }
      const links = [...new Set((row?.links ?? []).filter((key) => isBundlePortLinkTarget(key)))]
      const port: SchematicBundlePort = {
        id: entry.id,
        key: `port:${entry.id}`,
        connectorId: house.id,
        connectorKey: house.key,
        name: row?.name?.trim() || '出线口',
        side,
        offset,
        auto: entry.auto,
        x,
        y,
        links
      }
      bundlePorts.push(port)
      for (const targetKey of links) {
        const target = linkTargets.get(targetKey)
        if (target === undefined) continue
        pendingBundleLinks.push({
          id: `link:${port.id}->${targetKey}`,
          port,
          houseKey: house.key,
          targetKey,
          target
        })
      }
    }
  }

  // 分支点四向接入：按相邻端点相对分支点的方向给每条边分配上 / 下 / 左 / 右，
  // 让对向两条共线成十字、不同方向各走各的；否则多条边会一起贴上已有主干造成重合。
  type BranchIncidentRole = { edgeId: string; role: 'from' | 'to'; x: number; y: number }
  const branchIncidents = new Map<string, BranchIncidentRole[]>()
  const pushBranchIncident = (branchKey: string, item: BranchIncidentRole): void => {
    const list = branchIncidents.get(branchKey) ?? []
    list.push(item)
    branchIncidents.set(branchKey, list)
  }
  for (const seg of visibleSegments) {
    const fromKey = findTreeNodeKey(seg.from)
    const toKey = findTreeNodeKey(seg.to)
    if (fromKey === '' || toKey === '') continue
    if (branchByKey.has(fromKey)) {
      const other = portOfKey(toKey)
      if (other !== null) pushBranchIncident(fromKey, { edgeId: seg.id, role: 'from', x: other.x, y: other.y })
    }
    if (branchByKey.has(toKey)) {
      const other = portOfKey(fromKey)
      if (other !== null) pushBranchIncident(toKey, { edgeId: seg.id, role: 'to', x: other.x, y: other.y })
    }
  }
  // 束边先分配四向接入；出线口连线再在剩余侧里分配，不反过来改变束边走线。
  const branchSideOfEdge = new Map<string, { from?: RouteSide; to?: RouteSide }>()
  for (const branch of branches) {
    const incidents = branchIncidents.get(branch.key) ?? []
    const assigned = assignBranchSides({ x: branch.x, y: branch.y }, incidents)
    for (const incident of incidents) {
      const side = assigned.get(incident.edgeId)
      if (side === undefined) continue
      const entry = branchSideOfEdge.get(incident.edgeId) ?? {}
      entry[incident.role] = side
      branchSideOfEdge.set(incident.edgeId, entry)
    }
  }
  const linkBranchSides = new Map<string, RouteSide>()
  for (const branch of branches) {
    const links = pendingBundleLinks.filter((link) => link.targetKey === branch.key)
    if (links.length === 0) continue
    const treeTaken = (branchIncidents.get(branch.key) ?? [])
      .map((incident) => branchSideOfEdge.get(incident.edgeId)?.[incident.role])
      .filter((side): side is RouteSide => side !== undefined)
    const assigned = assignBranchSides(
      { x: branch.x, y: branch.y },
      links.map((link) => ({ edgeId: link.id, x: link.port.x, y: link.port.y })),
      treeTaken
    )
    for (const link of links) {
      const side = assigned.get(link.id)
      if (side !== undefined) linkBranchSides.set(link.id, side)
    }
  }

  const edges: SchematicEdge[] = []
  for (const seg of visibleSegments) {
    const fromKey = findTreeNodeKey(seg.from)
    const toKey = findTreeNodeKey(seg.to)
    if (fromKey === '' || toKey === '') continue
    const a = portOfKey(fromKey)
    const b = portOfKey(toKey)
    if (a === null || b === null) continue
    const edgeSides = branchSideOfEdge.get(seg.id)
    if (edgeSides?.from !== undefined) a.side = edgeSides.from
    if (edgeSides?.to !== undefined) b.side = edgeSides.to
    const points = routeAvoiding(a, b, style, obstaclesExcept())
    const mid = midpointAlong(points)
    const xs = points.map((p) => p.x)
    const ys = points.map((p) => p.y)
    const wires = flow.segFlow.get(seg.id) ?? 0
    const area = flow.segArea.get(seg.id)
    const diaMm = area === undefined ? null : bundleDia(area.sumD2, wires)
    const width = Math.max(2.4, trunkWidth(diaMm))
    const lenMm = seg.lengthMm ?? null
    const edge: SchematicEdge = {
      id: seg.id,
      fromKey,
      toKey,
      points,
      mid,
      x1: Math.min(...xs),
      x2: Math.max(...xs),
      y: ys.reduce((sum, y) => sum + y, 0) / ys.length,
      wires,
      diaMm,
      width,
      unknown: area?.unknown ?? 0,
      lenMm,
      label:
        lenMm === null
          ? null
          : { x: mid.x, y: mid.y - 9, text: `${Math.round(lenMm)} mm` }
    }
    edges.push(edge)
    visibleEdgeByKey.set(seg.id, edge)
  }

  // ── 出线口连线（按分支点分配到的接入侧生成路径） ──────────────────────
  for (const link of pendingBundleLinks) {
    const assigned = link.targetKey.startsWith('branch:') ? linkBranchSides.get(link.id) : undefined
    const points = bundlePortLinkPoints(
      link.port,
      link.target,
      houseObstacles.map((item) => item.box),
      assigned
    )
    bundlePortLinks.push({
      id: `${link.port.id}->${link.targetKey}`,
      portId: link.port.id,
      portKey: link.port.key,
      connectorKey: link.houseKey,
      targetKey: link.targetKey,
      points,
      mid: midpointAlong(points)
    })
  }

  // ── 导线路径 ───────────────────────────────────────────────────────
  const adjacency = new Map<string, { edge: SchematicEdge; other: string }[]>()
  for (const edge of edges) {
    const a = adjacency.get(edge.fromKey) ?? []
    a.push({ edge, other: edge.toKey })
    adjacency.set(edge.fromKey, a)
    const b = adjacency.get(edge.toKey) ?? []
    b.push({ edge, other: edge.fromKey })
    adjacency.set(edge.toKey, b)
  }
  interface TreeRoute {
    points: SchematicPoint[]
    segIds: string[]
  }
  const findTreeRoute = (fromKey: string, toKey: string): TreeRoute | null => {
    if (fromKey === toKey) return { points: [], segIds: [] }
    const queue: string[] = [fromKey]
    const visited = new Set<string>([fromKey])
    const prev = new Map<string, { key: string; edge: SchematicEdge; forward: boolean }>()
    while (queue.length > 0) {
      const cur = queue.shift() as string
      for (const item of adjacency.get(cur) ?? []) {
        if (visited.has(item.other)) continue
        visited.add(item.other)
        prev.set(item.other, {
          key: cur,
          edge: item.edge,
          forward: item.edge.fromKey === cur
        })
        if (item.other === toKey) {
          const chain: { edge: SchematicEdge; forward: boolean }[] = []
          let pointer = toKey
          while (pointer !== fromKey) {
            const entry = prev.get(pointer)
            if (entry === undefined) return null
            chain.unshift({ edge: entry.edge, forward: entry.forward })
            pointer = entry.key
          }
          const points: SchematicPoint[] = []
          const segIds: string[] = []
          for (const leg of chain) {
            const legPoints = leg.forward ? leg.edge.points : reversePoints(leg.edge.points)
            for (const point of legPoints) pushPoint(points, point)
            segIds.push(leg.edge.id)
          }
          return { points: simplifyPoints(points), segIds }
        }
        queue.push(item.other)
      }
    }
    return null
  }

  const resolveWireEnd = (wire: WireRow, side: 'from' | 'to'): SchematicWireEnd | null => {
    const ref = wireRefs(wire, side)
    if (ref.conn !== '') {
      const house = houseById.get(ref.conn)
      if (house === undefined) return null
      const pin = house.pins.find((item) => item.no === ref.pin)
      if (pin !== undefined) {
        return {
          kind: 'pin',
          nodeKey: house.key,
          label: `${house.code}-${ref.pin || '?'}`,
          connectorId: ref.conn,
          pinNo: ref.pin,
          x: pin.x,
          y: pin.y
        }
      }
      return {
        kind: 'pin',
        nodeKey: house.key,
        label: `${house.code}-${ref.pin || '?'}`,
        connectorId: ref.conn,
        pinNo: ref.pin,
        x: house.portX,
        y: house.portY
      }
    }
    if (ref.node === '') {
      const float = floatByKey.get(`float:${wire.id}:${side}`)
      if (float === undefined) return null
      return {
        kind: 'float',
        nodeKey: float.key,
        label: float.label,
        connectorId: '',
        pinNo: '',
        x: float.x,
        y: float.y
      }
    }
    if (spliceById.has(ref.node)) {
      const sp = spliceById.get(ref.node) as SchematicSplice
      return {
        kind: 'splice',
        nodeKey: sp.key,
        label: sp.name || sp.id,
        connectorId: '',
        pinNo: '',
        x: sp.x,
        y: sp.y
      }
    }
    if (ref.node.startsWith('gnd:')) {
      const groundRef = ref.node.slice('gnd:'.length) || 'G'
      const ground = groundByRef.get(groundRef)
      if (ground === undefined) return null
      return {
        kind: 'ground',
        nodeKey: ground.key,
        label: `搭铁 ${ground.code}`,
        connectorId: '',
        pinNo: '',
        x: ground.x,
        y: ground.y
      }
    }
    if (branchByTreeNodeId.has(ref.node)) {
      const branch = branchByTreeNodeId.get(ref.node) as SchematicBranch
      return {
        kind: 'tree',
        nodeKey: branch.key,
        label: branch.name,
        connectorId: '',
        pinNo: '',
        x: branch.x,
        y: branch.y
      }
    }
    const float = floatByKey.get(`float:${wire.id}:${side}`)
    if (float === undefined) return null
    return {
      kind: 'float',
      nodeKey: float.key,
      label: float.label,
      connectorId: '',
      pinNo: '',
      x: float.x,
      y: float.y
    }
  }

  const baseKeyOfEnd = (end: SchematicWireEnd, other: SchematicWireEnd | null): string => {
    if (end.kind === 'pin') return end.nodeKey
    if (end.kind === 'tree') return end.nodeKey
    if (end.kind === 'splice') {
      const anchorId = spliceAnchorNodeId.get(end.nodeKey.slice('splice:'.length)) ?? ''
      const anchorKey = anchorId !== '' ? treeNodeKey(anchorId) : ''
      if (anchorKey !== '' && portOfKey(anchorKey) !== null) return anchorKey
      if (other !== null) return baseKeyOfEnd(other, null)
      return end.nodeKey
    }
    if (other !== null) return baseKeyOfEnd(other, null)
    return end.nodeKey
  }

  const appendLocalFromEnd = (path: SchematicPoint[], end: SchematicWireEnd): void => {
    if (end.kind === 'pin') {
      const house = houseByKey.get(end.nodeKey)
      const pin = house?.pins.find((item) => item.no === end.pinNo)
      if (house !== undefined && pin !== undefined) {
        if (bundleView) {
          // 束线图里孔号格只是识别用的卡片内容，追踪线只能从卡片边缘出线口起步，
          // 不能从卡片内部孔格往外画，否则会横穿接插件简图。
          pushPoint(path, { x: house.portX, y: house.portY })
          return
        }
        pushPoint(path, { x: pin.x, y: pin.y })
        for (const point of railLeadPoints(house, pin)) pushPoint(path, point)
      } else {
        pushPoint(path, { x: end.x, y: end.y })
      }
      return
    }
    pushPoint(path, { x: end.x, y: end.y })
  }

  const appendLocalToEnd = (path: SchematicPoint[], end: SchematicWireEnd, basePoint: SchematicPoint | null): void => {
    if (end.kind === 'pin') {
      const house = houseByKey.get(end.nodeKey)
      const pin = house?.pins.find((item) => item.no === end.pinNo)
      if (house !== undefined && pin !== undefined) {
        if (bundleView) {
          pushPoint(path, { x: house.portX, y: house.portY })
          return
        }
        pushPoint(path, { x: house.portX, y: house.portY })
        const lead = railLeadPoints(house, pin)
        for (let i = lead.length - 2; i >= 0; i -= 1) pushPoint(path, lead[i])
        pushPoint(path, { x: pin.x, y: pin.y })
      } else {
        pushPoint(path, { x: end.x, y: end.y })
      }
      return
    }
    if (basePoint !== null) {
      const connector = routeAvoiding(basePoint, { x: end.x, y: end.y }, 'elbow', obstaclesExcept())
      for (const p of connector) pushPoint(path, p)
    }
    pushPoint(path, { x: end.x, y: end.y })
  }

  /**
   * 并接点不是走向树节点，它的导线是「并接点 → 另一端点」的一段实线。
   * 之前把并接点换成树锚点再套 findTreeRoute，会先绕回锚点分支点、再沿主干折返，
   * 视觉上就是一个大回环。这里直接从并接点走到另一端：
   * - 另一端是接插件时，先正交走到该接插件的汇总口，再沿端子线（汇总线 → 孔位汇总点 → 孔位）；
   *   不能直接以孔位汇总点为终点，否则折线可能越过汇总点后再折返，分轨平移时会变成斜线；
   * - 另一端是并接 / 搭铁 / 悬空等图元时，直接正交连过去。
   */
  const appendSpliceWirePath = (path: SchematicPoint[], from: SchematicWireEnd, to: SchematicWireEnd): void => {
    const routePointOf = (
      end: SchematicWireEnd
    ): { x: number; y: number; side?: SchematicExitSide } => {
      if (end.kind !== 'pin') return { x: end.x, y: end.y }
      const house = houseByKey.get(end.nodeKey)
      if (house === undefined) return { x: end.x, y: end.y, side: undefined }
      // 原理图式视图：孔位就在卡片边界上，可直接以孔位外侧为接入点（末端仍垂直接入）。
      // 束线图：孔号格在卡片内部，必须以卡片边缘的出线口为终点，不能连到卡片内部。
      if (bundleView) return { x: house.portX, y: house.portY, side: house.exitSide }
      return { x: end.x, y: end.y, side: house.exitSide }
    }
    // 接插件矩形全部保留为障碍，且所有折线都经过严格校验：
    // 不穿卡片、不贴边、不擦角，仅在最终接入孔位/端口时允许落在边界点。
    const route = routeAvoiding(routePointOf(from), routePointOf(to), 'elbow', obstaclesExcept())
    for (const p of route) pushPoint(path, p)
  }

  const wirePaths: SchematicWirePath[] = []
  const wireById = new Map<string, SchematicWirePath>()
  for (const wire of usableWires) {
    const from = resolveWireEnd(wire, 'from')
    const to = resolveWireEnd(wire, 'to')
    if (from === null || to === null) continue
    const fromBase = baseKeyOfEnd(from, to)
    const toBase = baseKeyOfEnd(to, from)
    const fromBasePort = portOfKey(fromBase)
    const toBasePort = portOfKey(toBase)
    if (fromBasePort === null || toBasePort === null) continue
    const path: SchematicPoint[] = []
    const treeRoute = findTreeRoute(fromBase, toBase)
    const usedSegments = treeRoute?.segIds ?? []
    if (from.kind === 'splice' || to.kind === 'splice') {
      appendSpliceWirePath(path, from, to)
    } else {
      // 起点：接插件从孔位经端子线到汇总口；并接 / 搭铁 / 悬空从自身到锚点。
      if (from.kind === 'pin') {
        appendLocalFromEnd(path, from)
      } else if (from.nodeKey !== fromBase) {
        const route = routeAvoiding(
          { x: from.x, y: from.y },
          { x: fromBasePort.x, y: fromBasePort.y, side: fromBasePort.side },
          'elbow',
          obstaclesExcept()
        )
        for (const p of route) pushPoint(path, p)
      } else {
        pushPoint(path, { x: fromBasePort.x, y: fromBasePort.y })
      }

      // 束内：沿走向树从起点锚点走到终点锚点（与总线走同一路径）。
      if (treeRoute !== null) {
        for (const p of treeRoute.points) pushPoint(path, p)
      } else if (fromBase !== toBase) {
        // 端点接插件也必须是障碍：否则 A* 会先穿过目标卡片再从背面短桩接入。
        const route = routeAvoiding(fromBasePort, toBasePort, style, obstaclesExcept())
        for (const p of route) pushPoint(path, p)
      }

      // 终点：从终点锚点回接插件孔位，或引到并接 / 搭铁 / 悬空端。
      if (to.kind === 'pin') {
        appendLocalToEnd(path, to, null)
      } else if (to.nodeKey !== toBase) {
        const route = routeAvoiding(
          { x: toBasePort.x, y: toBasePort.y, side: toBasePort.side },
          { x: to.x, y: to.y },
          'elbow',
          obstaclesExcept()
        )
        for (const p of route) pushPoint(path, p)
      } else {
        pushPoint(path, { x: to.x, y: to.y })
      }
    }

    const simplified = simplifyPoints(path)
    const entry: SchematicWirePath = {
      id: wire.id,
      wireId: wire.id,
      no: wire.no || wire.id,
      color: wire.color,
      color2: wire.color2,
      wire: wire.wire,
      points: simplified,
      from,
      to,
      usedSegments,
      labelAt: midpointAlong(simplified)
    }
    wirePaths.push(entry)
    wireById.set(entry.wireId, entry)
  }

  // ── 摘要节点与画幅 ─────────────────────────────────────────────────
  const nodes: SchematicNodeSummary[] = [
    ...houses.map((house) => ({
      key: house.key,
      kind: 'connector' as const,
      id: house.id,
      treeNodeId: house.treeNodeId,
      x: house.x,
      y: house.y,
      w: house.w,
      h: house.h,
      cx: house.cx,
      cy: house.cy,
      label: `${house.code}${house.name ? ` · ${house.name}` : ''}`,
      sub: house.model || `${house.pins.length} 孔`
    })),
    ...branches.map((branch) => ({
      key: branch.key,
      kind: 'branch' as const,
      id: branch.id,
      treeNodeId: branch.treeNodeId,
      x: branch.x - branch.w / 2,
      y: branch.y - branch.h / 2,
      w: branch.w,
      h: branch.h,
      cx: branch.x,
      cy: branch.y,
      label: `${branch.short} · ${branch.name}`,
      sub: branch.kind
    })),
    ...splices.map((splice) => ({
      key: splice.key,
      kind: 'splice' as const,
      id: splice.id,
      treeNodeId: '',
      x: splice.x - splice.w / 2,
      y: splice.y - splice.h / 2,
      w: splice.w,
      h: splice.h,
      cx: splice.x,
      cy: splice.y,
      label: splice.name,
      sub: `并接点 · 进 ${splice.incoming} 出 ${splice.outgoing}`
    })),
    ...grounds.map((ground) => ({
      key: ground.key,
      kind: 'ground' as const,
      id: ground.id,
      treeNodeId: '',
      x: ground.x - ground.w / 2,
      y: ground.y - ground.h / 2,
      w: ground.w,
      h: ground.h,
      cx: ground.x,
      cy: ground.y,
      label: `搭铁 ${ground.code}`,
      sub: ground.place || ground.kind
    })),
    ...floats.map((float) => ({
      key: float.key,
      kind: 'float' as const,
      id: float.id,
      treeNodeId: '',
      x: float.x - float.w / 2,
      y: float.y - float.h / 2,
      w: float.w,
      h: float.h,
      cx: float.x,
      cy: float.y,
      label: float.label,
      sub: '悬空 / 未接端'
    }))
  ]

  let minX = Infinity
  let minY = Infinity
  let maxBX = -Infinity
  let maxBY = -Infinity
  for (const node of nodes) {
    minX = Math.min(minX, node.x - 12)
    minY = Math.min(minY, node.y - 26)
    maxBX = Math.max(maxBX, node.x + node.w + 12)
    maxBY = Math.max(maxBY, node.y + node.h + 18)
  }
  for (const edge of edges) {
    for (const p of edge.points) {
      minX = Math.min(minX, p.x - 8)
      minY = Math.min(minY, p.y - 8)
      maxBX = Math.max(maxBX, p.x + 8)
      maxBY = Math.max(maxBY, p.y + 8)
    }
    if (edge.label !== null) {
      minX = Math.min(minX, edge.label.x - 24)
      minY = Math.min(minY, edge.label.y - 12)
    }
  }
  if (!bundleView) {
    for (const wire of wirePaths) {
      for (const p of wire.points) {
        minX = Math.min(minX, p.x - 6)
        minY = Math.min(minY, p.y - 6)
        maxBX = Math.max(maxBX, p.x + 6)
        maxBY = Math.max(maxBY, p.y + 6)
      }
    }
  }
  if (!Number.isFinite(minX) || !Number.isFinite(minY)) {
    minX = -220
    minY = -160
    maxBX = 220
    maxBY = 160
  }
  // 留出图框页眉 / 标题栏 / 拖动余量，避免拖到边缘时画幅抖动。
  const bounds = {
    x1: minX - 120,
    y1: minY - 100,
    x2: maxBX + 120,
    y2: maxBY + 120
  }
  const edgeXs = edges.flatMap((edge) => edge.points.map((p) => p.x))
  const edgeYs = edges.flatMap((edge) => edge.points.map((p) => p.y))
  const trunk =
    edgeXs.length > 0
      ? {
          x1: Math.min(...edgeXs),
          x2: Math.max(...edgeXs),
          y: edgeYs.reduce((s, y) => s + y, 0) / edgeYs.length
        }
      : { x1: 0, x2: 0, y: 0 }

  return {
    houses,
    branches,
    splices,
    grounds,
    floats,
    bundlePorts,
    bundlePortLinks,
    nodes,
    edges,
    runs: edges,
    wirePaths,
    wireById,
    viewMode,
    bounds,
    trunk,
    forks: [],
    bridges: [],
    sideBranches: [],
    stems: [],
    segments: []
  }
}

// ── 单线 / 电气网络追踪 ─────────────────────────────────────────────

export interface SchematicTraceLeg {
  wireId: string
  no: string
  color: string
  color2: string
  points: SchematicPoint[]
}

export interface SchematicWireTrace {
  wireId: string
  wireIds: string[]
  /** 沿同一电气网络追踪到的并接点 / 树节点。 */
  junctionKeys: string[]
  /** 追踪到的端点图元 key（接插件 / 搭铁 / 悬空 / 并接）。 */
  endpointNodeKeys: string[]
  /** 具体孔位端点：`house:xxx#pinNo`。 */
  endpointPinKeys: string[]
  legs: SchematicTraceLeg[]
  /** 所有相关导线走线，选中图层直接绘制。 */
  points: SchematicPoint[][]
}

/**
 * 从某根线出发，沿并接点 / 树节点扩展到同一电气网络的所有导线，
 * 直到接插件孔、搭铁、悬空等真正终点（满足「并接点要一直画到终点」）。
 */
export function schematicWireTrace(
  board: HarnessSchematicBoard,
  wireId: string
): SchematicWireTrace | null {
  const seed = board.wireById.get(wireId)
  if (seed === undefined) return null
  const junctionMap = new Map<string, string[]>()
  for (const wire of board.wirePaths) {
    for (const end of [wire.from, wire.to]) {
      if (end.kind !== 'splice') continue
      const list = junctionMap.get(end.nodeKey) ?? []
      list.push(wire.wireId)
      junctionMap.set(end.nodeKey, list)
    }
  }
  const visitedWires = new Set<string>([wireId])
  const expandedJunctions = new Set<string>()
  const queue: string[] = [wireId]
  while (queue.length > 0) {
    const id = queue.shift() as string
    const wire = board.wireById.get(id)
    if (wire === undefined) continue
    for (const end of [wire.from, wire.to]) {
      if (end.kind !== 'splice') continue
      if (expandedJunctions.has(end.nodeKey)) continue
      expandedJunctions.add(end.nodeKey)
      for (const otherId of junctionMap.get(end.nodeKey) ?? []) {
        if (!visitedWires.has(otherId)) {
          visitedWires.add(otherId)
          queue.push(otherId)
        }
      }
    }
  }
  const wireIds = [...visitedWires]
  const legs: SchematicTraceLeg[] = []
  const endpointNodeKeys = new Set<string>()
  const endpointPinKeys = new Set<string>()
  for (const id of wireIds) {
    const wire = board.wireById.get(id)
    if (wire === undefined) continue
    legs.push({
      wireId: wire.wireId,
      no: wire.no,
      color: wire.color,
      color2: wire.color2,
      points: wire.points
    })
    for (const end of [wire.from, wire.to]) {
      if (end.kind === 'pin') {
        endpointNodeKeys.add(end.nodeKey)
        endpointPinKeys.add(`${end.nodeKey}#${end.pinNo}`)
      } else if (end.kind !== 'splice') {
        endpointNodeKeys.add(end.nodeKey)
      }
    }
  }
  for (const key of expandedJunctions) endpointNodeKeys.add(key)
  return {
    wireId,
    wireIds,
    junctionKeys: [...expandedJunctions],
    endpointNodeKeys: [...endpointNodeKeys],
    endpointPinKeys: [...endpointPinKeys],
    legs,
    points: legs.map((leg) => leg.points)
  }
}

/** 给检查器 / 状态栏用：某个 nodeKey 对应的抽象树节点 id。 */
export function schematicTreeIdOfNode(node: SchematicNodeSummary): string {
  if (node.kind === 'connector' || node.kind === 'branch') return node.treeNodeId
  return ''
}

/** 导出给测试 / 调试：不需要 TreeDoc 字段时留空文档。 */
export function emptyTreeDoc(): TreeDoc {
  return { nodes: [], segments: [], problems: [] }
}
