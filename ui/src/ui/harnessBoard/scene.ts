/**
 * 线束图 → 公共画板场景。
 *
 * 公共画板只认「节点 + 路由好的折线」；线束领域的走向树、接插件孔位、导线与并接点
 * 都在这层翻译成场景。节点坐标是界面版面（可单独保存），不写回走向树 —— 走向树
 * 仍然只存领域数据（谁接谁、段长多少）。
 */
import type {
  ConnectorRow,
  PinRow,
  PinSetRow,
  SpliceRow,
  TreeDoc,
  TreeNodeRow,
  TreeSegmentRow,
  WireRow
} from '../../api/harness'
import { branchLabels, childrenOf, parentOf, segmentNumbers } from '../harnessTree'
import { pathTouchesBoxes, routeAvoidingBoxes } from '../orthoRoute'
import type { BoardPoint, BoardPositions, RenderedBoardEdge } from '../schematicBoardLayout'

export type HarnessSceneNodeKind = 'connector' | 'branch' | 'splice' | 'pass' | 'fixed'

export interface HarnessScenePin {
  no: string
  state: string
  signal: string
  wireId: string
  wireNo: string
  color: string
  color2: string
  wireSize: number | null
  hit?: boolean
}

export interface HarnessSceneBranchMeta {
  letter: string
  pass: number
  own: number
  along: number
  devices: number
  children: number
}

export interface HarnessSceneSpliceMeta {
  count: number
  wires: string[]
}

export interface HarnessSceneNode {
  key: string
  nodeId: string
  kind: HarnessSceneNodeKind
  code: string
  name: string
  sub: string
  detail: string
  remark: string
  x: number
  y: number
  width: number
  height: number
  connectorId: string
  pins: HarnessScenePin[]
  hiddenPins: number
  branch?: HarnessSceneBranchMeta
  splice?: HarnessSceneSpliceMeta
}

export interface HarnessSceneEdge extends RenderedBoardEdge {
  segmentId: string
  lengthMm: number | null
  lengthSrc: string
  trunk: boolean
  /** 定向流向：父节点 → 子节点。 */
  fromKey: string
  toKey: string
}

export type HarnessScope =
  | { kind: 'all' }
  | { kind: 'branch'; segment: string }
  | { kind: 'feature'; value: string; only?: boolean }

export interface HarnessSceneInput {
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  wires: WireRow[]
  splices: SpliceRow[]
  tree: TreeDoc
}

export interface HarnessSceneOptions {
  /** 已保存 / 拖动中的节点坐标；缺的节点按自动布局补。 */
  positions?: BoardPositions
  scope?: HarnessScope
}

export interface HarnessScene {
  nodes: HarnessSceneNode[]
  edges: HarnessSceneEdge[]
  positions: BoardPositions
  /** 自动布局给出的坐标（「重排版面」清空手动坐标后回到这里）。 */
  autoPositions: BoardPositions
  bounds: { width: number; height: number }
  /** 场景里每个节点都能查到的键集合（含被范围筛掉的节点，用于定位）。 */
  allKeys: string[]
  /** 当前范围实际可见的节点键。 */
  visibleKeys: string[]
  summary: {
    connectors: number
    branches: number
    splices: number
    pins: number
    segments: number
    lengthMm: number
    issues: string[]
  }
}

const PAD = 96
const COL_GAP = 118
const ROW_GAP = 42
const MAX_PIN_ROWS = 8

function clip(text: string, max = 16): string {
  const trimmed = (text ?? '').trim()
  return trimmed.length > max ? `${trimmed.slice(0, max - 1)}…` : trimmed
}

function pinSetOf(pins: PinSetRow[], connectorId: string): PinRow[] {
  const set = pins.find((item) => item.connector === connectorId)
  if (!set) return []
  return set.configs['标准'] ?? Object.values(set.configs)[0] ?? []
}

function wireAt(
  wires: WireRow[],
  connectorId: string,
  pinNo: string
): WireRow | undefined {
  return wires.find(
    (wire) =>
      (wire.fromConnector === connectorId && wire.fromPin === pinNo) ||
      (wire.toConnector === connectorId && wire.toPin === pinNo)
  )
}

