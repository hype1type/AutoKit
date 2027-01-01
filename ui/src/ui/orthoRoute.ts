/**
 * 正交可见性网格 A*：在轴对齐矩形障碍之间找一条横平竖直的折线。
 * 栅格坐标只取「起点 / 终点 + 障碍外扩后的边界」，不是按像素铺满，
 * 所以规模小、结果也不会有网格锯齿。
 */

export interface OrthoPoint {
  x: number
  y: number
}

export interface OrthoBox {
  x1: number
  y1: number
  x2: number
  y2: number
}

export interface OrthoRouteOptions {
  /** 障碍外扩安全距离（默认 10）。 */
  clearance?: number
  /** 每次拐弯的附加代价，用来少绕弯、少走 Z 字。 */
  bendPenalty?: number
  /** 起点离开锚点后的初始方向，避免第一步就按拐弯计费。 */
  startAxis?: 'h' | 'v'
  /**
   * 最多允许几个拐弯（不传 = 不限制，兼容旧调用）。线束图默认给 4：
   * 标准走线直连 / 1~2 拐，局部绕障碍最多再加 2 拐，不允许蛇形迷宫。
   */
  maxBends?: number
}

export interface OrthoEscape {
  axis: 'h' | 'v'
  /** 从节点内部朝外的方向：水平 ±1，垂直 ±1。 */
  dir: 1 | -1
}

interface HeapItem {
  state: number
  f: number
  h: number
}

class MinHeap {
  private items: HeapItem[] = []

  get size(): number {
    return this.items.length
  }

  push(item: HeapItem): void {
    const items = this.items
    items.push(item)
    let i = items.length - 1
    while (i > 0) {
      const parent = (i - 1) >> 1
      if (this.less(items[i], items[parent])) {
        ;[items[i], items[parent]] = [items[parent], items[i]]
        i = parent
      } else {
        break
      }
    }
  }

  pop(): HeapItem | undefined {
    const items = this.items
    if (items.length === 0) return undefined
    const top = items[0]
    const last = items.pop()!
    if (items.length > 0) {
      items[0] = last
      let i = 0
      for (;;) {
        const left = i * 2 + 1
        const right = left + 1
        let smallest = i
        if (left < items.length && this.less(items[left], items[smallest])) smallest = left
        if (right < items.length && this.less(items[right], items[smallest])) smallest = right
        if (smallest === i) break
        ;[items[i], items[smallest]] = [items[smallest], items[i]]
        i = smallest
      }
    }
    return top
  }

  private less(a: HeapItem, b: HeapItem): boolean {
    if (Math.abs(a.f - b.f) > 1e-6) return a.f < b.f
    return a.h < b.h
  }
}

const EPS = 1e-6

function uniqueSorted(values: number[]): number[] {
  return [...new Set(values.map((v) => Math.round(v * 1000) / 1000))].sort((a, b) => a - b)
}

function insideBox(x: number, y: number, b: OrthoBox): boolean {
  return x > b.x1 + EPS && x < b.x2 - EPS && y > b.y1 + EPS && y < b.y2 - EPS
}

/** 因为网格坐标已经包含所有障碍边界，两个相邻坐标之间的线段只需查中点是否在盒内。 */
function segmentBlocked(
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  boxes: OrthoBox[]
): boolean {
  const mx = (x1 + x2) / 2
  const my = (y1 + y2) / 2
  for (const b of boxes) {
    if (insideBox(mx, my, b)) return true
  }
  return false
}

function simplifyPath(points: OrthoPoint[]): OrthoPoint[] {
  const out: OrthoPoint[] = []
  for (const pt of points) {
    while (out.length >= 2) {
      const a = out[out.length - 2]
      const b = out[out.length - 1]
      const sameX = Math.abs(a.x - b.x) < 0.5 && Math.abs(b.x - pt.x) < 0.5
      const sameY = Math.abs(a.y - b.y) < 0.5 && Math.abs(b.y - pt.y) < 0.5
      if (!sameX && !sameY) break
      out.pop()
    }
    out.push(pt)
  }
  return out
}

/**
 * 返回从 start 到 goal 的正交折线（含首尾点）；找不到时返回 null。
 * 障碍会被外扩 `clearance`，不允许从外扩区域内部穿过，但允许贴着外扩边界走。
 */
