/**
 * 分支点的四向接入分配（纯函数）。
 *
 * 分支点本身只是一个点，没有固定端口；如果每条边各自做最短正交走线，
 * 多条边容易一起贴到已有的水平主干上。这里按相邻节点相对分支点的方向，
 * 给每条边分配一个朝向（上 / 下 / 左 / 右），让对向两条能共线成十字、
 * 相邻方向各走各的，接入段再沿该方向垂直接入。
 */
export type RouteSide = 'left' | 'right' | 'up' | 'down'

export interface BranchIncident {
  edgeId: string
  /** 相邻端点（通常是另一端的出线口 / 分支点中心）的坐标。 */
  x: number
  y: number
}

const SIDES: RouteSide[] = ['left', 'right', 'up', 'down']
const DIRS: Record<RouteSide, { x: number; y: number }> = {
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
  up: { x: 0, y: -1 },
  down: { x: 0, y: 1 }
}

function sideCost(side: RouteSide, dx: number, dy: number, len: number): number {
  const dir = DIRS[side]
  // 1 - cos：正对方向为 0，反向为 2；对角方向按夹角平滑比较。
  return 1 - (dx * dir.x + dy * dir.y) / len
}

/**
 * 给同一个分支点下的每条边分配接入侧。
 * `taken` 是已占用的侧（例如先分配完的束边），新边优先只从剩下的侧里选，
 * 保证加入出线口连线不会反过来改变既有束边的走线。
 * 边数不超过可用侧数时穷举所有不重复分配（最多 24 种），选总方向代价最小的；
 * 超出的边允许复用代价最小的侧，保持结果确定。
 */
export function assignBranchSides(
  branch: { x: number; y: number },
  incidents: BranchIncident[],
  taken: RouteSide[] = []
): Map<string, RouteSide> {
  const result = new Map<string, RouteSide>()
  const valid = incidents
    .map((item) => ({
      item,
      dx: item.x - branch.x,
      dy: item.y - branch.y,
      len: Math.hypot(item.x - branch.x, item.y - branch.y)
    }))
    .filter((entry) => entry.len > 0.01)
  if (valid.length === 0) return result

  const freeSides = SIDES.filter((side) => !taken.includes(side))
  if (valid.length <= freeSides.length) {
    const order = [...valid].sort((a, b) => a.item.edgeId.localeCompare(b.item.edgeId))
    let bestCost = Infinity
    let best: Map<string, RouteSide> | null = null
    const pick: RouteSide[] = []
    const used = new Array(freeSides.length).fill(false)
    const search = (index: number, cost: number): void => {
      if (index === order.length) {
        if (cost < bestCost - 1e-9) {
          bestCost = cost
          best = new Map(order.map((entry, i) => [entry.item.edgeId, pick[i]]))
        }
        return
      }
      const entry = order[index]
      for (let s = 0; s < freeSides.length; s += 1) {
        if (used[s]) continue
        used[s] = true
        pick.push(freeSides[s])
        search(index + 1, cost + sideCost(freeSides[s], entry.dx, entry.dy, entry.len))
        pick.pop()
        used[s] = false
      }
    }
    search(0, 0)
    if (best !== null) return best
  }

  const fallbackSides = freeSides.length > 0 ? freeSides : SIDES
  for (const entry of valid) {
    let bestSide = fallbackSides[0]
    let bestCost = Infinity
    for (const side of fallbackSides) {
      const cost = sideCost(side, entry.dx, entry.dy, entry.len)
      if (cost < bestCost - 1e-9) {
        bestCost = cost
        bestSide = side
      }
    }
    result.set(entry.item.edgeId, bestSide)
  }
  return result
}