function isSpliceKind(kind: string): boolean {
  return kind === '并接点' || kind === 'splice'
}

function matchesFeature(pin: PinRow, value: string): boolean {
  const want = value.trim().toLowerCase()
  if (!want) return false
  return (
    (pin.signal ?? '').trim().toLowerCase() === want ||
    (pin.desc ?? '').trim().toLowerCase() === want ||
    (pin.signal ?? '').trim().toLowerCase().includes(want) ||
    (pin.desc ?? '').trim().toLowerCase().includes(want)
  )
}

function connectorPins(
  connector: ConnectorRow | undefined,
  connectorId: string,
  pins: PinSetRow[],
  wires: WireRow[],
  feature: string
): { rows: HarnessScenePin[]; hidden: number; hits: number } {
  const source = connector ? pinSetOf(pins, connectorId) : []
  const rows: HarnessScenePin[] = source.map((pin) => {
    const wire = wireAt(wires, connectorId, pin.no)
    const hit = feature !== '' ? matchesFeature(pin, feature) : undefined
    return {
      no: pin.no,
      state: pin.state,
      signal: pin.signal || pin.desc || '',
      wireId: wire?.id ?? '',
      wireNo: wire?.no ?? '',
      color: wire?.color ?? '',
      color2: wire?.color2 ?? '',
      wireSize: wire?.wire ?? pin.wire ?? null,
      hit
    }
  })
  // 没有孔位表、但导线上有端点时，用导线把孔补出来（老数据也能看图）
  if (rows.length === 0) {
    for (const wire of wires) {
      if (wire.fromConnector === connectorId && wire.fromPin) {
        rows.push({
          no: wire.fromPin,
          state: '已用',
          signal: '',
          wireId: wire.id,
          wireNo: wire.no,
          color: wire.color,
          color2: wire.color2,
          wireSize: wire.wire,
          hit: feature !== '' ? false : undefined
        })
      }
      if (wire.toConnector === connectorId && wire.toPin) {
        rows.push({
          no: wire.toPin,
          state: '已用',
          signal: '',
          wireId: wire.id,
          wireNo: wire.no,
          color: wire.color,
          color2: wire.color2,
          wireSize: wire.wire,
          hit: feature !== '' ? false : undefined
        })
      }
    }
  }
  const hits = rows.filter((pin) => pin.hit === true).length
  const hidden = Math.max(0, rows.length - MAX_PIN_ROWS)
  return { rows: rows.slice(0, MAX_PIN_ROWS), hidden, hits }
}

function nodeSize(kind: HarnessSceneNodeKind, pinCount: number, hiddenPins: number): { width: number; height: number } {
  if (kind === 'connector') {
    return { width: 238, height: 54 + Math.max(1, pinCount) * 21 + (hiddenPins > 0 ? 18 : 0) + 12 }
  }
  if (kind === 'branch') return { width: 178, height: 78 }
  if (kind === 'splice') return { width: 178, height: 68 }
  return { width: 166, height: 62 }
}

interface RawNode {
  key: string
  nodeId: string
  kind: HarnessSceneNodeKind
  code: string
  name: string
  sub: string
  detail: string
  remark: string
  connectorId: string
  pins: HarnessScenePin[]
  hiddenPins: number
  width: number
  height: number
  branch?: HarnessSceneBranchMeta
  splice?: HarnessSceneSpliceMeta
}

