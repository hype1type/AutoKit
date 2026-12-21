/**
 * 并接点「总线柱」几何（方案 A）：把汇聚点展开成一条带独立端口的竖向小母线。
 *
 * 入线（导线终点落在并接点）从左侧端口进，出线（导线起点落在并接点）从右侧端口出。
 * 这里的纯函数同时给模型算节点高度、给路由器算锚点、给节点组件画端口，避免三处
 * 各自算一套坐标导致端口和线头对不上。
 */
import type { BoardNode } from './schematicBoard'
import { BOARD_HEADER_H, BOARD_ROW_H, BOARD_SPLICE_H } from './schematicBoardKeys'

export const SPLICE_BAR_W = 28
export const SPLICE_PORT_GAP = 24
export const SPLICE_BODY_TOP = 14
export const SPLICE_BODY_BOTTOM_PAD = 20
/** 端口离母线柱上下边的留白。 */
const SPLICE_PORT_INSET = 14

export interface SplicePortCounts {
  inCount: number
  outCount: number
}

export interface SpliceBusGeometry {
  /** 母线柱左 / 右边界（相对节点左上角）。 */
  barX: number
  barRight: number
  barMid: number
  bodyTop: number
  bodyBottom: number
  bodyHeight: number
  centerY: number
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

/** 给定节点尺寸与两侧端口数，算出母线柱、端口和标签的几何。 */
export function spliceBusGeometry(
  width: number,
  height: number,
  inCount: number,
  outCount: number
): SpliceBusGeometry {
  const barX = width / 2 - SPLICE_BAR_W / 2
  const barRight = barX + SPLICE_BAR_W
  const bodyTop = SPLICE_BODY_TOP
  const bodyBottom = Math.max(bodyTop + 12, height - SPLICE_BODY_BOTTOM_PAD)
  const bodyHeight = bodyBottom - bodyTop
  const centerY = (bodyTop + bodyBottom) / 2
  const portsY = (count: number): number[] => {
    if (count <= 0) return []
    const gap =
      count > 1
        ? Math.min(SPLICE_PORT_GAP, Math.max(8, (bodyHeight - 12) / (count - 1)))
        : 0
    const span = (count - 1) * gap
    const start = centerY - span / 2
    return Array.from({ length: count }, (_, index) => start + index * gap)
  }
  return {
    barX,
    barRight,
    barMid: width / 2,
    bodyTop,
    bodyBottom,
    bodyHeight,
    centerY,
    inPortsY: portsY(inCount),
    outPortsY: portsY(outCount)
  }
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
  side: 'in' | 'out'
  index: number
  counts: SplicePortCounts
}

export interface SplicePortLinkInput {
  key: string
  from: { nodeKey: string; pin?: string }
  to: { nodeKey: string; pin?: string }
}

export interface SplicePortPlan {
  /** `${edgeKey}\0${from|to}` → 这条线在并接点该占哪个端口。 */
  byEnd: Map<string, SplicePortAssignment>
  /** 并接点 key → 右侧出线按端口从上到下排列的导线 key。 */
  outgoing: Map<string, string[]>
}

export function spliceEndKey(edgeKey: string, end: 'from' | 'to'): string {
  return `${edgeKey}\u0000${end}`
}

function endpointAnchorY(
  node: BoardNode,
  pos: { x: number; y: number },
  pin: string | undefined
): number {
  if (node.kind === 'connector') {
    const idx = Math.max(0, node.rows.findIndex((row) => row.pin === pin))
    return pos.y + BOARD_HEADER_H + idx * BOARD_ROW_H + BOARD_ROW_H / 2
  }
  if (node.kind === 'splice' || node.kind === 'fuse') return pos.y + node.height / 2
  return pos.y
}

/**
 * 方案 A 的端口分派：入线（终点落在并接点）走左侧，出线（起点落在并接点）走右侧；
 * 同侧按对端锚点 y 升序排，端口从上到下对应目标从上到下，出线通道反排时不会互相交叉。
 */
export function planSplicePorts(
  links: SplicePortLinkInput[],
  byKey: Map<string, BoardNode>,
  positions: Record<string, { x: number; y: number }>
): SplicePortPlan {
  interface SpliceEntry {
    edgeKey: string
    end: 'from' | 'to'
    otherY: number
  }
  const groups = new Map<string, { nodeKey: string; side: 'in' | 'out'; list: SpliceEntry[] }>()
  const groupOf = (nodeKey: string, side: 'in' | 'out') => {
    const key = `${nodeKey}\u0000${side}`
    let group = groups.get(key)
    if (!group) {
      group = { nodeKey, side, list: [] }
      groups.set(key, group)
    }
    return group
  }
  for (const link of links) {
    if (link.from.nodeKey === link.to.nodeKey) continue
    const aNode = byKey.get(link.from.nodeKey)
    const bNode = byKey.get(link.to.nodeKey)
    const aPos = positions[link.from.nodeKey]
    const bPos = positions[link.to.nodeKey]
    if (!aNode || !bNode || !aPos || !bPos) continue
    if (aNode.kind === 'splice') {
      groupOf(link.from.nodeKey, 'out').list.push({
        edgeKey: link.key,
        end: 'from',
        otherY: endpointAnchorY(bNode, bPos, link.to.pin)
      })
    }
    if (bNode.kind === 'splice') {
      groupOf(link.to.nodeKey, 'in').list.push({
        edgeKey: link.key,
        end: 'to',
        otherY: endpointAnchorY(aNode, aPos, link.from.pin)
      })
    }
  }
  for (const group of groups.values()) {
    group.list.sort((x, y) => x.otherY - y.otherY || x.edgeKey.localeCompare(y.edgeKey))
  }
  const countsBySplice = new Map<string, SplicePortCounts>()
  for (const node of byKey.values()) {
    if (node.kind !== 'splice') continue
    countsBySplice.set(node.key, {
      inCount: groups.get(`${node.key}\u0000in`)?.list.length ?? 0,
      outCount: groups.get(`${node.key}\u0000out`)?.list.length ?? 0
    })
  }
  const byEnd = new Map<string, SplicePortAssignment>()
  const outgoing = new Map<string, string[]>()
  for (const group of groups.values()) {
    const counts = countsBySplice.get(group.nodeKey) ?? { inCount: 0, outCount: 0 }
    group.list.forEach((entry, index) => {
      byEnd.set(spliceEndKey(entry.edgeKey, entry.end), { side: group.side, index, counts })
    })
    if (group.side === 'out') outgoing.set(group.nodeKey, group.list.map((entry) => entry.edgeKey))
  }
  return { byEnd, outgoing }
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