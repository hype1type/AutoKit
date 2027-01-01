/**
 * 走向图几何规则（纯函数）：文字度量、正交折线、包围盒碰撞。
 *
 * 几何只在这里定义一次 —— 画布画线、标签避让、测试都读同一份折点，
 * 不允许视图层再自己拼一套折线，否则「看起来在改线、标签还按旧线避让」。
 */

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

/** 节点两行字块的高度：上下左右四种落位共用，布局按这个值给两侧留够空间。 */
export function routeNodeLabelHeight(metrics: RouteFontMetrics): number {
  return Math.ceil(metrics.titleFont * 1.15 + 2 + metrics.subFont * 1.15)
}

/** 节点两行字需要的宽度（含左右留白），供 layoutFlow 撑开同侧档位和主轴间距。 */
export function routeNodeLabelWidth(title: string, sub: string, metrics: RouteFontMetrics): number {
  const text = Math.max(
    estimateTextWidth(title, metrics.titleFont),
    estimateTextWidth(sub, metrics.subFont)
  )
  return Math.ceil(text + 10)
}

/** 实际绘制文字块的宽度（不含给布局用的额外留白）。 */
export function routeNodeTextWidth(title: string, sub: string, metrics: RouteFontMetrics): number {
  return Math.ceil(
    Math.max(12, estimateTextWidth(title, metrics.titleFont), estimateTextWidth(sub, metrics.subFont)) + 2
  )
}

export function overlaps(a: Rect, b: Rect): boolean {
  return a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}

export function overlapArea(a: Rect, b: Rect): number {
  const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)
  const h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y)
  return w > 0 && h > 0 ? w * h : 0
}

export function expandRect(r: Rect, by: number): Rect {
  return { x: r.x - by, y: r.y - by, w: r.w + by * 2, h: r.h + by * 2 }
}

/** 旧版节点整体占位（标记 + 下方两行字），保留给已有调用与布局回归对照。 */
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

/** 侧枝拐点：先留一小段竖颈再横折，拐点必须在两端短桩之间，不能折回节点。 */
export function routeEdgeBendY(from: Point, to: Point, dir: string): number | null {
  if (dir === '右') return null
  const absDx = Math.abs(to.x - from.x)
  const absDy = Math.abs(to.y - from.y)
  if (absDx < 1.5 || absDy < 1.5) return null
  const dy = to.y - from.y
  const step = dy > 0 ? 1 : -1
  const stub = Math.min(8, absDy / 2.5)
  // 拐点必须晚于首端短桩、早于末端短桩；中间不足 2px 就交给无横段的直折兜底。
  const free = absDy - stub * 2
  if (free <= 2) return null
  const desired = Math.max(18, Math.min(absDy * 0.35, 44))
  const neck = Math.min(Math.max(desired, stub + 1), absDy - stub - 1)
  return from.y + neck * step
}

/**
 * 分支段折线（严格正交，首尾是节点标记外的短桩）。
 *
 * - 对齐：两点在同一条横/竖线上时直接连；
 * - `右` 支：先横再竖；
 * - 其他错位分支：竖颈 → 横段 → 竖段，最多 2 个拐弯；
 * - 不再有「两端直接斜连」的兜底 —— 线束不会斜着长。
 */
export function routeEdgePolyline(
  from: Point,
  to: Point,
  dir: string,
  bend: number | null = routeEdgeBendY(from, to, dir)
): Point[] {
  const dx = to.x - from.x
  const dy = to.y - from.y
  if (Math.abs(dx) < 1.5) {
    const step = dy >= 0 ? 1 : -1
    const s = Math.min(8, Math.abs(dy) / 2.5)
    return [
      { x: from.x, y: from.y + s * step },
      { x: from.x, y: to.y - s * step }
    ]
  }
  if (Math.abs(dy) < 1.5) {
    const step = dx >= 0 ? 1 : -1
    const s = Math.min(7, Math.abs(dx) / 2.5)
    return [
      { x: from.x + s * step, y: from.y },
      { x: to.x - s * step, y: from.y }
    ]
  }
  const stepY = dy > 0 ? 1 : -1
  const s = Math.min(8, Math.abs(dy) / 2.5)
  if (dir === '右') {
    const stepX = dx > 0 ? 1 : -1
    const sx = Math.min(7, Math.abs(dx) / 2.5)
    return [
      { x: from.x + sx * stepX, y: from.y },
      { x: to.x, y: from.y },
      { x: to.x, y: to.y - s * stepY }
    ]
  }
  if (bend === null) {
    // 距离太短放不下横段时，改为水平错开一点再竖下，仍保持正交。
    const midY = from.y + (dy * 0.5)
    return [
      { x: from.x, y: from.y + s * stepY },
      { x: from.x, y: midY },
      { x: to.x, y: midY },
      { x: to.x, y: to.y - s * stepY }
    ]
  }
  return [
    { x: from.x, y: from.y + s * stepY },
    { x: from.x, y: bend },
    { x: to.x, y: bend },
    { x: to.x, y: to.y - s * stepY }
  ]
}

