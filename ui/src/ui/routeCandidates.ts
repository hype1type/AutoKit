/**
 * 走向图文字候选位与冲突罚分（纯函数）。
 *
 * 候选位置按偏好顺序排好，调用方拿第一个完全无冲突的；全部冲突才用罚分最小的兜底。
 */
import {
  ROUTE_NODE_RADIUS,
  expandRect,
  overlapArea,
  polylineIntersectsRect,
  routeNodeLabelHeight,
  routeNodeTextWidth,
  type Point,
  type Rect,
  type RouteFontMetrics
} from './routeGeometry'

export interface PlaceContext {
  obstacles: Rect[]
  lines: Point[][]
  bounds: Rect
}

export type NodeSide = 'up' | 'down' | 'left' | 'right'
export type NodeLabelSide = 'below' | 'above' | 'right' | 'left' | 'br' | 'bl' | 'tr' | 'tl'

const OBSTACLE_PENALTY = 1_000_000
const LINE_PENALTY = 800_000
const BOUND_PENALTY = 400_000

function boundsOverflow(box: Rect, bounds: Rect): number {
  let out = 0
  if (box.x < bounds.x + 1) out += bounds.x + 1 - box.x
  if (box.y < bounds.y + 1) out += bounds.y + 1 - box.y
  const right = bounds.x + bounds.w - 1
  const bottom = bounds.y + bounds.h - 1
  if (box.x + box.w > right) out += box.x + box.w - right
  if (box.y + box.h > bottom) out += box.y + box.h - bottom
  return out
}

function conflictScore(box: Rect, preference: number, ctx: PlaceContext): number {
  let score = preference * 3
  const padded = expandRect(box, 1)
  for (const obstacle of ctx.obstacles) {
    const area = overlapArea(padded, obstacle)
    if (area > 0) score += OBSTACLE_PENALTY + area * 10
  }
  for (const points of ctx.lines) {
    if (polylineIntersectsRect(points, padded)) score += LINE_PENALTY
  }
  score += BOUND_PENALTY * boundsOverflow(box, ctx.bounds)
  return score
}

export function chooseCandidate(
  candidates: Rect[],
  ctx: PlaceContext
): { box: Rect; clean: boolean; score: number } {
  let best = candidates[0]
  let bestScore = Number.POSITIVE_INFINITY
  for (let i = 0; i < candidates.length; i += 1) {
    const score = conflictScore(candidates[i], i, ctx)
    if (score <= i * 3) return { box: candidates[i], clean: true, score }
    if (score < bestScore) {
      bestScore = score
      best = candidates[i]
    }
  }
  return { box: best, clean: false, score: bestScore }
}

export function nodeLabelCandidates(
  node: Point,
  title: string,
  sub: string,
  metrics: RouteFontMetrics,
  occupied: Set<NodeSide>
): { side: NodeLabelSide; box: Rect; anchor: 'start' | 'middle' | 'end' }[] {
  const w = routeNodeTextWidth(title, sub, metrics)
  const h = routeNodeLabelHeight(metrics)
  const r = ROUTE_NODE_RADIUS
  const gap = 4
  const sideGap = 6
  const out: { side: NodeLabelSide; box: Rect; anchor: 'start' | 'middle' | 'end' }[] = []
  const below = {
    side: 'below' as const,
    box: { x: node.x - w / 2, y: node.y + r + gap, w, h },
    anchor: 'middle' as const
  }
  const above = {
    side: 'above' as const,
    box: { x: node.x - w / 2, y: node.y - r - gap - h, w, h },
    anchor: 'middle' as const
  }
  const right = {
    side: 'right' as const,
    box: { x: node.x + r + sideGap, y: node.y - h / 2, w, h },
    anchor: 'start' as const
  }
  const left = {
    side: 'left' as const,
    box: { x: node.x - r - sideGap - w, y: node.y - h / 2, w, h },
    anchor: 'end' as const
  }
  // 节点下方若有走线，优先把文字移到上方；右侧有主干则优先放左侧。
  if (occupied.has('down') && !occupied.has('up')) out.push(above, below)
  else out.push(below, above)
  if (occupied.has('right') && !occupied.has('left')) out.push(left, right)
  else out.push(right, left)
  // 上下左右都被占时，四角仍然能避开正交线（线只走水平/竖直）。
  out.push(
    { side: 'br', box: { x: node.x + r + 2, y: node.y + r + 2, w, h }, anchor: 'start' },
    { side: 'bl', box: { x: node.x - r - 2 - w, y: node.y + r + 2, w, h }, anchor: 'end' },
    { side: 'tr', box: { x: node.x + r + 2, y: node.y - r - 2 - h, w, h }, anchor: 'start' },
    { side: 'tl', box: { x: node.x - r - 2 - w, y: node.y - r - 2 - h, w, h }, anchor: 'end' }
  )
  return out
}

export function edgeCandidates(points: Point[], width: number, height: number): Rect[] {
  const gap = 6
  const segments: { a: Point; b: Point; len: number; index: number }[] = []
  for (let i = 0; i + 1 < points.length; i += 1) {
    const a = points[i]
    const b = points[i + 1]
    const len = Math.hypot(b.x - a.x, b.y - a.y)
    if (len > 4) segments.push({ a, b, len, index: i })
  }
  segments.sort((a, b) => b.len - a.len || a.index - b.index)
  const out: Rect[] = []
  const stations = [0.5, 0.34, 0.66, 0.2, 0.8]
  for (const { a, b } of segments) {
    const dx = b.x - a.x
    const dy = b.y - a.y
    const horizontal = Math.abs(dx) >= Math.abs(dy)
    for (const t of stations) {
      const px = a.x + dx * t
      const py = a.y + dy * t
      for (const side of [-1, 1]) {
        for (let lane = 0; lane < 3; lane += 1) {
          if (horizontal) {
            const cy = py + side * (gap + height / 2 + lane * (height + 3))
            out.push({ x: px - width / 2, y: cy - height / 2, w: width, h: height })
          } else {
            const cx = px + side * (gap + width / 2 + lane * (width + 4))
            out.push({ x: cx - width / 2, y: py - height / 2, w: width, h: height })
          }
        }
      }
    }
  }
  if (out.length === 0) {
    const mid = points[Math.floor(points.length / 2)] ?? { x: 0, y: 0 }
    out.push({ x: mid.x - width / 2, y: mid.y - height - gap, w: width, h: height })
  }
  return out
}

export function spliceCandidateOffsets(): [number, number][] {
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
  for (const dy of [-56, -34, -12, 10, 32, 54]) {
    for (const dx of [64, -64]) out.push([dx, dy])
  }
  return out
}
