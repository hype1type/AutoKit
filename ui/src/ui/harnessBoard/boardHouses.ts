/**
 * 接插件的落位与绘制几何：护套摆在哪、汇总线 / 吊线 / 端子线圆点坐标。
 */

import type { ConnectorRow } from '../../api/harness'
import { cavityCell, cavityGrid, orientGrid } from './housingTemplate'
import { CELL_H, CELL_W, DROP_MIN, FOOT_PAD, HEAD_H, HEAD_PAD, LINE_LEN, SCALE, STUB, TRUNK_Y } from './boardMetrics'
import { DEFAULT_SEG_MM } from '../harnessTree'
import { pinOffsets } from './boardFlow'
import type { BoardHouse, BoardPin, Placement } from './boardModel'

/**
 * 一条吊线画多长：**按段长等比**（`mm × SCALE`），只有短得放不下护套上方那行字时才兜住。
 *
 * `floor` 不是比例尺，是「再短也要留出这一块」。一级吊线用 `DROP_MIN`，二级分支下面
 * 还挂着环，所以传 `SIDE_DROP`。两处（给 `layoutUnder` 算第二层基线 y、`placeHouse`
 * 里画护套）**必须调同一个函数** —— 各写一遍就会错开一截，环和方块对不上。
 */
export function dropOf(mm: number | null, floor: number): number {
  return Math.max((mm ?? DEFAULT_SEG_MM) * SCALE, floor)
}

/**
 * 同一侧 N 台的横向档位：`0` = 分支点正上/正下方，`+k` = 右边第 k 层，`-k` = 左边第 k 层。
 *
 * 三台 → 中、右、左（用户要的「左边一个、右边一个、中间一个」）；
 * 两台 → 右、左（对称，正中留空）；五台 → 中、右、左、右二、左二。
 * 偶数时没有正中，是从右边起排 —— 图纸上分支点不会「偏着一台」。
 */
export function lanesOf(count: number): number[] {
  const lanes: number[] = []
  if (count % 2 === 1) lanes.push(0)
  let k = 1
  while (lanes.length < count) {
    lanes.push(k)
    if (lanes.length < count) lanes.push(-k)
    k += 1
  }
  return lanes
}

export function placeHouse(connector: ConnectorRow, placement: Placement, pins: BoardPin[]): BoardHouse {
  // `on` 是「串在主干上的件」：竖放、帘子从下缘出，和吊件同一套排法
  const vertical = placement.side !== 'left' && placement.side !== 'right'
  // 挂在哪条基线上：一级吊线是主干，二级分支是它上头那个子分支点
  const baseY = placement.baseY ?? TRUNK_Y
  const minDrop = placement.minDrop ?? DROP_MIN
  const base = cavityGrid(connector.cavities)
  const grid = orientGrid(base, vertical)
  const w = HEAD_PAD * 2 + grid.cols * CELL_W
  const h = HEAD_H + grid.rows * CELL_H + FOOT_PAD
  // 端子线只挂在**有线的孔**上：空置/预留孔不引线，帘子上也就不给它留槽 ——
  // 留槽会变成一串空档，汇总线还会多出一截没有线连着的黑线。
  // `slotOf` 把「第几个孔」映射到「帘子上的第几根线」，空孔是 -1。
  const slots: number[] = []
  const slotOf = pins.map((pin, i) => {
    if (pin.state !== '已用') return -1
    slots.push(i)
    return slots.length - 1
  })
  const { offsets, span } = pinOffsets(slots.length)
  const half = span / 2

  let x = 0
  let y = 0
  const dots: { x: number; y: number }[] = []
  let rail = { x1: placement.at, y1: baseY, x2: placement.at, y2: baseY }
  let drop: BoardHouse['drop'] = null
  let feed: BoardHouse['feed'] = null

  if (placement.side === 'left') {
    x = placement.at - LINE_LEN - STUB - w
    y = baseY - h / 2
    for (const offset of offsets) dots.push({ x: placement.at - LINE_LEN, y: baseY - half + offset })
    rail = { x1: placement.at, y1: dots[0]?.y ?? baseY, x2: placement.at, y2: dots[dots.length - 1]?.y ?? baseY }
  } else if (placement.side === 'right') {
    x = placement.at + LINE_LEN + STUB
    y = baseY - h / 2
    for (const offset of offsets) dots.push({ x: placement.at + LINE_LEN, y: baseY - half + offset })
    rail = { x1: placement.at, y1: dots[0]?.y ?? baseY, x2: placement.at, y2: dots[dots.length - 1]?.y ?? baseY }
  } else if (placement.side === 'on') {
    /*
     * 串在主干上的件（件连件的中转台）：方块**骑在主干线上**，帘子从它的下缘出。
     *
     * 以前这种件根本画不出来：主干只沿「非接插件」走，一遇到接插件就停，它后面的
     * 节点整棵消失 —— 图上只剩前面一两台，看起来就是「画不出来」。现在方块盖住
     * 主干那一小段（绘制顺序：主干先画、方块后画），视觉上正好是「束进方块、对面出来」。
     */
    x = placement.at - w / 2
    y = baseY - h / 2
    const railY = baseY + h / 2 + STUB + LINE_LEN
    const dotY = railY - LINE_LEN
    for (const offset of offsets) dots.push({ x: placement.at - half + offset, y: dotY })
    rail = {
      x1: dots[0]?.x ?? placement.at,
      y1: railY,
      x2: dots[dots.length - 1]?.x ?? placement.at,
      y2: railY
    }
  } else {
    const away = dropOf(placement.mm, minDrop)
    const railY = placement.side === 'up' ? baseY - away : baseY + away
    const dotY = placement.side === 'up' ? railY - LINE_LEN : railY + LINE_LEN
    x = placement.at - w / 2
    y = placement.side === 'up' ? dotY - STUB - h : dotY + STUB
    for (const offset of offsets) dots.push({ x: placement.at - half + offset, y: dotY })
    rail = { x1: dots[0]?.x ?? placement.at, y1: railY, x2: dots[dots.length - 1]?.x ?? placement.at, y2: railY }
    /*
     * 竖线从哪儿起：第一台直接从基线（分支点）垂下；同一个点上同侧的第二台起，
     * 从基线外 `FEED_GAP` 处的横线垂下 —— 所以 `drop.y2` 也跟着抬/降到那儿。
     */
    const footY = placement.feedY ?? baseY
    drop = { x: placement.at, y1: railY, y2: footY, text: String(placement.mm ?? '') }
    const origin = placement.feedX ?? placement.at
    if (Math.abs(origin - placement.at) > 0.5) {
      feed = { x1: origin, y1: footY, x2: placement.at, y2: footY }
    }
  }

  return {
    id: connector.id,
    code: connector.code,
    name: connector.name ?? '',
    model: connector.model,
    cavities: connector.cavities,
    grid,
    pins,
    slotOf,
    hit: null,
    only: false,
    side: placement.side,
    gender: connector.role === '插头' ? 'male' : connector.role === '插座' ? 'female' : null,
    x,
    y,
    w,
    h,
    dots,
    rail,
    drop,
    feed,
    baseY,
    trunkX: placement.at
  }
}

