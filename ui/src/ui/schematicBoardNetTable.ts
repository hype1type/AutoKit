/** 泳道视图里的「网络优先」轨道图：纯几何，和模型分开，方便单测。 */

import type { BoardEnd, BoardModel, BoardNet, BoardNode, BoardWire } from './schematicBoard'

export const NET_TABLE_WIDTH = 1080
export const NET_CARD_X = 20
export const NET_CARD_PAD_X = 20
export const NET_HEADER_H = 52
export const NET_TOPO_PAD_TOP = 10
export const NET_TOPO_PAD_BOTTOM = 14
export const NET_ROW_GAP = 14
export const NET_PAD_Y = 20
export const NET_NODE_W = 168
export const NET_NODE_H = 54
export const NET_COL_GAP = 68
export const NET_ROW_GAP_Y = 16

export interface NetTopoNode {
  key: string
  end: BoardEnd
  kind: BoardNode['kind'] | 'other'
  degree: number
  x: number
  y: number
}

export interface NetTopoEdge {
  wire: BoardWire
  fromKey: string
  toKey: string
  d: string
  labelX: number
  labelY: number
  labelW: number
}

export interface NetTableRow {
  net: BoardNet
  wires: BoardWire[]
  y: number
  height: number
  totalMm: number
  nodes: NetTopoNode[]
  edges: NetTopoEdge[]
}

export interface NetTableLayout {
  width: number
  height: number
  rows: NetTableRow[]
}

interface RawEdge {
  a: string
  b: string
  wire: BoardWire
}

interface RawTopology {
  net: BoardNet
  wires: BoardWire[]
  depth: Map<string, number>
  pos: Map<string, number>
  keys: string[]
  adj: Map<string, { key: string; wire: BoardWire }[]>
  edgeRefs: RawEdge[]
  maxDepth: number
  contentW: number
  contentH: number
}

/** 端点的唯一 key：带孔位时 href 到孔，不带孔位时就是节点本身。 */
function endKey(end: BoardEnd): string {
  return end.pin ? `${end.nodeKey}#${end.pin}` : end.nodeKey
}

function parseEnd(key: string): BoardEnd {
  const at = key.indexOf('#')
  return at >= 0 ? { nodeKey: key.slice(0, at), pin: key.slice(at + 1) } : { nodeKey: key }
}

function pickRoot(
  order: string[],
  adj: Map<string, { key: string; wire: BoardWire }[]>,
  links: BoardModel['links'],
  nodeMap: Map<string, BoardNode>
): string {
  const linked = new Set<string>()
  for (const link of links) {
    for (const key of [endKey(link.from), endKey(link.to)]) {
      if (adj.has(key)) linked.add(key)
    }
  }
  const scored = order.map((key, index) => {
    const node = nodeMap.get(parseEnd(key).nodeKey)
    const linkScore = linked.has(key) ? 0 : 1
    const kindScore = node?.kind === 'connector' ? 0 : node?.kind === 'splice' ? 1 : 2
    return { key, index, linkScore, kindScore }
  })
  scored.sort((a, b) => a.linkScore - b.linkScore || a.kindScore - b.kindScore || a.index - b.index)
  return scored[0]?.key ?? ''
}

function buildRawTopology(
  net: BoardNet,
  wires: BoardWire[],
  model: BoardModel,
  nodeMap: Map<string, BoardNode>
): RawTopology {
  const adj = new Map<string, { key: string; wire: BoardWire }[]>()
  const order: string[] = []
  const remember = (key: string) => {
    if (!order.includes(key)) order.push(key)
  }
  const add = (a: string, b: string, wire: BoardWire) => {
    const list = adj.get(a) ?? []
    list.push({ key: b, wire })
    adj.set(a, list)
  }
  for (const wire of wires) {
    const a = endKey(wire.from)
    const b = endKey(wire.to)
    remember(a)
    remember(b)
    add(a, b, wire)
    add(b, a, wire)
  }
  const root = pickRoot(order, adj, model.links, nodeMap)
  const visited = new Set<string>(root ? [root] : [])
  const depth = new Map<string, number>(root ? [[root, 0]] : [])
  const children = new Map<string, { key: string; wire: BoardWire }[]>()
  const edgeRefs: RawEdge[] = []
  const used = new Set<string>()
  const queue = root ? [root] : []
  while (queue.length > 0) {
    const current = queue.shift() as string
    for (const item of adj.get(current) ?? []) {
      if (used.has(item.wire.id)) continue
      used.add(item.wire.id)
      if (visited.has(item.key)) {
        edgeRefs.push({ a: current, b: item.key, wire: item.wire })
        continue
      }
      visited.add(item.key)
      depth.set(item.key, (depth.get(current) ?? 0) + 1)
      const kids = children.get(current) ?? []
      kids.push({ key: item.key, wire: item.wire })
      children.set(current, kids)
      edgeRefs.push({ a: current, b: item.key, wire: item.wire })
      queue.push(item.key)
    }
  }
  // 网络内部若有环，补上不在 BFS 树上的导线，避免丢线。
  for (const wire of wires) {
    if (used.has(wire.id)) continue
    const a = endKey(wire.from)
    const b = endKey(wire.to)
    used.add(wire.id)
    edgeRefs.push({ a, b, wire })
  }

  // 简单树形布局：叶子按顺序往下排，父节点放在首尾子节点的中点。
  let cursor = 0
  const pos = new Map<string, number>()
  const measure = (key: string): number => {
    const kids = children.get(key) ?? []
    if (kids.length === 0) {
      const cy = cursor + NET_NODE_H / 2
      pos.set(key, cy)
      cursor += NET_NODE_H + NET_ROW_GAP_Y
      return cy
    }
    const centers = kids.map((item) => measure(item.key))
    const cy = (centers[0] + centers[centers.length - 1]) / 2
    pos.set(key, cy)
    return cy
  }
  if (root) measure(root)
  const maxDepth = Math.max(0, ...[...depth.values()])
  const contentW = (maxDepth + 1) * NET_NODE_W + maxDepth * NET_COL_GAP
  const contentH = Math.max(NET_NODE_H, cursor - NET_ROW_GAP_Y)
  return {
    net,
    wires,
    depth,
    pos,
    keys: [...visited],
    adj,
    edgeRefs,
    maxDepth,
    contentW,
    contentH
  }
}

