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
import type { ConnectorRow, PinSetRow, SpliceRow, TreeDoc, TreeNodeRow, TreeSegmentRow, WireRow } from '../../api/harness'

import { DEFAULT_SEG_MM, branchLabels, countSubtree, trunkChild } from '../harnessTree'
import { routeIndex, routeWithIndex } from '../harnessWire'
import { cavityCell, cavityGrid, orientGrid, type Grid } from './housingTemplate'

/** 孔位格子（护套里孔与孔的间距）。绘制层要照着画格子，所以导出。 */
export const CELL_W = 24
export const CELL_H = 20
/**
 * 护套里孔区之上留多高。
 *
 * 编号和型号**不再写在护套里**，挪到图形外面（插合面那一侧，见 `boardDraw` 的 `pillTitle`），
 * 所以这里只剩胶囊圆头需要的边距 —— 原来 38 的标题条一去掉，一台矮了 26 上下。
 */
export const HEAD_H = 16
export const HEAD_PAD = 15
/** 孔区之下留多高（胶囊圆头的另一半）。 */
export const FOOT_PAD = 12
/** 端子线间距：所有接插件统一，不随护套宽窄变形。 */
const PIN_STEP = 20
/** 一列最多几根端子线；超过就拆列，列与列之间空一段。 */
const MAX_PER_COL = 8
const COL_GAP = 24
/** 端子线长度：统一，够放下最长的「21-1.5 白蓝」还有余量。 */
const LINE_LEN = 84
/** 圆点离护套的距离。 */
const STUB = 9
/**
 * 上/下挂的**最短**画多长（不是比例尺）：只够放下护套上方那行长度字和圆点。
 *
 * 以前这里是 260，而且同时当「没填长度的默认值」用 —— 结果是 200mm 的段
 * （200×0.6=120）和 750mm 的段（450）**都被撑成一样长的 260**，
 * 「图上谁长谁短」这条最该有的信息被这条兜底吃掉了（HX-0101 的 CN3 200 与 CN2 350
 * 画出来一样长）。比例归比例、兜底归兜底，两件事分开。
 */
const DROP_MIN = 90
/** 二级分支点离母件外缘多远：只是「再分一层」的意思，不必像主干吊线那么远。 */
const SIDE_GAP = 46
/** 二级分支上的接插件离子分支点多远（最小）。 */
const SIDE_DROP = 150
/** 同一个子分支点下并排的接插件之间**至少**留多少（护套更宽时按实际宽度让开）。 */
const SIDE_SPREAD = 132
/** 侧枝最多画到第几层：顶棚三层够用，再多图就撑爆了 —— 超过的层数仍记数据，只是不画。 */
const MAX_SIDE_DEPTH = 4
/** 1 mm 画多少世界单位。段长是实际长度，图上按这个比例走。 */
const SCALE = 0.6
/** 主干所在的那条水平线。 */
export const TRUNK_Y = 600

/**
 * 同一个分支点上同侧挂了好几台时，后面几台的横线拉在基线外多远（世界单位）。
 *
 * 不能是 0：几条线的横线和主干重合在一起，看起来就成了「从主干中间长出一条线」，
 * 分支点等于没画出来。30 够分出「一起捆扎了一小段再分开」的那一小段。
 */
const FEED_GAP = 30

/**
 * 主干笔宽的上下限（世界单位）。下限比原来的 2.4 略细、上限加粗，
 * 这样「A 之后束明显变细」在图上才看得出来。
 */
export const TRUNK_W = 2.4
const TRUNK_W_MIN = 2.2
const TRUNK_W_MAX = 6.2
/**
 * 束的填充率。六方最密堆积是 0.907，实际绞合线束 0.7~0.8；
 * 胶带捆扎取 0.72 —— 它同时把「线是圆的、排不满」和「绞合有缝隙」两件事算进去了。
 */
const FILL = 0.72

/**
 * 导线外径（mm），按导体截面查。取 AV / FLRY 一类车用线（薄壁绝缘）的典型值，
 * **不是**按导体截面反算的直径 —— 0.75 mm² 的铜只有 1 mm 粗，带上绝缘层是 1.85 mm，
 * 差别就是「一根线」和「一根线芯」的差别。
 */
const OD_TABLE: Array<[number, number]> = [
  [0.35, 1.3],
  [0.5, 1.55],
  [0.75, 1.85],
  [1.0, 2.05],
  [1.5, 2.35],
  [2.0, 2.6],
  [2.5, 2.9],
  [4.0, 3.55],
  [6.0, 4.3],
  [10.0, 5.6],
  [16.0, 7.0],
  [25.0, 8.6]
]

/** 截面（mm²）→ 外径（mm）。表外按最近的两点线性外推，不返回 0。 */
export function wireOd(mm2: number): number {
  if (!Number.isFinite(mm2) || mm2 <= 0) return OD_TABLE[2][1]
  const last = OD_TABLE[OD_TABLE.length - 1]
  const first = OD_TABLE[0]
  if (mm2 <= first[0]) return first[1]
  if (mm2 >= last[0]) return last[1]
  for (let i = 1; i < OD_TABLE.length; i += 1) {
    const hi = OD_TABLE[i]
    const lo = OD_TABLE[i - 1]
    if (mm2 <= hi[0]) {
      const k = (mm2 - lo[0]) / (hi[0] - lo[0])
      return lo[1] + k * (hi[1] - lo[1])
    }
  }
  return last[1]
}

/**
 * 一束线的外径：**按截面算，不按根数算**。
 *
 * 每根线连同绝缘层占的面积 A_i = π (d_i/2)²，捆成一束之后的总截面是
 * `ΣA_i / η`（η = 填充率），再折回圆的直径：
 *
 *   A_out = Σ π (d_i/2)²
 *   D = √(4 A_out / (π η)) = √(Σ d_i² / η)
 *
 * 20 根 0.75 的束：Σ d² = 20 × 3.42 = 68.4，D = √(68.4/0.72) = 9.7 mm。
 * 换成「根数 × 单根直径」会得 37 mm，那是 20 根并排、没捆起来的样子。
 *
 * `sumD2` 是 Σ d²（已经平方过，调用方累加时不用再开方），`count` 只用来判空。
 */
export function bundleDia(sumD2: number, count: number): number | null {
  if (count <= 0 || !Number.isFinite(sumD2) || sumD2 <= 0) return null
  return Math.sqrt(sumD2 / FILL)
}

/**
 * 束径 → 图上笔宽（世界单位）。
 *
 * 8 米的束要是按真实比例画，10 mm 的束是 6 个世界单位，会把吊线和断面字全盖住；
 * 反过来按根数线性映射，4 根和 26 根挤在 2~3 像素里看不出差别。所以取**对数刻度**：
 * 每翻一倍粗 1.8 个世界单位，D=3 mm 时正好是 2.2。
 */
export function trunkWidth(diaMm: number | null): number {
  if (diaMm === null || diaMm <= 0) return TRUNK_W
  const raw = TRUNK_W_MIN + 1.8 * Math.log2(diaMm / 3)
  return Math.min(TRUNK_W_MAX, Math.max(TRUNK_W_MIN, raw))
}

export type BoardSide = 'left' | 'right' | 'up' | 'down' | 'on'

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
  /**
   * `only` = 只留这条回路走到的接插件，其余整台连护套、吊线、侧枝一起不画。
   *
   * 默认（`only` 不填）只把不相关的孔线淡下去、结构全留 —— 结构是读图的骨架，
   * 一台不命中就整台淡掉，人就看不出「这台挂在哪一支上」。但真要顺着一条信号
   * 走一遍时，那些整台都不沾边的接插件就是噪音，所以要这个开关。
   */
  | { kind: 'feature'; value: string; only?: boolean }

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
  /** 名称：图纸上写在编号下面；空 = 退回型号。 */
  name: string
  model: string
  cavities: number
  grid: Grid
  pins: BoardPin[]
  /** 每个孔对应帘子上的第几根线；空置/预留孔是 -1。 */
  slotOf: number[]
  /** 功能视图下哪些孔命中（按孔索引）；空 = 不筛，全部正常画。 */
  hit: boolean[] | null
  /**
   * 「只看这条回路」生效时的这一台。
   *
   * 与 `hit` 的区别是**处置方式**：普通功能视图把没命中的孔线淡到 0.16（结构要留着，
   * 淡一点还是能看出这台有几根线），而只看回路时它们**一根都不画** —— 淡线叠在
   * 命中线上，人仍然会把那几根读成「这条回路在这儿也接了东西」。
   * 同一件事：汇总线也跟着收到命中孔那一段，两端不再各留一截空线。
   */
  only: boolean
  side: BoardSide
  /**
   * 公母。`male` = 插头（轮廓底部凸出一个圆角舌片），`female` = 插座（凹进一个口），
   * `null` = 角色没填。直接取 `Connector.role`，不另存一份：公母本来就是件自己的属性。
   */
  gender: 'male' | 'female' | null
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
  /**
   * 出口到本台落点的那一小段横线：**同一个分支点上挂了好几台时才有**。
   *
   * 分支点只有一个出口（`feed.x1` 就在那个环上），几台护套并排让开之后各自由
   * 一条横线接过去，竖线再从横线末端垂下。没有它，第二台起会把自己的竖线
   * 直接落到让开后的主干位置，看起来像「主干中间凭空长出一条线」。
   */
  feed: { x1: number; y1: number; x2: number; y2: number } | null
  /** 这一台挂在哪条基线上（主干 `TRUNK_Y`，二级分支是子分支点的 y）。 */
  baseY: number
  /** 落到主干的 x。 */
  trunkX: number
}

export interface BoardSegmentLabel {
  x: number
  y: number
  text: string
}

interface LabelBox {
  x1: number
  y1: number
  x2: number
  y2: number
}

interface LabelLine {
  x1: number
  y1: number
  x2: number
  y2: number
  /** 线半宽（世界单位），障碍判定时把字框再往外让这么多。 */
  r: number
}

/** 字宽估算：拉丁字符按等宽 5.4，中文按 9（`DIM_FONT` 是 9px）。 */
function textW(text: string): number {
  let w = 0
  for (const ch of text) w += ch.charCodeAt(0) > 255 ? 9 : 5.4
  return w
}

/** 分支记录上的备注：模型里存一份算好的标签/备注位置，画板与 SVG 直接用。 */
interface BranchLabelPos {
  labelX: number
  labelY: number
  remarkX: number
  remarkY: number
}

