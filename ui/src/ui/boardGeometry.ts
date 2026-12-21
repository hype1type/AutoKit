import type { BoardNode } from './schematicBoard'
import type { BoardPoint, BoardPositions, RenderedBoardEdge } from './schematicBoardLayout'

export function clonePositions(source: BoardPositions): BoardPositions {
  const out: BoardPositions = {}
  for (const [key, point] of Object.entries(source)) out[key] = { x: point.x, y: point.y }
  return out
}

/** 元件中心点（世界坐标）；没有保存坐标时返回 null。 */
export function nodeCenterPoint(node: BoardNode | undefined, pos: BoardPoint | undefined): BoardPoint | null {
  if (!node || !pos) return null
  return { x: pos.x + node.width / 2, y: pos.y + node.height / 2 }
}

/** 导线走线外包框的中心，用于搜索定位后把这条线移到视口中间。 */
export function edgeCenterPoint(edge: RenderedBoardEdge): BoardPoint {
  if (edge.points.length === 0) return edge.labelPoint
  let x1 = Number.POSITIVE_INFINITY
  let y1 = Number.POSITIVE_INFINITY
  let x2 = Number.NEGATIVE_INFINITY
  let y2 = Number.NEGATIVE_INFINITY
  for (const point of edge.points) {
    x1 = Math.min(x1, point.x)
    y1 = Math.min(y1, point.y)
    x2 = Math.max(x2, point.x)
    y2 = Math.max(y2, point.y)
  }
  return { x: (x1 + x2) / 2, y: (y1 + y2) / 2 }
}

/** 当前视图选中（且未锁定）元件的世界坐标矩形列表，供对齐 / 等距使用。 */
export function selectedNodeRects(
  nodes: BoardNode[],
  positions: BoardPositions,
  selectedKeys: string[],
  lockedKeys: Set<string>
): { key: string; x: number; y: number; width: number; height: number }[] {
  const want = new Set(selectedKeys)
  const out: { key: string; x: number; y: number; width: number; height: number }[] = []
  for (const node of nodes) {
    if (!want.has(node.key) || lockedKeys.has(node.key)) continue
    const pos = positions[node.key]
    if (!pos) continue
    out.push({ key: node.key, x: pos.x, y: pos.y, width: node.width, height: node.height })
  }
  return out
}