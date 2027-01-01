/**
 * 线束图结构编辑：新增下级节点时的就近落位。
 *
 * 以前新增分支点没有人工坐标，会落到旧自动布局 / 邻居均值的位置（经常离上级很远）。
 * 这里按上级当前在画板上的中心与尺寸，取紧贴上级四侧的位置，并避开已有节点；
 * 结果写进 layoutPositions，让新节点一出现就在上级旁边。
 */

export interface PlacementBox {
  key: string
  x: number
  y: number
  w: number
  h: number
}

export interface PlacementParent {
  key: string
  /** connector / branch / splice / ground / float */
  kind: string
  cx: number
  cy: number
  w: number
  h: number
}

export interface PlacementPoint {
  x: number
  y: number
}

/** 新节点与上级边缘之间的最小空隙（px）。 */
const GAP = 34
/** 判断是否撞到其它节点时额外留的呼吸空间（px）。 */
const PAD = 14

function overlaps(
  center: PlacementPoint,
  size: number,
  box: PlacementBox
): boolean {
  const half = size / 2 + PAD
  const left = center.x - half
  const right = center.x + half
  const top = center.y - half
  const bottom = center.y + half
  return !(
    right <= box.x - PAD ||
    left >= box.x + box.w + PAD ||
    bottom <= box.y - PAD ||
    top >= box.y + box.h + PAD
  )
}

function collisionCount(candidate: PlacementPoint, size: number, siblings: PlacementBox[]): number {
  let count = 0
  for (const box of siblings) {
    if (overlaps(candidate, size, box)) count += 1
  }
  return count
}

/**
 * 给新分支点找上级旁边的落点。
 * 优先放在上级正下方，被挡住时依次试右、左、上；四个方向都挤时选碰撞最少的那一个。
 */
export function placeNewChildNear(
  parent: PlacementParent,
  siblings: PlacementBox[],
  childSize: number
): PlacementPoint {
  const half = parent
  const childHalf = childSize / 2
  const baseGap = GAP + childHalf
  const candidates: PlacementPoint[] = [
    { x: parent.cx, y: parent.cy + half.h / 2 + baseGap },
    { x: parent.cx + half.w / 2 + baseGap, y: parent.cy },
    { x: parent.cx - half.w / 2 - baseGap, y: parent.cy },
    { x: parent.cx, y: parent.cy - half.h / 2 - baseGap }
  ]
  const others = siblings.filter((box) => box.key !== parent.key)
  let best = candidates[0]
  let bestCount = collisionCount(best, childSize, others)
  for (const candidate of candidates) {
    const count = collisionCount(candidate, childSize, others)
    if (count === 0) return candidate
    if (count < bestCount) {
      best = candidate
      bestCount = count
    }
  }
  return best
}