function segmentHitsBox(seg: LabelLine, box: LabelBox, pad: number): boolean {
  const minX = box.x1 - pad - seg.r
  const maxX = box.x2 + pad + seg.r
  const minY = box.y1 - pad - seg.r
  const maxY = box.y2 + pad + seg.r
  const dx = seg.x2 - seg.x1
  const dy = seg.y2 - seg.y1
  let t0 = 0
  let t1 = 1
  const clip = (p: number, q: number): boolean => {
    if (Math.abs(p) < 1e-9) return q >= 0
    const t = q / p
    if (p < 0) {
      if (t > t1) return false
      if (t > t0) t0 = t
    } else {
      if (t < t0) return false
      if (t < t1) t1 = t
    }
    return true
  }
  return (
    clip(-dx, seg.x1 - minX) &&
    clip(dx, maxX - seg.x1) &&
    clip(-dy, seg.y1 - minY) &&
    clip(dy, maxY - seg.y1)
  )
}

function boxesOverlap(a: LabelBox, b: LabelBox, pad: number): boolean {
  return a.x1 < b.x2 + pad && a.x2 > b.x1 - pad && a.y1 < b.y2 + pad && a.y2 > b.y1 - pad
}

/**
 * 分支点标签的落位：空心环旁边四个候选位（右下 / 左下 / 右上 / 左上），挑第一个
 * 不与线条、别的文字相撞的。默认右下，但分支点那条出口竖线就在环正下方、
 * 折线/斜线又往两侧铺开，贴着线写会压到线上（用户反馈的 `B 4·30` 就是贴着竖线）。
 *
 * 碰撞只看几何，和 `view` 无关：所以位置在模型里算一次，画的时候直接用 `labelX/labelY`，
 * SVG 导出和截图画面能对上。
 */
function placeBranchLabels(
  branches: BoardBranch[],
  houses: BoardHouse[],
  stems: Board['stems'],
  forks: BoardFork[],
  sides: BoardSideBranch[],
  splices: BoardSplice[],
  segments: BoardSegmentLabel[],
  left: number,
  right: number
): { branches: BoardBranch[]; sides: BoardSideBranch[] } {
  const lines: LabelLine[] = []
  const boxes: LabelBox[] = []
  // 主干：按最粗的束让一点，别让字框算出来压在主干的粗边上
  lines.push({ x1: left, y1: TRUNK_Y, x2: right, y2: TRUNK_Y, r: TRUNK_W_MAX / 2 + 1 })
  for (const stem of stems) lines.push({ ...stem, r: 1.8 })
  for (const side of sides) lines.push({ x1: side.x, y1: side.fromY, x2: side.x, y2: side.y, r: 1.5 })
  for (const house of houses) {
    boxes.push({ x1: house.x, y1: house.y, x2: house.x + house.w, y2: house.y + house.h })
    lines.push({ ...house.rail, r: 1.4 })
    if (house.drop !== null) {
      const drop = house.drop
      lines.push({ x1: drop.x, y1: drop.y1, x2: drop.x, y2: drop.y2, r: 1.8 })
      // 斜线画法：从基线直接斜插到吊件，折线避让也要算上这一刀
      const originX = house.feed === null ? drop.x : house.feed.x1
      if (house.feed !== null) {
        lines.push({
          x1: originX,
          y1: house.baseY,
          x2: drop.x,
          y2: drop.y1,
          r: 1.8
        })
      }
    }
    if (house.feed !== null) lines.push({ ...house.feed, r: 1.4 })
  }
  for (const seg of segments) {
    if (seg.text === '') continue
    const half = (seg.text.length * 5.4 + 4) / 2
    boxes.push({ x1: seg.x - half, y1: seg.y - 9, x2: seg.x + half, y2: seg.y + 2 })
  }
  for (const splice of splices) {
    if (!splice.placed) continue
    boxes.push({ x1: splice.x - 5, y1: splice.y - 5, x2: splice.x + 5, y2: splice.y + 5 })
    const head = splice.name === '' ? splice.id : splice.name
    const w = (head.length + 6) * 5.4
    boxes.push({ x1: splice.x + 4, y1: splice.labelY - 5, x2: splice.x + 4 + w, y2: splice.labelY + 5 })
  }
  for (const fork of forks) {
    const w = fork.label.length * 5.4 + 10
    boxes.push({ x1: fork.x - w, y1: fork.y - 9, x2: fork.x + w, y2: fork.y + 9 })
  }

  const placedBoxes: LabelBox[] = []
  const pickBox = (candidates: LabelBox[]): LabelBox => {
    const bad = (box: LabelBox): number => {
      let score = 0
      for (const line of lines) if (segmentHitsBox(line, box, 3)) score += 1
      for (const b of boxes) if (boxesOverlap(box, b, 3)) score += 1
      for (const b of placedBoxes) if (boxesOverlap(box, b, 4)) score += 1
      return score
    }
    let pick = candidates[0]
    let pickScore = Number.POSITIVE_INFINITY
    for (const box of candidates) {
      const score = bad(box)
      if (score < pickScore) {
        pick = box
        pickScore = score
      }
      if (score === 0) break
    }
    placedBoxes.push(pick)
    return pick
  }

  const out = branches.map((item) => {
    const text = `${item.short} ${item.own}\u00b7${item.along}`
    // 留一个勾位的宽：`view.checked` 命中时会多画一个 `✓`
    const labelW = textW(text) + 5.4 + 2
    const remark = item.remark.trim()
    const remarkW = remark === '' ? 0 : textW(remark) + 4
    // 有备注时把「标签 + 备注」当成一个两行块一起落位，两块之间不会自己叠上
    const w = Math.max(labelW, remarkW)
    const h = remark === '' ? 10 : 21
    const gapX = 12
    const gapY = 8
    const candidates: LabelBox[] = [
      { x1: item.x + gapX, y1: TRUNK_Y + gapY, x2: item.x + gapX + w, y2: TRUNK_Y + gapY + h },
      { x1: item.x - gapX - w, y1: TRUNK_Y + gapY, x2: item.x - gapX, y2: TRUNK_Y + gapY + h },
      { x1: item.x + gapX, y1: TRUNK_Y - gapY - h, x2: item.x + gapX + w, y2: TRUNK_Y - gapY },
      { x1: item.x - gapX - w, y1: TRUNK_Y - gapY - h, x2: item.x - gapX, y2: TRUNK_Y - gapY }
    ]
    const pick = pickBox(candidates)
    const pos: BranchLabelPos = {
      labelX: pick.x1,
      labelY: pick.y1,
      remarkX: pick.x1,
      remarkY: pick.y1 + 11
    }
    return { ...item, ...pos }
  })

  /*
   * 二级分支点（吊线脚下的 A1 / A1.1）：标签同样落位，备注另起一行。母件轮廓、
   * 吊线和旁边的接插件都算障碍，所以不会压到护套上。
   */
  const sideOut = sides.map((item) => {
    const text = item.mm === null ? item.label : `${item.label} ${item.mm}`
    const labelW = textW(text) + 2
    const remark = item.remark.trim()
    const remarkW = remark === '' ? 0 : textW(remark) + 4
    const w = Math.max(labelW, remarkW)
    const h = remark === '' ? 10 : 21
    const x = item.x
    const y = item.y
    const candidates: LabelBox[] = [
      { x1: x + 9, y1: y - 5, x2: x + 9 + w, y2: y - 5 + h },
      { x1: x - 9 - w, y1: y - 5, x2: x - 9, y2: y - 5 + h },
      { x1: x + 9, y1: y + 9, x2: x + 9 + w, y2: y + 9 + h },
      { x1: x - 9 - w, y1: y + 9, x2: x - 9, y2: y + 9 + h },
      { x1: x + 9, y1: y - 9 - h, x2: x + 9 + w, y2: y - 9 },
      { x1: x - 9 - w, y1: y - 9 - h, x2: x - 9, y2: y - 9 }
    ]
    const pick = pickBox(candidates)
    return {
      ...item,
      labelX: pick.x1,
      labelY: pick.y1,
      remarkX: pick.x1,
      remarkY: pick.y1 + 11
    }
  })
  return { branches: out, sides: sideOut }
}

/**
 * 主干上的段长字：两段靠得太近就上下错一层，不许叠成一团。
 *
 * 字是居中画的，宽按字数估（等宽数字约 5.4px/字）。只有两档：主线一档
 * （`TRUNK_Y - 12`）和往上让 11px 的备用档。以前所有字都挤在同一档上，
 * 只要相邻两段的中点近于字宽就会叠 —— 400 和 380 这种相邻段、或者短段
 * （50mm 只画 30px）连成串时，数字直接糊成一片。
 */
function spreadSegmentLabels(rows: BoardSegmentLabel[]): BoardSegmentLabel[] {
  const widthOf = (text: string): number => text.length * 5.4 + 6
  const right = [Number.NEGATIVE_INFINITY, Number.NEGATIVE_INFINITY]
  for (const row of [...rows].sort((a, b) => a.x - b.x)) {
    const half = widthOf(row.text) / 2
    let layer = row.x - half < right[0] + 4 ? 1 : 0
    // 两档都放不下（连着三段极短）：挪到右边界更小的那档，尽量少叠而不是叠在正中
    if (layer === 1 && row.x - half < right[1] + 4) layer = right[0] <= right[1] ? 0 : 1
    right[layer] = row.x + half
    row.y += layer === 1 ? -11 : 0
  }
  return rows
}

/**
 * 主干上的一段「束」：图上是一根线，物理上是一把扎起来的线。
 *
 * 笔宽由这段里经过的线**截面**算（`bundleDia` → `trunkWidth`），所以走到分叉点
 * 会明显变细 —— 这不是画法花样，它就是把断面数字画成了粗细。
 */
export interface BoardRun {
  /** 分支段 id。 */
  id: string
  x1: number
  x2: number
  /** 这段里经过的线数（= 断面的「进入」）。 */
  wires: number
  /** 束外径（mm）。一根线都没有时算不出来，给 null。 */
  diaMm: number | null
  /** 图上笔宽（世界单位）。 */
  width: number
  /** 截面没填、按 0.75 mm² 估的根数。图上照画，但卡片要说明是估的。 */
  unknown: number
  /** 这段的实际长度（mm），双击插入分支点时按它换算位置。 */
  lenMm: number | null
}

/**
 * 一个分支点在图上占的位置 + 它的**断面**。
 *
 * 断面是这笔数据里唯一能拿来判断「这个分支点该不该存在」的东西：从这里分出去几根线、
 * 主干还要带几根走下去。只挂一根线的点、或者一根线都不经过的点，断面会自己露出来。
 * `pass` 必须等于 `own + along`，不等就说明有导线落不到这棵树上。
 */