export function routeOrthogonal(
  start: OrthoPoint,
  goal: OrthoPoint,
  rawBoxes: OrthoBox[],
  options: OrthoRouteOptions = {}
): OrthoPoint[] | null {
  const clearance = options.clearance ?? 10
  const bendPenalty = options.bendPenalty ?? 24
  const boxes: OrthoBox[] = rawBoxes
    .map((b) => ({
      x1: Math.min(b.x1, b.x2) - clearance,
      y1: Math.min(b.y1, b.y2) - clearance,
      x2: Math.max(b.x1, b.x2) + clearance,
      y2: Math.max(b.y1, b.y2) + clearance
    }))
    .filter((b) => b.x2 - b.x1 > EPS && b.y2 - b.y1 > EPS)

  if (Math.abs(start.x - goal.x) < EPS && Math.abs(start.y - goal.y) < EPS) {
    return [start, goal]
  }

  const xs = uniqueSorted([start.x, goal.x, ...boxes.flatMap((b) => [b.x1, b.x2])])
  const ys = uniqueSorted([start.y, goal.y, ...boxes.flatMap((b) => [b.y1, b.y2])])
  const nx = xs.length
  const ny = ys.length

  const findIndex = (arr: number[], value: number): number => {
    let best = 0
    let bestDelta = Infinity
    for (let i = 0; i < arr.length; i++) {
      const delta = Math.abs(arr[i] - value)
      if (delta < bestDelta) {
        bestDelta = delta
        best = i
      }
    }
    return best
  }
  const sx = findIndex(xs, start.x)
  const sy = findIndex(ys, start.y)
  const gx = findIndex(xs, goal.x)
  const gy = findIndex(ys, goal.y)
  const startVertex = sy * nx + sx
  const goalVertex = gy * nx + gx

  const blocked = new Uint8Array(nx * ny)
  for (let yi = 0; yi < ny; yi++) {
    for (let xi = 0; xi < nx; xi++) {
      const x = xs[xi]
      const y = ys[yi]
      let hit = false
      for (const b of boxes) {
        if (insideBox(x, y, b)) {
          hit = true
          break
        }
      }
      blocked[yi * nx + xi] = hit ? 1 : 0
    }
  }
  blocked[startVertex] = 0
  blocked[goalVertex] = 0

  // 状态：上一步方向（0=横向，1=纵向，2=起点尚未移动）× 已用拐弯数（仅设置 maxBends 时展开）。
  const bounded = options.maxBends !== undefined
  const maxBends = bounded ? Math.max(0, Math.floor(options.maxBends ?? 0)) : 0
  const buckets = maxBends + 1
  const perVertex = 3 * buckets
  const total = nx * ny * perVertex
  const stateOf = (vertex: number, dir: number, bends: number): number =>
    vertex * perVertex + dir * buckets + bends
  const gScore = new Float64Array(total)
  gScore.fill(Infinity)
  const cameFrom = new Int32Array(total)
  cameFrom.fill(-1)
  const closed = new Uint8Array(total)

  const initialDir = options.startAxis === 'v' ? 1 : options.startAxis === 'h' ? 0 : 2
  const startState = stateOf(startVertex, initialDir, 0)
  gScore[startState] = 0
  const heuristic = (vertex: number): number => {
    const xi = vertex % nx
    const yi = Math.floor(vertex / nx)
    return Math.abs(xs[xi] - xs[gx]) + Math.abs(ys[yi] - ys[gy])
  }
  const heap = new MinHeap()
  heap.push({ state: startState, f: heuristic(startVertex), h: heuristic(startVertex) })

  let bestGoalState = -1
  while (heap.size > 0) {
    const item = heap.pop()!
    const state = item.state
    if (closed[state]) continue
    closed[state] = 1
    const vertex = Math.floor(state / perVertex)
    const rem = state % perVertex
    const dir = Math.floor(rem / buckets)
    const bends = rem % buckets
    if (vertex === goalVertex) {
      bestGoalState = state
      break
    }
    const xi = vertex % nx
    const yi = Math.floor(vertex / nx)
    const moves: [number, number, number][] = []
    if (xi > 0) moves.push([xi - 1, yi, 0])
    if (xi + 1 < nx) moves.push([xi + 1, yi, 0])
    if (yi > 0) moves.push([xi, yi - 1, 1])
    if (yi + 1 < ny) moves.push([xi, yi + 1, 1])

    for (const [nxi, nyi, moveDir] of moves) {
      const nVertex = nyi * nx + nxi
      if (blocked[nVertex]) continue
      const x1 = xs[xi]
      const y1 = ys[yi]
      const x2 = xs[nxi]
      const y2 = ys[nyi]
      if (segmentBlocked(x1, y1, x2, y2, boxes)) continue
      const step = Math.abs(x2 - x1) + Math.abs(y2 - y1)
      const turned = dir !== 2 && dir !== moveDir
      const bend = turned ? bendPenalty : 0
      const nextBends = bounded ? bends + (turned ? 1 : 0) : 0
      if (bounded && nextBends > maxBends) continue
      const nextState = stateOf(nVertex, moveDir, nextBends)
      const nextG = gScore[state] + step + bend
      if (nextG + 1e-6 < gScore[nextState]) {
        gScore[nextState] = nextG
        cameFrom[nextState] = state
        const h = heuristic(nVertex)
        heap.push({ state: nextState, f: nextG + h, h })
      }
    }
  }

  if (bestGoalState < 0) return null
  const path: OrthoPoint[] = []
  let cur = bestGoalState
  while (cur >= 0) {
    const vertex = Math.floor(cur / perVertex)
    const xi = vertex % nx
    const yi = Math.floor(vertex / nx)
    path.push({ x: xs[xi], y: ys[yi] })
    cur = cameFrom[cur]
  }
  path.reverse()
  return simplifyPath(path)
}

