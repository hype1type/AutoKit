/**
 * 线束图的模型层：把「接插件 + 孔位 + 导线 + 走向树」拼成一张能画的图。
 *
 * 四份数据本来就分开存（孔位按接插件分片、导线按线束分片、走向是一棵树），而画板要的
 * 只有一句话：**谁挂在主干的哪一头、每个孔上是什么线什么颜色**。这层聚合只做一次，
 * 绘制层因此不碰任何 api 类型。
 *
 * 坐标不进领域数据（`docs/harness-model.md` §8）：这里算出来的位置只是「这一版的布局」，
 * 将来存进 `ui_extra.json` 的也只有人摆过的那几个块，图的来源永远是树 + 孔位 + 导线。
 */
import type { ConnectorRow, PinSetRow, TreeDoc, TreeNodeRow, TreeSegmentRow, WireRow } from '../../api/harness'

import { cavityCell, cavityGrid, orientGrid, type Grid } from './housingTemplate'

/** 孔位格子（护套里孔与孔的间距）。绘制层要照着画格子，所以导出。 */
export const CELL_W = 30
export const CELL_H = 24
/** 护套标题条高度：编号 + 型号要写在孔位上方。 */
export const HEAD_H = 38
export const HEAD_PAD = 9
/** 端子线间距：所有接插件统一，不随护套宽窄变形。 */
const PIN_STEP = 20
/** 一列最多几根端子线；超过就拆列，列与列之间空一段。 */
const MAX_PER_COL = 8
const COL_GAP = 24
/** 端子线长度：统一，够放下最长的「21-1.5 白蓝」还有余量。 */
const LINE_LEN = 84
/** 圆点离护套的距离。 */
const STUB = 9
/** 上/下挂的最小垂直距离：护套 + 端子线 + 汇总线，再近就压到主干上。 */
const MIN_DROP = 260
/** 1 mm 画多少世界单位。段长是实际长度，图上按这个比例走。 */
const SCALE = 0.6
/** 主干所在的那条水平线。 */
export const TRUNK_Y = 600

export type BoardSide = 'left' | 'right' | 'up' | 'down'

/**
 * 画哪一块。
 *
 * 三档不是三张图，是同一条数据的三种取法（`docs/harness-board.md`）：总图整棵树，
 * 分支图切一个子树的切片，功能不是切结构而是标出「这个信号走到哪几根线」。
 * 坐标永远由树现算，所以「分支图」不需要单独一套布局，也就不存在拼接。
 */
export type BoardScope =
  | { kind: 'all' }
  | { kind: 'branch'; segment: string }
  | { kind: 'feature'; value: string }

export interface BoardPin {
  no: string
  state: string
  /** 线径 `mm² × 100`；空 = 没填。 */
  wire: number | null
  /** 这个孔上导线的颜色（中文色名，空 = 没接线）。 */
  color: string
  color2: string
  /** 信号名（`CAN_H` / `SPD`）与功能描述，功能视图按这两个筛。 */
  signal: string
  feature: string
}

export interface BoardHouse {
  id: string
  code: string
  model: string
  cavities: number
  grid: Grid
  pins: BoardPin[]
  /** 每个孔对应帘子上的第几根线；空置/预留孔是 -1。 */
  slotOf: number[]
  /** 功能视图下哪些孔命中（按孔索引）；空 = 不筛，全部正常画。 */
  hit: boolean[] | null
  side: BoardSide
  /** 护套左上角（世界坐标）。 */
  x: number
  y: number
  w: number
  h: number
  /** 每根端子线的圆点位置。 */
  dots: { x: number; y: number }[]
  /** 汇总线（两端点）。 */
  rail: { x1: number; y1: number; x2: number; y2: number }
  /** 汇总线到主干的那一截：只有上/下挂有；`text` 是段长。 */
  drop: { x: number; y1: number; y2: number; text: string } | null
  /** 落到主干的 x。 */
  trunkX: number
}

