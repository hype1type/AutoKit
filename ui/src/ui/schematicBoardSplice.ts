/**
 * 并接点「总线柱」几何：把汇聚点展开成一条带独立端口的母线。
 *
 * 方向跟随实际走线：左右连接为主时画竖向母线柱（端口在左右），
 * 上下连接为主时画横向母线排（端口在上下）；四个方向都有连接时，
 * 每个端口按对端相对位置落到对应侧，不再全部挤在左右两侧。
 * 纯函数同时给模型算节点高度、给路由器算锚点、给节点组件画端口，避免三处坐标不一致。
 */
import type { BoardNode } from './schematicBoard'
import { BOARD_HEADER_H, BOARD_ROW_H, BOARD_SPLICE_H } from './schematicBoardKeys'

export const SPLICE_BAR_W = 28
export const SPLICE_PORT_GAP = 24
export const SPLICE_BODY_TOP = 14
export const SPLICE_BODY_BOTTOM_PAD = 20
/** 端口离母线柱端部的留白。 */
const SPLICE_PORT_INSET = 14

export type SpliceOrientation = 'vertical' | 'horizontal'
export type SpliceSide = 'left' | 'right' | 'top' | 'bottom'

export interface SplicePortCounts {
  inCount: number
  outCount: number
}

export interface SpliceNodePlan {
  orientation: SpliceOrientation
  sideCounts: Record<SpliceSide, number>
}

export interface SplicePoint {
  x: number
  y: number
}

export interface SplicePortMark extends SplicePoint {
  side: SpliceSide
}

export interface SpliceBusGeometry {
  orientation: SpliceOrientation
  /** 母线柱左 / 右边界（相对节点左上角）。 */
  barX: number
  barRight: number
  barMid: number
  bodyTop: number
  bodyBottom: number
  bodyHeight: number
  centerX: number
  centerY: number
  /** 四个方向各自的端口坐标（相对节点左上角）。 */
  sides: Record<SpliceSide, SplicePoint[]>
  /** 兼容旧调用：左右两侧端口的 y 列表。 */
  inPortsY: number[]
  outPortsY: number[]
}

/**
 * 按两侧端口数算并接点节点高度。
 * 至少保留原来的 44px；端口越多柱体越高，避免相邻元件压住端口。
 */
export function spliceBusHeight(inCount: number, outCount: number): number {
  const maxPorts = Math.max(1, inCount, outCount)
  const bodyHeight = (maxPorts - 1) * SPLICE_PORT_GAP + SPLICE_PORT_INSET * 2
  return Math.max(BOARD_SPLICE_H, SPLICE_BODY_TOP + bodyHeight + SPLICE_BODY_BOTTOM_PAD)
}

function distribute(count: number, start: number, end: number, gapCap = SPLICE_PORT_GAP): number[] {
  if (count <= 0) return []
  if (count === 1) return [(start + end) / 2]
  const span = Math.max(0, end - start)
  const gap = Math.min(gapCap, Math.max(6, span / (count - 1)))
  const total = (count - 1) * gap
  const mid = (start + end) / 2
  return Array.from({ length: count }, (_, index) => mid - total / 2 + index * gap)
}