function buildRawNodes(input: HarnessSceneInput, scope: HarnessScope): {
  raw: Map<string, RawNode>
  connectorKeyById: Map<string, string>
  feature: string
} {
  const feature = scope.kind === 'feature' ? scope.value : ''
  const connectorById = new Map(input.connectors.map((item) => [item.id, item]))
  const nodeByConnector = new Map<string, TreeNodeRow>()
  for (const node of input.tree.nodes) {
    if (node.kind === '接插件' && node.connector) nodeByConnector.set(node.connector, node)
  }
  const labels = branchLabels(input.tree.nodes, input.tree.segments)
  const incoming = new Map<string, TreeSegmentRow>()
  for (const segment of input.tree.segments) {
    if (segment.from !== segment.to && !incoming.has(segment.to)) incoming.set(segment.to, segment)
  }
  const raw = new Map<string, RawNode>()
  const connectorKeyById = new Map<string, string>()

  const spliceIds = new Set<string>()
  for (const item of input.splices) if (item.id) spliceIds.add(item.id)
  for (const node of input.tree.nodes) if (isSpliceKind(node.kind)) spliceIds.add(node.id)
  const spliceRowById = new Map(input.splices.map((item) => [item.id, item]))
  const treeNodeById = new Map(input.tree.nodes.map((node) => [node.id, node]))

  for (const node of input.tree.nodes) {
    if (!node.id || isSpliceKind(node.kind)) continue
    if (node.kind === '接插件') {
      const connector = connectorById.get(node.connector)
      const pinInfo = connectorPins(connector, node.connector, input.pins, input.wires, feature)
      const code = connector?.code || node.name || node.connector || node.id
      const name = node.name || connector?.name || connector?.model || '未选接插件'
      const sub = connector?.model ? connector.model : node.connector ? '未填型号' : '未选接插件'
      const size = nodeSize('connector', pinInfo.rows.length, pinInfo.hidden)
      raw.set(node.id, {
        key: node.id,
        nodeId: node.id,
        kind: 'connector',
        code,
        name,
        sub,
        detail: connector ? [connector.role, connector.viewSide].filter(Boolean).join(' · ') : '',
        remark: node.remark ?? '',
        connectorId: node.connector,
        pins: pinInfo.rows,
        hiddenPins: pinInfo.hidden,
        width: size.width,
        height: size.height
      })
      if (node.connector) connectorKeyById.set(node.connector, node.id)
      continue
    }
    if (node.kind === '分支点') {
      const kids = input.tree.segments.filter((seg) => seg.from === node.id && seg.to !== node.id)
      const parent = incoming.get(node.id)
      const pass = kids.length + (parent ? 1 : 0)
      const size = nodeSize('branch', 0, 0)
      const letter = labels.get(node.id) ?? '?'
      raw.set(node.id, {
        key: node.id,
        nodeId: node.id,
        kind: 'branch',
        code: letter,
        name: node.name || `分支点 ${letter}`,
        sub: parent?.lengthMm != null ? `${parent.lengthMm} mm` : '长度未填',
        detail: `${kids.length} 支 · ${pass} 段`,
        remark: node.remark ?? '',
        connectorId: '',
        pins: [],
        hiddenPins: 0,
        width: size.width,
        height: size.height,
        branch: {
          letter,
          pass,
          own: kids.length,
          along: 0,
          devices: 0,
          children: kids.length
        }
      })
      continue
    }
    const size = nodeSize(node.kind === '固定点' ? 'fixed' : 'pass', 0, 0)
    raw.set(node.id, {
      key: node.id,
      nodeId: node.id,
      kind: node.kind === '固定点' ? 'fixed' : 'pass',
      code: node.name || node.kind,
      name: node.name || node.kind,
      sub: node.id,
      detail: node.kind,
      remark: node.remark ?? '',
      connectorId: '',
      pins: [],
      hiddenPins: 0,
      width: size.width,
      height: size.height
    })
  }

  // 接插件没进走向树：不丢，按孤立节点补出来（场景里能看到、能定位）
  for (const connector of input.connectors) {
    if (connectorKeyById.has(connector.id)) continue
    const key = `conn:${connector.id}`
    const pinInfo = connectorPins(connector, connector.id, input.pins, input.wires, feature)
    const size = nodeSize('connector', pinInfo.rows.length, pinInfo.hidden)
    raw.set(key, {
      key,
      nodeId: '',
      kind: 'connector',
      code: connector.code || connector.id,
      name: connector.name || connector.model || connector.code || connector.id,
      sub: connector.model || '未填型号',
      detail: [connector.role, connector.viewSide].filter(Boolean).join(' · '),
      remark: connector.remark ?? '',
      connectorId: connector.id,
      pins: pinInfo.rows,
      hiddenPins: pinInfo.hidden,
      width: size.width,
      height: size.height
    })
    connectorKeyById.set(connector.id, key)
  }

  // 并接点：走向树里可能有同名节点（id = 并接点 id），也可能只在 wireDoc.splices 里
  for (const spliceId of spliceIds) {
    if (!spliceId) continue
    const treeNode = treeNodeById.get(spliceId)
    const row = spliceRowById.get(spliceId)
    const key = treeNode ? treeNode.id : `splice:${spliceId}`
    const wires = input.wires.filter((wire) => wire.fromNode === spliceId || wire.toNode === spliceId)
    const size = nodeSize('splice', 0, 0)
    raw.set(key, {
      key,
      nodeId: treeNode?.id ?? '',
      kind: 'splice',
      code: clip(row?.name || treeNode?.name || spliceId.replace(/^n-/, ''), 8),
      name: row?.name || treeNode?.name || spliceId,
      sub: `${wires.length} 根导线`,
      detail: wires.map((wire) => wire.no).filter(Boolean).join(' / '),
      remark: treeNode?.remark ?? '',
      connectorId: '',
      pins: [],
      hiddenPins: 0,
      width: size.width,
      height: size.height,
      splice: {
        count: wires.length,
        wires: wires.map((wire) => wire.no).filter(Boolean)
      }
    })
  }

  return { raw, connectorKeyById, feature }
}