export interface BoardSegmentLabel {
  x: number
  y: number
  text: string
}

export interface Board {
  houses: BoardHouse[]
  trunk: { x1: number; x2: number; y: number }
  segments: BoardSegmentLabel[]
  /** 整张图的范围，视图 fit 用。 */
  bounds: { x1: number; y1: number; x2: number; y2: number }
}

export interface BoardSource {
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  tree: TreeDoc
  wires: WireRow[]
}

/** 孔号排序：`1` / `A1` 混着来的时候按「字母前缀 + 数字」比，纯字典序会把 10 排到 2 前面。 */
function pinNoKey(no: string): [string, number] {
  const m = /^([^\d]*)(\d+)$/.exec(no.trim())
  if (m === null) return [no, 0]
  return [m[1], Number(m[2])]
}

function sortPins<T extends { no: string }>(rows: T[]): T[] {
  return [...rows].sort((a, b) => {
    const ka = pinNoKey(a.no)
    const kb = pinNoKey(b.no)
    if (ka[0] !== kb[0]) return ka[0] < kb[0] ? -1 : 1
    return ka[1] - kb[1]
  })
}

/**
 * 每个孔上是什么线。
 *
 * 一根导线有两端，**任一端落在这个孔上就算这个孔有线**（起点孔和终点孔都要画出来，
 * 否则「对面那台插头看得见线、这台看不见」）。同孔多根线时取第一根 —— 图上只画一条，
 * 其余的细节留给导线表。
 */
function wireLookup(wires: WireRow[]): Map<string, { color: string; color2: string; wire: number | null }> {
  const found = new Map<string, { color: string; color2: string; wire: number | null }>()
  const key = (connector: string, pin: string) => `${connector}\u0001${pin}`
  for (const row of wires) {
    const entry = { color: row.color, color2: row.color2, wire: row.wire }
    if (row.fromConnector !== '') {
      const k = key(row.fromConnector, row.fromPin)
      if (!found.has(k)) found.set(k, entry)
    }
    if (row.toConnector !== '') {
      const k = key(row.toConnector, row.toPin)
      if (!found.has(k)) found.set(k, entry)
    }
  }
  return found
}

function pinsOf(source: BoardSource, connector: ConnectorRow): BoardPin[] {
  const set = source.pins.find((item) => item.connector === connector.id)
  const rows = set?.configs['标准'] ?? []
  const found = wireLookup(source.wires)
  const key = (pin: string) => `${connector.id}\u0001${pin}`

  if (rows.length === 0) {
    // 孔位表还没录：按孔数给一排空孔，至少让护套的方框能画出来
    return Array.from({ length: Math.max(1, connector.cavities) }, (_, i) => ({
      no: String(i + 1),
      state: '空置',
      wire: null,
      color: '',
      color2: '',
      signal: '',
      feature: ''
    }))
  }

  return sortPins(
    rows.map((row) => {
      const wire = found.get(key(row.no))
      return {
        no: row.no,
        state: row.state,
        wire: row.wire,
        color: wire?.color ?? '',
        color2: wire?.color2 ?? '',
        signal: row.signal,
        feature: row.desc
      }
    })
  )
}

/** 一台接插件在主干上的挂法。 */
interface Placement {
  connector: string
  side: BoardSide
  /** 落到主干的 x。 */
  at: number
  /** 这一段的实际长度（mm）。端点接插件没有。 */
  mm: number | null
}

/**
 * 从走向树读出「谁在主干上、谁挂在旁边」。
 *
 * 规则只有一条：**沿树往下走，遇到分支点就继续走主干，遇到接插件就挂在旁边**。
 * 主干上的接插件按上下交替挂，免得全挤在一侧；树干两端各自占一头（左端朝左、
 * 右端朝右），这样导线自然从端点往里汇。
 *
 * 没有走向树时不假装有图：把接插件按顺序摆成一条主干，宁可平铺也不画一棵假树。
 */
