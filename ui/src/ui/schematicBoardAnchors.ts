/**
 * 原理图节点的出线锚点：接插件 / 独立器件按端口行高、并接点按总线柱四侧端口、保险丝与搭铁点按固定边。
 * 纯几何计算，供路由器使用。
 */
import type { BoardNode } from './schematicBoard'
import { BOARD_HEADER_H, BOARD_ROW_H } from './schematicBoardKeys'
import { spliceNodeGeometry, type SplicePortAssignment } from './schematicBoardSplice'
import type { BoardPoint } from './schematicBoardLayout'

export interface Anchor {
  point: BoardPoint
  axis: 'h' | 'v'
  /** 从节点内部朝外的方向：水平 ±1，垂直 ±1。 */
  dir: 1 | -1
  /** 第一次拐弯离节点边缘的距离；接插件留得更宽，拐角不贴脸。 */
  lead: number
}

/** 接插件出线后的第一拐角留白；原来的 26px 贴着本体，看起来像线挂在引脚边上拐弯。 */
const CONNECTOR_LEAD = 44
export const PART_LEAD = 34
const GROUND_LEAD = 26

export function anchorFor(
  node: BoardNode,
  pos: BoardPoint,
  pin: string | undefined,
  towardX: number,
  splicePort?: SplicePortAssignment
): Anchor {
  if (node.kind === 'connector' || node.kind === 'device') {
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
    // 并接点按实际走线方向分到 left / right / top / bottom 四侧端口。
    const orientation = splicePort?.orientation ?? 'vertical'
    const sideCounts = splicePort?.sideCounts ?? {
      left: node.splicePorts?.inCount ?? 1,
      right: node.splicePorts?.outCount ?? 1,
      top: 0,
      bottom: 0
    }
    const geo = spliceNodeGeometry(node.width, node.height, { orientation, sideCounts })
    const side = splicePort?.side ?? (towardX < pos.x + node.width / 2 ? 'left' : 'right')
    const points = geo.sides[side]
    const index = Math.min(Math.max(0, splicePort?.index ?? 0), Math.max(0, points.length - 1))
    const point = points[index] ?? { x: geo.centerX, y: geo.centerY }
    const horizontal = side === 'left' || side === 'right'
    return {
      point: { x: pos.x + point.x, y: pos.y + point.y },
      axis: horizontal ? 'h' : 'v',
      dir: side === 'left' || side === 'top' ? -1 : 1,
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