interface LayoutBox {
  key: string
  width: number
  height: number
}

function computeAutoPositions(
  raw: Map<string, RawNode>,
  segments: TreeSegmentRow[],
  connectorKeyById: Map<string, string>,
  wires: WireRow[]
): BoardPositions {
  const positions: BoardPositions = {}
  const flowKeys = [...raw.values()]
    .filter((node) => node.kind !== 'splice' && node.nodeId !== '')
    .map((node) => node.key)
  const flowSet = new Set(flowKeys)
  const children = new Map<string, string[]>()
  const parent = new Map<string, string>()
  for (const segment of segments) {
    if (segment.from === segment.to) continue
    if (!flowSet.has(segment.from) || !flowSet.has(segment.to)) continue
    if (parent.has(segment.to)) continue
    parent.set(segment.to, segment.from)
    const list = children.get(segment.from)
    if (list) list.push(segment.to)
    else children.set(segment.from, [segment.to])
  }
  const roots = flowKeys.filter((key) => !parent.has(key))
  const visiting = new Set<string>()
  const span = new Map<string, number>()
  const boxOf = (key: string): LayoutBox => {
    const node = raw.get(key)!
    return { key, width: node.width, height: node.height }
  }
  function spanOf(key: string): number {
    const cached = span.get(key)
    if (cached !== undefined) return cached
    const box = boxOf(key)
    if (visiting.has(key)) return box.height
    visiting.add(key)
    const kids = (children.get(key) ?? []).filter((kid) => kid !== key && raw.has(kid))
    let h = box.height
    if (kids.length > 0) {
      const total = kids.reduce((sum, kid, index) => sum + spanOf(kid) + (index > 0 ? ROW_GAP : 0), 0)
      h = Math.max(box.height, total)
    }
    visiting.delete(key)
    span.set(key, h)
    return h
  }
  function place(key: string, x: number, top: number): void {
    const box = boxOf(key)
    const h = spanOf(key)
    const y = top + (h - box.height) / 2
    positions[key] = { x, y }
    const kids = (children.get(key) ?? []).filter((kid) => kid !== key && raw.has(kid))
    if (kids.length === 0) return
    let cursor = top
    for (const kid of kids) {
      const kidSpan = spanOf(kid)
      place(kid, x + box.width + COL_GAP, cursor)
      cursor += kidSpan + ROW_GAP
    }
  }
  let cursorY = PAD
  for (const root of roots) {
    place(root, PAD, cursorY)
    cursorY += spanOf(root) + ROW_GAP + 28
  }

  // 孤立接插件：作为单独一列排在所有树根下面
  let isolatedY = cursorY
  for (const node of raw.values()) {
    if (node.kind !== 'connector' || node.nodeId !== '') continue
    positions[node.key] = { x: PAD, y: isolatedY }
    isolatedY += node.height + ROW_GAP
  }

  // 并接点：放在右侧独立列，按相连接插件的平均 y 排，避免压在主树上
  const splices = [...raw.values()].filter((node) => node.kind === 'splice')
  if (splices.length > 0) {
    let maxRight = PAD
    for (const [key, point] of Object.entries(positions)) {
      const node = raw.get(key)
      if (!node) continue
      maxRight = Math.max(maxRight, point.x + node.width)
    }
    const targetOf = (spliceId: string): number => {
      let total = 0
      let count = 0
      for (const wire of wires) {
        const other =
          wire.fromNode === spliceId
            ? connectorKeyById.get(wire.toConnector)
            : wire.toNode === spliceId
              ? connectorKeyById.get(wire.fromConnector)
              : undefined
        if (!other) continue
        const point = positions[other]
        if (point) {
          total += point.y
          count += 1
        }
      }
      return count > 0 ? total / count : PAD
    }
    const ordered = splices
      .map((node) => ({ node, targetY: targetOf(node.nodeId || node.key.replace(/^splice:/, '')) }))
      .sort((a, b) => a.targetY - b.targetY)
    let y = PAD
    for (const item of ordered) {
      const want = Math.max(PAD, item.targetY - item.node.height / 2)
      const placedY = Math.max(y, want)
      positions[item.node.key] = { x: maxRight + 120, y: placedY }
      y = placedY + item.node.height + ROW_GAP
    }
  }
  return positions
}