export interface BoardBranch {
  id: string
  name: string
  /** 图上标的短名（`A`）：节点名可能就是「分支点 A」，取末字。 */
  short: string
  /** 备注（结构里填的节点备注）：有值就画在标签下一行，已经过碰撞避让。 */
  remark: string
  /** 主干上的 x。 */
  x: number
  /** 标签左上角（画的时候 `textBaseline = 'top'`）：由 `placeBranchLabels` 选位，避开线条和其它文字。 */
  labelX: number
  labelY: number
  /** 备注左上角（和标签同一个块，下一行）。 */
  remarkX: number
  remarkY: number
  /** 距根的累计实际长度（mm）。 */
  mm: number
  /** 从上游进到这一点的线数。 */
  pass: number
  /** 从这一点分出去的线数。 */
  own: number
  /** 沿主干继续走的线数。 */
  along: number
  /** 直接挂在这里的接插件编号。 */
  devices: string[]
  /** 这些设备上的信号名（去重）。 */
  signals: string[]
  /** 主干末端那台不计入 `own`，所以 `own + along` 应与 `pass` 相等（`level` 说明这事）。 */
  up: { id: string; mm: number | null } | null
  /** 下游各段（含主干续段与吊线）。 */
  downs: { id: string; mm: number | null }[]
  /** 这一点上「进入」那一束的外径（mm）。 */
  diaMm: number | null
  /** ok 断面闭合；info 只提示；warn 数据不自洽。 */
  level: 'ok' | 'info' | 'warn'
  note: string
}

/**
 * 主干在一点分成两路（前后两段路都算主干，比如「前舱一路、后舱一路」）时，图上只画得下
 * 一条主轴，另一支没画 —— 以前它是**静默消失**的：那支里的接插件、段、导线全都不在图上，
 * 人只会觉得「我明明录了 CN7，怎么没了」。这里把它记下来，图上标一个断口，点它进分支图。
 *
 * 位置故意画在主轴的上方、用虚线断开：不是「那里真有一个岔口」，而是「这里的分叉还有
 * 一支没画」。
 */
export interface BoardFork {
  x: number
  y: number
  /** 图上那句话：`另 1 支 · 3 段 · 2 台`。 */
  label: string
  /** 没画的那几支的起点段 id：点它 = 切到这一支的分支图。 */
  segments: string[]
}

/**
 * 二级分支点：吊线接插件脚下再分一层。
 *
 * 主干只画一条横轴，所以一级吊线是「竖直一排」；再往下一层没有主干可挂，就在母件
 * 的外缘接一条短线，末端一个环（`A1` / `E1`），下面的接插件并排挂在环上。
 * 位置全由树现算，和主干同一套坐标系。
 */
export interface BoardSideBranch {
  /** 环的位置。 */
  x: number
  y: number
  /** 母件外缘（连线从这里长出去）。 */
  fromY: number
  /** 图上标的字：`A1`。 */
  label: string
  /** 备注（该分支点节点上填的）：有值就画在标签下一行。 */
  remark: string
  /** 标签 / 备注左上角：由 `placeBranchLabels` 在模型里算好（避让线条与护套）。 */
  labelX: number
  labelY: number
  remarkX: number
  remarkY: number
  /** 这一段的 mm。 */
  mm: number | null
  side: 'up' | 'down'
  /** 母件（接插件 id）。 */
  parent: string
  /** 下面那几台接插件的横向偏移：多于一台时环两侧要拉一条横线接过去。 */
  dxs: number[]
  /** 第几层侧枝（0 = 一级吊线脚下那一层，越深越往外）。 */
  depth: number
}

/**
 * 并接点（`§23`）：几根线在这里压在一起，是**电气**的连通，不是几何分束。
 *
 * 它不进走向树（`tree.rs` 跳过它），所以画板上没有它自己的位置 —— 位置由「接线的那几根线」
 * 反推：进线从哪儿来、出线到哪儿去，两边的**共同祖先**就是压接发生的那个分束点。
 * 断面在这里会让出比进多（一根主线压接成三根），图上的数字差多少由 `gain` 说清，
 * 不算错 —— 没有它，顶棚的 B+ 只能假装从 CN1 的三个孔各自出来。
 */
export interface BoardSplice {
  id: string
  /** 图上标的字（`J1`）。 */
  name: string
  /** 压接点落在主干线上的 x。同一锚点上有多个并接点时沿导线方向左右错开。 */
  x: number
  /** 压接点的 y —— 落在主干线（或接插件轮廓）上，不悬空。 */
  y: number
  /** 名字那一行字的 y：压在点上方，多个并接点时逐行抬高，避免文字互相压住。 */
  labelY: number
  /** 进到这里的线根数（这个并接点自己的）。 */
  incoming: number
  /** 从这里引出去的线根数（这个并接点自己的）。 */
  outgoing: number
  /** 断面在这里多出来的根数：`outgoing - incoming`（> 0 就是一根主线分出几根）。 */
  gain: number
  /** 压接点落在哪个分支点（图上标字母）；落在接插件上时为那台接插件的编号。 */
  at: string
  /** 定位不到（一根线都没接全、或端点不在树上）：图上不画，清单里说。 */
  placed: boolean
}

export interface Board {
  houses: BoardHouse[]
  branches: BoardBranch[]
  /** 主干按段画：笔宽 = 这一段束的粗细。 */
  runs: BoardRun[]
  /** 主干分叉里没画进总图的那几支（见 `BoardFork`）。 */
  forks: BoardFork[]
  /** 二级分支点（吊线接插件脚下那一层）。 */
  sideBranches: BoardSideBranch[]
  /** 并接点（电气压接点，见 `BoardSplice`）。 */
  splices: BoardSplice[]
  trunk: { x1: number; x2: number; y: number }
  /**
   * 「分支点出口 → 各台横线」之间那几小段竖线（折线画法用）。
   *
   * 吊件都从基线外 `FEED_GAP` 处的横线分出去；分支点在基线上，中间这 30 得有人画。
   * 奇数台时有正中那台，它的竖线从基线直下，正好把这段补上；**偶数台没有正中**，
   * 横线就悬在离主干 30 的地方，谁也没画 —— 图上看着像「接插件跟分支点没连上」。
   */
  stems: { x1: number; y1: number; x2: number; y2: number }[]
  segments: BoardSegmentLabel[]
  /** 整张图的范围，视图 fit 用。 */
  bounds: { x1: number; y1: number; x2: number; y2: number }
}