function edgePath(
  a: NetTopoNode,
  b: NetTopoNode
): { d: string; labelX: number; labelY: number } {
  if (Math.abs(a.x - b.x) < 1) {
    // 同一列（或自环）的边：向右绕一个小弧，避免直接穿过节点。
    const x1 = a.x + NET_NODE_W / 2
    const y1 = a.y
    const x2 = b.x + NET_NODE_W / 2
    const y2 = b.y
    const pull = Math.max(34, Math.abs(y2 - y1) * 0.3)
    return {
      d: `M ${x1} ${y1} C ${x1 + pull} ${y1}, ${x2 + pull} ${y2}, ${x2} ${y2}`,
      labelX: x1 + pull * 0.75,
      labelY: (y1 + y2) / 2
    }
  }
  const leftToRight = a.x < b.x
  const x1 = leftToRight ? a.x + NET_NODE_W / 2 : a.x - NET_NODE_W / 2
  const x2 = leftToRight ? b.x - NET_NODE_W / 2 : b.x + NET_NODE_W / 2
  const y1 = a.y
  const y2 = b.y
  const pull = Math.max(22, Math.abs(x2 - x1) * 0.55)
  const c1 = leftToRight ? x1 + pull : x1 - pull
  const c2 = leftToRight ? x2 - pull : x2 + pull
  return {
    d: `M ${x1} ${y1} C ${c1} ${y1}, ${c2} ${y2}, ${x2} ${y2}`,
    labelX: (x1 + x2) / 2,
    labelY: (y1 + y2) / 2
  }
}

export function buildNetTableLayout(model: BoardModel, width = NET_TABLE_WIDTH): NetTableLayout {
  const wireMap = new Map(model.wires.map((wire) => [wire.id, wire]))
  const nodeMap = new Map(model.nodes.map((node) => [node.key, node]))
  const sorted = model.nets
    .map((net, index) => ({ net, index }))
    .sort((a, b) => b.net.wires.length - a.net.wires.length || a.index - b.index)
  const raws = sorted.map(({ net }) => {
    const wires = net.wires
      .map((id) => wireMap.get(id))
      .filter((wire): wire is BoardWire => Boolean(wire))
    return buildRawTopology(net, wires, model, nodeMap)
  })
  const maxContentW = Math.max(0, ...raws.map((raw) => raw.contentW))
  const horizontalPad = 2 * (NET_CARD_X + NET_CARD_PAD_X)
  const finalWidth = Math.max(width, maxContentW + horizontalPad)
  const topoLeft = NET_CARD_X + NET_CARD_PAD_X
  const topoWidth = finalWidth - topoLeft * 2

  const rows: NetTableRow[] = []
  let cursorY = NET_PAD_Y
  for (const raw of raws) {
    const rowY = cursorY
    const topoTop = rowY + NET_HEADER_H + NET_TOPO_PAD_TOP
    const height = NET_HEADER_H + NET_TOPO_PAD_TOP + raw.contentH + NET_TOPO_PAD_BOTTOM
    const offsetX = topoLeft + Math.max(0, (topoWidth - raw.contentW) / 2)
    const nodes: NetTopoNode[] = raw.keys.map((key) => {
      const d = raw.depth.get(key) ?? 0
      const end = parseEnd(key)
      const node = nodeMap.get(end.nodeKey)
      return {
        key,
        end,
        kind: node?.kind ?? 'other',
        degree: (raw.adj.get(key) ?? []).length,
        x: offsetX + d * (NET_NODE_W + NET_COL_GAP) + NET_NODE_W / 2,
        y: topoTop + (raw.pos.get(key) ?? NET_NODE_H / 2)
      }
    })
    const byKey = new Map(nodes.map((node) => [node.key, node]))
    const edges: NetTopoEdge[] = []
    for (const ref of raw.edgeRefs) {
      const a = byKey.get(ref.a)
      const b = byKey.get(ref.b)
      if (!a || !b) continue
      const geo = edgePath(a, b)
      const no = ref.wire.no || '—'
      edges.push({
        wire: ref.wire,
        fromKey: ref.a,
        toKey: ref.b,
        d: geo.d,
        labelX: geo.labelX,
        labelY: geo.labelY,
        labelW: Math.max(38, no.length * 5.8 + 14)
      })
    }
    rows.push({
      net: raw.net,
      wires: raw.wires,
      y: rowY,
      height,
      totalMm: raw.wires.reduce((sum, wire) => sum + (wire.lengthMm ?? 0), 0),
      nodes,
      edges
    })
    cursorY += height + NET_ROW_GAP
  }
  return {
    width: finalWidth,
    height: Math.max(420, cursorY - NET_ROW_GAP + NET_PAD_Y),
    rows
  }
}