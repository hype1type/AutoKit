/**
 * 走向图文字落位（纯函数）：节点两行字、分支段标签、并接点只读标记。
 *
 * 落位顺序是固定的：先节点文字（它决定边标签要让开哪些块），再段标签，最后并接点。
 * 所有文字框都必须同时满足：不压别的文字/节点、不与任何走线相交、不出画布边界。
 * 候选位置按偏好顺序尝试，第一个完全不冲突的就采用；全部冲突才退到罚分最小的一个。
 */
import type { FlowEdge, FlowLayout } from './harnessTree'
import {
  ROUTE_NODE_RADIUS,
  estimateTextWidth,
  routeEdgePolyline,
  routeFlowPolylines,
  routeFontMetrics,
  routeNodeTextWidth,
  type Point,
  type Rect,
  type RouteFontMetrics
} from './routeGeometry'
import {
  chooseCandidate,
  edgeCandidates,
  nodeLabelCandidates,
  spliceCandidateOffsets,
  type NodeSide,
  type PlaceContext
} from './routeCandidates'

export interface RouteNodeLabelPlacement {
  id: string
  side: 'below' | 'above' | 'right' | 'left' | 'br' | 'bl' | 'tr' | 'tl'
  titleX: number
  titleY: number
  subX: number
  subY: number
  anchor: 'start' | 'middle' | 'end'
  box: Rect
}

export interface RouteEdgePlacement {
  id: string
  text: string
  x: number
  y: number
  box: Rect
}

export interface RouteSpliceInput {
  id: string
  name: string
  /** 压接点所在走向节点 id；空 = 定位不到，不画。 */
  anchor: string
}

export interface RouteSplicePlacement {
  id: string
  text: string
  anchorX: number
  anchorY: number
  x: number
  y: number
  labelX: number
  labelY: number
  labelAnchor: 'start' | 'end'
  box: Rect
}

export interface RouteLabelInput {
  layout: FlowLayout
  nodeText: (id: string) => { title: string; sub: string }
  edgeText: (edge: FlowEdge) => string
  touch: boolean
  splices?: RouteSpliceInput[]
}

export interface RouteLabelResult {
  metrics: RouteFontMetrics
  /** 每个节点「标记 + 实际落位的两行字」合成后的占位盒。 */
  nodeBoxes: Map<string, Rect>
  nodeLabels: Map<string, RouteNodeLabelPlacement>
  edges: Map<string, RouteEdgePlacement>
  splices: RouteSplicePlacement[]
}

interface EdgeLine {
  id: string
  points: Point[]
}

function markerRect(node: Point): Rect {
  return {
    x: node.x - ROUTE_NODE_RADIUS,
    y: node.y - ROUTE_NODE_RADIUS,
    w: ROUTE_NODE_RADIUS * 2,
    h: ROUTE_NODE_RADIUS * 2
  }
}

function unionRect(a: Rect, b: Rect): Rect {
  const x = Math.min(a.x, b.x)
  const y = Math.min(a.y, b.y)
  const right = Math.max(a.x + a.w, b.x + b.w)
  const bottom = Math.max(a.y + a.h, b.y + b.h)
  return { x, y, w: right - x, h: bottom - y }
}

/** 从节点中心指向走线短桩，判断这条边占了节点的哪一侧。 */
function sideFromEdge(points: Point[] | undefined, from: Point, to: Point): { from: NodeSide; to: NodeSide } | null {
  if (!points || points.length === 0) return null
  const sideOf = (dx: number, dy: number): NodeSide =>
    Math.abs(dx) > Math.abs(dy)
      ? dx >= 0
        ? 'right'
        : 'left'
      : dy >= 0
        ? 'down'
        : 'up'
  const first = points[0]
  const last = points[points.length - 1]
  return {
    from: sideOf(first.x - from.x, first.y - from.y),
    to: sideOf(last.x - to.x, last.y - to.y)
  }
}