export interface FlowRouteNode {
  id: string
  x: number
  y: number
}

export interface FlowRouteEdge {
  id: string
  from: string
  to: string
  dir?: string
}

/** 同一父节点下的竖侧枝：按左右分扇面，从节点底/顶的不同位置各自出线。 */
function siblingStartOffset(index: number, count: number, side: -1 | 0 | 1): number {
  if (side === 0) return 0
  if (count <= 1) return side * 4
  // 左侧从 -8 排到 -2.5，右侧从 +2.5 排到 +8；越靠外的目标出口越靠外。
  const span = 5.5
  const distance = 2.5 + (index * span) / (count - 1)
  return side * distance
}

/**
 * 多支竖侧枝的横向跑道：目标越远，横段越靠近父节点（跑道越浅），
 * 这样近支的竖段落点不会被远支的横段横穿。
 */
function siblingLaneOffset(
  from: Point,
  to: Point,
  dir: string,
  laneIndex: number,
  laneCount: number
): number | null {
  if (laneCount <= 1) return routeEdgeBendY(from, to, dir)
  const absDy = Math.abs(to.y - from.y)
  const absDx = Math.abs(to.x - from.x)
  if (absDx < 1.5 || absDy < 1.5) return null
  const stub = Math.min(8, absDy / 2.5)
  const minOffset = stub + 2
  const maxOffset = absDy - stub - 2
  if (maxOffset < minOffset) return null
  const desired = Math.max(18, Math.min(absDy * 0.35, 44))
  const span = maxOffset - minOffset
  const spacing = Math.min(12, span / Math.max(1, laneCount - 1))
  const used = spacing * (laneCount - 1)
  const start = Math.max(minOffset, Math.min(Math.max(desired, minOffset), maxOffset - used))
  const offset = Math.min(maxOffset, start + laneIndex * spacing)
  return from.y + (to.y >= from.y ? 1 : -1) * offset
}

/**
 * 走向图所有边的折线（画布、标签避让、几何测试共用同一份）。
 *
 * 同父节点的多条竖侧枝如果都从圆心同一竖颈出发，再在同一条 bendY 上分左右，
 * 重合段会叠成一根线，看起来像只有一条。这里做两件事：
 * 1. 各支从节点圆周的不同扇点出线（左右分侧、同侧拉开发散；同 x 的多支也错开扇点）；
 * 2. 同父节点下的所有竖侧枝（不区分左右）按目标距离分配不同深度的横向跑道，
 *    即使两支都标了「下」、分居左右，也不会共用同一条横向跑道或竖向出线，
 *    横段也不会落在父节点所在的水平主轴上。
 * 其余情况仍复用 `routeEdgePolyline`，方向与拐弯上限不变。
 */