function simplify(points: BoardPoint[]): BoardPoint[] {
  const deduped: BoardPoint[] = []
  for (const pt of points) {
    const last = deduped[deduped.length - 1]
    if (!last || Math.abs(last.x - pt.x) > 0.5 || Math.abs(last.y - pt.y) > 0.5) deduped.push(pt)
  }
  const out: BoardPoint[] = []
  for (const pt of deduped) {
    while (out.length >= 2) {
      const p = out[out.length - 2]
      const q = out[out.length - 1]
      const sameX = Math.abs(p.x - q.x) < 0.5 && Math.abs(q.x - pt.x) < 0.5
      const sameY = Math.abs(p.y - q.y) < 0.5 && Math.abs(q.y - pt.y) < 0.5
      if (!sameX && !sameY) break
      out.pop()
    }
    out.push(pt)
  }
  return out
}

function roundedPath(points: BoardPoint[], radius = 10): string {
  if (points.length === 0) return ''
  const fmt = (pt: BoardPoint) => `${pt.x.toFixed(1)} ${pt.y.toFixed(1)}`
  if (points.length === 1) return `M ${fmt(points[0])}`
  const cmds: string[] = [`M ${fmt(points[0])}`]
  for (let i = 1; i < points.length; i++) {
    const curr = points[i]
    if (i === points.length - 1) {
      cmds.push(`L ${fmt(curr)}`)
      break
    }
    const prev = points[i - 1]
    const next = points[i + 1]
    const lenIn = Math.abs(curr.x - prev.x) + Math.abs(curr.y - prev.y)
    const lenOut = Math.abs(next.x - curr.x) + Math.abs(next.y - curr.y)
    const r = Math.min(radius, lenIn / 2, lenOut / 2)
    if (r < 1) {
      cmds.push(`L ${fmt(curr)}`)
      continue
    }
    const inDx = (curr.x - prev.x) / (lenIn || 1)
    const inDy = (curr.y - prev.y) / (lenIn || 1)
    const outDx = (next.x - curr.x) / (lenOut || 1)
    const outDy = (next.y - curr.y) / (lenOut || 1)
    cmds.push(`L ${fmt({ x: curr.x - inDx * r, y: curr.y - inDy * r })}`)
    cmds.push(`Q ${fmt(curr)} ${fmt({ x: curr.x + outDx * r, y: curr.y + outDy * r })}`)
  }
  return cmds.join(' ')
}