function placeNodeLabels(
  layout: FlowLayout,
  input: RouteLabelInput,
  metrics: RouteFontMetrics,
  lines: EdgeLine[],
  polylines: Map<string, Point[]>,
  contextBase: { bounds: Rect; markers: Rect[] }
): { labels: Map<string, RouteNodeLabelPlacement>; boxes: Map<string, Rect> } {
  const points = new Map(layout.nodes.map((node) => [node.id, { x: node.x, y: node.y }]))
  const occupiedSides = new Map<string, Set<NodeSide>>()
  for (const node of layout.nodes) occupiedSides.set(node.id, new Set())
  for (const edge of layout.edges) {
    const from = points.get(edge.from)
    const to = points.get(edge.to)
    if (!from || !to) continue
    const sides = sideFromEdge(polylines.get(edge.id), from, to)
    if (!sides) continue
    occupiedSides.get(edge.from)?.add(sides.from)
    occupiedSides.get(edge.to)?.add(sides.to)
  }
  const labels = new Map<string, RouteNodeLabelPlacement>()
  const boxes = new Map<string, Rect>()
  const placed: Rect[] = []
  const order = [...layout.nodes].sort((a, b) => {
    const ta = input.nodeText(a.id)
    const tb = input.nodeText(b.id)
    return (
      routeNodeTextWidth(tb.title, tb.sub, metrics) -
        routeNodeTextWidth(ta.title, ta.sub, metrics) || a.id.localeCompare(b.id)
    )
  })
  for (const node of order) {
    const text = input.nodeText(node.id)
    const candidates = nodeLabelCandidates(
      node,
      text.title,
      text.sub,
      metrics,
      occupiedSides.get(node.id) ?? new Set()
    )
    const ctx: PlaceContext = {
      obstacles: [...contextBase.markers, ...placed],
      lines: lines.map((line) => line.points),
      bounds: contextBase.bounds
    }
    const pick = chooseCandidate(
      candidates.map((item) => item.box),
      ctx
    )
    const chosen = candidates.find((item) => item.box === pick.box) ?? candidates[0]
    const box = chosen.box
    const anchor = chosen.anchor
    const x = anchor === 'start' ? box.x + 1 : anchor === 'end' ? box.x + box.w - 1 : box.x + box.w / 2
    const titleY = box.y + metrics.titleFont * 0.95
    const subY = box.y + metrics.titleFont * 1.15 + 2 + metrics.subFont * 0.95
    labels.set(node.id, {
      id: node.id,
      side: chosen.side,
      titleX: x,
      titleY,
      subX: x,
      subY,
      anchor,
      box
    })
    boxes.set(node.id, unionRect(markerRect(node), box))
    placed.push(box)
  }
  return { labels, boxes }
}

function placeSplices(
  splices: RouteSpliceInput[],
  anchorPoints: Map<string, Point>,
  occupied: Rect[],
  metrics: RouteFontMetrics,
  bounds: Rect,
  lineObstacles: Point[][]
): RouteSplicePlacement[] {
  const placed: RouteSplicePlacement[] = []
  const offsets = spliceCandidateOffsets()
  const sorted = [...splices].sort((a, b) => a.id.localeCompare(b.id))
  for (const splice of sorted) {
    const anchor = anchorPoints.get(splice.anchor)
    if (!anchor) continue
    const name = splice.name.trim() || splice.id
    const text = `并 ${name}`
    const textW = estimateTextWidth(text, metrics.spliceFont)
    const labelX = 9
    const labelY = metrics.spliceFont * 0.35
    const h = Math.max(15, metrics.spliceFont * 1.35)
    const candidates: { offset: [number, number]; box: Rect }[] = []
    for (const offset of offsets) {
      const [dx, dy] = offset
      const x = anchor.x + dx
      const y = anchor.y + dy
      const labelAnchor: 'start' | 'end' = dx < 0 ? 'end' : 'start'
      const box: Rect =
        labelAnchor === 'start'
          ? { x: x - 6, y: y - h / 2, w: 15 + textW, h }
          : { x: x - labelX - textW - 6, y: y - h / 2, w: labelX + textW + 12, h }
      candidates.push({ offset, box })
    }
    const ctx: PlaceContext = {
      obstacles: [...occupied, ...placed.map((item) => item.box)],
      lines: lineObstacles,
      bounds
    }
    const pick = chooseCandidate(
      candidates.map((item) => item.box),
      ctx
    )
    const chosen = candidates.find((item) => item.box === pick.box) ?? candidates[0]
    const [dx, dy] = chosen.offset
    const x = anchor.x + dx
    const y = anchor.y + dy
    const labelAnchor: 'start' | 'end' = dx < 0 ? 'end' : 'start'
    placed.push({
      id: splice.id,
      text,
      anchorX: anchor.x,
      anchorY: anchor.y,
      x,
      y,
      labelX: labelAnchor === 'start' ? x + labelX : x - labelX,
      labelY: y + labelY,
      labelAnchor,
      box: chosen.box
    })
  }
  return placed
}

