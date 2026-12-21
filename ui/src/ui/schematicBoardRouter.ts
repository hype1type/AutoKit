/**
 * 原理图边路由器：统一通道分组、并行分轨、外圈绕行与线号标签避让。
 * 由 `schematicBoardLayout.buildBoardGeometry` 调用，纯函数，便于单测。
 */

import type { BoardEnd, BoardNode } from './schematicBoard'
import { BOARD_HEADER_H, BOARD_ROW_H } from './schematicBoardKeys'
import type { BoardPoint, BoardPositions, RenderedBoardEdge } from './schematicBoardLayout'
import { fitWireAnnotation, wireLabelSize, type WireAnnotationLevels } from './wireAnnotation'

interface Anchor {
  point: BoardPoint
  axis: 'h' | 'v'
  /** 从节点内部朝外的方向：水平 ±1，垂直 ±1。 */
  dir: 1 | -1
  /** 第一次拐弯离节点边缘的距离；接插件留得更宽，拐角不贴脸。 */
  lead: number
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

const SPLICE_CENTER_Y = 20
/** 接插件出线后的第一拐角留白；原来的 26px 贴着本体，看起来像线挂在引脚边上拐弯。 */
const CONNECTOR_LEAD = 44
const PART_LEAD = 34
const GROUND_LEAD = 26

function anchorFor(node: BoardNode, pos: BoardPoint, pin: string | undefined, towardX: number): Anchor {
  if (node.kind === 'connector') {
    const idx = Math.max(0, node.rows.findIndex((row) => row.pin === pin))
    const y = pos.y + BOARD_HEADER_H + idx * BOARD_ROW_H + BOARD_ROW_H / 2
    const left = towardX < pos.x + node.width / 2
    return {
      point: { x: left ? pos.x : pos.x + node.width, y },
      axis: 'h',
      dir: left ? -1 : 1,
      lead: CONNECTOR_LEAD
    }
  }
  if (node.kind === 'splice') {
    const left = towardX < pos.x + node.width / 2
    return {
      point: { x: pos.x + node.width / 2, y: pos.y + SPLICE_CENTER_Y },
      axis: 'h',
      dir: left ? -1 : 1,
      lead: PART_LEAD
    }
  }
  if (node.kind === 'fuse') {
    const left = towardX < pos.x + node.width / 2
    return {
      point: { x: left ? pos.x : pos.x + node.width, y: pos.y + node.height / 2 },
      axis: 'h',
      dir: left ? -1 : 1,
      lead: PART_LEAD
    }
  }
  return { point: { x: pos.x + node.width / 2, y: pos.y }, axis: 'v', dir: -1, lead: GROUND_LEAD }
}

function dedupe(points: BoardPoint[]): BoardPoint[] {
  return points.filter(
    (pt, i) =>
      i === 0 ||
      Math.abs(pt.x - points[i - 1].x) > 0.5 ||
      Math.abs(pt.y - points[i - 1].y) > 0.5
  )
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
  shape: 'hh' | 'hv' | 'vh' | 'vv' | 'outer'
  group: string
  base: number
  /** 走外圈时是 top / bottom；普通通道是左右列之间的通道。 */
  outer: boolean
  /** 同组并排时向外堆叠（沿 stackDir 方向），而不是以 0 为中心上下铺开。 */
  stackOut?: 1 | -1
}

interface Box {
  key?: string
  x1: number
  y1: number
  x2: number
  y2: number
}

/**
 * 分轨组键必须用通道的精确位置，不能按 48px 分桶：
 * 拖动并接点时通道基值连续变化，跨过一个桶就换组，同组线的 8px 偏移会突然重排，
 * 表现就是连接线在拖动过程中来回「晃」。
 */
function routeKey(prefix: string, value: number): string {
  return `${prefix}:${value.toFixed(1)}`
}

/**
 * 竖向通道避障：在 [lo, hi] 里挑一个离 desired 最近、且不在节点盒里的 x。
 * 跨列长线以前直接取两端中点，常正好穿过中间那一列的元件（线从节点身上穿过去）。
 */
function freeChannelX(desired: number, lo: number, hi: number, y1: number, y2: number, boxes: Box[]): number {
  const top = Math.min(y1, y2)
  const bottom = Math.max(y1, y2)
  const margin = 12
  const blocked = boxes
    .filter((b) => b.y1 < bottom - 0.5 && b.y2 > top + 0.5)
    .map((b) => ({ x1: b.x1 - margin, x2: b.x2 + margin }))
  const inside = (x: number) => blocked.some((r) => x > r.x1 && x < r.x2)
  if (!inside(desired)) return desired
  const candidates = [lo, hi, ...blocked.flatMap((r) => [r.x1 - 0.1, r.x2 + 0.1])].filter(
    (x) => x >= lo && x <= hi && !inside(x)
  )
  if (candidates.length === 0) return desired
  return candidates.reduce((best, x) =>
    Math.abs(x - desired) < Math.abs(best - desired) ? x : best
  )
}

function simplify(points: BoardPoint[]): BoardPoint[] {
  const out: BoardPoint[] = []
  for (const pt of dedupe(points)) {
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

/** 正交折线画成圆角路径：拐角仍是同一坐标，只是用二次曲线过渡，看起来不那么生硬。 */
function roundedPath(points: BoardPoint[], radius = 9): string {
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
    const before = { x: curr.x - inDx * r, y: curr.y - inDy * r }
    const after = { x: curr.x + outDx * r, y: curr.y + outDy * r }
    cmds.push(`L ${fmt(before)}`)
    cmds.push(`Q ${fmt(curr)} ${fmt(after)}`)
  }
  return cmds.join(' ')
}

/**
 * 标注候选位置：优先放在最长线段上，并尽量贴在线的外侧（不压在线上）；
 * 每条线段的中间、次中间和两端附近都取点，避免多条线汇在并接点时标签挤在汇合点。
 */
function labelCandidates(points: BoardPoint[], labelW: number, labelH: number): BoardPoint[] {
  const segments: { x1: number; y1: number; x2: number; y2: number; len: number; horizontal: boolean }[] = []
  for (let i = 0; i + 1 < points.length; i++) {
    const p = points[i]
    const q = points[i + 1]
    const dx = q.x - p.x
    const dy = q.y - p.y
    const horizontal = Math.abs(dy) < 0.5
    const vertical = Math.abs(dx) < 0.5
    if (!horizontal && !vertical) continue
    const len = Math.abs(dx) + Math.abs(dy)
    if (len < 8) continue
    segments.push({ x1: p.x, y1: p.y, x2: q.x, y2: q.y, len, horizontal })
  }
  segments.sort((a, b) => b.len - a.len)

  const out: BoardPoint[] = []
  const seen = new Set<string>()
  const push = (x: number, y: number) => {
    const key = `${Math.round(x * 2)},${Math.round(y * 2)}`
    if (seen.has(key)) return
    seen.add(key)
    out.push({ x, y })
  }
  const ratios = [0.5, 0.35, 0.65, 0.2, 0.8]
  for (const seg of segments) {
    const margin = Math.min(18, seg.len * 0.25)
    const usable = ratios.filter((t) => Math.min(t, 1 - t) * seg.len >= margin - 0.1)
    const along = usable.length > 0 ? usable : [0.5]
    const normal = (seg.horizontal ? labelH / 2 : labelW / 2) + 6
    for (const t of along) {
      const px = seg.x1 + (seg.x2 - seg.x1) * t
      const py = seg.y1 + (seg.y2 - seg.y1) * t
      for (const offset of [-normal, normal, 0]) {
        if (seg.horizontal) push(px, py + offset)
        else push(px + offset, py)
      }
    }
  }
  if (out.length === 0) out.push(points[0] ?? { x: 0, y: 0 })
  return out
}

function routeCrossesBox(points: BoardPoint[], boxes: Box[]): boolean {
  for (let i = 0; i + 1 < points.length; i++) {
    const seg = { x1: points[i].x, y1: points[i].y, x2: points[i + 1].x, y2: points[i + 1].y }
    for (const b of boxes) {
      const inner = { x1: b.x1 + 1, y1: b.y1 + 1, x2: b.x2 - 1, y2: b.y2 - 1 }
      if (inner.x2 <= inner.x1 || inner.y2 <= inner.y1) continue
      if (segmentHitsBox(seg, inner)) return true
    }
  }
  return false
}

/** 跨列直连被中间一列元件挡住时，从挡路元件的上方或下方绕过去（6 点折线）。 */
function detourHh(a: Anchor, b: Anchor, boxes: Box[]): BoardPoint[] | null {
  const left = a.point.x <= b.point.x ? a : b
  const right = left === a ? b : a
  const xL = left.point.x
  const xR = right.point.x
  const yL = left.point.y
  const yR = right.point.y
  const spanBoxes = boxes.filter((box) => box.x2 > xL + 2 && box.x1 < xR - 2)
  const blockers = spanBoxes.filter(
    (box) => box.y2 > Math.min(yL, yR) - 8 && box.y1 < Math.max(yL, yR) + 8
  )
  if (blockers.length === 0 || xR - xL < 80) return null
  const top = Math.min(...spanBoxes.map((box) => box.y1)) - 18
  const bottom = Math.max(...spanBoxes.map((box) => box.y2)) + 18
  const avg = (yL + yR) / 2
  const corridor = Math.abs(avg - top) <= Math.abs(avg - bottom) ? top : bottom
  const lo = xL + 12
  const hi = xR - 12
  const spanW = xR - xL
  const lead = Math.min(44, Math.max(24, spanW / 3))
  const x1 = freeChannelX(xL + lead, lo, hi, yL, corridor, spanBoxes)
  const x2 = freeChannelX(xR - lead, lo, hi, corridor, yR, spanBoxes)
  const pts: BoardPoint[] = [
    left.point,
    { x: x1, y: yL },
    { x: x1, y: corridor },
    { x: x2, y: corridor },
    { x: x2, y: yR },
    right.point
  ]
  return a.point.x <= b.point.x ? pts : pts.reverse()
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
  const nodeBoxes: Box[] = []
  for (const node of byKey.values()) {
    const pos = positions[node.key]
    if (!pos) continue
    minY = Math.min(minY, pos.y)
    maxY = Math.max(maxY, pos.y + node.height)
    nodeBoxes.push({ key: node.key, x1: pos.x, y1: pos.y, x2: pos.x + node.width, y2: pos.y + node.height })
  }
  if (!Number.isFinite(minY)) {
    minY = 0
    maxY = 0
  }
  const outer = { top: minY - 64, bottom: maxY + 64 }
  /*
   * 障碍盒里不能带本线的起止节点：
   * 并接点的锚点就是节点中心（在它自己的包围盒里），不排除自己的话，
   * 每条连到并接点的线都会被判定「穿过节点」，触发绕上/绕下，
   * 拖动并接点时平均高度一变，绕行方向就在上/下之间跳，线看起来一直在晃。
   */
  const obstaclesOf = (input: EdgeInput): Box[] =>
    nodeBoxes.filter((box) => box.key !== input.from.nodeKey && box.key !== input.to.nodeKey)

  const plans: EdgePlan[] = []
  for (const item of anchors) {
    const { input, a, b } = item
    const planBase = { input, a, b }
    const obstacles = obstaclesOf(input)
    if (a.axis === 'h' && b.axis === 'h') {
      const facing =
        (a.dir === 1 && b.dir === -1 && a.point.x < b.point.x) ||
        (a.dir === -1 && b.dir === 1 && a.point.x > b.point.x)
      if (facing) {
        // 两端相向（无论 from→to 是左到右还是右到左）：在左右两列之间的空隙里走竖通道。
        const lo = Math.min(a.point.x, b.point.x)
        const hi = Math.max(a.point.x, b.point.x)
        const base = freeChannelX((lo + hi) / 2, lo, hi, a.point.y, b.point.y, obstacles)
        plans.push({ ...planBase, shape: 'hh', base, group: routeKey('v', base), outer: false })
      } else if (a.dir === b.dir) {
        // 同一侧的锚点（同列元件、同向出口）：贴着这一列外侧走，不再绕整张图的外圈。
        const lead = Math.max(a.lead, b.lead)
        const base = a.dir > 0
          ? Math.max(a.point.x, b.point.x) + lead
          : Math.min(a.point.x, b.point.x) - lead
        plans.push({
          ...planBase,
          shape: 'hh',
          base,
          group: `${a.dir > 0 ? 'vr' : 'vl'}:${base.toFixed(1)}`,
          outer: false,
          stackOut: a.dir
        })
      } else {
        // 背向出口（很少见）：仍走外圈，但让通道朝画布外堆叠，避免多条线叠回节点上。
        const avgY = (a.point.y + b.point.y) / 2
        const top = Math.abs(avgY - outer.top) <= Math.abs(outer.bottom - avgY)
        plans.push({
          ...planBase,
          shape: 'outer',
          base: top ? outer.top : outer.bottom,
          group: top ? 'outer:top' : 'outer:bottom',
          outer: true,
          stackOut: top ? -1 : 1
        })
      }
    } else if (a.axis === 'h' && b.axis === 'v') {
      const base = a.point.x + a.dir * a.lead
      plans.push({ ...planBase, shape: 'hv', base, group: routeKey('v', base), outer: false })
    } else if (a.axis === 'v' && b.axis === 'h') {
      const base = a.point.y + a.dir * a.lead
      plans.push({ ...planBase, shape: 'vh', base, group: routeKey('h', base), outer: false })
    } else {
      // 两个竖向锚点：在同一侧（通常都是搭铁点顶部）统一走到节点上/下方再横连。
      const ay = a.point.y + a.dir * a.lead
      const by = b.point.y + b.dir * b.lead
      const base = a.dir === b.dir ? (a.dir < 0 ? Math.min(ay, by) : Math.max(ay, by)) : (ay + by) / 2
      plans.push({
        ...planBase,
        shape: 'vv',
        base,
        group: routeKey('h', base),
        outer: false,
        ...(a.dir === b.dir ? { stackOut: a.dir } : {})
      })
    }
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
      const offset = plan.stackOut
        ? index * 8 * plan.stackOut
        : (index - (list.length - 1) / 2) * 8
      offsetOf.set(plan, offset)
    })
  }