function readPlacements(source: BoardSource): {
  placements: Placement[]
  trunkEnd: number
  links: { x: number; text: string }[]
  /** 每条分支段在图上占的 x 区间：分支视图靠它知道「从哪儿开始画」。 */
  segX: Map<string, { x1: number; x2: number }>
} {
  const { tree } = source
  const nodeById = new Map<string, TreeNodeRow>(tree.nodes.map((node) => [node.id, node]))
  const kidsOf = new Map<string, typeof tree.segments>()
  for (const segment of tree.segments) {
    const list = kidsOf.get(segment.from) ?? []
    list.push(segment)
    kidsOf.set(segment.from, list)
  }
  const hasParent = new Set(tree.segments.map((segment) => segment.to))
  const root = tree.nodes.find((node) => !hasParent.has(node.id)) ?? null

  const placements: Placement[] = []
  const links: { x: number; text: string }[] = []
  const segX = new Map<string, { x1: number; x2: number }>()

  if (root === null) {
    // 无走向：接插件平铺成一条主干，间距固定，至少能看孔位
    let x = 0
    source.connectors.forEach((connector, index) => {
      placements.push({ connector: connector.id, side: index === 0 ? 'left' : (index % 2 === 1 ? 'up' : 'down'), at: x, mm: null })
      x += 380
    })
    return { placements, trunkEnd: Math.max(0, x - 380), links, segX }
  }

  // 根接插件占主干左端
  if (root.kind === '接插件' && root.connector !== '') {
    placements.push({ connector: root.connector, side: 'left', at: 0, mm: null })
  }

  // 主干预走：只沿「子节点是分支点」的那支走，遇到接插件就停
  let x = 0
  let cursor: TreeNodeRow | null = root
  let upTurn = true
  const chain: { id: string; x: number }[] = []
  while (cursor !== null) {
    const kids: TreeSegmentRow[] = kidsOf.get(cursor.id) ?? []
    const next: TreeSegmentRow | undefined = kids.find((segment) => nodeById.get(segment.to)?.kind === '分支点')
    if (next === undefined) break
    const length = next.lengthMm ?? 300
    const startX = x
    x += length * SCALE
    links.push({ x: (startX + x) / 2, text: String(next.lengthMm ?? '') })
    segX.set(next.id, { x1: startX, x2: x })
    cursor = nodeById.get(next.to) ?? null
    if (cursor === null) break
    chain.push({ id: cursor.id, x })
  }

  // 分支点下的接插件：上下交替；主干的最后一支把第一台摆到右端
  const lastId = chain.length > 0 ? chain[chain.length - 1].id : root.id
  const lastIsBranch = nodeById.get(lastId)?.kind === '分支点'
  const lastKids = kidsOf.get(lastId) ?? []
  const lastHasBranchKid = lastKids.some((segment) => nodeById.get(segment.to)?.kind === '分支点')
  const endSide = lastIsBranch && !lastHasBranchKid

  for (const item of chain) {
    const kids = kidsOf.get(item.id) ?? []
    const connSegs = kids.filter((segment) => nodeById.get(segment.to)?.kind === '接插件')
    const atEnd = item.id === lastId && endSide
    let first = true
    for (const segment of connSegs) {
      const target = nodeById.get(segment.to)
      if (target === undefined || target.connector === '') continue
      if (atEnd && first) {
        const at = item.x + (segment.lengthMm ?? 300) * SCALE
        placements.push({ connector: target.connector, side: 'right', at, mm: segment.lengthMm })
        links.push({ x: item.x + ((segment.lengthMm ?? 300) * SCALE) / 2, text: String(segment.lengthMm ?? '') })
        segX.set(segment.id, { x1: item.x, x2: at })
      } else {
        placements.push({ connector: target.connector, side: upTurn ? 'up' : 'down', at: item.x, mm: segment.lengthMm })
        segX.set(segment.id, { x1: item.x, x2: item.x })
        upTurn = !upTurn
      }
      first = false
    }
  }

  // 根就是接插件、没有分支点：只画一台
  const trunkEnd = Math.max(x, ...placements.filter((p) => p.side !== 'left').map((p) => p.at), 0)
  return { placements, trunkEnd, links, segX }
}

