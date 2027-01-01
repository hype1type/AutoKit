/**
 * 走向图的文字度量与标签避让（纯函数，无 DOM 依赖）。
 *
 * 布局本身只管节点落在哪；文字是后加上去的，如果还按固定偏移硬放，
 * 长名字、同侧多支、平板大字号都会互相压字。这里统一做三件事：
 * 1. 估算每段文字的包围盒（按字号与中英文宽度，和画布字体同一套尺度）；
 * 2. 给每条分支段标签挑一个不压节点、不压其他标签的位置，并尽量少跨别的线；
 * 3. 给并接点只读标记在锚点周围挑一个不压字的位置，多个并接点自动错开。
 */
import type { FlowEdge, FlowLayout } from './harnessTree'

export interface Point {
  x: number
  y: number
}

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

export const ROUTE_NODE_RADIUS = 12

export interface RouteFontMetrics {
  titleFont: number
  subFont: number
  edgeFont: number
  spliceFont: number
  titleY: number
  subY: number
}

/** 和 TreeCanvas 的 CSS 字号保持一致：平板触屏一档更大。 */
export function routeFontMetrics(touch: boolean): RouteFontMetrics {
  return touch
    ? { titleFont: 12, subFont: 10, edgeFont: 10, spliceFont: 10, titleY: 20, subY: 32 }
    : { titleFont: 10, subFont: 8.5, edgeFont: 8.5, spliceFont: 9, titleY: 18, subY: 29 }
}

/** 估算单行文字宽度：全角按一个字宽，等宽英数按 0.62，其余按 0.56。 */
export function estimateTextWidth(text: string, fontSize: number, mono = false): number {
  let width = 0
  for (const ch of String(text ?? '')) {
    const code = ch.charCodeAt(0)
    if (code > 0x2e80) width += fontSize * 1.02
    else if (ch === ' ') width += fontSize * 0.34
    else if (mono) width += /[0-9]/.test(ch) ? fontSize * 0.62 : fontSize * 0.6
    else if (/[A-Z0-9]/.test(ch)) width += fontSize * 0.64
    else width += fontSize * 0.55
  }
  return Math.max(1, Math.ceil(width * 10) / 10)
}

/** 节点下方两行字（含左右留白）需要占的宽度，供 layoutFlow 撑开同侧档位和主轴间距。 */
export function routeNodeLabelWidth(title: string, sub: string, metrics: RouteFontMetrics): number {
  const text = Math.max(
    estimateTextWidth(title, metrics.titleFont),
    estimateTextWidth(sub, metrics.subFont)
  )
  return Math.ceil(text + 10)
}

export function overlaps(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}

export function overlapArea(a: Rect, b: Rect): number {
  const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)
  const h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y)
  return w > 0 && h > 0 ? w * h : 0
}

function expandRect(r: Rect, by: number): Rect {
  return { x: r.x - by, y: r.y - by, w: r.w + by * 2, h: r.h + by * 2 }
}

/** 节点整体占位：标记圆 + 下方两行字，作为一个碰撞盒。 */
export function nodeFootprint(
  id: string,
  x: number,
  y: number,
  title: string,
  sub: string,
  metrics: RouteFontMetrics
): { id: string; box: Rect } {
  const labelW = routeNodeLabelWidth(title, sub, metrics)
  const w = Math.max(ROUTE_NODE_RADIUS * 2 + 8, labelW)
  const top = y - ROUTE_NODE_RADIUS - 3
  const bottom = y + metrics.subY + metrics.subFont * 0.45 + 4
  return { id, box: { x: x - w / 2, y: top, w, h: bottom - top } }
}

/** 和 TreeCanvas 的 edgePath 使用同一套折点规则。 */
export function routeEdgeBendY(from: Point, to: Point, dir: string): number | null {
  if (dir === '右') return null
  if (Math.abs(to.x - from.x) < 2 || Math.abs(to.y - from.y) < 2) return null
  const d = to.y - from.y
  return from.y + Math.max(18, Math.min(Math.abs(d) * 0.35, 44)) * Math.sign(d)
}