export function routeFlowPolylines(
  nodes: FlowRouteNode[],
  edges: FlowRouteEdge[]
): Map<string, Point[]> {
  const points = new Map(nodes.map((node) => [node.id, { x: node.x, y: node.y }]))
  const result = new Map<string, Point[]>()
  const groups = new Map<string, FlowRouteEdge[]>()
  for (const edge of edges) {
    const from = points.get(edge.from)
    const to = points.get(edge.to)
    if (!from || !to) continue
    const dy = to.y - from.y
    if (edge.dir === '右' || Math.abs(dy) < 1.5) continue
    const key = `${edge.from}|${dy >= 0 ? 'd' : 'u'}`
    const list = groups.get(key)
    if (list) list.push(edge)
    else groups.set(key, [edge])
  }

  const startOffset = new Map<string, number>()
  const laneIndex = new Map<string, number>()
  const laneCount = new Map<string, number>()
  for (const group of groups.values()) {
    const sides: { side: -1 | 0 | 1; list: FlowRouteEdge[] }[] = [
      { side: -1, list: [] },
      { side: 0, list: [] },
      { side: 1, list: [] }
    ]
    for (const edge of group) {
      const from = points.get(edge.from)!
      const to = points.get(edge.to)!
      const dx = to.x - from.x
      const side: -1 | 0 | 1 = Math.abs(dx) < 1.5 ? 0 : dx < 0 ? -1 : 1
      sides.find((item) => item.side === side)!.list.push(edge)
    }
    for (const { side, list } of sides) {
      // 出线扇点：同侧按目标 x 从左到右排，避免扇点交叉。
      const byX = [...list].sort((a, b) => {
        const ax = points.get(a.to)!.x
        const bx = points.get(b.to)!.x
        return ax - bx || a.id.localeCompare(b.id)
      })
      if (side === 0 && byX.length > 1) {
        // 两个目标恰好都在父节点正下方/正上方：也要错开一点扇点，不能叠成同一条竖线。
        byX.forEach((edge, index) => {
          startOffset.set(edge.id, -4 + (index * 8) / (byX.length - 1))
        })
      } else {
        byX.forEach((edge, index) => {
          startOffset.set(edge.id, siblingStartOffset(index, byX.length, side))
        })
      }
    }
    /*
     * 横向跑道按整个父节点的分支统一排（不只按同侧）：左右各一支且都标「下」时，
     * 若两侧都用默认 bendY，两条横段会落在同一水平线上，看起来像一条穿过父节点的直线，
     * 竖向出线也容易视觉粘连。统一排深浅后每一支都有自己的跑道。
     */
    const horizontal = group.filter((edge) => {
      const from = points.get(edge.from)!
      const to = points.get(edge.to)!
      return Math.abs(to.x - from.x) >= 1.5 || Math.abs(startOffset.get(edge.id) ?? 0) >= 1.5
    })
    const byDistance = [...horizontal].sort((a, b) => {
      const fromA = points.get(a.from)!
      const fromB = points.get(b.from)!
      const da = Math.abs(points.get(a.to)!.x - fromA.x)
      const db = Math.abs(points.get(b.to)!.x - fromB.x)
      return db - da || a.id.localeCompare(b.id)
    })
    byDistance.forEach((edge, index) => {
      laneIndex.set(edge.id, index)
      laneCount.set(edge.id, byDistance.length)
    })
  }

  for (const edge of edges) {
    const from = points.get(edge.from)
    const to = points.get(edge.to)
    if (!from || !to) continue
    const offset = startOffset.get(edge.id) ?? 0
    const origin = offset === 0 ? from : { x: from.x + offset, y: from.y }
    const bend = siblingLaneOffset(
      origin,
      to,
      edge.dir ?? '',
      laneIndex.get(edge.id) ?? 0,
      laneCount.get(edge.id) ?? 1
    )
    // 只有真正分叉的多支才需要强制指定 bend；单支仍走默认几何，保持原有回归行为。
    const pointsOfEdge =
      laneCount.has(edge.id) && laneIndex.has(edge.id)
        ? routeEdgePolyline(origin, to, edge.dir ?? '', bend)
        : routeEdgePolyline(origin, to, edge.dir ?? '', undefined)
    result.set(edge.id, pointsOfEdge)
  }
  return result
}

export function polylinePath(points: Point[]): string {
  if (points.length === 0) return ''
  return points
    .map((p, i) => `${i === 0 ? 'M' : 'L'} ${p.x} ${p.y}`)
    .join(' ')
}

export function polylineBendCount(points: Point[]): number {
  let bends = 0
  let previous = ''
  for (let i = 0; i + 1 < points.length; i += 1) {
    const a = points[i]
    const b = points[i + 1]
    const dx = Math.abs(b.x - a.x)
    const dy = Math.abs(b.y - a.y)
    if (dx < 0.5 && dy < 0.5) continue
    const axis = dx < 0.5 ? 'v' : dy < 0.5 ? 'h' : 'd'
    if (previous !== '' && previous !== axis) bends += 1
    previous = axis
  }
  return bends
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