export function layoutRouteLabels(input: RouteLabelInput): RouteLabelResult {
  const { layout } = input
  const metrics = routeFontMetrics(input.touch)
  const points = new Map(layout.nodes.map((node) => [node.id, { x: node.x, y: node.y }]))
  const bounds: Rect = { x: 0, y: 0, w: Math.max(1, layout.width), h: Math.max(1, layout.height) }
  const markers = layout.nodes.map(markerRect)

  const polylines = routeFlowPolylines(layout.nodes, layout.edges)
  const lineEdges: EdgeLine[] = layout.edges
    .map((edge) => {
      const pointsOfEdge = polylines.get(edge.id)
      if (!pointsOfEdge) return null
      return { id: edge.id, points: pointsOfEdge }
    })
    .filter((item): item is EdgeLine => item !== null)

  const nodeResult = placeNodeLabels(layout, input, metrics, lineEdges, polylines, { bounds, markers })
  const nodeBoxes = nodeResult.boxes
  const nodeObstacles = [...nodeBoxes.values(), ...markers]

  const ordered = layout.edges
    .map((edge, index) => {
      const from = points.get(edge.from)
      const to = points.get(edge.to)
      if (!from || !to) return null
      const text = input.edgeText(edge)
      return {
        edge,
        from,
        to,
        text,
        index,
        width: Math.ceil(estimateTextWidth(text, metrics.edgeFont, true) + 6),
        height: Math.ceil(metrics.edgeFont * 1.35) + 2,
        points: polylines.get(edge.id) ?? routeEdgePolyline(from, to, edge.dir)
      }
    })
    .filter((item): item is NonNullable<typeof item> => item !== null)
    // 宽标签先放，优先挑到最合适的位置；渲染顺序仍按 layout.edges
    .sort((a, b) => b.width - a.width || a.index - b.index)

  const placements = new Map<string, RouteEdgePlacement>()
  const labelObstacles: Rect[] = []
  const allLines = lineEdges.map((line) => line.points)
  for (const item of ordered) {
    const candidates = edgeCandidates(item.points, item.width, item.height)
    const ctx: PlaceContext = {
      obstacles: [...nodeObstacles, ...labelObstacles],
      lines: allLines,
      bounds
    }
    const pick = chooseCandidate(candidates, ctx)
    const box = pick.box
    const cx = box.x + box.w / 2
    const cy = box.y + box.h / 2
    placements.set(item.edge.id, {
      id: item.edge.id,
      text: item.text,
      x: cx,
      y: cy + metrics.edgeFont * 0.35,
      box
    })
    labelObstacles.push(box)
  }

  const spliceInputs = input.splices ?? []
  const splices =
    spliceInputs.length === 0
      ? []
      : placeSplices(
          spliceInputs,
          points,
          [...nodeObstacles, ...labelObstacles],
          metrics,
          bounds,
          allLines
        )

  return { metrics, nodeBoxes, nodeLabels: nodeResult.labels, edges: placements, splices }
}