/** 分支段的折线顶点（只用于避让计算，和画出来的路径保持同形）。 */
export function routeEdgePolyline(
  from: Point,
  to: Point,
  dir: string,
  bend: number | null = routeEdgeBendY(from, to, dir)
): Point[] {
  const dx = to.x - from.x
  const dy = to.y - from.y
  if (dir === '右' && Math.abs(dx) > 2 && Math.abs(dy) > 2) {
    const step = dy > 0 ? 1 : -1
    return [
      { x: from.x + 7, y: from.y },
      { x: to.x, y: from.y },
      { x: to.x, y: to.y - 8 * step }
    ]
  }
  if (bend !== null) {
    const step = dy > 0 ? 1 : -1
    return [
      { x: from.x, y: from.y + 8 * step },
      { x: from.x, y: bend },
      { x: to.x, y: bend },
      { x: to.x, y: to.y - 8 * step }
    ]
  }
  if (Math.abs(dx) < 2) {
    const step = dy > 0 ? 1 : -1
    return [
      { x: from.x, y: from.y + 8 * step },
      { x: to.x, y: to.y - 8 * step }
    ]
  }
  const step = dx > 0 ? 1 : -1
  return [
    { x: from.x + 7 * step, y: from.y },
    { x: to.x - 7 * step, y: to.y }
  ]
}

/** 线段是否穿过矩形（Liang-Barsky 裁剪）。 */
export function segmentIntersectsRect(a: Point, b: Point, rect: Rect): boolean {
  let t0 = 0
  let t1 = 1
  const dx = b.x - a.x
  const dy = b.y - a.y
  const p = [-dx, dx, -dy, dy]
  const q = [a.x - rect.x, rect.x + rect.w - a.x, a.y - rect.y, rect.y + rect.h - a.y]
  for (let i = 0; i < 4; i += 1) {
    if (p[i] === 0) {
      if (q[i] < 0) return false
      continue
    }
    const t = q[i] / p[i]
    if (p[i] < 0) {
      if (t > t1) return false
      if (t > t0) t0 = t
    } else {
      if (t < t0) return false
      if (t < t1) t1 = t
    }
  }
  return t0 <= t1
}

export function polylineIntersectsRect(points: Point[], rect: Rect): boolean {
  for (let i = 0; i + 1 < points.length; i += 1) {
    if (segmentIntersectsRect(points[i], points[i + 1], rect)) return true
  }
  return false
}

interface EdgeLine {
  id: string
  points: Point[]
}

function edgeCandidates(
  edge: FlowEdge,
  from: Point,
  to: Point,
  width: number,
  height: number
): Point[] {
  const points = routeEdgePolyline(from, to, edge.dir)
  const gap = 7
  const segments: { a: Point; b: Point; len: number; index: number }[] = []
  for (let i = 0; i + 1 < points.length; i += 1) {
    const a = points[i]
    const b = points[i + 1]
    const len = Math.hypot(b.x - a.x, b.y - a.y)
    if (len > 1) segments.push({ a, b, len, index: i })
  }
  // 长段优先：标签优先贴着最长的那一段，折线拐角附近放不下再换段
  segments.sort((a, b) => b.len - a.len || a.index - b.index)
  const out: Point[] = []
  for (const { a, b } of segments) {
    const dx = b.x - a.x
    const dy = b.y - a.y
    const horizontal = Math.abs(dx) >= Math.abs(dy)
    for (const t of [0.5, 0.34, 0.66]) {
      const px = a.x + dx * t
      const py = a.y + dy * t
      if (horizontal) {
        out.push(
          { x: px, y: py - gap - height / 2 },
          { x: px, y: py + gap + height / 2 },
          { x: px, y: py - gap - height / 2 - height },
          { x: px, y: py + gap + height / 2 + height }
        )
      } else {
        out.push(
          { x: px + gap + width / 2, y: py },
          { x: px - gap - width / 2, y: py },
          { x: px + gap + width / 2 + width, y: py },
          { x: px - gap - width / 2 - width, y: py }
        )
      }
      // 斜段额外给垂直两侧的候选位置
      if (Math.abs(dx) > 2 && Math.abs(dy) > 2) {
        const len = Math.hypot(dx, dy)
        const nx = -dy / len
        const ny = dx / len
        const offset = Math.max(width, height) / 2 + gap
        out.push({ x: px + nx * offset, y: py + ny * offset })
        out.push({ x: px - nx * offset, y: py - ny * offset })
      }
    }
  }
  return out.length ? out : [{ x: (from.x + to.x) / 2, y: from.y - 14 }]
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
  nodeBoxes: Map<string, Rect>
  edges: Map<string, RouteEdgePlacement>
  splices: RouteSplicePlacement[]
}

function scoreBox(
  box: Rect,
  preference: number,
  obstacles: Rect[],
  hardPenalty: number,
  lineObstacles: Point[][],
  bounds: Rect
): number {
  let score = preference * 2
  for (const obstacle of obstacles) {
    const area = overlapArea(box, obstacle)
    if (area > 0) score += hardPenalty + area * 10
  }
  const expanded = expandRect(box, 2)
  for (const points of lineObstacles) {
    if (polylineIntersectsRect(points, expanded)) score += 260
  }
  if (box.x < bounds.x + 2) score += 3000 * (bounds.x + 2 - box.x)
  if (box.y < bounds.y + 2) score += 3000 * (bounds.y + 2 - box.y)
  const right = bounds.x + bounds.w - 2
  const bottom = bounds.y + bounds.h - 2
  if (box.x + box.w > right) score += 3000 * (box.x + box.w - right)
  if (box.y + box.h > bottom) score += 3000 * (box.y + box.h - bottom)
  return score
}

