/**
 * 整束原理图的几何：自动布局（转出）与正交走线。
 *
 * 纯函数：输入模型 + 坐标表，输出画布几何（路径、标签点、图幅边界、泳道带 / 模块分区）。
 * 版面位置由调用方持久化；自动布局只在「没有保存过」或「新增元件」时补位。
 */

import type { BoardEnd, BoardModel, BoardNode, BoardView } from './schematicBoard'
import { BOARD_HEADER_H, BOARD_ROW_H } from './schematicBoardKeys'
import { BLOCK_ZONE_W, BLOCK_ZONE_X } from './schematicBoardAuto'

export { autoBoardLayout, mergeBoardLayout } from './schematicBoardAuto'

export interface BoardPoint {
  x: number
  y: number
}
export type BoardPositions = Record<string, BoardPoint>

export interface BoardZone {
  key: string
  no: string
  label: string
  sub: string
  x: number
  y: number
  width: number
  height: number
}

export interface BoardGeometry {
  bounds: { width: number; height: number }
  wires: RenderedBoardEdge[]
  lanes: { key: string; label: string; y: number; height: number }[]
  blocks: BoardZone[]
  positions: BoardPositions
}

export interface RenderedBoardEdge {
  key: string
  kind: 'wire' | 'supply' | 'ground'
  wireId: string
  fromKey: string
  toKey: string
  pinFrom: string
  pinTo: string
  points: BoardPoint[]
  d: string
  labelPoint: BoardPoint
  no: string
  label: string
  color: string
}

function anchorFor(
  node: BoardNode,
  pos: BoardPoint,
  pin: string | undefined,
  towardX: number
): { point: BoardPoint; axis: 'h' | 'v' } {
  if (node.kind === 'connector') {
    const idx = Math.max(0, node.rows.findIndex((row) => row.pin === pin))
    const y = pos.y + BOARD_HEADER_H + idx * BOARD_ROW_H + BOARD_ROW_H / 2
    const left = towardX < pos.x + node.width / 2
    return { point: { x: left ? pos.x : pos.x + node.width, y }, axis: 'h' }
  }
  if (node.kind === 'splice') {
    return { point: { x: pos.x + node.width / 2, y: pos.y + node.height / 2 }, axis: 'h' }
  }
  if (node.kind === 'fuse') {
    const left = towardX < pos.x + node.width / 2
    return { point: { x: left ? pos.x : pos.x + node.width, y: pos.y + node.height / 2 }, axis: 'h' }
  }
  return { point: { x: pos.x + node.width / 2, y: pos.y }, axis: 'v' }
}

function routePoints(a: BoardPoint, aAxis: 'h' | 'v', b: BoardPoint, bAxis: 'h' | 'v'): BoardPoint[] {
  const dirx = b.x >= a.x ? 1 : -1
  const diry = b.y >= a.y ? 1 : -1
  if (aAxis === 'h' && bAxis === 'h') {
    const midX = Math.abs(b.x - a.x) < 30 ? a.x + dirx * 26 : (a.x + b.x) / 2
    return [a, { x: midX, y: a.y }, { x: midX, y: b.y }, b]
  }
  if (aAxis === 'h' && bAxis === 'v') {
    return [a, { x: b.x, y: a.y }, b]
  }
  if (aAxis === 'v' && bAxis === 'h') {
    return [a, { x: a.x, y: b.y }, b]
  }
  const midY = Math.abs(b.y - a.y) < 26 ? a.y + diry * 22 : (a.y + b.y) / 2
  return [a, { x: a.x, y: midY }, { x: b.x, y: midY }, b]
}

function dedupe(points: BoardPoint[]): BoardPoint[] {
  return points.filter(
    (pt, i) =>
      i === 0 || Math.abs(pt.x - points[i - 1].x) > 0.5 || Math.abs(pt.y - points[i - 1].y) > 0.5
  )
}

function pointOnPolyline(points: BoardPoint[], ratio: number): BoardPoint {
  const segs: number[] = []
  let total = 0
  for (let i = 1; i < points.length; i++) {
    const len = Math.abs(points[i].x - points[i - 1].x) + Math.abs(points[i].y - points[i - 1].y)
    segs.push(len)
    total += len
  }
  if (total === 0) return points[0]
  let need = total * ratio
  for (let i = 0; i < segs.length; i++) {
    if (need <= segs[i] || i === segs.length - 1) {
      const t = segs[i] === 0 ? 0 : Math.min(1, need / segs[i])
      return {
        x: points[i].x + (points[i + 1].x - points[i].x) * t,
        y: points[i].y + (points[i + 1].y - points[i].y) * t
      }
    }
    need -= segs[i]
  }
  return points[points.length - 1]
}

function edgeGeometry(
  from: BoardEnd,
  to: BoardEnd,
  positions: BoardPositions,
  byKey: Map<string, BoardNode>
): { points: BoardPoint[]; d: string; labelPoint: BoardPoint } | null {
  const aNode = byKey.get(from.nodeKey)
  const bNode = byKey.get(to.nodeKey)
  const aPos = positions[from.nodeKey]
  const bPos = positions[to.nodeKey]
  if (!aNode || !bNode || !aPos || !bPos) return null
  const aToward = bPos.x + bNode.width / 2
  const bToward = aPos.x + aNode.width / 2
  const a = anchorFor(aNode, aPos, from.pin, aToward)
  const b = anchorFor(bNode, bPos, to.pin, bToward)
  const points = dedupe(routePoints(a.point, a.axis, b.point, b.axis))
  const d = points.map((pt, i) => `${i === 0 ? 'M' : 'L'} ${pt.x.toFixed(1)} ${pt.y.toFixed(1)}`).join(' ')
  return { points, d, labelPoint: pointOnPolyline(points, 0.5) }
}