/** 给定节点尺寸与四侧端口数，算出母线柱、端口和标签几何。 */
export function spliceNodeGeometry(
  width: number,
  height: number,
  plan: SpliceNodePlan
): SpliceBusGeometry {
  const horizontal = plan.orientation === 'horizontal'
  if (horizontal) {
    const bodyHeight = SPLICE_BAR_W
    const bodyTop = Math.max(12, (height - bodyHeight) / 2)
    const bodyBottom = bodyTop + bodyHeight
    const centerY = (bodyTop + bodyBottom) / 2
    const maxPorts = Math.max(1, plan.sideCounts.top, plan.sideCounts.bottom)
    const maxSpan = Math.max(28, width - 28)
    const bodyWidth = Math.min(maxSpan, Math.max(SPLICE_BAR_W + 24, (maxPorts - 1) * SPLICE_PORT_GAP + SPLICE_BAR_W))
    const barX = (width - bodyWidth) / 2
    const barRight = barX + bodyWidth
    const centerX = width / 2
    const topXs = distribute(plan.sideCounts.top, barX + 6, barRight - 6, 20)
    const bottomXs = distribute(plan.sideCounts.bottom, barX + 6, barRight - 6, 20)
    const sideYs = (count: number) => distribute(count, bodyTop + 4, bodyBottom - 4, 10)
    const leftYs = sideYs(plan.sideCounts.left)
    const rightYs = sideYs(plan.sideCounts.right)
    const sides: Record<SpliceSide, SplicePoint[]> = {
      left: leftYs.map((y) => ({ x: barX, y })),
      right: rightYs.map((y) => ({ x: barRight, y })),
      top: topXs.map((x) => ({ x, y: bodyTop })),
      bottom: bottomXs.map((x) => ({ x, y: bodyBottom }))
    }
    return {
      orientation: 'horizontal',
      barX,
      barRight,
      barMid: centerX,
      bodyTop,
      bodyBottom,
      bodyHeight,
      centerX,
      centerY,
      sides,
      inPortsY: leftYs,
      outPortsY: rightYs
    }
  }
  const barX = width / 2 - SPLICE_BAR_W / 2
  const barRight = barX + SPLICE_BAR_W
  const bodyTop = SPLICE_BODY_TOP
  const bodyBottom = Math.max(bodyTop + 12, height - SPLICE_BODY_BOTTOM_PAD)
  const bodyHeight = bodyBottom - bodyTop
  const centerY = (bodyTop + bodyBottom) / 2
  const centerX = width / 2
  const sideYs = (count: number) => distribute(count, bodyTop + 6, bodyBottom - 6, SPLICE_PORT_GAP)
  const leftYs = sideYs(plan.sideCounts.left)
  const rightYs = sideYs(plan.sideCounts.right)
  const capXs = (count: number) => distribute(count, barX + 4, barRight - 4, 10)
  const sides: Record<SpliceSide, SplicePoint[]> = {
    left: leftYs.map((y) => ({ x: barX, y })),
    right: rightYs.map((y) => ({ x: barRight, y })),
    top: capXs(plan.sideCounts.top).map((x) => ({ x, y: bodyTop })),
    bottom: capXs(plan.sideCounts.bottom).map((x) => ({ x, y: bodyBottom }))
  }
  return {
    orientation: 'vertical',
    barX,
    barRight,
    barMid: centerX,
    bodyTop,
    bodyBottom,
    bodyHeight,
    centerX,
    centerY,
    sides,
    inPortsY: leftYs,
    outPortsY: rightYs
  }
}

/** 兼容旧调用：只给左右两侧端口数，默认竖向母线柱。 */
export function spliceBusGeometry(
  width: number,
  height: number,
  inCount: number,
  outCount: number,
  orientation: SpliceOrientation = 'vertical'
): SpliceBusGeometry {
  return spliceNodeGeometry(width, height, {
    orientation,
    sideCounts: { left: inCount, right: outCount, top: 0, bottom: 0 }
  })
}

export function splicePortMarks(geo: SpliceBusGeometry): SplicePortMark[] {
  const marks: SplicePortMark[] = []
  for (const side of ['left', 'right', 'top', 'bottom'] as const) {
    for (const point of geo.sides[side]) marks.push({ ...point, side })
  }
  return marks
}

/** 按导线方向统计每个并接点的入/出端口数（终点落在并接点 = 入，起点落在并接点 = 出）。 */
export function countSplicePorts(
  spliceIds: string[],
  wires: { from: { nodeKey: string }; to: { nodeKey: string } }[]
): Map<string, SplicePortCounts> {
  const counts = new Map<string, SplicePortCounts>()
  for (const id of spliceIds) counts.set(id, { inCount: 0, outCount: 0 })
  for (const item of wires) {
    if (item.from.nodeKey.startsWith('node:')) {
      const entry = counts.get(item.from.nodeKey.slice(5))
      if (entry) entry.outCount += 1
    }
    if (item.to.nodeKey.startsWith('node:')) {
      const entry = counts.get(item.to.nodeKey.slice(5))
      if (entry) entry.inCount += 1
    }
  }
  return counts
}

export interface SplicePortAssignment {
  side: SpliceSide
  index: number
  counts: SplicePortCounts
  orientation: SpliceOrientation
  sideCounts: Record<SpliceSide, number>
}

export interface SplicePortLinkInput {
  key: string
  from: { nodeKey: string; pin?: string }
  to: { nodeKey: string; pin?: string }
}

export interface SplicePortPlan {
  /** `${edgeKey}\0${from|to}` → 这条线在并接点占哪个端口。 */
  byEnd: Map<string, SplicePortAssignment>
  /** 并接点 key → 右侧出线（起点落在并接点）按端口从上到下排列的导线 key。 */
  outgoing: Map<string, string[]>
  /** 并接点 key → 当前朝向与四侧端口数（给节点绘制使用）。 */
  nodes: Map<string, SpliceNodePlan>
}

export function spliceEndKey(edgeKey: string, end: 'from' | 'to'): string {
  return `${edgeKey}\u0000${end}`
}