/**
 * 「只看这条回路」：把这一台的汇总线收到命中孔那一段 —— **但绝不越过挂点**。
 *
 * 收的原因是汇总线按**所有已用孔**排，只有一根孔命中时它两头各留一大截空线，
 * 图上看着就是「端子线的汇合点还接着别的线」。
 *
 * 不能做的是把挂点挪过来。线束的物理走法是「孔 → 汇总线 → 挂点 → 主干」，
 * 挂点由结构定（`drop.x` / 主干上的 `placement.at`），视图过滤只该**去掉不在回路上的孔**，
 * 不该重新布线。所以汇总线至少要跨到挂点：命中孔偏在一头时，中间那条横线正是真实的折弯；
 * 把它拉直成「孔直落主干」，就是凭空改了走线。
 */
export function trimHouse(house: BoardHouse): void {
  const hit = house.hit
  if (hit === null) return
  const slots: number[] = []
  for (let i = 0; i < hit.length; i += 1) {
    if (!hit[i]) continue
    const slot = house.slotOf[i] ?? -1
    if (slot >= 0) slots.push(slot)
  }
  if (slots.length === 0) return
  const first = house.dots[Math.min(...slots)]
  const last = house.dots[Math.max(...slots)]
  if (first === undefined || last === undefined) return
  if (house.side !== 'left' && house.side !== 'right') {
    // 汇总线是横的：x 范围要含挂点（`drop.x`）。串在主干上的件没有吊线，方块自己盖住主干
    const xs = house.drop === null ? [first.x, last.x] : [first.x, last.x, house.drop.x]
    house.rail = {
      x1: Math.min(...xs),
      y1: house.rail.y1,
      x2: Math.max(...xs),
      y2: house.rail.y1
    }
  } else {
    // 汇总线是竖的：y 范围要含所在车道基线（`baseY`），否则端子线横过去落在半空
    const ys = [first.y, last.y, house.baseY]
    house.rail = {
      x1: house.rail.x1,
      y1: Math.min(...ys),
      x2: house.rail.x1,
      y2: Math.max(...ys)
    }
  }
}

/** 孔在护套里的格子位置（画孔位用）。 */
export function cellOf(house: BoardHouse, index: number): { col: number; row: number } {
  return cavityCell(house.grid, index)
}