const TOUCH_EPS = 0.05

function intersectionExtents(a: OrthoPoint, b: OrthoPoint, box: OrthoBox): { w: number; h: number } | null {
  const minX = Math.min(a.x, b.x)
  const maxX = Math.max(a.x, b.x)
  const minY = Math.min(a.y, b.y)
  const maxY = Math.max(a.y, b.y)
  const ix1 = Math.max(minX, Math.min(box.x1, box.x2))
  const ix2 = Math.min(maxX, Math.max(box.x1, box.x2))
  if (ix1 > ix2 + TOUCH_EPS) return null
  const iy1 = Math.max(minY, Math.min(box.y1, box.y2))
  const iy2 = Math.min(maxY, Math.max(box.y1, box.y2))
  if (iy1 > iy2 + TOUCH_EPS) return null
  return { w: Math.max(0, ix2 - ix1), h: Math.max(0, iy2 - iy1) }
}

/**
 * 折线是否与节点矩形发生接触 / 碰撞。
 *
 * 规则比 A* 的「不穿内部」更严：
 * - 线段穿过矩形内部、压在矩形边上、或仅在矩形角上擦过，都算碰撞；
 * - 只有折线**首尾端点**可以落在矩形边界上（接插件孔位 / 出线口的正常接入点）；
 *   中间拐点即使只碰到矩形角也不允许。
 */
export function pathTouchesBoxes(
  points: OrthoPoint[],
  boxes: OrthoBox[],
  eps = TOUCH_EPS
): boolean {
  if (points.length < 2) return false
  const first = points[0]
  const last = points[points.length - 1]
  for (let i = 0; i + 1 < points.length; i += 1) {
    const a = points[i]
    const b = points[i + 1]
    for (const box of boxes) {
      const hit = intersectionExtents(a, b, box)
      if (hit === null) continue
      // 有长度的重叠一定是穿入内部或贴边。
      if (hit.w > eps || hit.h > eps) return true
      // 单点接触只允许发生在整条折线的终点（孔位 / 出线口）。
      const px = a.x === b.x ? a.x : Math.max(Math.min(a.x, b.x), Math.min(box.x1, box.x2))
      const py = a.y === b.y ? a.y : Math.max(Math.min(a.y, b.y), Math.min(box.y1, box.y2))
      const atStart =
        i === 0 && Math.abs(px - first.x) <= eps && Math.abs(py - first.y) <= eps
      const atEnd =
        i === points.length - 2 && Math.abs(px - last.x) <= eps && Math.abs(py - last.y) <= eps
      if (!atStart && !atEnd) return true
    }
  }
  return false
}

function cleanOrthoPath(points: OrthoPoint[]): OrthoPoint[] {
  const out: OrthoPoint[] = []
  for (const pt of points) {
    while (out.length >= 2) {
      const a = out[out.length - 2]
      const b = out[out.length - 1]
      const sameX = Math.abs(a.x - b.x) < 0.5 && Math.abs(b.x - pt.x) < 0.5
      const sameY = Math.abs(a.y - b.y) < 0.5 && Math.abs(b.y - pt.y) < 0.5
      if (!sameX && !sameY) break
      out.pop()
    }
    out.push(pt)
  }
  return out
}