function centerOf(node: BoardNode, pos: { x: number; y: number }): SplicePoint {
  return { x: pos.x + node.width / 2, y: pos.y + node.height / 2 }
}

function endpointAnchorY(
  node: BoardNode,
  pos: { x: number; y: number },
  pin: string | undefined
): number {
  if (node.kind === 'connector' || node.kind === 'device') {
    const idx = Math.max(0, node.rows.findIndex((row) => row.pin === pin))
    return pos.y + BOARD_HEADER_H + idx * BOARD_ROW_H + BOARD_ROW_H / 2
  }
  if (node.kind === 'splice' || node.kind === 'fuse') return pos.y + node.height / 2
  return pos.y
}

/**
 * 端口落在哪一侧：主轴方向（竖向柱看左右、横向排看上下）优先，
 * 只有目标真正落在正交方向的投影范围内时才从端部接出。
 * 直接按 |dx| / |dy| 比大小会把「右下方很远的接插件」误分到下边，看起来像母线方向乱跳。
 */
function sideForTarget(
  node: BoardNode,
  pos: { x: number; y: number },
  target: { x: number; y: number },
  orientation: SpliceOrientation
): SpliceSide {
  if (orientation === 'vertical') {
    if (target.x < pos.x) return 'left'
    if (target.x > pos.x + node.width) return 'right'
    return target.y >= pos.y + node.height / 2 ? 'bottom' : 'top'
  }
  if (target.y < pos.y) return 'top'
  if (target.y > pos.y + node.height) return 'bottom'
  return target.x >= pos.x + node.width / 2 ? 'right' : 'left'
}

function emptySideCounts(): Record<SpliceSide, number> {
  return { left: 0, right: 0, top: 0, bottom: 0 }
}

/**
 * 端口分派：先按相邻节点相对位置投票决定并接点朝向（左右为主→竖向柱，上下为主→横向排），
 * 再按「主轴优先」把每条线的端点落到对应侧，同侧按对端坐标升序排，减少交叉。
 */
export function planSplicePorts(
  links: SplicePortLinkInput[],
  byKey: Map<string, BoardNode>,
  positions: Record<string, { x: number; y: number }>
): SplicePortPlan {
  const votes = new Map<string, { vertical: number; horizontal: number }>()
  for (const node of byKey.values()) {
    if (node.kind === 'splice') votes.set(node.key, { vertical: 0, horizontal: 0 })
  }
  interface SpliceEntry {
    nodeKey: string
    side: SpliceSide
    end: 'from' | 'to'
    edgeKey: string
    otherX: number
    otherY: number
  }
  interface RawEntry {
    nodeKey: string
    node: BoardNode
    pos: { x: number; y: number }
    target: SplicePoint
    end: 'from' | 'to'
    edgeKey: string
    otherX: number
    otherY: number
  }
  const raw: RawEntry[] = []
  for (const link of links) {
    if (link.from.nodeKey === link.to.nodeKey) continue
    const aNode = byKey.get(link.from.nodeKey)
    const bNode = byKey.get(link.to.nodeKey)
    const aPos = positions[link.from.nodeKey]
    const bPos = positions[link.to.nodeKey]
    if (!aNode || !bNode || !aPos || !bPos) continue
    if (aNode.kind === 'splice') {
      const sc = centerOf(aNode, aPos)
      const oc = centerOf(bNode, bPos)
      const dx = oc.x - sc.x
      const dy = oc.y - sc.y
      const vote = votes.get(aNode.key)
      if (vote) {
        if (Math.abs(dy) > Math.abs(dx)) vote.vertical += 1
        else vote.horizontal += 1
      }
      raw.push({
        nodeKey: aNode.key,
        node: aNode,
        pos: aPos,
        target: oc,
        end: 'from',
        edgeKey: link.key,
        otherX: oc.x,
        otherY: endpointAnchorY(bNode, bPos, link.to.pin)
      })
    }
    if (bNode.kind === 'splice') {
      const sc = centerOf(bNode, bPos)
      const ac = centerOf(aNode, aPos)
      const dx = ac.x - sc.x
      const dy = ac.y - sc.y
      const vote = votes.get(bNode.key)
      if (vote) {
        if (Math.abs(dy) > Math.abs(dx)) vote.vertical += 1
        else vote.horizontal += 1
      }
      raw.push({
        nodeKey: bNode.key,
        node: bNode,
        pos: bPos,
        target: ac,
        end: 'to',
        edgeKey: link.key,
        otherX: ac.x,
        otherY: endpointAnchorY(aNode, aPos, link.from.pin)
      })
    }
  }
  const nodes = new Map<string, SpliceNodePlan>()
  const orientationOf = (key: string): SpliceOrientation => {
    const vote = votes.get(key) ?? { vertical: 0, horizontal: 0 }
    return vote.vertical > vote.horizontal ? 'horizontal' : 'vertical'
  }
  for (const node of byKey.values()) {
    if (node.kind !== 'splice') continue
    nodes.set(node.key, { orientation: orientationOf(node.key), sideCounts: emptySideCounts() })
  }
  const groups = new Map<string, { nodeKey: string; side: SpliceSide; list: SpliceEntry[] }>()
  const groupOf = (nodeKey: string, side: SpliceSide) => {
    const key = `${nodeKey}\u0000${side}`
    let group = groups.get(key)
    if (!group) {
      group = { nodeKey, side, list: [] }
      groups.set(key, group)
    }
    return group
  }
  for (const entry of raw) {
    const side = sideForTarget(entry.node, entry.pos, entry.target, orientationOf(entry.nodeKey))
    groupOf(entry.nodeKey, side).list.push({
      nodeKey: entry.nodeKey,
      side,
      end: entry.end,
      edgeKey: entry.edgeKey,
      otherX: entry.otherX,
      otherY: entry.otherY
    })
  }
  for (const group of groups.values()) {
    const byY = group.side === 'left' || group.side === 'right'
    group.list.sort((x, y) =>
      byY
        ? x.otherY - y.otherY || x.edgeKey.localeCompare(y.edgeKey)
        : x.otherX - y.otherX || x.edgeKey.localeCompare(y.edgeKey)
    )
    const plan = nodes.get(group.nodeKey)
    if (plan) plan.sideCounts[group.side] = group.list.length
  }
  const byEnd = new Map<string, SplicePortAssignment>()
  const outgoing = new Map<string, string[]>()
  for (const group of groups.values()) {
    const plan = nodes.get(group.nodeKey) ?? {
      orientation: 'vertical' as const,
      sideCounts: emptySideCounts()
    }
    const counts: SplicePortCounts = {
      inCount: 0,
      outCount: 0
    }
    for (const item of group.list) {
      if (item.end === 'to') counts.inCount += 1
      else counts.outCount += 1
    }
    group.list.forEach((entry, index) => {
      byEnd.set(spliceEndKey(entry.edgeKey, entry.end), {
        side: group.side,
        index,
        counts: group.nodeKey ? (byKey.get(group.nodeKey)?.splicePorts ?? counts) : counts,
        orientation: plan.orientation,
        sideCounts: plan.sideCounts
      })
    })
    if (group.side === 'right') {
      const rightOutgoing = group.list.filter((entry) => entry.end === 'from').map((entry) => entry.edgeKey)
      if (rightOutgoing.length > 0) outgoing.set(group.nodeKey, rightOutgoing)
    }
  }
  return { byEnd, outgoing, nodes }
}