function spliceCandidateOffsets(): [number, number][] {
  const out: [number, number][] = [
    [18, -16],
    [-18, -16],
    [22, 0],
    [-22, 0],
    [0, -27],
    [0, 25],
    [32, -26],
    [-32, -26],
    [34, 0],
    [-34, 0],
    [18, 20],
    [-18, 20]
  ]
  for (const dy of [-38, -18, 4, 26, 44]) {
    for (const dx of [48, -48]) out.push([dx, dy])
  }
  return out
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
    let best: RouteSplicePlacement | null = null
    let bestScore = Infinity
    for (let idx = 0; idx < offsets.length; idx += 1) {
      const [dx, dy] = offsets[idx]
      const x = anchor.x + dx
      const y = anchor.y + dy
      const labelAnchor: 'start' | 'end' = dx < 0 ? 'end' : 'start'
      const box: Rect =
        labelAnchor === 'start'
          ? { x: x - 6, y: y - h / 2, w: 15 + textW, h }
          : { x: x - labelX - textW - 6, y: y - h / 2, w: labelX + textW + 12, h }
      const score = scoreBox(
        box,
        idx,
        [...occupied, ...placed.map((item) => item.box)],
        120000,
        lineObstacles,
        bounds
      )
      if (score < bestScore) {
        bestScore = score
        best = {
          id: splice.id,
          text,
          anchorX: anchor.x,
          anchorY: anchor.y,
          x,
          y,
          labelX: labelAnchor === 'start' ? x + labelX : x - labelX,
          labelY: y + labelY,
          labelAnchor,
          box
        }
      }
    }
    if (best) placed.push(best)
  }
  return placed
}

export function layoutRouteLabels(input: RouteLabelInput): RouteLabelResult {
  const { layout } = input
  const metrics = routeFontMetrics(input.touch)
  const points = new Map(layout.nodes.map((node) => [node.id, { x: node.x, y: node.y }]))
  const bounds: Rect = { x: 0, y: 0, w: Math.max(1, layout.width), h: Math.max(1, layout.height) }

  const nodeBoxes = new Map<string, Rect>()
  for (const node of layout.nodes) {
    const text = input.nodeText(node.id)
    nodeBoxes.set(node.id, nodeFootprint(node.id, node.x, node.y, text.title, text.sub, metrics).box)
  }
  const nodeObstacles = [...nodeBoxes.values()]

  const lineEdges: EdgeLine[] = layout.edges
    .map((edge) => {
      const from = points.get(edge.from)
      const to = points.get(edge.to)
      if (!from || !to) return null
      return { id: edge.id, points: routeEdgePolyline(from, to, edge.dir) }
    })
    .filter((item): item is EdgeLine => item !== null)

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
        height: Math.ceil(metrics.edgeFont * 1.35)
      }
    })
    .filter((item): item is NonNullable<typeof item> => item !== null)
    // 宽标签先放，优先挑到最合适的位置；渲染顺序仍按 layout.edges
    .sort((a, b) => b.width - a.width || a.index - b.index)

  const placements = new Map<string, RouteEdgePlacement>()
  const labelObstacles: Rect[] = []
  for (const item of ordered) {
    const candidates = edgeCandidates(item.edge, item.from, item.to, item.width, item.height)
    const otherLines = lineEdges
      .filter((line) => line.id !== item.edge.id)
      .map((line) => line.points)
    let bestBox: Rect | null = null
    let bestScore = Infinity
    for (let idx = 0; idx < candidates.length; idx += 1) {
      const candidate = candidates[idx]
      const box: Rect = {
        x: candidate.x - item.width / 2,
        y: candidate.y - item.height / 2,
        w: item.width,
        h: item.height
      }
      const score = scoreBox(
        box,
        idx,
        [...nodeObstacles, ...labelObstacles],
        160000,
        otherLines,
        bounds
      )
      if (score < bestScore) {
        bestScore = score
        bestBox = box
      }
    }
    const box = bestBox ?? {
      x: (item.from.x + item.to.x) / 2 - item.width / 2,
      y: (item.from.y + item.to.y) / 2 - item.height / 2,
      w: item.width,
      h: item.height
    }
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
          lineEdges.map((line) => line.points)
        )

  return { metrics, nodeBoxes, edges: placements, splices }
}