function firstStepBacktracks(path: OrthoPoint[], escape?: OrthoEscape): boolean {
  if (!escape || path.length < 2) return false
  const a = path[0]
  const b = path[1]
  const dx = b.x - a.x
  const dy = b.y - a.y
  if (Math.abs(dx) < 0.01 && Math.abs(dy) < 0.01) return false
  if (escape.axis === 'h') {
    if (Math.abs(dy) >= 0.01) return false
    return escape.dir > 0 ? dx < -0.5 : dx > 0.5
  }
  if (Math.abs(dx) >= 0.01) return false
  return escape.dir > 0 ? dy < -0.5 : dy > 0.5
}

function outsideCandidates(
  start: OrthoPoint,
  goal: OrthoPoint,
  boxes: OrthoBox[],
  margin: number
): OrthoPoint[][] {
  if (boxes.length === 0) {
    return [
      cleanOrthoPath([start, { x: goal.x, y: start.y }, goal]),
      cleanOrthoPath([start, { x: start.x, y: goal.y }, goal])
    ]
  }
  const minX = Math.min(...boxes.map((b) => Math.min(b.x1, b.x2)))
  const maxX = Math.max(...boxes.map((b) => Math.max(b.x1, b.x2)))
  const minY = Math.min(...boxes.map((b) => Math.min(b.y1, b.y2)))
  const maxY = Math.max(...boxes.map((b) => Math.max(b.y1, b.y2)))
  const left = minX - margin
  const right = maxX + margin
  const top = minY - margin
  const bottom = maxY + margin
  const raw: OrthoPoint[][] = [
    [start, { x: goal.x, y: start.y }, goal],
    [start, { x: start.x, y: goal.y }, goal],
    [start, { x: start.x, y: top }, { x: goal.x, y: top }, goal],
    [start, { x: start.x, y: bottom }, { x: goal.x, y: bottom }, goal],
    [start, { x: left, y: start.y }, { x: left, y: goal.y }, goal],
    [start, { x: right, y: start.y }, { x: right, y: goal.y }, goal]
  ]
  for (const x of [left, right]) {
    for (const y of [top, bottom]) {
      raw.push([start, { x, y: start.y }, { x, y }, { x: goal.x, y }, goal])
      raw.push([start, { x: start.x, y }, { x, y }, { x, y: goal.y }, goal])
    }
  }
  return raw.map(cleanOrthoPath)
}

/**
 * 避障 + 结果校验 + 外圈兜底：
 * - 先用可见性网格 A*（优先 10px 安全距离，逐级放宽到 6 / 4 / 1 / 0.2px）找路，并校验折线不碰任何矩形；
 * - 网格无解时再走画布外圈候选，外圈候选同样逐条校验；
 * - 返回路径保证不穿过、不贴边、不擦角，只有首尾点允许落在障碍边界上。
 */
export function routeAvoidingBoxes(
  start: OrthoPoint,
  goal: OrthoPoint,
  boxes: OrthoBox[],
  options: OrthoRouteOptions & { escape?: OrthoEscape } = {}
): OrthoPoint[] | null {
  const bendPenalty = options.bendPenalty ?? 24
  const preferred: 'h' | 'v' =
    options.startAxis ??
    (options.escape?.axis ??
      (Math.abs(goal.x - start.x) >= Math.abs(goal.y - start.y) ? 'h' : 'v'))
  const alternate: 'h' | 'v' = preferred === 'h' ? 'v' : 'h'
  let backtrackFallback: OrthoPoint[] | null = null
  for (const clearance of [options.clearance ?? 10, 6, 4, 1, 0.2]) {
    for (const startAxis of [preferred, alternate]) {
      const path = routeOrthogonal(start, goal, boxes, {
        clearance,
        bendPenalty,
        startAxis,
        maxBends: options.maxBends
      })
      if (path === null || pathTouchesBoxes(path, boxes)) continue
      if (firstStepBacktracks(path, options.escape)) {
        if (backtrackFallback === null) backtrackFallback = path
        continue
      }
      return path
    }
  }
  if (backtrackFallback !== null) return backtrackFallback

  let best: OrthoPoint[] | null = null
  let bestLen = Number.POSITIVE_INFINITY
  const valid: OrthoPoint[][] = []
  for (const cand of outsideCandidates(start, goal, boxes, 16)) {
    if (pathTouchesBoxes(cand, boxes)) continue
    let len = 0
    for (let i = 0; i + 1 < cand.length; i += 1) {
      len += Math.abs(cand[i + 1].x - cand[i].x) + Math.abs(cand[i + 1].y - cand[i].y)
    }
    if (firstStepBacktracks(cand, options.escape)) {
      valid.push(cand)
      continue
    }
    if (len < bestLen) {
      bestLen = len
      best = cand
    }
  }
  if (best !== null) return best
  return valid.length > 0 ? valid[0] : null
}