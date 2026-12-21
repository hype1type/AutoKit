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

  // 每个网格点 3 个状态：0=上一步横向，1=上一步纵向，2=起点尚未移动。
  const STATES = 3
  const total = nx * ny * STATES
  const gScore = new Float64Array(total)
  gScore.fill(Infinity)
  const cameFrom = new Int32Array(total)
  cameFrom.fill(-1)
  const closed = new Uint8Array(total)

  const initialDir = options.startAxis === 'v' ? 1 : options.startAxis === 'h' ? 0 : 2
  const startState = startVertex * STATES + initialDir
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
    const vertex = Math.floor(state / STATES)
    if (vertex === goalVertex) {
      bestGoalState = state
      break
    }
    const dir = state % STATES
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
      const bend = dir !== 2 && dir !== moveDir ? bendPenalty : 0
      const nextState = nVertex * STATES + moveDir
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
    const vertex = Math.floor(cur / STATES)
    const xi = vertex % nx
    const yi = Math.floor(vertex / nx)
    path.push({ x: xs[xi], y: ys[yi] })
    cur = cameFrom[cur]
  }
  path.reverse()
  return simplifyPath(path)
}