function longestSegmentLabelPoint(points: BoardPoint[]): BoardPoint {
  let best = { len: -1, x: 0, y: 0, horizontal: true }
  for (let i = 0; i + 1 < points.length; i++) {
    const a = points[i]
    const b = points[i + 1]
    const len = Math.abs(b.x - a.x) + Math.abs(b.y - a.y)
    if (len <= best.len) continue
    best = {
      len,
      x: (a.x + b.x) / 2,
      y: (a.y + b.y) / 2,
      horizontal: Math.abs(b.y - a.y) < Math.abs(b.x - a.x)
    }
  }
  return best.horizontal ? { x: best.x, y: best.y - 15 } : { x: best.x + 32, y: best.y }
}

interface Port {
  x: number
  y: number
  axis: 'h' | 'v'
  dx: number
  dy: number
}

function portsFor(a: HarnessSceneNode, b: HarnessSceneNode, index: number, count: number): { from: Port; to: Port } {
  const stagger = (index - (count - 1) / 2) * 14
  const aRight = a.x + a.width
  const bRight = b.x + b.width
  if (aRight <= b.x + 1) {
    return {
      from: { x: aRight, y: a.y + a.height / 2 + stagger, axis: 'h', dx: 1, dy: 0 },
      to: { x: b.x, y: b.y + b.height / 2 + stagger, axis: 'h', dx: -1, dy: 0 }
    }
  }
  if (bRight <= a.x + 1) {
    return {
      from: { x: a.x, y: a.y + a.height / 2 + stagger, axis: 'h', dx: -1, dy: 0 },
      to: { x: bRight, y: b.y + b.height / 2 + stagger, axis: 'h', dx: 1, dy: 0 }
    }
  }
  if (a.y + a.height <= b.y + 1) {
    return {
      from: { x: a.x + a.width / 2 + stagger, y: a.y + a.height, axis: 'v', dx: 0, dy: 1 },
      to: { x: b.x + b.width / 2 + stagger, y: b.y, axis: 'v', dx: 0, dy: -1 }
    }
  }
  return {
    from: { x: a.x + a.width / 2 + stagger, y: a.y, axis: 'v', dx: 0, dy: -1 },
    to: { x: b.x + b.width / 2 + stagger, y: b.y + b.height, axis: 'v', dx: 0, dy: 1 }
  }
}

function routeEdge(
  from: HarnessSceneNode,
  to: HarnessSceneNode,
  boxes: HarnessSceneNode[],
  index: number,
  count: number
): { points: BoardPoint[]; d: string; labelPoint: BoardPoint } {
  const { from: a, to: b } = portsFor(from, to, index, count)
  const lead = 16
  // 端点节点也纳入障碍：端口在节点边界上、短桩向外 lead px，正常出线不碰自身；
  // 若把端点排除，A* 可能从节点背面绕过来时直接穿过卡片再接入。
  const obstacles = boxes.map((box) => ({ x1: box.x, y1: box.y, x2: box.x + box.width, y2: box.y + box.height }))
  const escape = { axis: a.axis, dir: a.dx !== 0 ? (a.dx > 0 ? 1 : -1) : (a.dy > 0 ? 1 : -1) } as const
  let fallback: BoardPoint[] = []
  let safe: BoardPoint[] | null = null
  // 默认短桩可能落进相邻节点，逐级缩短桩长重试；所有候选都按严格不接触校验。
  for (const stub of [lead, 8, 4, 2, 1]) {
    const start = { x: a.x + a.dx * stub, y: a.y + a.dy * stub }
    const goal = { x: b.x + b.dx * stub, y: b.y + b.dy * stub }
    const routed = routeAvoidingBoxes(start, goal, obstacles, {
      clearance: 10,
      bendPenalty: 80,
      startAxis: a.axis,
      escape,
      maxBends: 4
    })
    const full = simplify([
      { x: a.x, y: a.y },
      ...(routed ?? [start, { x: goal.x, y: start.y }, goal]),
      { x: b.x, y: b.y }
    ])
    const lFallback = simplify([
      { x: a.x, y: a.y },
      start,
      { x: goal.x, y: start.y },
      goal,
      { x: b.x, y: b.y }
    ])
    fallback = lFallback
    if (!pathTouchesBoxes(full, obstacles)) {
      safe = full
      break
    }
    if (!pathTouchesBoxes(lFallback, obstacles)) {
      safe = lFallback
      break
    }
  }
  // 只有节点本身互相重叠、几何上无路可走时才会走到最后的 L 形兜底。
  const points = safe ?? fallback
  return { points, d: roundedPath(points), labelPoint: longestSegmentLabelPoint(points) }
}