export interface BoardSource {
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  tree: TreeDoc
  wires: WireRow[]
  /** 本束的并接点。没有就空着（不传等于没有）。 */
  splices?: SpliceRow[]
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

/**
 * 一台接插件的孔位（连带每个孔上那根线的颜色 / 线径）。
 *
 * 两份字典由 `buildBoard` 建一次传进来：以前这里每次调用都 `pins.find` + 重扫整张
 * 导线表建 `wireLookup`，N 台接插件就是 O(N × 导线数) —— 大线束里这是最大的一块。
 */
function pinsOf(
  pinSets: Map<string, PinSetRow>,
  found: ReturnType<typeof wireLookup>,
  connector: ConnectorRow
): BoardPin[] {
  const set = pinSets.get(connector.id)
  const rows = set?.configs['标准'] ?? []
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
  /** 落到哪条基线上：主干是 `TRUNK_Y`，二级分支是它上头那个子分支点的 y。 */
  at: number
  /** 这一段的实际长度（mm）。端点接插件没有。 */
  mm: number | null
  /** 挂靠的基线（默认主干）；子分支上的接插件从子分支点起算。 */
  baseY?: number
  /** 侧向最少要让开多少（默认 `DROP_MIN`）：二级分支下面还挂着环，要留得更宽。 */
  minDrop?: number
  /**
   * 这条吊件真正从哪个 x 分出去（缺省 = `at`）。
   *
   * 同一个分支点上挂好几台（都标「下」）时，几台要并排让开，否则护套叠成一条竖线；
   * 但**出口只有一个**：都在分支点那个点上。没有这个字段，第二台起就会把自己的竖线
   * 落到「让开以后」的主干位置上 —— 图上看起来像从主干中间长出一条线，
   * 和那个分支点毫无关系（HX-0101 的分支点 C 就是这样）。
   */
  feedX?: number
  /**
   * 这条吊件的竖线从哪条 y 开始（缺省 = 基线 `baseY`）。
   *
   * 同一个分支点上同侧挂了好几台时，第一台照旧直接从分支点垂下；后面几台在基线
   * 外 `FEED_GAP` 处拉一条横线过去再垂下 —— 分支点那儿本来就是捆扎的一段，
   * 几条线并行一小段再分开，正是现场的样子。
   */
  feedY?: number
}

/**
 * 二级分支：主干上那个分支点 → 吊线接插件之后，接插件身上还能再分出一条。
 *
 * 客车顶棚线束就是这样：主干分到顶灯，顶灯那台接插件再往后顶灯 / 阅读灯分。
 * 一级吊线只画成一排，**二级及以下以前是静默消失的**（那台完全不出现，图上什么都没有），
 * 所以这里给它一个环 + 一条短线，告诉人「这台下面还有一层」。
 */
interface SideBranch {
  /** 环的位置。 */
  x: number
  y: number
  /** 母件外缘的 y（连线从这儿长出去）。 */
  fromY: number
  /** 母件（接插件）id。 */
  parent: string
  /** 这一段的 mm，标在环旁边。 */
  mm: number | null
  side: 'up' | 'down'
  label: string
  /** 备注（该分支点节点上填的）。 */
  remark: string
  /** 标签 / 备注左上角（buildBoard 收尾由 placeBranchLabels 算好）。 */
  labelX: number
  labelY: number
  remarkX: number
  remarkY: number
  /** 下面那几台接插件的横向位置（相对 `x`）：多于一台时环两侧要拉一条横线。 */
  dxs: number[]
  /** 第几层侧枝（0 = 一级吊线脚下那一层）。 */
  depth: number
}

/** 主干上一个分支点的位置骨架；断面数字由 `readFlow` 事后填。 */
interface BranchSpot {
  nodeId: string
  name: string
  remark: string
  short: string
  x: number
  /** 距根的累计长度。 */
  mm: number
  up: { id: string; mm: number | null } | null
  kids: TreeSegmentRow[]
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

/** 主干上的一点分出了几条「主干分支」，其中哪几条没画。 */
export interface OffBranch {
  /** 分叉点（主轴上的那个分支点）id。 */
  from: string
  /** 没画的那一支的起点段。 */
  segment: string
  segs: number
  mm: number
  devices: number
}

function readPlacements(source: BoardSource): {
  placements: Placement[]
  trunkEnd: number
  links: { x: number; text: string }[]
  spots: BranchSpot[]
  /** 主轴以外、没画进总图的那几支主干（图上标断口，不许静默消失）。 */
  offBranches: OffBranch[]
  /** 每条分支段在图上占的 x 区间：分支视图靠它知道「从哪儿开始画」。 */
  segX: Map<string, { x1: number; x2: number }>
  /** 二级分支点（吊线接插件身上再分出来的那一层）。 */
  sideBranches: SideBranch[]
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
  /*
   * 图上要标的字母和抽屉里显示的名字是**同一份**：`branchLabels` 一次算完，
   * 谁用谁查。以前这里自己发一个小字母表、抽屉那边显示 `n-0015`，同一处两个名字。
   */
  const labels = branchLabels(tree.nodes, tree.segments)

  const placements: Placement[] = []
  const links: { x: number; text: string }[] = []
  const spots: BranchSpot[] = []
  const offBranches: OffBranch[] = []
  const segX = new Map<string, { x1: number; x2: number }>()
  const sideBranches: SideBranch[] = []
  const connById = new Map(source.connectors.map((item) => [item.id, item]))
  /** 竖着摆的护套尺寸：二级分支要贴着母件的边算下一层从哪儿起。 */
  const boxOf = (connector: ConnectorRow | undefined): { w: number; h: number } => {
    if (connector === undefined) return { w: HEAD_PAD * 2 + 2 * CELL_W, h: HEAD_H + 2 * CELL_H + FOOT_PAD }
    const grid = orientGrid(cavityGrid(connector.cavities), true)
    return { w: HEAD_PAD * 2 + grid.cols * CELL_W, h: HEAD_H + grid.rows * CELL_H + FOOT_PAD }
  }

  /*
   * 一级吊线接插件脚下再往下：分支点 → 一排接插件 → 它们脚下再长分支点 …
   *
   * 客车顶棚这种树很容易有三层（主干 → 顶灯总成 → 顶灯左右 → 阅读灯）。以前只画到
   * 第二层，第三层整棵消失；现在从母件外缘往外让一截画一个环，环下面挂一排，哪一台
   * 自己脚下还有分支点就继续 —— 深度封顶 `MAX_SIDE_DEPTH`，脏数据不至于把图撑爆。
   */
  const layoutUnder = (
    motherNodeId: string,
    motherConnector: string,
    motherEdgeY: number,
    x: number,
    side: 'up' | 'down',
    labelBase: string,
    depth: number
  ): void => {
    if (depth >= MAX_SIDE_DEPTH) return
    const kidSpots = (kidsOf.get(motherNodeId) ?? []).filter(
      (kid) => nodeById.get(kid.to)?.kind === '分支点'
    )
    for (const [index, kid] of kidSpots.entries()) {
      const spotNode = nodeById.get(kid.to)
      if (spotNode === undefined) continue
      const ringY = side === 'up' ? motherEdgeY - SIDE_GAP : motherEdgeY + SIDE_GAP
      // 第一层写 `A1`，再往下 `A1.1`、`A1.1.1`：名字里就能看出是第几层，也是结构里那个分支点的名字
      const label = depth === 0 ? `${labelBase}${index + 1}` : `${labelBase}.${index + 1}`
      const kids = (kidsOf.get(spotNode.id) ?? []).filter(
        (sub) => nodeById.get(sub.to)?.kind === '接插件'
      )
      const count = kids.length
      const dxs: number[] = []
      sideBranches.push({
        x,
        y: ringY,
        fromY: motherEdgeY,
        parent: motherConnector,
        mm: kid.lengthMm,
        side,
        label,
        remark: (spotNode.remark ?? '').trim(),
        labelX: x + 9,
        labelY: ringY - 5,
        remarkX: x + 9,
        remarkY: ringY + 6,
        dxs,
        depth
      })
      /*
       * 并排几台之间留多宽：不能比这几台里最宽的那台还窄，否则两个护套叠在一起。
       * 4 列护套（cav > 24）宽 138，会在 132 的间距里压住相邻那台，所以按实际宽度让。
       */
      const widest = Math.max(0, ...kids.map((sub) => {
        const node = nodeById.get(sub.to)
        return boxOf(connById.get(node?.connector ?? '')).w
      }))
      const spread = Math.max(SIDE_SPREAD, widest + 26)
      for (const [k, sub] of kids.entries()) {
        const childNode = nodeById.get(sub.to)
        if (childNode === undefined || childNode.connector === '') continue
        const dx = count > 1 ? (k - (count - 1) / 2) * spread : 0
        dxs.push(dx)
        const at = x + dx
        const mm = sub.lengthMm ?? SIDE_DROP
        const away = Math.max(mm * SCALE, SIDE_DROP)
        const railY = side === 'up' ? ringY - away : ringY + away
        const edgeY =
          side === 'up'
            ? railY - LINE_LEN - STUB - boxOf(connById.get(childNode.connector)).h
            : railY + LINE_LEN + STUB + boxOf(connById.get(childNode.connector)).h
        placements.push({
          connector: childNode.connector,
          side,
          at,
          mm: sub.lengthMm,
          baseY: ringY,
          minDrop: SIDE_DROP
        })
        segX.set(sub.id, { x1: at, x2: at })
        // 这一台自己脚下还有分支点 → 再下一层
        layoutUnder(childNode.id, childNode.connector, edgeY, at, side, label, depth + 1)
      }
    }
  }

  if (root === null) {
    // 无走向：接插件平铺成一条主干，间距固定，至少能看孔位
    let x = 0
    source.connectors.forEach((connector, index) => {
      placements.push({ connector: connector.id, side: index === 0 ? 'left' : (index % 2 === 1 ? 'up' : 'down'), at: x, mm: null })
      x += 380
    })
    return { placements, trunkEnd: Math.max(0, x - 380), links, spots, offBranches, segX, sideBranches }
  }

  // 根接插件占主干左端
  if (root.kind === '接插件' && root.connector !== '') {
    placements.push({ connector: root.connector, side: 'left', at: 0, mm: null })
  }

  /*
   * 主干预走：沿「主干上的标记」那支走 —— 分支点、过孔、固定点都算，遇到接插件就停。
   *
   * 以前这里只认分支点：主干一遇到过孔就 break，**过孔后面那一整段接插件全部静默
   * 消失**（数据在、图上看不到）。结构图那边把过孔画在主干上，图纸却断在过孔前，
   * 两张图的相对位置自然对不上。现在两边同一套口径：过孔 / 固定点串在主干上，
   * 只有分支点进 `spots`（断面和环要靠它算）。
   */
  let x = 0
  let mmRun = 0
  let cursor: TreeNodeRow | null = root
  let upTurn = true
  const chain: { id: string; x: number }[] = []
  /** 已经画过的接插件：件连件那段路自己画了，后面按分支点扫孩子时不能再画一遍。 */
  const drawn = new Set<string>()
  /** 分支段填的方向：`上` / `下` 定侧，`右` 走右延线，空 = 老规矩。 */
  const dirSide = (segment: TreeSegmentRow): 'up' | 'down' | '' => {
    const text = (segment.dir ?? '').trim()
    if (text === '上') return 'up'
    if (text === '下') return 'down'
    return ''
  }
  while (cursor !== null) {
    const kids: TreeSegmentRow[] = kidsOf.get(cursor.id) ?? []
    const onTrunk = kids.filter((segment) => nodeById.get(segment.to)?.kind !== '接插件')
    const branchKids = onTrunk.filter(
      (segment) => nodeById.get(segment.to)?.kind === '分支点'
    )
    /*
     * 一个节点下面挂两条「主路」= 主干在这里分成两路（前舱一路、后舱一路）。
     * 图上只有一条横轴，所以只画一条；**但另一条必须记下来**：
     * 以前这里直接 `kids.find` 取第一条，剩下那支连同它下面的接插件整支消失，
     * 图上什么提示都没有，断面却还把那支的线算在「继续」里 —— 数字对、图不全，最难查。
     */
    const next = trunkChild(branchKids.length > 0 ? branchKids : onTrunk, tree.nodes, tree.segments)
    for (const segment of onTrunk) {
      if (segment === next) continue
      const weight = countSubtree(segment.to, tree.nodes, tree.segments)
      offBranches.push({
        from: cursor.id,
        segment: segment.id,
        // 这一支从它自己那一根段算起：`countSubtree` 只数「进去以后」的
        segs: weight.segs + 1,
        mm: weight.mm + (segment.lengthMm ?? 0),
        devices: weight.devices
      })
    }
    if (next === undefined) {
      /*
       * 主干走到这儿没了「路上的标记」，但下面还挂着接插件 —— 这是**件连件**：
       * `分支点 → CN2 → CN3`，或者 `CN1 → CN2` 直连。
       *
       * 以前这里直接 break，那台件连同它下面的一切整棵消失。两台件的图看起来就是
       * 「画不出来」：图上只有最前面一台，后面全没了，也不报错。现在分两种落法：
       *
       * - 这台件**自己下面还有节点** → 它必须站在主干上（`on`，方块骑线），否则它的
       *   下游无处可画；
       * - 它是叶子（后面什么都没有）→ 摆到右延线上（`right`），到此为止。
       *
       * 侧向吊件不归这里管：标了「上 / 下」的接插件是分支点分出去的吊件，留给下面
       * 那个 `chain` 循环按方向画，否则「分支点下两台件」会被硬拽到主干上。
       */
      const connKids = kids.filter(
        (segment) => nodeById.get(segment.to)?.kind === '接插件'
      )
      const carries = (segment: TreeSegmentRow): boolean =>
        (kidsOf.get(segment.to) ?? []).length > 0
      /*
       * 分支点下面只有**一台**接插件：主线就顺着它走下去，那是「件接在路中间」。
       * 分支点下面挂着好几台：那是真的分叉（前舱一路、后舱一路），主干到这里就该结束，
       * 各支按 `chain` 的老规矩画成吊件 —— 不能把其中一支当主干，否则它的下游
       * 会被拽上主干，本来该有的二级分支环（`A1` 那层）整个消失。
       */
      const lone =
        connKids.length === 1 && dirSide(connKids[0]) === ''
          ? connKids[0]
          : undefined
      const carrier =
        cursor.kind === '接插件'
          ? connKids.find((segment) => dirSide(segment) === '')
          : lone
      if (carrier === undefined) break
      const target = nodeById.get(carrier.to)
      if (target === undefined || target.connector === '') break
      const carrierMm = carrier.lengthMm ?? DEFAULT_SEG_MM
      const carrierStart = x
      x += carrierMm * SCALE
      mmRun += carrierMm
      links.push({ x: (carrierStart + x) / 2, text: String(carrier.lengthMm ?? '') })
      segX.set(carrier.id, { x1: carrierStart, x2: x })
      const more = carries(carrier)
      placements.push({
        connector: target.connector,
        side: more ? 'on' : 'right',
        at: x,
        mm: carrier.lengthMm
      })
      drawn.add(target.connector)
      if (!more) break
      cursor = target
      continue
    }
    const length = next.lengthMm ?? DEFAULT_SEG_MM
    const startX = x
    x += length * SCALE
    mmRun += length
    links.push({ x: (startX + x) / 2, text: String(next.lengthMm ?? '') })
    segX.set(next.id, { x1: startX, x2: x })
    cursor = nodeById.get(next.to) ?? null
    if (cursor === null) break
    const named = cursor.name.trim()
    // 字母由 `branchLabels` 统一发：无名点也有一张脸（「分支点 G」），
    // 而不是让图上标空、抽屉里标 `n-0015`
    const short = labels.get(cursor.id) ?? ''
    chain.push({ id: cursor.id, x })
    /*
     * 只有分支点进 `spots`：断面（这一处进几根、出几根）和那个环都是分支才有的东西。
     * 过孔 / 固定点只是主干上的一个标记，进来会多画一个没有意义的环、多出一张空断面卡片。
     */
    if (cursor.kind === '分支点') {
      // 主干上每经过一个分支点，就记下它的位置与「上游是哪一段」——断面靠这段算
      spots.push({
        nodeId: cursor.id,
        name: named === '' ? '分支点' : named,
        remark: (cursor.remark ?? '').trim(),
        short,
        x,
        mm: mmRun,
        up: { id: next.id, mm: next.lengthMm },
        kids: kidsOf.get(cursor.id) ?? []
      })
    }
  }

  // 分支点下的接插件：上下交替；主干的最后一支把第一台摆到右端
  const lastId = chain.length > 0 ? chain[chain.length - 1].id : root.id
  const lastIsBranch = nodeById.get(lastId)?.kind === '分支点'
  const lastKids = kidsOf.get(lastId) ?? []
  const lastHasBranchKid = lastKids.some((segment) => nodeById.get(segment.to)?.kind === '分支点')
  const endSide = lastIsBranch && !lastHasBranchKid

  /**
   * 同一个点、同一侧挂好几台时要并排让开，不能叠成一条竖线。
   *
   * 以前靠「上下交替」天然避开；一旦人把两台都标成「上」，它们就会在同一个 `at` 上
   * 完全重合。真实图纸的做法是沿主干方向挨着排、各占一段，所以这里按护套宽度往前推。
   */
  const cursorOf = new Map<string, number>()

  /**
   * 已经摆下的护套占位（世界坐标矩形）。
   *
   * 同一个分支点内部靠 `cursorOf` 一排就够；但**相邻两个分支点的吊件也会撞**：
   * A 的三台往下铺完，可能正好落在 B 下面那台的宽度范围里 —— 数据一变（某段从
   * 300 改成 900），后画的那台护套就盖在前一台身上。以前没有任何检查，图上看不出
   * 问题只是因为 `h-0001` 这几段恰好深浅差得远。
   *
   * 这里逐个记下来，摆新的之前先算矩形、撞了就往右让一格，直到不撞。
   */
  const taken: { x1: number; x2: number; y1: number; y2: number }[] = []

  /** 一台吊件护套在图上占的矩形（与 `placeHouse` 里同一套算式，`dropOf` 也共用）。 */
  const rectOf = (
    side: 'up' | 'down',
    at: number,
    box: { w: number; h: number },
    away: number
  ): { x1: number; x2: number; y1: number; y2: number } => {
    const top =
      side === 'down'
        ? TRUNK_Y + away + LINE_LEN + STUB
        : TRUNK_Y - away - LINE_LEN - STUB - box.h
    return { x1: at - box.w / 2, x2: at + box.w / 2, y1: top, y2: top + box.h }
  }

  /** 横向留出 `SIDE_GAP`、纵向必须真的重叠，才算「撞上了」。 */
  const clashHit = (
    rect: { x1: number; x2: number; y1: number; y2: number },
    other: { x1: number; x2: number; y1: number; y2: number }
  ): boolean =>
    rect.y1 < other.y2 &&
    other.y1 < rect.y2 &&
    rect.x1 < other.x2 + SIDE_GAP &&
    other.x1 < rect.x2 + SIDE_GAP

  /*
   * 占位矩形用网格分桶：以前 `clash` 每次扫整张 `taken`（每摆一台还可能让好几格），
   * 大线束里 branch 一多就是 O(台数²)。分桶只负责缩小候选，判定仍走 `clashHit`，
   * 命中取**插入顺序最靠前**的那一条 —— 与逐条 `find` 的结果完全一致（让位方向依赖它）。
   */
  const CLASH_CELL = 256
  const takenGrid = new Map<string, number[]>()
  const cellOf = (cx: number, cy: number): string => `${cx},${cy}`
  const indexTaken = (index: number): void => {
    const r = taken[index]
    const cx1 = Math.floor(r.x1 / CLASH_CELL)
    const cx2 = Math.floor(r.x2 / CLASH_CELL)
    const cy1 = Math.floor(r.y1 / CLASH_CELL)
    const cy2 = Math.floor(r.y2 / CLASH_CELL)
    for (let cx = cx1; cx <= cx2; cx += 1) {
      for (let cy = cy1; cy <= cy2; cy += 1) {
        const key = cellOf(cx, cy)
        const list = takenGrid.get(key) ?? []
        list.push(index)
        takenGrid.set(key, list)
      }
    }
  }
  const clash = (
    rect: { x1: number; x2: number; y1: number; y2: number }
  ): { x1: number; x2: number } | undefined => {
    // 候选格子 = 判定条件放宽 `SIDE_GAP` 后的包围盒覆盖到的格子
    const qx1 = Math.floor((rect.x1 - SIDE_GAP) / CLASH_CELL)
    const qx2 = Math.floor((rect.x2 + SIDE_GAP) / CLASH_CELL)
    const qy1 = Math.floor(rect.y1 / CLASH_CELL)
    const qy2 = Math.floor(rect.y2 / CLASH_CELL)
    const seen = new Set<number>()
    for (let cx = qx1; cx <= qx2; cx += 1) {
      for (let cy = qy1; cy <= qy2; cy += 1) {
        for (const index of takenGrid.get(cellOf(cx, cy)) ?? []) seen.add(index)
      }
    }
    const order = [...seen].sort((a, b) => a - b)
    for (const index of order) {
      const other = taken[index]
      if (clashHit(rect, other)) return other
    }
    return undefined
  }

  for (const item of chain) {
    const kids = kidsOf.get(item.id) ?? []
    const connSegs = kids.filter((segment) => nodeById.get(segment.to)?.kind === '接插件')
    const atEnd = item.id === lastId && endSide
    const spotShort = labels.get(item.id) ?? ''
    let first = true
    /*
     * 先收再摆：同一分支点下的吊件按「**中 / 右 / 左**」对称摆开。
     *
     * 以前是一路往右排（第一台在分支点正下方，第二台往右一格……），三台就成了
     * 「从左往右一条斜排」。真实图纸里一个捆扎点分出几条支，是中间一台、两边各一台
     * —— 左右都走。要对称就得先知道这一侧一共几台、各自多宽，所以拆成两遍：
     * 先收（这一遍也顺手把「右」支和端部那台发出去），再按档位摆。
     */
    const legs = new Map<
      'up' | 'down',
      { segment: TreeSegmentRow; target: TreeNodeRow; box: { w: number; h: number }; away: number }[]
    >()

    for (const segment of connSegs) {
      const target = nodeById.get(segment.to)
      if (target === undefined || target.connector === '') continue
      // 件连件那段路已经在主干预走里画过了（`on` / `right`），这里不再画第二遍
      if (drawn.has(target.connector)) continue
      const goRight = (segment.dir ?? '').trim() === '右'
      const fixed = dirSide(segment)
      /*
       * 「主干末端那台摆到右端」是**兜底**：人明确填了「上 / 下」时，那条指令优先级
       * 更高，否则末端的分支点下面你标了「上」，图还是把它甩到右边去。
       */
      if (goRight || (atEnd && first && fixed === '')) {
        const step = (segment.lengthMm ?? DEFAULT_SEG_MM) * SCALE
        const key = `${item.id}|right`
        const used = cursorOf.get(key) ?? 0
        const at = item.x + used + step
        placements.push({ connector: target.connector, side: 'right', at, mm: segment.lengthMm })
        links.push({ x: item.x + used + step / 2, text: String(segment.lengthMm ?? '') })
        segX.set(segment.id, { x1: item.x + used, x2: at })
        // 这一台占掉「往前走多远」，下一台（同侧同点）从它后面接上
        cursorOf.set(key, used + step + SIDE_GAP)
      } else {
        const side = fixed !== '' ? fixed : upTurn ? 'up' : 'down'
        // 只有「没填方向」的那几台参与交替：填了「上」的不该把下一台的节奏打乱
        if (fixed === '') upTurn = !upTurn
        const list = legs.get(side) ?? []
        list.push({
          segment,
          target,
          box: boxOf(connById.get(target.connector)),
          away: dropOf(segment.lengthMm, DROP_MIN)
        })
        legs.set(side, list)
      }
      first = false
    }

    /*
     * 第二遍：按档位摆。
     *
     * `lanesOf` 给的是「中、右、左、右二、左二…」—— 两台时没有正中，一台右一台左；
     * 三台就是用户要的「左一个、右一个、中间一个」。每一档都从**自己那一侧已占到的
     * 边缘**往外推一个 `SIDE_GAP`，所以宽窄不同的护套间隙仍然一致。
     */
    for (const [side, list] of legs) {
      const lanes = lanesOf(list.length)
      let rightEdge = 0
      let leftEdge = 0
      for (let i = 0; i < list.length; i += 1) {
        const leg = list[i]
        const lane = lanes[i]
        let at =
          lane === 0
            ? item.x
            : lane > 0
              ? item.x + rightEdge + SIDE_GAP + leg.box.w / 2
              : item.x + leftEdge - SIDE_GAP - leg.box.w / 2
        /*
         * 撞上别人的吊件就往**自己这一侧**让（右边的继续往右、左边的继续往左），
         * 让到被撞那台的边缘外一个 `SIDE_GAP`。上限 64 次只防脏数据互相推不开。
         */
        for (let guard = 0; guard < 64; guard += 1) {
          const hit = clash(rectOf(side, at, leg.box, leg.away))
          if (hit === undefined) break
          at = lane < 0 ? hit.x1 - SIDE_GAP - leg.box.w / 2 : hit.x2 + SIDE_GAP + leg.box.w / 2
        }
        taken.push(rectOf(side, at, leg.box, leg.away))
        indexTaken(taken.length - 1)
        if (lane === 0) {
          rightEdge = leg.box.w / 2
          leftEdge = -leg.box.w / 2
        } else if (lane > 0) {
          rightEdge = at - item.x + leg.box.w / 2
        } else {
          leftEdge = at - item.x - leg.box.w / 2
        }
        /*
         * 出口只有一个：都在分支点那个点上。只要没落在分支点正上/正下方，就由一条
         * 横线接回去（`feedX` / `feedY`）—— 否则竖线落在「让开以后」的主干位置上，
         * 图上看起来像从主干中间凭空长出一条线。对称摆开之后几乎每台都需要这条横线。
         */
        placements.push({
          connector: leg.target.connector,
          side,
          at,
          mm: leg.segment.lengthMm,
          feedX: item.x,
          feedY:
            Math.abs(at - item.x) > 0.5
              ? TRUNK_Y + (side === 'up' ? -FEED_GAP : FEED_GAP)
              : undefined
        })
        segX.set(leg.segment.id, { x1: item.x, x2: item.x })

        /*
         * 二级及以下：这台吊线接插件脚下还长着分支点，就再画一层；那一层再长分支点，
         * 继续往下画（`layoutUnder` 递归）。以前这些子树整棵都不出现在图上（静默消失）：
         * 现在每一层都有一个环 + 一条短线，下面的接插件真的有位置可摆。
         */
        const railY = side === 'up' ? TRUNK_Y - leg.away : TRUNK_Y + leg.away
        const edgeY =
          side === 'up' ? railY - LINE_LEN - STUB - leg.box.h : railY + LINE_LEN + STUB + leg.box.h
        layoutUnder(leg.target.id, leg.target.connector, edgeY, at, side, spotShort, 0)
      }
    }
  }

  // 根就是接插件、没有分支点：只画一台
  const trunkEnd = Math.max(x, ...placements.filter((p) => p.side !== 'left').map((p) => p.at), 0)
  return { placements, trunkEnd, links, spots, offBranches, segX, sideBranches }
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

/**
 * 每根导线在这棵树上走了哪几段，每条段上因此有几根线经过。
 *
 * 树是连通无环的，两台设备之间只有一条路径：各自往上溯到分岔点（LCA），两边跨过的
 * 段合起来就是这根线经过的分支。**「经过分支」不用人去填**，它是算出来的 —— 这也是
 * 分支点断面能对上账的前提：段上的线数是数出来的，不是猜的。
 */
/** 一个并接点在树上对应的信息：压接点落在哪个节点、进几根、出几根。 */
interface SpliceInfo {
  id: string
  name: string
  /** 压接点（两边的共同祖先）。空 = 定位不到。 */
  anchor: string
  /** 进到这里的线根数（终点落在它）。 */
  incoming: number
  /** 从这里引出去的线根数（起点是它）。 */
  outgoing: number
}

/**
 * 并接点定位：进线与出线两头都落到树上，**共同祖先**就是压接发生的位置。
 *
 * 一根 B+ 主线从 CN1 出来、在 A 处压成三根给三个顶灯：进线那头是 CN1、出线那头是三台灯，
 * 四台的共同祖先正是分支点 A —— 也就是图纸上那个「一个孔一根粗线、到 A 压接分三根」的位置。
 * 两端有任何一个不在树上（端点被删、导线只填了一端），这个并接点就定位不到，图上不画。
 */
function readSplices(source: BoardSource): Map<string, SpliceInfo> {
  const out = new Map<string, SpliceInfo>()
  for (const row of source.splices ?? []) {
    out.set(row.id, { id: row.id, name: row.name, anchor: '', incoming: 0, outgoing: 0 })
  }
  if (out.size === 0) return out

  const nodeOfConnector = new Map<string, string>()
  for (const node of source.tree.nodes) {
    if (node.kind !== '接插件' || node.connector === '') continue
    if (!nodeOfConnector.has(node.connector)) nodeOfConnector.set(node.connector, node.id)
  }

  const parentOf = new Map<string, string>()
  for (const segment of source.tree.segments) {
    if (segment.to !== segment.from) parentOf.set(segment.to, segment.from)
  }
  const chainCache = new Map<string, string[]>()
  const chainOf = (node: string): string[] => {
    const hit = chainCache.get(node)
    if (hit !== undefined) return hit
    const list: string[] = []
    let cur: string | null = node
    const guard = source.tree.nodes.length + 2
    for (let i = 0; cur !== null && i < guard; i += 1) {
      list.push(cur)
      cur = parentOf.get(cur) ?? null
    }
    chainCache.set(node, list)
    return list
  }
  const lca = (nodes: string[]): string => {
    if (nodes.length === 0) return ''
    const first = chainOf(nodes[0])
    // 每条链建一次 Set：`includes` 在每个候选上都是线性的，深度一上来就成倍放大
    const sets = nodes.map((id) => new Set(chainOf(id)))
    for (const candidate of first) {
      if (sets.every((set) => set.has(candidate))) return candidate
    }
    return ''
  }

  /*
   * 锚点只用**出线**那一头的共同祖先。
   *
   * 进线那头通常是 CN1（树的根），把根也算进 LCA 的话，任何并接点都会被算到根上 ——
   * 压接明明发生在 A，图上却画到 CN1 旁边。出线那头是三台灯，它们的共同祖先才是 A。
   * 一根出线都没有的并接点（只进了不出去）才退回到进线那一头。
   */
  const outs = new Map<string, string[]>()
  const ins = new Map<string, string[]>()
  const push = (target: Map<string, string[]>, splice: string, other: string): void => {
    if (other === '') return
    const list = target.get(splice) ?? []
    list.push(other)
    target.set(splice, list)
  }

  for (const wire of source.wires) {
    const fromNode = wire.fromConnector !== '' ? nodeOfConnector.get(wire.fromConnector) ?? '' : ''
    const toNode = wire.toConnector !== '' ? nodeOfConnector.get(wire.toConnector) ?? '' : ''
    // 起点落在并接点 = 这根线从这里引出去；终点落在并接点 = 这根线进到这里
    if (wire.fromConnector === '' && wire.fromNode !== '' && out.has(wire.fromNode)) {
      out.get(wire.fromNode)!.outgoing += 1
      push(outs, wire.fromNode, toNode)
    }
    if (wire.toConnector === '' && wire.toNode !== '' && out.has(wire.toNode)) {
      out.get(wire.toNode)!.incoming += 1
      push(ins, wire.toNode, fromNode)
    }
  }

  for (const info of out.values()) {
    info.anchor = lca(outs.get(info.id) ?? []) || lca(ins.get(info.id) ?? [])
  }
  return out
}

function readFlow(source: BoardSource): {
  segFlow: Map<string, number>
  /** 每段里所有线的 Σd²（外径的平方和）与「截面没填、按 0.75 估」的根数。 */
  segArea: Map<string, { sumD2: number; unknown: number }>
  /** 并接点（含锚点）。断面要靠它算「这里多出来的几根是压接，不是错」。 */
  splices: Map<string, SpliceInfo>
} {
  const nodeOfConnector = new Map<string, string>()
  for (const node of source.tree.nodes) {
    if (node.kind !== '接插件' || node.connector === '') continue
    /*
     * **先到先得**，不覆盖。
     *
     * 一台接插件被两个节点占用时（属性面板会置灰、后端会拦，但历史上存过的数据还在），
     * 以前这里是 `set` —— 后者盖掉前者，这根线路上所有导线都算到后一个节点，
     * 前一个节点的断面变成「0 进 0 出」。一个数字错、一个数字对，人只会觉得断面算错了。
     * 只认第一个，至少两台设备的位置和断面都还是各自的（问题清单会说清楚重复占用）。
     */
    if (!nodeOfConnector.has(node.connector)) nodeOfConnector.set(node.connector, node.id)
  }

  // 孔上才有截面（`wire` 是 mm² × 100 的整数）：一根线两端各一个孔，优先取起点那端
  const gauge = new Map<string, number>()
  for (const set of source.pins) {
    for (const row of set.configs['标准'] ?? []) {
      if (row.wire !== null && row.wire !== undefined && row.wire > 0) {
        gauge.set(`${set.connector}|${row.no}`, row.wire)
      }
    }
  }

  const segFlow = new Map<string, number>()
  const segArea = new Map<string, { sumD2: number; unknown: number }>()
  const splices = readSplices(source)
  // 走向树的父指针只建一次：以前每根线 `routeBetween` 都重建一遍 Map（O(线 × 段)）
  const index = routeIndex(source.tree)

  for (const wire of source.wires) {
    /*
     * 端点三种：接插件孔、并接点、空。
     *
     * 并接点在树上没有节点（`tree.rs` 跳过它），所以这里把它换成**压接点**：进线算到压接点
     * 为止，出线从压接点算起。这样「一根主线 → 在 A 处压接 → 三根到三个灯」在流量上就是
     * A 之前 1 根、A 之后 3 根，正好是图上的样子。
     */
    const from =
      wire.fromConnector !== '' ? nodeOfConnector.get(wire.fromConnector) ?? '' : splices.get(wire.fromNode)?.anchor ?? ''
    const to =
      wire.toConnector !== '' ? nodeOfConnector.get(wire.toConnector) ?? '' : splices.get(wire.toNode)?.anchor ?? ''
    if (from === '' || to === '') continue
    const route = routeWithIndex(index, from, to)
    if (route === null) continue

    const mm2 =
      gauge.get(`${wire.fromConnector}|${wire.fromPin}`) ??
      gauge.get(`${wire.toConnector}|${wire.toPin}`) ??
      0
    // 截面没填不能假装知道：按 0.75 估一条，但记下来，卡片上要说「是估的」
    const d = mm2 > 0 ? wireOd(mm2 / 100) : wireOd(0.75)

    for (const seg of route.segs) {
      segFlow.set(seg, (segFlow.get(seg) ?? 0) + 1)
      const area = segArea.get(seg) ?? { sumD2: 0, unknown: 0 }
      area.sumD2 += d * d
      if (mm2 <= 0) area.unknown += 1
      segArea.set(seg, area)
    }
  }

  return { segFlow, segArea, splices }
}

/**
 * 分支点的断面：进多少、分出去多少、主干还带多少。
 *
 * `own` 是直接挂在这个点下的设备占用的线数，`along` 是继续沿主干走的线数，
 * 两者之和必须等于 `pass`。**不闭合就说明有导线落不到这棵树上**（漏节点、段断了、
 * 或者导线的终点其实是并接点）—— 这个错误以前是看不出来的。
 */
function buildBranches(
  source: BoardSource,
  spots: BranchSpot[],
  segFlow: Map<string, number>,
  segArea: Map<string, { sumD2: number; unknown: number }>,
  splices: Map<string, SpliceInfo>,
  placements: Placement[]
): BoardBranch[] {
  const nodeById = new Map(source.tree.nodes.map((node) => [node.id, node]))
  const byConnector = new Map(source.connectors.map((connector) => [connector.id, connector]))
  /**
   * 主干末端那台（画在主干预走方向上、朝右的那台）不算「从这里分出去」——
   * 它和主干在同一条线上，只是主干到此为止。混进 `own` 会让最后一个分支点
   * 显示成「分出 8 根、继续 0 根」，看着像主干断了。
   */
  const tailSet = new Set(placements.filter((item) => item.side === 'right').map((item) => item.connector))

  /**
   * 无名分支点补字母：图上标的是「第几个分叉」，不是节点 id。
   *
   * 走一遍 spots 顺序发 A、B、C……，已经被占用的字母跳过 —— 加了新点之后，
   * 原来那些 A~F 不会因为多了一个点而改名（名字一变，人对账的记录就全乱）。
   */
  const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'
  const takenShort = new Set(spots.map((spot) => spot.short).filter((short) => short !== ''))
  let letterCursor = 0
  const nextShort = (): string => {
    while (letterCursor < LETTERS.length && takenShort.has(LETTERS[letterCursor])) letterCursor += 1
    if (letterCursor >= LETTERS.length) return `#${spots.length}`
    const letter = LETTERS[letterCursor]
    takenShort.add(letter)
    letterCursor += 1
    return letter
  }

  const signalsOf = (connector: string): string[] => {
    const set = source.pins.find((item) => item.connector === connector)
    return (set?.configs['标准'] ?? []).filter((row) => row.signal !== '').map((row) => row.signal)
  }

  /*
   * 并接点让「分出 + 继续」比「进入」多，这不是错。
   *
   * 一根 2.5 的 B+ 主线从 CN1 拉到 A，在 A 压接成三根 0.75 分别给三个顶灯：A 之前 1 根、
   * A 之后 3 根。图上一直是这么画的，断面上「多出 2 根」正是压接点。所以先把每个并接点
   * 记到它所在的那个分支点名下，判等式时把这个差值当成解释得通的部分。
   */
  const parentOf = new Map<string, string>()
  for (const segment of source.tree.segments) {
    if (segment.to !== segment.from) parentOf.set(segment.to, segment.from)
  }
  const branchOfAnchor = (anchor: string): string => {
    if (anchor === '') return ''
    let cur: string | null = anchor
    const guard = source.tree.nodes.length + 2
    for (let i = 0; cur !== null && i < guard; i += 1) {
      if (nodeById.get(cur)?.kind === '分支点') return cur
      cur = parentOf.get(cur) ?? null
    }
    return ''
  }
  const gainOf = new Map<string, { gain: number; names: string[] }>()
  for (const info of splices.values()) {
    const delta = info.outgoing - info.incoming
    if (delta <= 0) continue
    const host = branchOfAnchor(info.anchor)
    if (host === '') continue
    const prev = gainOf.get(host) ?? { gain: 0, names: [] }
    prev.gain += delta
    prev.names.push(info.name === '' ? info.id : info.name)
    gainOf.set(host, prev)
  }

  return spots.map((spot) => {
    const pass = spot.up === null ? 0 : (segFlow.get(spot.up.id) ?? 0)
    const area = spot.up === null ? undefined : segArea.get(spot.up.id)
    const diaMm = area === undefined ? null : bundleDia(area.sumD2, pass)
    const connKids = spot.kids.filter((segment) => nodeById.get(segment.to)?.kind === '接插件')
    const branchKids = spot.kids.filter((segment) => nodeById.get(segment.to)?.kind === '分支点')
    const isTail = (segment: TreeSegmentRow): boolean =>
      tailSet.has(nodeById.get(segment.to)?.connector ?? '')
    const ownKids = connKids.filter((segment) => !isTail(segment))
    const tailKids = connKids.filter(isTail)
    const own = ownKids.reduce((sum, segment) => sum + (segFlow.get(segment.id) ?? 0), 0)
    const along =
      tailKids.reduce((sum, segment) => sum + (segFlow.get(segment.id) ?? 0), 0) +
      branchKids.reduce((sum, segment) => sum + (segFlow.get(segment.id) ?? 0), 0)

    const devices: string[] = []
    const signals: string[] = []
    for (const segment of ownKids) {
      const connector = nodeById.get(segment.to)?.connector ?? ''
      if (connector === '') continue
      const code = byConnector.get(connector)?.code ?? ''
      if (code !== '' && !devices.includes(code)) devices.push(code)
      for (const signal of signalsOf(connector)) if (!signals.includes(signal)) signals.push(signal)
    }

    let level: BoardBranch['level'] = 'ok'
    let note = ''
    const short = spot.short === '' ? nextShort() : spot.short
    const gain = gainOf.get(spot.nodeId)
    const gainMm = gain?.gain ?? 0
    const diff = own + along - pass
    if (pass === 0 && own === 0 && along === 0) {
      level = 'warn'
      note = '没有任何导线经过这里'
    } else if (diff !== 0 && diff !== gainMm) {
      level = 'warn'
      note =
        gain === undefined
          ? `断面不闭合：分出 ${own} + 继续 ${along} ≠ 进入 ${pass}`
          : `断面不闭合：分出 ${own} + 继续 ${along} ≠ 进入 ${pass}（并接 ${gain.names.join('、')} 只解释得了 ${gainMm} 根）`
    } else if (gain !== undefined && diff > 0) {
      // 并接点在这里：进得少、出得多，正是「一根主线压接成几根」
      level = 'info'
      note = `并接 ${gain.names.join('、')}：进 ${pass} 根、出 ${own + along} 根，多的 ${diff} 根是同一根铜在这里压接分出去的`
    } else if (own === 0 && pass > 0) {
      level = 'info'
      /*
       * 分出去 0 根有两种完全不同的原因，**不能说成同一句**：
       *
       * - 这个点下面根本没挂设备（多半是多按了一下「加分叉点」）→ 该挂设备或删掉；
       * - 设备挂上了，但它们一台都没接线（孔位还没录、或者孔全是空置/预留）→
       *   这时说「要么把设备挂到它下面」等于让人做一件已经做完的事。
       */
      note =
        devices.length > 0
          ? `分出去 ${devices.length} 台（${devices.join('、')}），但一根线都没接到它们的孔上：先把孔位录好、把要接的孔设成「已用」，再在导线表里连过去`
          : `没有一根线在这里分开（进入 ${pass} 根、继续 ${along} 根）：要么把设备挂到它下面，要么删掉它`
    } else if (own <= 1 && pass <= 2) {
      level = 'info'
      note = '只有一进一出的小吊点，可考虑与相邻分支点合并'
    }

    return {
      id: spot.nodeId,
      name: spot.name,
      short,
      remark: spot.remark,
      x: spot.x,
      labelX: spot.x + 7,
      labelY: TRUNK_Y + 6,
      remarkX: spot.x + 7,
      remarkY: TRUNK_Y + 17,
      mm: spot.mm,
      pass,
      own,
      along,
      devices,
      signals,
      up: spot.up,
      downs: spot.kids.map((segment) => ({ id: segment.id, mm: segment.lengthMm })),
      diaMm,
      level,
      note
    }
  })
}

/**
 * 一条吊线画多长：**按段长等比**（`mm × SCALE`），只有短得放不下护套上方那行字时才兜住。
 *
 * `floor` 不是比例尺，是「再短也要留出这一块」。一级吊线用 `DROP_MIN`，二级分支下面
 * 还挂着环，所以传 `SIDE_DROP`。两处（给 `layoutUnder` 算第二层基线 y、`placeHouse`
 * 里画护套）**必须调同一个函数** —— 各写一遍就会错开一截，环和方块对不上。
 */
function dropOf(mm: number | null, floor: number): number {
  return Math.max((mm ?? DEFAULT_SEG_MM) * SCALE, floor)
}

/**
 * 同一侧 N 台的横向档位：`0` = 分支点正上/正下方，`+k` = 右边第 k 层，`-k` = 左边第 k 层。
 *
 * 三台 → 中、右、左（用户要的「左边一个、右边一个、中间一个」）；
 * 两台 → 右、左（对称，正中留空）；五台 → 中、右、左、右二、左二。
 * 偶数时没有正中，是从右边起排 —— 图纸上分支点不会「偏着一台」。
 */
function lanesOf(count: number): number[] {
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

function placeHouse(connector: ConnectorRow, placement: Placement, pins: BoardPin[]): BoardHouse {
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
  let rail = { x1: placement.at, y1: TRUNK_Y, x2: placement.at, y2: TRUNK_Y }
  let drop: BoardHouse['drop'] = null
  let feed: BoardHouse['feed'] = null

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
  } else if (placement.side === 'on') {
    /*
     * 串在主干上的件（件连件的中转台）：方块**骑在主干线上**，帘子从它的下缘出。
     *
     * 以前这种件根本画不出来：主干只沿「非接插件」走，一遇到接插件就停，它后面的
     * 节点整棵消失 —— 图上只剩前面一两台，看起来就是「画不出来」。现在方块盖住
     * 主干那一小段（绘制顺序：主干先画、方块后画），视觉上正好是「束进方块、对面出来」。
     */
    x = placement.at - w / 2
    y = TRUNK_Y - h / 2
    const railY = TRUNK_Y + h / 2 + STUB + LINE_LEN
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
function trimHouse(house: BoardHouse): void {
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
    // 汇总线是竖的：y 范围要含主干（`TRUNK_Y`），否则端子线横过去落在半空
    const ys = [first.y, last.y, TRUNK_Y]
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

/**
 * 把「没画的那几支」折成图上的一条提示：同一个分叉点只标一次，写清有几支、多少段、几台。
 *
 * 只算**能看见的分叉点**：分支图里主轴可能就被切在中间，提「另一支没画」反而添乱。
 */
function forksOf(off: OffBranch[], spots: BranchSpot[], left: number, right: number): BoardFork[] {
  const byFrom = new Map<string, OffBranch[]>()
  for (const item of off) {
    const list = byFrom.get(item.from) ?? []
    list.push(item)
    byFrom.set(item.from, list)
  }
  const forks: BoardFork[] = []
  for (const [from, list] of byFrom) {
    const spot = spots.find((item) => item.nodeId === from)
    if (spot === undefined) continue
    if (spot.x < left - 1 || spot.x > right + 1) continue
    const segs = list.reduce((sum, item) => sum + item.segs, 0)
    const devices = list.reduce((sum, item) => sum + item.devices, 0)
    forks.push({
      x: spot.x,
      y: TRUNK_Y,
      label: `另 ${list.length} 支 · ${segs} 段 · ${devices} 台`,
      segments: list.map((item) => item.segment)
    })
  }
  return forks
}

export function buildBoard(source: BoardSource, scope: BoardScope = { kind: 'all' }): Board {
  const byId = new Map(source.connectors.map((connector) => [connector.id, connector]))
  // 孔位表 + 导线表各建一次索引，供下面每台接插件取自己的孔（以前在 pinsOf 里按台重建）
  const pinSets = new Map(source.pins.map((item) => [item.connector, item]))
  const wireAt = wireLookup(source.wires)
  const flow = readFlow(source)
  const { placements, trunkEnd, links, spots, offBranches, segX, sideBranches } = readPlacements(source)

  /** 功能视图的筛子：信号名优先，没填才退到功能描述（两个都进下拉会出一堆重复项）。 */
  const hitOf = scope.kind === 'feature' ? scope.value : ''
  const matches = (pin: BoardPin): boolean =>
    hitOf !== '' && (pin.signal !== '' ? pin.signal : pin.feature) === hitOf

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

  /*
   * 功能视图 + 「只看这条回路」：把整台都没命中的接插件先滤掉，再走后面同一套布局。
   *
   * 一定要在 `kept` 阶段滤，不能等到画的时候跳过 —— 布局本身（左右游标、避让、
   * 主干 `left/right`、画幅）都是按 `kept` 算的，画的时候跳过会留一地空洞。
   * 一台都没命中时不做裁剪：那会得到一张空图，还不如让用户看到「这个信号没录进孔表」。
   */
  if (hitOf !== '' && scope.kind === 'feature' && scope.only === true) {
    const matched = placements.filter((item) => {
      const connector = byId.get(item.connector)
      if (connector === undefined) return false
      return pinsOf(pinSets, wireAt, connector).some(matches)
    })
    if (matched.length > 0) {
      kept = matched
      // 主干留挂点前一小截：这一段是从主干某处出去的，整段砍掉就看不出它挂在哪儿
      trunkX1 = Math.min(...matched.map((item) => item.at)) - 60
    }
  }

  const houses: BoardHouse[] = []
  for (const placement of kept) {
    const connector = byId.get(placement.connector)
    if (connector === undefined) continue
    const pins = pinsOf(pinSets, wireAt, connector)
    const house = placeHouse(connector, placement, pins)
    if (hitOf !== '') {
      const hit = pins.map(matches)
      // 一台都没命中时不留空的 hit 数组：那会把整台都画淡，看不出结构
      house.hit = hit.some(Boolean) ? hit : null
      if (house.hit !== null && scope.kind === 'feature' && scope.only === true) {
        house.only = true
        trimHouse(house)
      }
    }
    houses.push(house)
  }

  const positions = kept.map((item) => item.at)
  // 二级分支点只画母件还在图上的那几个：分支视图切掉一部分时不能留孤立的环
  const keptIds = new Set(kept.map((item) => item.connector))
  const sides = sideBranches.filter((item) => keptIds.has(item.parent))
  const left = trunkX1 ?? Math.min(0, ...positions)
  // 主干只画到最后一个落点：右端那台接插件挂在自己的汇总线上，主干不该穿进它的护套
  const right = Math.max(trunkX1 === null ? trunkEnd : left + 120, ...positions, left + 120)

  const xs = houses.flatMap((house) => [house.x, house.x + house.w, house.rail.x1, house.rail.x2])
  const ys = houses.flatMap((house) => [house.y, house.y + house.h, house.rail.y1, house.rail.y2])
  const x1 = Math.min(left, ...xs)
  const x2 = Math.max(right, ...xs)
  const y1 = Math.min(TRUNK_Y, ...ys)
  const y2 = Math.max(TRUNK_Y, ...ys, ...sides.map((item) => item.y))
  // 分支图只标这一截里的段长：上游那些数字留着会散在画外，看着像图上多了东西
  const segs =
    scope.kind === 'branch' ? links.filter((link) => link.x > left && link.x < right) : links

  // 分支点只画在主干看得见的范围内：分支视图里不该冒出上游那些点
  const branches = buildBranches(source, spots, flow.segFlow, flow.segArea, flow.splices, placements).filter(
    (item) => item.x >= left - 1 && item.x <= right + 1
  )

  // 主干按段画：每一段的笔宽就是这一段束的粗细，走到分叉点会缩下去
  const segById = new Map(source.tree.segments.map((segment) => [segment.id, segment]))
  const runs: BoardRun[] = []
  for (const [id, span] of segX) {
    const a = Math.max(span.x1, left)
    const b = Math.min(span.x2, right)
    if (b - a < 1) continue
    const wires = flow.segFlow.get(id) ?? 0
    const area = flow.segArea.get(id)
    const diaMm = area === undefined ? null : bundleDia(area.sumD2, wires)
    const lenMm = segById.get(id)?.lengthMm ?? null
    runs.push({
      id,
      x1: a,
      x2: b,
      wires,
      diaMm,
      width: trunkWidth(diaMm),
      unknown: area?.unknown ?? 0,
      lenMm
    })
  }
  runs.sort((leftRun, rightRun) => leftRun.x1 - rightRun.x1)

  // 主干分叉里没画进总图的那几支：图上标断口（分支视图里不标——它本来就只画一支）
  const forks = scope.kind === 'all' ? forksOf(offBranches, spots, left, right) : []

  /*
   * 并接点画在哪：压接点本身在树上没有节点，只能借它的**锚点**（出线那一头的共同祖先）落位置。
   * 锚在主干分支点上 → 画在那个环的上方一点点；锚在某台接插件上（两端都短、没经过分支点）
   * → 画在那台接插件下面。定位不到的（端点被删了）也留着，`placed=false`，清单里点名。
   *
   * 压接点本身落在**导线（主干线）上**：它本来就是束里一个真实的压接位置，悬空画在线的上方
   * 会被读成「线外还有一个零件」。落到接插件上时同理，点贴在护套轮廓底边上。
   *
   * **每个并接点单独画、单独标名字**：电气上它们必须按信号分开（不同信号压在一起就是短路），
   * 不能合成一个点把 J2/J3/J4 并成「J2×3」—— 那样图上既看不出各是哪个点，进/出根数也
   * 加在一起算错了。落在同一锚点上的几个并接点沿导线左右错开一点，名字行逐行抬高。
   */
  const SPLICE_DOT_GAP = 14
  const SPLICE_LABEL_GAP = 13
  const nodeById = new Map(source.tree.nodes.map((node) => [node.id, node]))
  const spotOf = new Map(spots.map((spot) => [spot.nodeId, spot]))
  const houseOf = new Map(houses.map((house) => [house.id, house]))
  const rawSplices: { info: SpliceInfo; x: number; y: number; at: string; placed: boolean }[] = []
  const anchorCount = new Map<string, number>()
  for (const info of flow.splices.values()) {
    const spot = spotOf.get(info.anchor)
    const anchorConnector = nodeById.get(info.anchor)?.connector ?? ''
    const house = anchorConnector === '' ? undefined : houseOf.get(anchorConnector)
    let x = 0
    let y = 0
    let at = ''
    let placed = false
    if (spot !== undefined) {
      x = spot.x
      y = TRUNK_Y
      at = branches.find((item) => item.id === info.anchor)?.short ?? ''
      placed = true
    } else if (house !== undefined) {
      x = house.x + house.w / 2
      y = house.y + house.h
      at = house.code
      placed = true
    }
    if (placed) {
      const key = `${x}|${y}`
      anchorCount.set(key, (anchorCount.get(key) ?? 0) + 1)
    }
    rawSplices.push({ info, x, y, at, placed })
  }
  const anchorIndex = new Map<string, number>()
  const allSplices: BoardSplice[] = rawSplices.map(({ info, x, y, at, placed }) => {
    let dotX = x
    let labelY = y
    if (placed) {
      const key = `${x}|${y}`
      const total = anchorCount.get(key) ?? 1
      const row = anchorIndex.get(key) ?? 0
      anchorIndex.set(key, row + 1)
      dotX = x + (row - (total - 1) / 2) * SPLICE_DOT_GAP
      labelY = y - 14 - row * SPLICE_LABEL_GAP
    }
    return {
      id: info.id,
      name: info.name,
      x: dotX,
      y,
      labelY,
      incoming: info.incoming,
      outgoing: info.outgoing,
      gain: info.outgoing - info.incoming,
      at,
      placed
    }
  })
  const shownSplices = allSplices.filter(
    (item) => !item.placed || (item.x >= left - 1 && item.x <= right + 1)
  )

  /*
   * 分支点出口的那一小段竖线：从基线到吊件横线的高度（`FEED_GAP`）。
   *
   * 奇数台时正中那台自己就有一条从基线直下的竖线，看不出缺；**偶数台一左一右，
   * 两条横线都从基线外 30 处起步，中间那 30 没人画** —— 图上就是「两台接插件
   * 跟分支点断开」。同一个分支点只补一条（key 带上基线 y 和横线 y，二级分支各自独立）。
   */
  const stems: Board['stems'] = []
  const seenStem = new Set<string>()
  /*
   * 有正中那台的簇不用补：它自己的竖线就从基线直下，已经把这 30 盖住了。
   * 补了也不出错（同 x 重叠、颜色不透明），但会多一条「不跟着聚焦淡」的线。
   */
  const centered = new Set<string>()
  for (const house of houses) {
    if (house.feed !== null || house.drop === null) continue
    if (house.side !== 'up' && house.side !== 'down') continue
    centered.add(`${house.drop.x}|${house.baseY}`)
  }
  for (const house of houses) {
    const feed = house.feed
    if (feed === null) continue
    if (Math.abs(feed.y1 - house.baseY) < 0.5) continue
    if (centered.has(`${feed.x1}|${house.baseY}`)) continue
    const key = `${feed.x1}|${house.baseY}|${feed.y1}`
    if (seenStem.has(key)) continue
    seenStem.add(key)
    stems.push({ x1: feed.x1, y1: house.baseY, x2: feed.x1, y2: feed.y1 })
  }

  const segments = spreadSegmentLabels(
    segs.map((link) => ({ x: link.x, y: TRUNK_Y - 12, text: link.text }))
  )
  const { branches: branchesWithLabels, sides: sidesWithLabels } = placeBranchLabels(
    branches,
    houses,
    stems,
    forks,
    sides,
    shownSplices,
    segments,
    left,
    right
  )

  // 护套外三行字（编号 / 名称 / 型号）在四侧都要留得下：上方约 55、下方约 42、左右按件号长度留 64。
  let bx1 = x1 - 64
  let by1 = Math.min(y1, ...shownSplices.filter((item) => item.placed).map((item) => item.y)) - 62
  let bx2 = x2 + 64
  let by2 = y2 + 52
  for (const item of branchesWithLabels) {
    const w = Math.max(textW(`${item.short} ${item.own}\u00b7${item.along}`) + 7.4, textW(item.remark) + 4)
    const h = item.remark === '' ? 10 : 21
    bx1 = Math.min(bx1, item.labelX - 4)
    bx2 = Math.max(bx2, item.labelX + w + 4)
    by1 = Math.min(by1, item.labelY - 4)
    by2 = Math.max(by2, item.labelY + h + 4)
  }
  for (const item of sidesWithLabels) {
    const text = item.mm === null ? item.label : `${item.label} ${item.mm}`
    const w = Math.max(textW(text) + 2, textW(item.remark) + 4)
    const h = item.remark === '' ? 10 : 21
    bx1 = Math.min(bx1, item.labelX - 4)
    bx2 = Math.max(bx2, item.labelX + w + 4)
    by1 = Math.min(by1, item.labelY - 4)
    by2 = Math.max(by2, item.labelY + h + 4)
  }

  return {
    houses,
    branches: branchesWithLabels,
    runs,
    forks,
    sideBranches: sidesWithLabels,
    splices: shownSplices,
    stems,
    trunk: { x1: left, x2: right, y: TRUNK_Y },
    segments,
    bounds: {
      /*
       * 四周留 40：编号/型号现在画在护套外面（见 `boardDraw` 的 `pillTitle`），
       * 上挂件往上写两行约 31 高，还得让开插合面的舌，留 24 会被裁掉字头。
       */
      x1: bx1,
      y1: by1,
      x2: bx2,
      y2: by2
    }
  }
}