  const edges: RenderedBoardEdge[] = []
  const allSegments: RoutedSegment[] = []
  const labelSizes: { width: number; height: number }[] = []

  for (const plan of plans) {
    const offset = offsetOf.get(plan) ?? 0
    const a: Anchor = { ...plan.a, point: { ...plan.a.point } }
    const b: Anchor = { ...plan.b, point: { ...plan.b.point } }
    let points: BoardPoint[]
    if (plan.shape === 'outer') {
      /*
       * 外圈通道：两端各向外探出 lead 再上下拐，中间横平。
       * 只给「背向出口」兜底，普通反向线不再被误判成绕外圈。
       */
      const y = plan.base + offset
      const ax = a.point.x + a.dir * a.lead
      const bx = b.point.x + b.dir * b.lead
      points = [a.point, { x: ax, y: a.point.y }, { x: ax, y }, { x: bx, y }, { x: bx, y: b.point.y }, b.point]
    } else if (plan.shape === 'hh') {
      const midX = plan.base + offset
      points = [a.point, { x: midX, y: a.point.y }, { x: midX, y: b.point.y }, b.point]
      const facing =
        (a.dir === 1 && b.dir === -1 && a.point.x < b.point.x) ||
        (a.dir === -1 && b.dir === 1 && a.point.x > b.point.x)
      if (facing && routeCrossesBox(points, obstaclesOf(plan.input))) {
        const around = detourHh(a, b, obstaclesOf(plan.input))
        if (around) points = around
      }
    } else if (plan.shape === 'hv') {
      // 水平出 → 竖通道 → 竖向锚点的外侧再水平对准，最后沿锚点方向竖着进入（不能再横着贴顶进搭铁点）。
      const x = plan.base + offset
      const stubY = b.point.y + b.dir * b.lead
      points = [a.point, { x, y: a.point.y }, { x, y: stubY }, { x: b.point.x, y: stubY }, b.point]
    } else if (plan.shape === 'vh') {
      const ay = plan.base + offset
      const bx = b.point.x + b.dir * b.lead
      points = [a.point, { x: a.point.x, y: ay }, { x: bx, y: ay }, { x: bx, y: b.point.y }, b.point]
    } else {
      // v-v：两端都先沿锚点方向离开节点，再在节点上/下方横连（不再从节点顶边横穿）。
      const ay = a.point.y + a.dir * a.lead
      const by = b.point.y + b.dir * b.lead
      const midY = plan.base + offset
      points = [
        a.point,
        { x: a.point.x, y: ay },
        { x: a.point.x, y: midY },
        { x: b.point.x, y: midY },
        { x: b.point.x, y: by },
        b.point
      ]
    }
    points = simplify(points)
    const d = roundedPath(points, 9)

    // 2.4 / AN-05：按最长可用直线段决定标注等级；放不下按 L0→L1→L2→L3 降，线号不截断
    let longest = 0
    for (let i = 0; i + 1 < points.length; i++) {
      longest = Math.max(longest, Math.abs(points[i + 1].x - points[i].x) + Math.abs(points[i + 1].y - points[i].y))
    }
    const levels = plan.input.levels
    const edgeLabel = levels
      ? fitWireAnnotation(levels, Math.max(96, Math.min(260, longest - 16)), 10)
      : plan.input.label
    const labelSize = wireLabelSize(edgeLabel, 10)
    const edgeIndex = edges.length
    for (let i = 0; i + 1 < points.length; i++) {
      allSegments.push({
        x1: points[i].x,
        y1: points[i].y,
        x2: points[i + 1].x,
        y2: points[i + 1].y,
        route: edgeIndex
      })
    }
    labelSizes.push({ width: labelSize.width, height: labelSize.height })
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
      labelPoint: { x: 0, y: 0 },
      no: plan.input.no,
      label: edgeLabel,
      color: plan.input.color
    })
  }

  /*
   * 1.5 标注避让统一在全部走线完成之后做：
   * - 候选点沿每条线段的中部与侧边取，不再只取折线中点；
   * - 和节点 / 已放标签重叠按硬冲突处理，和任何导线重叠也重罚；
   * - 因为所有边都已算完，标签会避开整张图的线，而不是只避开先画的线。
   */
  const placedLabels: { x1: number; y1: number; x2: number; y2: number }[] = []
  for (let index = 0; index < edges.length; index++) {
    const edge = edges[index]
    const { width: labelW, height: labelH } = labelSizes[index]
    const halfW = labelW / 2
    const halfH = labelH / 2
    const candidates = labelCandidates(edge.points, labelW, labelH)
    let bestPoint = candidates[0]
    let bestBox = { x1: 0, y1: 0, x2: 0, y2: 0 }
    let bestScore = Number.POSITIVE_INFINITY
    for (const pt of candidates) {
      const box = { x1: pt.x - halfW, y1: pt.y - halfH, x2: pt.x + halfW, y2: pt.y + halfH }
      let score = 0
      for (const n of nodeBoxes) {
        if (box.x1 < n.x2 + 4 && box.x2 > n.x1 - 4 && box.y1 < n.y2 + 4 && box.y2 > n.y1 - 4) score += 1_000_000
      }
      for (const b of placedLabels) {
        if (box.x1 < b.x2 + 4 && box.x2 > b.x1 - 4 && box.y1 < b.y2 + 4 && box.y2 > b.y1 - 4) score += 1_000_000
      }
      let hits = 0
      for (const s of allSegments) {
        if (segmentHitsBox(s, box)) hits++
      }
      score += hits * 1000
      if (score < bestScore) {
        bestPoint = pt
        bestBox = box
        bestScore = score
      }
      if (score === 0) break
    }
    edge.labelPoint = bestPoint
    placedLabels.push(bestBox)
  }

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
