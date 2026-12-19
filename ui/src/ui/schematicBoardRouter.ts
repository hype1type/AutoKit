/**
 * 原理图边路由器：统一通道分组、并行分轨、外圈绕行与线号标签避让。
 * 由 `schematicBoardLayout.buildBoardGeometry` 调用，纯函数，便于单测。
 */

import type { BoardEnd, BoardNode } from './schematicBoard'
import { BOARD_HEADER_H, BOARD_ROW_H } from './schematicBoardKeys'
import type { BoardPoint, BoardPositions, RenderedBoardEdge } from './schematicBoardLayout'
import { annotationWidth, fitWireAnnotation, type WireAnnotationLevels } from './wireAnnotation'

interface Anchor {
  point: BoardPoint
  axis: 'h' | 'v'
  /** 从节点内部朝外的方向：水平 ±1，垂直 ±1。 */
  dir: 1 | -1
}

/** 线段与轴对齐矩形是否相交（Liang–Barsky 裁剪，纯函数；标签避让评分用）。 */
function segmentHitsBox(
  s: { x1: number; y1: number; x2: number; y2: number },
  b: { x1: number; y1: number; x2: number; y2: number }
): boolean {
  const dx = s.x2 - s.x1
  const dy = s.y2 - s.y1
  let t0 = 0
  let t1 = 1
  const clip = (p: number, q: number): boolean => {
    if (p === 0) return q >= 0
    const r = q / p
    if (p < 0) {
      if (r > t1) return false
      if (r > t0) t0 = r
    } else {
      if (r < t0) return false
      if (r < t1) t1 = r
    }
    return true
  }
  return (
    clip(-dx, s.x1 - b.x1) &&
    clip(dx, b.x2 - s.x1) &&
    clip(-dy, s.y1 - b.y1) &&
    clip(dy, b.y2 - s.y1)
  )
}

function anchorFor(node: BoardNode, pos: BoardPoint, pin: string | undefined, towardX: number): Anchor {
  if (node.kind === 'connector') {
    const idx = Math.max(0, node.rows.findIndex((row) => row.pin === pin))
    const y = pos.y + BOARD_HEADER_H + idx * BOARD_ROW_H + BOARD_ROW_H / 2
    const left = towardX < pos.x + node.width / 2
    return { point: { x: left ? pos.x : pos.x + node.width, y }, axis: 'h', dir: left ? -1 : 1 }
  }
  if (node.kind === 'splice') {
    const left = towardX < pos.x + node.width / 2
    return { point: { x: pos.x + node.width / 2, y: pos.y + node.height / 2 }, axis: 'h', dir: left ? -1 : 1 }
  }
  if (node.kind === 'fuse') {
    const left = towardX < pos.x + node.width / 2
    return { point: { x: left ? pos.x : pos.x + node.width, y: pos.y + node.height / 2 }, axis: 'h', dir: left ? -1 : 1 }
  }
  return { point: { x: pos.x + node.width / 2, y: pos.y }, axis: 'v', dir: -1 }
}