function blockZones(model: BoardModel, width: number, height: number): BoardZone[] {
  const codes = (kind: string) =>
    model.nodes
      .filter((node) => node.kind === kind)
      .map((node) => node.code)
      .sort()
  const power = [...codes('fuse'), ...codes('ground')]
  const connectors = codes('connector')
  const splices = codes('splice')
  const linked = new Set<string>()
  for (const item of model.links) {
    for (const end of [item.from, item.to]) {
      if (end.nodeKey.startsWith('conn:')) linked.add(end.nodeKey)
    }
  }
  const mainCount = linked.size > 0 ? linked.size : connectors.length > 0 ? 1 : 0
  const loadCount = Math.max(0, connectors.length - mainCount)
  return [
    {
      key: 'power',
      no: '01',
      label: '电源与保护',
      sub: power.slice(0, 3).join(' · ') || '无保护器件',
      x: BLOCK_ZONE_X.power,
      y: 40,
      width: BLOCK_ZONE_W.power,
      height: height - 64
    },
    {
      key: 'main',
      no: '02',
      label: '主接插件',
      sub: `${mainCount} 个主插件 · ${connectors.length} 个接插件`,
      x: BLOCK_ZONE_X.main,
      y: 40,
      width: BLOCK_ZONE_W.main,
      height: height - 64
    },
    {
      key: 'splice',
      no: '03',
      label: '并接分配',
      sub: splices.slice(0, 4).join(' · ') || '无并接点',
      x: BLOCK_ZONE_X.splice,
      y: 40,
      width: BLOCK_ZONE_W.splice,
      height: height - 64
    },
    {
      key: 'load',
      no: '04',
      label: '负载接插件',
      sub: `${loadCount} 个负载插件 · 按孔位核对`,
      x: BLOCK_ZONE_X.load,
      y: 40,
      width: Math.max(300, width - BLOCK_ZONE_X.load - 24),
      height: height - 64
    }
  ]
}

export function buildBoardGeometry(
  model: BoardModel,
  positions: BoardPositions,
  view: BoardView
): BoardGeometry {
  const byKey = new Map(model.nodes.map((node) => [node.key, node]))
  const edges: RenderedBoardEdge[] = []
  for (const wire of model.wires) {
    const geo = edgeGeometry(wire.from, wire.to, positions, byKey)
    if (!geo) continue
    edges.push({
      key: `wire:${wire.id}`,
      kind: 'wire',
      wireId: wire.id,
      fromKey: wire.from.nodeKey,
      toKey: wire.to.nodeKey,
      pinFrom: wire.from.pin ?? '',
      pinTo: wire.to.pin ?? '',
      ...geo,
      no: wire.no,
      label: wire.no,
      color: ''
    })
  }
  for (const item of model.links) {
    const geo = edgeGeometry(item.from, item.to, positions, byKey)
    if (!geo) continue
    edges.push({
      key: `link:${item.id}`,
      kind: item.kind,
      wireId: '',
      fromKey: item.from.nodeKey,
      toKey: item.to.nodeKey,
      pinFrom: item.from.pin ?? '',
      pinTo: item.to.pin ?? '',
      ...geo,
      no: '',
      label: item.label,
      color: ''
    })
  }
  let maxX = 0
  let maxY = 0
  for (const node of model.nodes) {
    const pos = positions[node.key]
    if (!pos) continue
    maxX = Math.max(maxX, pos.x + node.width)
    maxY = Math.max(maxY, pos.y + node.height)
  }
  for (const edge of edges) {
    for (const pt of edge.points) {
      maxX = Math.max(maxX, pt.x)
      maxY = Math.max(maxY, pt.y)
    }
  }
  if (view === 'sheet') {
    return {
      bounds: { width: Math.max(1680, maxX + 440), height: Math.max(1150, maxY + 200) },
      wires: edges,
      lanes: [],
      blocks: [],
      positions
    }
  }
  if (view === 'blocks') {
    const width = Math.max(1280, maxX + 60)
    const height = Math.max(860, maxY + 90)
    return {
      bounds: { width, height },
      wires: edges,
      lanes: [],
      blocks: blockZones(model, width, height),
      positions
    }
  }
  const lanes: BoardGeometry['lanes'] = []
  const middle = model.nodes.filter((node) => node.kind === 'connector' || node.kind === 'splice')
  const middleBottom = Math.max(320, ...middle.map((node) => (positions[node.key]?.y ?? 0) + node.height))
  lanes.push(
    { key: 'power', label: '01 电源 · 保护', y: 48, height: 128 },
    { key: 'net', label: '02 接插件 · 并接分配', y: 176, height: middleBottom - 150 },
    { key: 'ground', label: '03 搭铁', y: middleBottom + 56, height: Math.max(150, maxY - middleBottom - 40) }
  )
  return {
    bounds: { width: Math.max(1280, maxX + 90), height: Math.max(640, maxY + 110) },
    wires: edges,
    lanes,
    blocks: [],
    positions
  }
}

export function isConnectorKey(key: string): boolean {
  return key.startsWith('conn:')
}
export function connectorIdOf(key: string): string {
  return key.startsWith('conn:') ? key.slice(5) : ''
}