export interface SpliceBusAnchorItem {
  input: { key: string }
  a: { point: { x: number; y: number } }
  b: { point: { x: number; y: number }; axis: 'h' | 'v' }
}

/** 给每个并接点的多根右向出线分配独占通道（靠上的出线走靠右的通道）。 */
export function planSpliceBusChannels(
  outgoing: Iterable<string[]>,
  itemByKey: Map<string, SpliceBusAnchorItem>,
  lead: number
): Map<string, number> {
  const busChannelOf = new Map<string, number>()
  for (const edgeKeys of outgoing) {
    if (edgeKeys.length < 2) continue
    const rightItems = edgeKeys
      .map((key) => itemByKey.get(key))
      .filter(
        (item): item is SpliceBusAnchorItem =>
          item
            ? item.b.axis === 'h' && item.b.point.x > item.a.point.x + 1
            : false
      )
    if (rightItems.length < 2) continue
    const nearestTargetX = Math.min(...rightItems.map((item) => item.b.point.x))
    const channels = spliceBusChannelXs(
      rightItems[0].a.point.x,
      nearestTargetX,
      rightItems.length,
      lead
    )
    rightItems.forEach((item, order) => busChannelOf.set(item.input.key, channels[order]))
  }
  return busChannelOf
}

/**
 * 并接点多根出线各自的竖向通道 x：从母线右侧 lead 处开始，
 * 到最近目标左侧 26px 为止；端口从上到下、通道从右到左反排。
 */
export function spliceBusChannelXs(
  portX: number,
  nearestTargetX: number,
  count: number,
  lead: number
): number[] {
  if (count <= 0) return []
  const startX = portX + lead
  if (count === 1) return [startX]
  const endLimit = nearestTargetX - 26
  const step = Math.min(18, Math.max(0, (endLimit - startX) / (count - 1)))
  return Array.from({ length: count }, (_, order) => startX + (count - 1 - order) * step)
}
