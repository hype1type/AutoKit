/**
 * 线束图的命中测试：屏幕/世界坐标下的热区判定，只读 Board，不碰画布。
 */
import type { Board, BoardBranch, BoardFork, BoardHouse } from './boardModel'
import { TRUNK_W } from './boardMetrics'

/**
 * 点到二级（及以下）分支点的环了吗。
 *
 * 环只有 3.4 个世界单位，缩到 20% 时屏幕上两三个像素；所以容差和主干分支点同一套
 * （调用方按缩放放大），并且**环旁边的 `A1 60` 那行字也算热区** —— 缩小时字比环显眼。
 */
export function hitSideBranch(
  board: Board,
  x: number,
  y: number,
  tol = 8
): Board['sideBranches'][number] | null {
  for (const item of board.sideBranches) {
    if (Math.abs(x - item.x) <= tol && Math.abs(y - item.y) <= tol) return item
    if (x >= item.x - tol && x <= item.x + 26 + tol && Math.abs(y - item.y) <= tol) return item
  }
  return null
}

/**
 * 点中并接点了吗。热区把右边那行「S1 1→3」也包进来 —— 缩小时字比点显眼。
 */
export function hitSplice(board: Board, x: number, y: number, tol = 8): Board['splices'][number] | null {
  for (const item of board.splices) {
    if (!item.placed) continue
    const onDot = Math.abs(x - item.x) <= tol && Math.abs(y - item.y) <= tol
    // 名字那行字在点上方，也把它算进热区 —— 缩小时字比点显眼
    const onLabel = x >= item.x - 2 && x <= item.x + 64 && Math.abs(y - item.labelY) <= 7
    if (onDot || onLabel) return item
  }
  return null
}

/** 供组件做 hit-test 用：点到哪台护套了。 */
export function hitHouse(board: Board, x: number, y: number): BoardHouse | null {
  for (const house of board.houses) {
    if (x >= house.x && x <= house.x + house.w && y >= house.y && y <= house.y + house.h) return house
  }
  return null
}

/**
 * 点到分支点了吗：环上那一小块，或者右边「A 3·17」那串字。
 *
 * `tol` 是**世界坐标**下的容差，由调用方按缩放算。图上那个环只有 4.6 个世界单位，
 * 缩到 26% 时屏幕上不到 3 像素 —— 容差若写死在数据坐标里，缩着就点不中了。
 */
export function hitBranch(board: Board, x: number, y: number, tol = 8): BoardBranch | null {
  for (const item of board.branches) {
    if (Math.abs(x - item.x) <= tol && Math.abs(y - item.y) <= tol * 1.2) return item
    if (x >= item.x - tol && x <= item.x + 44 + tol && y >= item.y + 4 && y <= item.y + 14 + tol) return item
  }
  return null
}

/**
 * 点到「没画的那一支」的标记了吗：斜线 + 末端断口 + 那行字，整片都算热区。
 *
 * 这块热区在主干**上方**，和分支环（在主干上、字在下方）不重叠，所以先判这个、
 * 再判 `hitBranch` 也不会抢。
 */
export function hitFork(board: Board, x: number, y: number, tol = 10): BoardFork | null {
  for (const item of board.forks) {
    if (x >= item.x - tol && x <= item.x + 56 + tol && y >= item.y - 36 - tol && y <= item.y - 2) return item
  }
  return null
}

/** 主干在某个 x 处的笔宽（落点圆头要照着它长，不然会被粗束埋掉）。 */
export function runWidthAt(board: Board, x: number, y?: number): number {
  const hits = board.runs.filter((item) => x >= item.x1 - 0.5 && x <= item.x2 + 0.5)
  if (y !== undefined) {
    const near = hits.find((item) => Math.abs(item.y - y) <= Math.max(item.width / 2, 4))
    if (near !== undefined) return near.width
  }
  return hits[0]?.width ?? TRUNK_W
}

/**
 * 双击主干命中了哪一段。
 *
 * 插入分支点这件事只有图上知道「你点在哪」：树里只知道段长，不知道段长被画了多长。
 * 返回 `at` = 离段起点的 mm（按图上的比例换算，再夹在 10mm 与「段长 − 10mm」之间，
 * 免得在端口上插出一个零长度段）。
 */
export function hitRun(
  board: Board,
  x: number,
  y: number,
  tol = 6
): { run: Board['runs'][number]; at: number } | null {
  for (const run of board.runs) {
    const band = Math.max(run.width / 2 + tol, tol)
    if (x < run.x1 - tol || x > run.x2 + tol) continue
    if (Math.abs(y - run.y) > band) continue
    if (run.lenMm === null || run.lenMm <= 0) continue
    const span = run.x2 - run.x1
    const ratio = span <= 0 ? 0.5 : (x - run.x1) / span
    const at = Math.min(Math.max(Math.round(run.lenMm * ratio), 10), run.lenMm - 10)
    if (run.lenMm < 20) continue
    return { run, at }
  }
  return null
}