/**
 * 端子线的位置：每根线在帘子上的偏移，以及整幅帘子多长。
 *
 * 一列最多 `MAX_PER_COL` 根，多出来的另起一列、列间空 `COL_GAP`。列数按「刚好够放」
 * 算，每列再**均分**（21 根 → 7/7/7，不是 8/8/5），末列不会只剩一两根吊在外面。
 * 线不到一列时行为与以前完全一致。
 */
function pinOffsets(count: number): { offsets: number[]; span: number } {
  if (count <= 0) return { offsets: [], span: 0 }
  const cols = Math.ceil(count / MAX_PER_COL)
  const per = Math.ceil(count / cols)
  const offsets: number[] = []
  let cursor = 0
  for (let col = 0; col < cols; col += 1) {
    const size = Math.min(per, count - col * per)
    if (size <= 0) break
    for (let i = 0; i < size; i += 1) offsets.push(cursor + i * PIN_STEP)
    cursor += (size - 1) * PIN_STEP + COL_GAP
  }
  const span = offsets.length > 0 ? offsets[offsets.length - 1] : 0
  return { offsets, span }
}

function placeHouse(connector: ConnectorRow, placement: Placement, pins: BoardPin[]): BoardHouse {
  const vertical = placement.side === 'up' || placement.side === 'down'
  const base = cavityGrid(connector.cavities)
  const grid = orientGrid(base, vertical)
  const w = HEAD_PAD * 2 + grid.cols * CELL_W
  const h = HEAD_H + grid.rows * CELL_H + 8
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
  let rail = { x1: placement.at, y1: TRUNK_Y, x2: placement.at, y2: TRUNK_Y }
  let drop: BoardHouse['drop'] = null

  if (placement.side === 'left') {
    x = placement.at - LINE_LEN - STUB - w
    y = TRUNK_Y - h / 2
    for (const offset of offsets) dots.push({ x: placement.at - LINE_LEN, y: TRUNK_Y - half + offset })
    rail = { x1: placement.at, y1: dots[0]?.y ?? TRUNK_Y, x2: placement.at, y2: dots[dots.length - 1]?.y ?? TRUNK_Y }
  } else if (placement.side === 'right') {
    x = placement.at + LINE_LEN + STUB
    y = TRUNK_Y - h / 2
    for (const offset of offsets) dots.push({ x: placement.at + LINE_LEN, y: TRUNK_Y - half + offset })
    rail = { x1: placement.at, y1: dots[0]?.y ?? TRUNK_Y, x2: placement.at, y2: dots[dots.length - 1]?.y ?? TRUNK_Y }
  } else {
    const away = Math.max((placement.mm ?? MIN_DROP) * SCALE, MIN_DROP)
    const railY = placement.side === 'up' ? TRUNK_Y - away : TRUNK_Y + away
    const dotY = placement.side === 'up' ? railY - LINE_LEN : railY + LINE_LEN
    x = placement.at - w / 2
    y = placement.side === 'up' ? dotY - STUB - h : dotY + STUB
    for (const offset of offsets) dots.push({ x: placement.at - half + offset, y: dotY })
    rail = { x1: dots[0]?.x ?? placement.at, y1: railY, x2: dots[dots.length - 1]?.x ?? placement.at, y2: railY }
    drop = { x: placement.at, y1: railY, y2: TRUNK_Y, text: String(placement.mm ?? '') }
  }

  return {
    id: connector.id,
    code: connector.code,
    model: connector.model,
    cavities: connector.cavities,
    grid,
    pins,
    slotOf,
    hit: null,
    side: placement.side,
    x,
    y,
    w,
    h,
    dots,
    rail,
    drop,
    trunkX: placement.at
  }
}