export function buildHarnessScene(input: HarnessSceneInput, options: HarnessSceneOptions = {}): HarnessScene {
  const scope: HarnessScope = options.scope ?? { kind: 'all' }
  const { raw, connectorKeyById } = buildRawNodes(input, scope)
  const autoPositions = computeAutoPositions(raw, input.tree.segments, connectorKeyById, input.wires)
  const positions: BoardPositions = {}
  for (const [key, point] of Object.entries(autoPositions)) {
    const override = options.positions?.[key]
    positions[key] = {
      x: override && Number.isFinite(override.x) ? override.x : point.x,
      y: override && Number.isFinite(override.y) ? override.y : point.y
    }
  }

  // 范围筛选
  const visible = new Set<string>(raw.keys())
  if (scope.kind === 'branch') {
    const segment = input.tree.segments.find((item) => item.id === scope.segment)
    const rootKey = segment?.to
    if (rootKey && raw.has(rootKey)) {
      const keep = new Set<string>()
      const walk = (key: string): void => {
        if (keep.has(key)) return
        keep.add(key)
        for (const kid of childrenOf(input.tree.segments, key)) {
          if (raw.has(kid)) walk(kid)
        }
      }
      walk(rootKey)
      // 接在子树接插件上的并接点一起留
      for (const node of raw.values()) {
        if (node.kind !== 'splice') continue
        const spliceId = node.nodeId || node.key.replace(/^splice:/, '')
        const linked = input.wires.some((wire) => {
          if (wire.fromNode !== spliceId && wire.toNode !== spliceId) return false
          const other = connectorKeyById.get(wire.fromConnector) ?? connectorKeyById.get(wire.toConnector)
          return other ? keep.has(other) : false
        })
        if (linked) keep.add(node.key)
      }
      visible.clear()
      for (const key of keep) visible.add(key)
    }
  } else if (scope.kind === 'feature') {
    const matchedConnectors = new Set<string>()
    for (const node of raw.values()) {
      if (node.kind === 'connector' && node.pins.some((pin) => pin.hit === true)) matchedConnectors.add(node.key)
    }
    if (scope.only) {
      const keep = new Set<string>()
      const addAncestors = (key: string): void => {
        let cursor: string | null = key
        while (cursor && raw.has(cursor) && !keep.has(cursor)) {
          keep.add(cursor)
          cursor = parentOf(input.tree.segments, cursor)
        }
      }
      for (const key of matchedConnectors) addAncestors(key)
      const pinHitsFeature = (connectorId: string, pinNo: string): boolean => {
        if (!connectorId || !pinNo) return false
        const row = pinSetOf(input.pins, connectorId).find((item) => item.no === pinNo)
        return row ? matchesFeature(row, scope.value) : false
      }
      const spliceTouchesFeature = (spliceId: string): boolean =>
        input.wires.some((wire) => {
          if (wire.fromNode !== spliceId && wire.toNode !== spliceId) return false
          return pinHitsFeature(wire.fromConnector, wire.fromPin) || pinHitsFeature(wire.toConnector, wire.toPin)
        })
      for (const node of raw.values()) {
        if (node.kind !== 'splice') continue
        const spliceId = node.nodeId || node.key.replace(/^splice:/, '')
        if (spliceTouchesFeature(spliceId)) keep.add(node.key)
      }
      visible.clear()
      for (const key of keep) visible.add(key)
    }
  }

  const nodes: HarnessSceneNode[] = []
  for (const node of raw.values()) {
    if (!visible.has(node.key)) continue
    const point = positions[node.key] ?? { x: PAD, y: PAD }
    nodes.push({
      ...node,
      x: point.x,
      y: point.y
    })
  }
  const nodeByKey = new Map(nodes.map((node) => [node.key, node]))

  const allKeys = [...raw.keys()]
  const visibleKeys = nodes.map((node) => node.key)
  const segmentNos = segmentNumbers(input.tree.nodes, input.tree.segments)
  const edgeVisible = new Set<string>()
  const edges: HarnessSceneEdge[] = []
  for (const segment of input.tree.segments) {
    if (!nodeByKey.has(segment.from) || !nodeByKey.has(segment.to)) continue
    if (segment.from === segment.to) continue
    if (edgeVisible.has(segment.id)) continue
    edgeVisible.add(segment.id)
    edges.push({
      key: `seg:${segment.id || `${segment.from}->${segment.to}`}`,
      kind: 'wire',
      wireId: segment.id,
      fromKey: segment.from,
      toKey: segment.to,
      pinFrom: '',
      pinTo: '',
      points: [],
      d: '',
      labelPoint: { x: 0, y: 0 },
      no: segmentNos.get(segment.id) ?? '',
      label: '',
      color: '',
      segmentId: segment.id,
      lengthMm: segment.lengthMm ?? null,
      lengthSrc: segment.lengthSrc ?? '',
      trunk: nodeByKey.get(segment.to)?.kind === 'branch'
    })
  }

  // 同一侧多条边分散端口
  const sideCounts = new Map<string, number>()
  for (const edge of edges) {
    const a = nodeByKey.get(edge.fromKey)!
    const b = nodeByKey.get(edge.toKey)!
    const key = `${a.key}:${b.key}`
    sideCounts.set(key, (sideCounts.get(key) ?? 0) + 1)
  }
  const sideIndex = new Map<string, number>()
  const boxes = nodes
  for (const edge of edges) {
    const a = nodeByKey.get(edge.fromKey)!
    const b = nodeByKey.get(edge.toKey)!
    const key = `${a.key}:${b.key}`
    const index = sideIndex.get(key) ?? 0
    sideIndex.set(key, index + 1)
    const routed = routeEdge(a, b, boxes, index, sideCounts.get(key) ?? 1)
    edge.points = routed.points
    edge.d = routed.d
    edge.labelPoint = routed.labelPoint
    const no = edge.no || '段'
    const len = edge.lengthMm === null ? '长度未填' : `${edge.lengthMm} mm`
    edge.label = `${no} ${len}`
  }

  let maxX = PAD
  let maxY = PAD
  for (const node of nodes) {
    maxX = Math.max(maxX, node.x + node.width)
    maxY = Math.max(maxY, node.y + node.height)
  }
  const bounds = { width: Math.ceil(maxX + PAD), height: Math.ceil(maxY + PAD) }

  const branches = nodes.filter((node) => node.kind === 'branch')
  const splices = nodes.filter((node) => node.kind === 'splice')
  const connectors = nodes.filter((node) => node.kind === 'connector')
  const pinsUsed = connectors.reduce((sum, node) => sum + node.pins.filter((pin) => pin.state === '已用' || pin.wireNo).length, 0)
  const lengthMm = edges.reduce((sum, edge) => sum + (edge.lengthMm ?? 0), 0)
  const issues = input.tree.problems ?? []

  return {
    nodes,
    edges,
    positions,
    autoPositions,
    bounds,
    allKeys,
    visibleKeys,
    summary: {
      connectors: connectors.length,
      branches: branches.length,
      splices: splices.length,
      pins: pinsUsed,
      segments: edges.length,
      lengthMm,
      issues
    }
  }
}

/** 场景节点 key 是否能对应树节点（用于检查器判断能否改结构）。 */
export function isTreeSceneNode(node: Pick<HarnessSceneNode, 'nodeId'>): boolean {
  return node.nodeId !== ''
}

/** 把位置整理成只含有效坐标的纯对象，写 ui_extra 前调用。 */
export function cleanPositions(raw: unknown): BoardPositions {
  if (!raw || typeof raw !== 'object') return {}
  const out: BoardPositions = {}
  for (const [key, value] of Object.entries(raw as Record<string, unknown>)) {
    if (!key || !value || typeof value !== 'object') continue
    const point = value as { x?: unknown; y?: unknown }
    if (typeof point.x !== 'number' || typeof point.y !== 'number') continue
    if (!Number.isFinite(point.x) || !Number.isFinite(point.y)) continue
    out[key] = { x: point.x, y: point.y }
  }
  return out
}