function dedupe(points: BoardPoint[]): BoardPoint[] {
  return points.filter(
    (pt, i) =>
      i === 0 ||
      Math.abs(pt.x - points[i - 1].x) > 0.5 ||
      Math.abs(pt.y - points[i - 1].y) > 0.5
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

export interface EdgeInput {
  key: string
  kind: 'wire' | 'supply' | 'ground'
  wireId: string
  from: BoardEnd
  to: BoardEnd
  no: string
  label: string
  /** 2.4：导线四档标注（L0 完整 / L1 省信号 / L2 线号 / L3 导线表行号）。 */
  levels?: WireAnnotationLevels
  color: string
}

interface EdgePlan {
  input: EdgeInput
  a: Anchor
  b: Anchor
  group: string
  base: number
  /** 走外圈时是 top / bottom；普通通道是左右列之间的通道。 */
  outer: boolean
}

function routeKey(prefix: string, value: number): string {
  return `${prefix}:${Math.round(value / 48)}`
}

/**
 * 统一布线与标注：
 * - 每条边先只算「走哪条通道」，按通道分组；
 * - 同组再按 8px 等距分轨，最后才展开成坐标点；
 * - 所有边完成后，再沿折线给线号选避让位置。
 */
export function routeEdges(
  inputs: EdgeInput[],
  positions: BoardPositions,
  byKey: Map<string, BoardNode>
): RenderedBoardEdge[] {
  const anchors = inputs.map((input) => {
    const aNode = byKey.get(input.from.nodeKey)
    const bNode = byKey.get(input.to.nodeKey)
    const aPos = positions[input.from.nodeKey]
    const bPos = positions[input.to.nodeKey]
    if (!aNode || !bNode || !aPos || !bPos) return null
    const a = anchorFor(aNode, aPos, input.from.pin, bPos.x + bNode.width / 2)
    const b = anchorFor(bNode, bPos, input.to.pin, aPos.x + aNode.width / 2)
    return { input, a, b, aNode, bNode, aPos, bPos }
  }).filter((item): item is NonNullable<typeof item> => item !== null)

  let minY = Number.POSITIVE_INFINITY
  let maxY = Number.NEGATIVE_INFINITY
  for (const node of byKey.values()) {
    const pos = positions[node.key]
    if (!pos) continue
    minY = Math.min(minY, pos.y)
    maxY = Math.max(maxY, pos.y + node.height)
  }
  if (!Number.isFinite(minY)) {
    minY = 0
    maxY = 0
  }
  const outer = { top: minY - 64, bottom: maxY + 64 }

  const plans: EdgePlan[] = []
  for (const item of anchors) {
    const { input, a, b } = item
    let group = ''
    let base = 0
    let isOuter = false
    if (a.axis === 'h' && b.axis === 'h') {
      const forward = a.point.x <= b.point.x && b.point.x - a.point.x >= 80
      if (forward) {
        base = (a.point.x + b.point.x) / 2
        group = routeKey('v', base)
      } else {
        const avgY = (a.point.y + b.point.y) / 2
        const y = Math.abs(avgY - outer.top) <= Math.abs(outer.bottom - avgY) ? outer.top : outer.bottom
        base = y
        group = y === outer.top ? 'outer:top' : 'outer:bottom'
        isOuter = true
      }
    } else if (a.axis === 'h' && b.axis === 'v') {
      base = a.point.x + a.dir * 26
      group = routeKey('v', base)
    } else if (a.axis === 'v' && b.axis === 'h') {
      base = a.point.y + a.dir * 26
      group = routeKey('h', base)
    } else {
      base = (a.point.y + b.point.y) / 2
      group = 'outer:mid'
      isOuter = true
    }
    plans.push({ input, a, b, group, base, outer: isOuter })
  }

  const groups = new Map<string, EdgePlan[]>()
  for (const plan of plans) {
    const list = groups.get(plan.group) ?? []
    list.push(plan)
    groups.set(plan.group, list)
  }
  const offsetOf = new Map<EdgePlan, number>()
  for (const list of groups.values()) {
    list.forEach((plan, index) => {
      const offset = (index - (list.length - 1) / 2) * 8
      offsetOf.set(plan, offset)
    })
  }

  const edges: RenderedBoardEdge[] = []
  const placedLabels: { x1: number; y1: number; x2: number; y2: number }[] = []
  const placedSegments: RoutedSegment[] = []
  const nodeBoxes = [...byKey.values()].flatMap((node) => {
    const pos = positions[node.key]
    return pos
      ? [{ x1: pos.x, y1: pos.y, x2: pos.x + node.width, y2: pos.y + node.height }]
      : []
  })

  for (const plan of plans) {
    const offset = offsetOf.get(plan) ?? 0
    const a: Anchor = { ...plan.a, point: { ...plan.a.point } }
    const b: Anchor = { ...plan.b, point: { ...plan.b.point } }
    let points: BoardPoint[]
    if (plan.outer) {
      /*
       * 外圈通道：直接把两端的出口高度改到目标通道，再把中间一段横平。
       * 这里用一个小变换复用 ortho：把 a/b 的 y 临时设到通道上会丢失进/出竖段，
       * 所以按通道方向手写正交折线。
       */
      if (plan.group.startsWith('outer:') && a.axis === 'h' && b.axis === 'h') {
        const y = plan.base + offset
        const ax = a.point.x + a.dir * 26
        const bx = b.point.x + b.dir * 26
        points = [a.point, { x: ax, y: a.point.y }, { x: ax, y }, { x: bx, y }, { x: bx, y: b.point.y }, b.point]
      } else {
        const midY = plan.base + offset
        points = [a.point, { x: a.point.x, y: midY }, { x: b.point.x, y: midY }, b.point]
      }
    } else if (a.axis === 'h' && b.axis === 'h' && a.point.x <= b.point.x && b.point.x - a.point.x >= 80) {
      const midX = plan.base + offset
      points = [a.point, { x: midX, y: a.point.y }, { x: midX, y: b.point.y }, b.point]
    } else if (a.axis === 'h' && b.axis === 'v') {
      const x = plan.base + offset
      points = [a.point, { x, y: a.point.y }, { x, y: b.point.y }, b.point]
    } else if (a.axis === 'v' && b.axis === 'h') {
      const ay = plan.base + offset
      const bx = b.point.x + b.dir * 26
      points = [a.point, { x: a.point.x, y: ay }, { x: bx, y: ay }, { x: bx, y: b.point.y }, b.point]
    } else {
      // v-v 或其它形状：沿中轴走外圈
      const midY = plan.base + offset
      points = [a.point, { x: a.point.x, y: midY }, { x: b.point.x, y: midY }, b.point]
    }
    points = dedupe(points)
    const d = points.map((pt, i) => `${i === 0 ? 'M' : 'L'} ${pt.x.toFixed(1)} ${pt.y.toFixed(1)}`).join(' ')

    // 2.4 / AN-05：按最长可用直线段决定标注等级；放不下按 L0→L1→L2→L3 降，线号不截断
    let longest = 0
    for (let i = 0; i + 1 < points.length; i++) {
      longest = Math.max(longest, Math.abs(points[i + 1].x - points[i].x) + Math.abs(points[i + 1].y - points[i].y))
    }
    const levels = plan.input.levels
    const edgeLabel = levels
      ? fitWireAnnotation(levels, Math.max(96, Math.min(260, longest - 16)), 10)
      : plan.input.label
    const labelW = Math.max(30, levels ? annotationWidth(edgeLabel, 10) + 12 : plan.input.label.length * 5.6 + 10)
    const edgeIndex = edges.length
    // 1.5 标注避让：沿折线取候选点 × 上下偏移（先压线位置，再让到线上/下方），
    // 每个候选按「压节点 / 压已放标签 / 压已走折线」打分，分低者胜。
    const candidates = [0.5, 0.35, 0.65, 0.22, 0.78, 0.12, 0.88]
    const shifts = [0, -14, 14]
    let bestPoint = pointOnPolyline(points, 0.5)
    let bestScore = Number.POSITIVE_INFINITY
    for (const shift of shifts) {
      for (const ratio of candidates) {
        const pt = pointOnPolyline(points, ratio)
        const cy = pt.y + shift
        const box = { x1: pt.x - labelW / 2, y1: cy - 9, x2: pt.x + labelW / 2, y2: cy + 9 }
        let score = 0
        for (const n of nodeBoxes) {
          if (box.x1 < n.x2 + 4 && box.x2 > n.x1 - 4 && box.y1 < n.y2 + 4 && box.y2 > n.y1 - 4) score += 10
        }
        for (const b of placedLabels) {
          if (box.x1 < b.x2 + 4 && box.x2 > b.x1 - 4 && box.y1 < b.y2 + 4 && box.y2 > b.y1 - 4) score += 10
        }
        for (const s of placedSegments) {
          if (segmentHitsBox(s, box)) score += 3
        }
        if (score < bestScore) {
          bestPoint = { x: pt.x, y: cy }
          bestScore = score
        }
        if (score === 0) break
      }
      if (bestScore === 0) break
    }
    placedLabels.push({
      x1: bestPoint.x - labelW / 2,
      y1: bestPoint.y - 9,
      x2: bestPoint.x + labelW / 2,
      y2: bestPoint.y + 9
    })
    for (let i = 0; i + 1 < points.length; i++) {
      placedSegments.push({
        x1: points[i].x,
        y1: points[i].y,
        x2: points[i + 1].x,
        y2: points[i + 1].y,
        route: edgeIndex
      })
    }

    edges.push({
      key: plan.input.key,
      kind: plan.input.kind,
      wireId: plan.input.wireId,
      fromKey: plan.input.from.nodeKey,
      toKey: plan.input.to.nodeKey,
      pinFrom: plan.input.from.pin ?? '',
      pinTo: plan.input.to.pin ?? '',
      points,
      d,
      labelPoint: bestPoint,
      no: plan.input.no,
      label: edgeLabel,
      color: plan.input.color
    })
  }

  // 2.5 / LG-02：两条不相连的导线十字交叉时，横线段在交叉点让出半圆跨线桥（向上凸），竖线直行
  applyCrossingBridges(edges, placedSegments)
  return edges
}

export interface RoutedSegment {
  x1: number
  y1: number
  x2: number
  y2: number
  /** 所属边在 edges 里的下标；同一底座分开画。 */
  route: number
}

/** 2.5 / LG-02：纯函数，把线段间的正交交叉写进各边 bridges（横线向上凸，竖线直行）。 */
export function applyCrossingBridges(edges: RenderedBoardEdge[], segments: RoutedSegment[]): void {
  const bridgesOf = edges.map(() => [] as { x: number; y: number; axis: 'h' | 'v' }[])
  const addBridge = (edgeIndex: number, x: number, y: number, axis: 'h' | 'v') => {
    const list = bridgesOf[edgeIndex]
    if (list.some((b) => Math.abs(b.x - x) < 4 && Math.abs(b.y - y) < 4)) return
    list.push({ x, y, axis })
  }
  for (let i = 0; i < segments.length; i++) {
    const a = segments[i]
    const aH = Math.abs(a.y1 - a.y2) < 0.5
    const aV = Math.abs(a.x1 - a.x2) < 0.5
    if (!aH && !aV) continue
    for (let j = i + 1; j < segments.length; j++) {
      const b = segments[j]
      if (b.route === a.route) continue
      const ea = edges[a.route]
      const eb = edges[b.route]
      if (ea.wireId !== '' && ea.wireId === eb.wireId) continue
      if ((ea.fromKey === eb.fromKey && ea.pinFrom === eb.pinFrom) || (ea.toKey === eb.toKey && ea.pinTo === eb.pinTo)) continue
      const bH = Math.abs(b.y1 - b.y2) < 0.5
      const bV = Math.abs(b.x1 - b.x2) < 0.5
      let hSeg: RoutedSegment | null = null
      let vSeg: RoutedSegment | null = null
      if (aH && bV) {
        hSeg = a
        vSeg = b
      } else if (aV && bH) {
        hSeg = b
        vSeg = a
      } else continue
      const x = vSeg.x1
      const y = hSeg.y1
      const inH = x > Math.min(hSeg.x1, hSeg.x2) + 3 && x < Math.max(hSeg.x1, hSeg.x2) - 3
      const inV = y > Math.min(vSeg.y1, vSeg.y2) + 3 && y < Math.max(vSeg.y1, vSeg.y2) - 3
      if (inH && inV) addBridge(hSeg.route, x, y, 'h')
    }
  }
  edges.forEach((edge, i) => {
    if (bridgesOf[i].length > 0) edge.bridges = bridgesOf[i]
  })
}