/** 孔在护套里的格子位置（画孔位用）。 */
export function cellOf(house: BoardHouse, index: number): { col: number; row: number } {
  return cavityCell(house.grid, index)
}

export function buildBoard(source: BoardSource, scope: BoardScope = { kind: 'all' }): Board {
  const byId = new Map(source.connectors.map((connector) => [connector.id, connector]))
  const { placements, trunkEnd, links, segX } = readPlacements(source)

  // 分支视图 = 切子树。不是另画一张图：同一棵树、同一套坐标，只是把不在这支里的
  // 接插件和段滤掉，主干从这一段的起点开始画。
  let kept = placements
  let trunkX1: number | null = null
  if (scope.kind === 'branch') {
    const kidsOf = new Map<string, TreeSegmentRow[]>()
    for (const segment of source.tree.segments) {
      const list = kidsOf.get(segment.from) ?? []
      list.push(segment)
      kidsOf.set(segment.from, list)
    }
    const head = source.tree.segments.find((segment) => segment.id === scope.segment)
    if (head === undefined) {
      kept = []
    } else {
      const subtree = new Set<string>()
      const queue = [head.to]
      while (queue.length > 0) {
        const id = queue.shift() as string
        if (subtree.has(id)) continue
        subtree.add(id)
        for (const kid of kidsOf.get(id) ?? []) queue.push(kid.to)
      }
      const inside = new Set(
        source.tree.nodes
          .filter((node) => subtree.has(node.id) && node.kind === '接插件' && node.connector !== '')
          .map((node) => node.connector)
      )
      kept = placements.filter((item) => inside.has(item.connector))
      // 主干只留「挂点」那一小截：这一段是从主干的某一点分出去的，图上看不出挂点就没有上下文
      const anchor = segX.get(scope.segment)?.x1 ?? Math.min(...kept.map((item) => item.at), 0)
      trunkX1 = anchor - 60
    }
  }

  const houses: BoardHouse[] = []
  const hitOf = scope.kind === 'feature' ? scope.value : ''
  for (const placement of kept) {
    const connector = byId.get(placement.connector)
    if (connector === undefined) continue
    const pins = pinsOf(source, connector)
    const house = placeHouse(connector, placement, pins)
    if (hitOf !== '') {
      // 口径统一取「信号名，没填才退到功能描述」：两个都进下拉会让 SPD 和「常电电源」并排重复
      const hit = pins.map((pin) => (pin.signal !== '' ? pin.signal : pin.feature) === hitOf)
      // 一台都没命中时不留空的 hit 数组：那会把整台都画淡，看不出结构
      house.hit = hit.some(Boolean) ? hit : null
    }
    houses.push(house)
  }

  const positions = kept.map((item) => item.at)
  const left = trunkX1 ?? Math.min(0, ...positions)
  // 主干只画到最后一个落点：右端那台接插件挂在自己的汇总线上，主干不该穿进它的护套
  const right = Math.max(trunkX1 === null ? trunkEnd : left + 120, ...positions, left + 120)

  const xs = houses.flatMap((house) => [house.x, house.x + house.w, house.rail.x1, house.rail.x2])
  const ys = houses.flatMap((house) => [house.y, house.y + house.h, house.rail.y1, house.rail.y2])
  const x1 = Math.min(left, ...xs)
  const x2 = Math.max(right, ...xs)
  const y1 = Math.min(TRUNK_Y, ...ys)
  const y2 = Math.max(TRUNK_Y, ...ys)

  // 分支图只标这一截里的段长：上游那些数字留着会散在画外，看着像图上多了东西
  const segs =
    scope.kind === 'branch' ? links.filter((link) => link.x > left && link.x < right) : links

  return {
    houses,
    trunk: { x1: left, x2: right, y: TRUNK_Y },
    segments: segs.map((link) => ({ x: link.x, y: TRUNK_Y - 12, text: link.text })),
    bounds: { x1: x1 - 24, y1: y1 - 24, x2: x2 + 24, y2: y2 + 24 }
  }
}
