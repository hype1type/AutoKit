/**
 * 线束图的绘制层。
 *
 * 只吃「模型 + 视口」，不读任何 ref、不碰 api：同一张图换个视口再画一遍就该一模一样。
 *
 * 三条画法规矩（v2 起定下，`docs/harness-board.md` §7.1）：
 * 1. **颜色只属于端子引线**。汇总线、吊线、主干一律纯黑 —— 真实图纸不是彩色的，
 *    颜色是软件能给的那点额外信息，给到端子那一小段就够了。
 * 2. **文字落在线的侧面，不压线、不断线**。竖走贴线左侧，横走贴线上方。
 * 3. **数字只标在线上**（段长写主干段上方、吊线长写吊线旁），不压任何框。
 */
import type { Board, BoardBranch, BoardFork, BoardHouse } from './boardModel'
import { CELL_H, CELL_W, HEAD_H, HEAD_PAD, TRUNK_Y } from './boardModel'
import type { PinFocus } from './issueFocus'
import { cavityCell } from './housingTemplate'

/*
 * 颜色分两套：浅色纸（打印/白天用）和深色纸（暗色主题）。
 *
 * 为什么要两套、以及**不能只换一个底色**：图纸上的颜色是有含义的（`1-0.75 红` 就是红那根线），
 * 深色底上把「红」直接搬过去会暗到看不出颜色，而把「黑」画成黑就是画在纸上没画。所以深色纸是
 * 一整套**同色相、提亮度**的映射，只有和底色几乎同色的那根（深色纸上是「黑」）额外描一圈反差边
 * —— 和浅色纸上「白线描灰边」是同一条规矩：颜色照实，靠边线让它可见。
 */
export interface BoardPalette {
  /** 主干、汇总线、吊线的墨色。 */
  ink: string
  /** 纸（画布底色、空心环/断口的内芯）。 */
  sheet: string
  /**
   * 护套的底色。比纸亮（浅色纸）/ 亮一档（深色纸），让一件在空处也有个「面」。
   *
   * 孔**不用**这个色：孔是白的（= 纸色），所以孔看起来是挖穿的空腔 —— 这是跑道图形的
   * 关键一笔，孔和护套底一个色就成了一片糊。
   */
  houseFill: string
  /**
   * 母头孔圈的描边色（公头用 `muted`，比它实一档）。
   *
   * 一台上光孔就有八圈，孔边要是和护套外框一个份量，件看起来就是一叠圆环。
   */
  pinEdge: string
  muted: string
  /** 正在看的那一处（分支点、二级环）：强调色。 */
  accent: string
  /** 并接点：紫色实心点。和分支点的空心环、断口的橙色虚线都不同。 */
  splice: string
  /** 段长数字这类「次要但要读」的字。 */
  dimText: string
  /** 空置孔的叉。 */
  freePin: string
  /** 被挑出来的孔（校验提醒聚焦）的孔号块底。 */
  hotFill: string
  danger: string
  ok: string
  info: string
  /**
   * 和纸几乎同色的那一种导线颜色 + 它的描边色（`null` = 这纸上不需要描边）。
   * 浅色纸上是「白」，深色纸上是「黑」。
   */
  halo: { color: string; edge: string } | null
  wire: Record<string, string>
  wireUnknown: string
}

const PALETTE_LIGHT: BoardPalette = {
  ink: '#1f2430',
  sheet: '#fbfcfd',
  houseFill: '#f4f7fc',
  pinEdge: '#c8d0de',
  muted: '#6b7280',
  accent: '#3b58a5',
  splice: '#6a4bb0',
  dimText: '#3a4150',
  freePin: '#c2c9d3',
  hotFill: '#dce6fa',
  danger: '#d93b30',
  ok: '#2e7d32',
  info: '#ef6c00',
  halo: { color: '#ffffff', edge: '#8d94a1' },
  wire: {
    红: '#d93b30',
    黑: '#1f2430',
    白: '#ffffff',
    蓝: '#1976d2',
    绿: '#2e7d32',
    黄: '#e6a400',
    棕: '#8d6e63',
    灰: '#9aa1ad',
    橙: '#ef6c00',
    紫: '#6a1b9a',
    粉: '#d4518c'
  },
  wireUnknown: '#9aa1ad'
}

/**
 * 深色纸的取值和 `styles/base.css` 的 `--sheet-bg` / `--text` / `--muted` 同一档，别各写一套。
 * 导线只提亮、不改色相：数据说「绿」，看的还是绿，只是亮到黑底上看得见。
 *
 * 边框比 `--border`（#3a4048）亮一档：护套的底色就是纸色，框再和纸一个亮度，
 * 那一排接插件在没有吊线的地方就只剩一团糊 —— 纸深了，框得相应亮。
 */
const PALETTE_DARK: BoardPalette = {
  ink: '#e6e9ef',
  sheet: '#1a1d22',
  houseFill: '#1e2229',
  pinEdge: '#48525f',
  muted: '#9aa3b2',
  accent: '#7f9be0',
  splice: '#b49ae6',
  dimText: '#c7cdd8',
  freePin: '#5c6675',
  hotFill: '#2c3b57',
  danger: '#ef6b68',
  ok: '#57b96a',
  info: '#f29a3d',
  halo: { color: '#1f2430', edge: '#6f7a8c' },
  wire: {
    红: '#ef5a4d',
    黑: '#1f2430',
    白: '#ffffff',
    蓝: '#4c9be8',
    绿: '#4caf50',
    黄: '#f0b429',
    棕: '#a98477',
    灰: '#aab2be',
    橙: '#ff8a3d',
    紫: '#a86bd6',
    粉: '#e87ab0'
  },
  wireUnknown: '#8b94a3'
}

/** 深色主题用哪套颜色。`dark` 未传就是浅色纸（导出永远走浅色纸，见 `BoardCanvas` 的导出）。 */
export function paletteFor(dark: boolean | undefined): BoardPalette {
  return dark === true ? PALETTE_DARK : PALETTE_LIGHT
}

const LABEL_FONT = '8.5px Consolas, "Microsoft YaHei", monospace'
const HEAD_FONT = '600 9.5px Consolas, "Microsoft YaHei", monospace'
const SUB_FONT = '8px Consolas, "Microsoft YaHei", monospace'
const DIM_FONT = '9px Consolas, "Microsoft YaHei", monospace'

const DOT_R = 2.6
const TRUNK_W = 2.4
const DROP_W = 2.0
const WIRE_W = 1.2
const RAIL_W = 2.1

export interface BoardView {
  zoom: number
  /** 人已经核对过的分支点 id：环画成绿实心。这一版只活在内存，不落数据。 */
  checked?: Set<string>
  /** 正在看的那处二级（及以下）分支点的 label：环画成强调色。 */
  sideFocus?: string
  /** 正在看的那处并接点 id：实心点画大一圈、强调色。 */
  spliceFocus?: string
  /** 电气校验报了错的接插件 id：右上角标红三角。 */
  flagged?: Set<string>
  /** 鼠标停在这个分支点上：把它的全名（结构抽屉里那行「名称」）写在环上方。 */
  branchFocus?: string
  /** 暗色主题：整张图纸换成深色纸（详见 `paletteFor`）。不传 = 浅色纸。 */
  dark?: boolean
  /**
   * 分支点分线的画法。
   *
   * - `elbow`（默认）= 折线：先横一小段（`house.feed`）再竖下来，像「山」字；
   * - `diagonal` = 一条斜线，从分支点直接斜插到汇总线，几台一起看是一把扇子。
   *
   * 两种都是真实总图里的画法（老图纸偏斜线、现代图纸偏折线），所以只做画法开关，
   * 不动模型 —— 模型里 `feed` / `drop` 都还在，切回来立刻就是原样。
   */
  linkStyle?: 'elbow' | 'diagonal'
  /**
   * 校验提醒聚焦：只画这条提醒涉及的孔和导线经过的束段，其余**不画**。
   *
   * 不重排布局 —— 提醒要「看清这个孔在图的哪儿」，把别的台挪走反而丢上下文。
   * 哪些东西留下、哪些不画由 `focusCutsOf` 决定（模型里算，可测）。
   */
  pinFocus?: PinFocus
  /**
   * 走线追踪：和校验聚焦同一套裁切/高亮，但中线用被追的导线（或信号）的线色，
   * 并且把线端点上的并接点也一起点亮。
   */
  trace?: {
    focus: PinFocus
    /** 线色原值（中文色名）；空 = 退回强调色。 */
    color: string
    splices: Set<string>
  }
}

/** 走线高亮用的颜色：按当前纸的线色表取；和纸同色的那根用反差边色，免得看不见。 */
function traceStroke(pal: BoardPalette, color: string): string {
  if (color === '') return pal.accent
  if (pal.halo !== null && color === pal.halo.color) return pal.halo.edge
  return pal.wire[color] ?? pal.accent
}

/** 当前生效的聚焦：校验聚焦优先，其次走线追踪。 */
function activeFocusOf(view: BoardView): PinFocus | undefined {
  return view.pinFocus ?? view.trace?.focus
}

function focusColorOf(view: BoardView, pal: BoardPalette): string {
  if (view.pinFocus !== undefined || view.trace === undefined) return pal.accent
  return traceStroke(pal, view.trace.color)
}

/** 线宽在缩小后不能消失：细线至少留一像素。 */
function stroke(zoom: number) {
  return (w: number) => Math.max(w, 1 / Math.max(zoom, 0.05))
}

function line(
  ctx: CanvasRenderingContext2D,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
  width: number,
  color: string,
  pal: BoardPalette
): void {
  /*
   * 和纸几乎同色的导线（浅色纸上是白、深色纸上是黑）必须描一圈反差边：
   * 数据里「白」就得画成白，「黑」就得画成黑，不能为了看得见改成灰 —— 那样修车的人对色就错一位。
   */
  if (pal.halo !== null && color === pal.halo.color) {
    ctx.beginPath()
    ctx.moveTo(x1, y1)
    ctx.lineTo(x2, y2)
    ctx.strokeStyle = pal.halo.edge
    ctx.lineWidth = width + 1.1
    ctx.stroke()
  }
  ctx.beginPath()
  ctx.moveTo(x1, y1)
  ctx.lineTo(x2, y2)
  ctx.strokeStyle = color
  ctx.lineWidth = width
  ctx.stroke()
}

function dot(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  color: string,
  zoom: number,
  pal: BoardPalette
): void {
  ctx.beginPath()
  ctx.arc(x, y, Math.max(DOT_R, 1.4 / Math.max(zoom, 0.05)), 0, Math.PI * 2)
  ctx.fillStyle = color
  ctx.fill()
  if (pal.halo !== null && color === pal.halo.color) {
    // 和 `line()` 同一套：点也要有边，不然点是一团背景色，线是一根带边的线
    ctx.strokeStyle = pal.halo.edge
    ctx.lineWidth = Math.max(0.9, 0.7 / Math.max(zoom, 0.05))
    ctx.stroke()
  }
}

/**
 * 校验聚焦时「画什么、不画什么」。
 *
 * 用户要的是**把无关的线隐藏掉**，不是淡下去：淡一点仍然看不出是哪一根，
 * 一条回路上并排十几根同色线的时候尤其如此。所以这块判定单独拿出来算，绘制层照着画。
 *
 * 三样东西留下来，是因为它们是「这条回路接在哪」本身：
 * - 命中台的护套（`dimHouses` 之外的台照常画）；
 * - 命中的端子引线（`pinLineLook` 判）；
 * - 命中的主干段（`runs`）。
 *
 * 其余一律不画：未命中台的线、未命中段、出口竖段、分支环/并接点/断口、段长数字。
 * `segments` 为空（导线没填「经过分支」）时不裁主干 —— 那等于把主干整条抹掉，
 * 只剩两台孤岛，比不裁更糟。
 */
export interface FocusCuts {
  /** 只剩护套轮廓的台（台里的线一根不画）。 */
  dimHouses: Set<string>
  /** 要画的主干段 id；`null` = 不裁（没给 `segments`）。 */
  runs: Set<string> | null
  /** 出口竖段、分支环/并接点/断口、段长数字这些「别人的几何」画不画。 */
  others: boolean
}

export function focusCutsOf(board: Board, focus: PinFocus | undefined): FocusCuts {
  if (focus === undefined) return { dimHouses: new Set(), runs: null, others: true }
  const dimHouses = new Set<string>()
  for (const house of board.houses) if (!focus.pins.has(house.id)) dimHouses.add(house.id)
  let runs: Set<string> | null = null
  if (focus.segments.size > 0) {
    const matched = new Set<string>()
    for (const run of board.runs) if (focus.segments.has(run.id)) matched.add(run.id)
    /*
     * 一段都没对上时**不裁**：宁可主干整条留着，也不能把整条主干抹掉只留几个孤岛。
     * 段 id 对不上（导线记的是节点 id、这边是段 id）以前就是在这里把主干全画没的。
     */
    if (matched.size > 0) runs = matched
  }
  return { dimHouses, runs, others: false }
}

/**
 * 端子引线该怎么画：被点到的那根、其余、以及「没它的份」时是淡还是根本不画。
 *
 * 三档不是随手定的：
 * - `hot`：加粗一倍 + 铺光晕。十几根同色线挨着，只加粗还是认不出是哪根；
 * - `feature`（功能视图里不在这条功能上）：0.16，**结构和孔位还要能读**，
 *   按功能裁掉结构就不再是线束图了；
 * - `focus`（校验聚焦里不是这条提醒的孔）：**不画**。聚焦是一条「只看这根线从哪到哪」
 *   的视图，同一条回路上无关的引线留着就是噪声 —— 和「只看这条回路」一个口径。
 */
export type PinLineOff = 'none' | 'feature' | 'focus'

export interface PinLineLook {
  width: number
  opacity: number
  halo: boolean
  /** `false` = 这根线不该出现在图上（不是画得淡，是不画）。 */
  draw: boolean
}

export function pinLineLook(hot: boolean, off: PinLineOff): PinLineLook {
  if (hot) return { width: WIRE_W * 2, opacity: 1, halo: true, draw: true }
  if (off === 'focus') return { width: WIRE_W, opacity: 0, halo: false, draw: false }
  if (off === 'feature') return { width: WIRE_W, opacity: 0.16, halo: false, draw: true }
  return { width: WIRE_W, opacity: 1, halo: false, draw: true }
}

/**
 * 「只看这条回路」时，这个孔的端子线根本不画。
 *
 * 和 `pinLineLook` 的 `feature` 档分家的理由：那一档是**淡显**，服务「结构全留」的
 * 普通功能视图；而只看回路时，淡线挨着命中线并排走，人还是会读成「这个孔也接了」。
 * 两种视图两种处置，别混成一个档位 —— 混了就只能二选一。
 */
export function pinLineHidden(house: BoardHouse, index: number): boolean {
  return house.only && house.hit !== null && house.hit[index] === false
}

/** `150` → `1.5`，`75` → `0.75`；空值不写 0。 */
function gaugeText(wire: number | null): string {
  if (wire === null) return ''
  return (wire / 100).toFixed(2).replace(/0$/, '')
}

/** 端子线上的信号名最多留几个字：再长就压到隔壁那根线的字上了。 */
const SIGNAL_MAX = 12

/**
 * 端子线旁边那行字：`孔号-线径 颜色 信号名`，空的一律不写。
 *
 * 信号名优先用 `signal`（`CAN_H`），没填才退到功能描述（`常电电源`）——
 * 和功能视图、「只看这条回路」同一套口径，否则同一个孔在两种视图里会叫两个名字。
 * 拿不到信号名的孔不加尾巴，不为凑字段写占位符。
 */
export function pinLabel(house: BoardHouse, index: number): string {
  const pin = house.pins[index]
  if (pin === undefined) return ''
  const gauge = gaugeText(pin.wire)
  const color = pin.color === '' ? '' : ` ${pin.color}${pin.color2 === '' ? '' : pin.color2}`
  const signal = pin.signal !== '' ? pin.signal : pin.feature
  const tail = signal === '' ? '' : ` ${signal.length > SIGNAL_MAX ? `${signal.slice(0, SIGNAL_MAX - 1)}…` : signal}`
  return `${pin.no}${gauge === '' ? '' : `-${gauge}`}${color}${tail}`
}

/** 估一行字有多宽：中文按字号、西文按 0.55 个字号。只用来判断「放不放得下」。 */
function textWidth(text: string, fontPx: number): number {
  let wide = 0
  for (const ch of text) wide += /[\u3000-\u9fff\uff00-\uffef]/.test(ch) ? fontPx : fontPx * 0.55
  return wide
}

/**
 * 放到画不下就截断加省略号。
 *
 * 端子线的字是**贴着这根线**写的，线长只有 84（`LINE_LEN`），`孔号-线径 颜色 信号名`
 * 四样凑齐很容易超。宁可截断信号名，也不能让两个字在图上叠成一团 ——
 * 叠了比少几个字更糟，人会读成一个别的信号。
 */
export function fitText(text: string, maxPx: number, fontPx: number): string {
  if (textWidth(text, fontPx) <= maxPx) return text
  let out = ''
  for (const ch of text) {
    if (textWidth(`${out}${ch}…`, fontPx) > maxPx) break
    out += ch
  }
  return `${out}…`
}

/**
 * 护套的圆角半径：矮件两头就是完整半圆（真胶囊），高件留一段直边。
 *
 * 一排孔的件高 48，`h/2` = 24 正好是半圆；8 孔竖排高 108，`h/2` 会把两侧一圆到底，
 * 底边连一段直的都不剩，舌/凹没地方站 —— 所以还要被 `w/2 - 6`（每边留 6 的直边）
 * 和 24 双重封顶。
 */
function pillRadius(house: BoardHouse): number {
  return Math.min(house.h / 2, house.w / 2 - 6, 24)
}

/**
 * 护套轮廓：跑道形 + 插合面的舌（公）/ 凹（母）。
 *
 * 舌/凹宽度不超过底边直段：窄到只剩一列孔的件也要留得出两边的直边，
 * 不然整条底边都被口吃掉，看起来像被啃了一角。
 */
function pillPath(ctx: CanvasRenderingContext2D, house: BoardHouse): void {
  const { x, y, w, h } = house
  const r = pillRadius(house)
  const cx0 = x + w / 2
  /*
   * 舌/凹的半宽必须**严格落在底边的直段里**（`x+r … x+w-r`）。
   *
   * 一开始按 `w*0.34` 给，78 宽的件算出 26 —— 比直段的一半（19）还宽，
   * 路径从右下圆角一路往右折回去，底边整条自交，画出来就是「底边断了、旁边挂个拱」。
   * 现在的式子保证舌两边各留 4 的直边，任何宽高比都不会折返。
   */
  const m = Math.max(6, Math.min(20, w / 2 - r - 4))
  const d = 8
  const k = 4

  /*
   * 舌/凹一律朝**插合面那一侧**：下挂件朝下、上挂件和串在主干上的件朝上。
   *
   * 只画在底边再靠翻转解决朝向，比写四套坐标干净：镜像只翻一次路径，
   * 坐标烘焙进 path 之后外部照常 `fill()` / `stroke()`，不需要把这两个动作塞进来。
   */
  const flip = house.side === 'up' || house.side === 'on'
  ctx.save()
  if (flip) {
    ctx.translate(0, 2 * (y + h / 2))
    ctx.scale(1, -1)
  }

  ctx.beginPath()
  ctx.moveTo(x + r, y)
  ctx.lineTo(x + w - r, y)
  ctx.arcTo(x + w, y, x + w, y + r, r)
  ctx.lineTo(x + w, y + h - r)
  ctx.arcTo(x + w, y + h, x + w - r, y + h, r)

  if (house.gender === 'male') {
    ctx.lineTo(cx0 + m, y + h)
    ctx.lineTo(cx0 + m, y + h + d - k)
    ctx.quadraticCurveTo(cx0 + m, y + h + d, cx0 + m - k, y + h + d)
    ctx.lineTo(cx0 - m + k, y + h + d)
    ctx.quadraticCurveTo(cx0 - m, y + h + d, cx0 - m, y + h + d - k)
    ctx.lineTo(cx0 - m, y + h)
  } else if (house.gender === 'female') {
    ctx.lineTo(cx0 + m, y + h)
    ctx.lineTo(cx0 + m, y + h - d + k)
    ctx.quadraticCurveTo(cx0 + m, y + h - d, cx0 + m - k, y + h - d)
    ctx.lineTo(cx0 - m + k, y + h - d)
    ctx.quadraticCurveTo(cx0 - m, y + h - d, cx0 - m, y + h - d + k)
    ctx.lineTo(cx0 - m, y + h)
  }

  ctx.lineTo(x + r, y + h)
  ctx.arcTo(x, y + h, x, y + h - r, r)
  ctx.lineTo(x, y + r)
  ctx.arcTo(x, y, x + r, y, r)
  ctx.closePath()
  ctx.restore()
}

/**
 * 编号与型号：写在护套外、插合面那一侧。
 *
 * 为什么不在护套里：护套高度是按孔位算的，往里塞两行字就得给每台多留 38 的标题条，
 * 一条主干上十几台，那一条白白占掉的带子比孔区本身还高。挪到外面，一台矮掉 26 上下，
 * 而且编号离自己那台最近，不存在「这几行字是哪台的」。
 *
 * 上挂件写上方、下挂件写下方、左右两端的件写左右 —— 一律是**背离端子线**的那一侧：
 * 线从插合面的对面进来，字就写在插合面这边，谁也不会压着线。
 */
function pillTitle(ctx: CanvasRenderingContext2D, house: BoardHouse, pal: BoardPalette): void {
  const cx = house.x + house.w / 2
  const cy = house.y + house.h / 2
  /*
   * 三行：编号、名称（有才写）、型号（始终显示，空写 —）。
   * 以前名称有值时型号被吞掉；用户要在图上直接认件号，所以型号固定占一行。
   */
  const code = house.code
  const name = house.name.trim()
  const model = house.model.trim()
  const subLines = name !== '' ? [name, model === '' ? '\u2014' : model] : [model === '' ? '\u2014' : model]
  const lines = [code, ...subLines]
  const LINE_H = 11

  ctx.save()
  ctx.font = HEAD_FONT
  ctx.fillStyle = pal.ink
  if (house.side === 'down') {
    ctx.textAlign = 'center'
    ctx.textBaseline = 'top'
    ctx.fillText(code, cx, house.y + house.h + 12)
    ctx.font = SUB_FONT
    ctx.fillStyle = pal.muted
    for (let i = 0; i < subLines.length; i += 1) {
      ctx.fillText(subLines[i], cx, house.y + house.h + 23 + i * LINE_H)
    }
  } else if (house.side === 'left' || house.side === 'right') {
    const tx = house.side === 'left' ? house.x - 7 : house.x + house.w + 7
    ctx.textAlign = house.side === 'left' ? 'right' : 'left'
    ctx.textBaseline = 'top'
    const top = cy - (lines.length * LINE_H) / 2
    ctx.fillText(code, tx, top)
    ctx.font = SUB_FONT
    ctx.fillStyle = pal.muted
    for (let i = 0; i < subLines.length; i += 1) {
      ctx.fillText(subLines[i], tx, top + (i + 1) * LINE_H)
    }
  } else {
    // `up` / `on`：护套上方是空白，行序从上到下 = 编号、名称、型号
    ctx.textAlign = 'center'
    ctx.textBaseline = 'bottom'
    const bottom = house.y - 14
    for (let i = lines.length - 1; i >= 0; i -= 1) {
      const line = lines[i]
      const y = bottom - (lines.length - 1 - i) * LINE_H
      if (i === 0) {
        ctx.font = HEAD_FONT
        ctx.fillStyle = pal.ink
      } else {
        ctx.font = SUB_FONT
        ctx.fillStyle = pal.muted
      }
      ctx.fillText(line, cx, y)
    }
  }
  ctx.restore()
}

/**
 * 一台接插件：护套 + 孔位 + 端子引线 + 汇总线 + 文字。
 *
 * 端子线**只有已用孔才引出来**：空置孔要装盲堵、预留孔是留给将来的，都不该有线
 * （`docs/harness-model.md` §3.3.1）。孔位格子里仍然标孔号，所以「这个孔现在是空的」
 * 一眼能看出来。
 */
function drawHouse(
  ctx: CanvasRenderingContext2D,
  house: BoardHouse,
  views: BoardView,
  pal: BoardPalette
): void {
  const px = stroke(views.zoom)
  // `on`（串在主干上的件）也是竖放：端子线竖着连到下面的汇总线
  const vertical = house.side !== 'left' && house.side !== 'right'

  /*
   * 校验提醒聚焦：没被点到的台只剩**护套轮廓 + 孔格子**，台里的线一根不画。
   * 留轮廓是因为「这条回路接在哪台」本身是要看的信息；线全藏掉，图上就只剩要点的那条回路
   * —— 和「只看这条回路」一个口径（那里连台都不画，这里至少还看得出接在哪台上）。
   */
  const focus = activeFocusOf(views)
  const hotColor = focusColorOf(views, pal)
  const hotSet = focus?.pins.get(house.id)
  const dimHouse = focus !== undefined && hotSet === undefined
  ctx.save()
  if (dimHouse) ctx.globalAlpha = 0.2

  // 汇总线：比端子线粗一档，两端正好收在首末两根线上，不留线头
  // （「只看这条回路」时它已收到命中孔那一段；只剩一个孔时这段长度为 0，不画）
  // 校验聚焦时命中台也只亮一部分孔：同样把汇总线收到命中孔那一段，且不越过挂点 ——
  // 不然一根端子线旁边会多出半截空线，看着像「汇合点还连着别的线」。
  let rail = house.rail
  if (hotSet !== undefined) {
    const slots: number[] = []
    for (let i = 0; i < house.pins.length; i += 1) {
      const pin = house.pins[i]
      if (pin === undefined || pin.state !== '已用' || !hotSet.has(pin.no)) continue
      const slot = house.slotOf[i] ?? -1
      if (slot >= 0) slots.push(slot)
    }
    const hotDots = slots.map((slot) => house.dots[slot]).filter((at): at is { x: number; y: number } => at !== undefined)
    if (hotDots.length > 0) {
      if (house.side !== 'left' && house.side !== 'right') {
        const xs = hotDots.map((at) => at.x)
        if (house.drop !== null) xs.push(house.drop.x)
        rail = {
          x1: Math.min(...xs),
          y1: house.rail.y1,
          x2: Math.max(...xs),
          y2: house.rail.y1
        }
      } else {
        const ys = hotDots.map((at) => at.y)
        ys.push(TRUNK_Y)
        rail = {
          x1: house.rail.x1,
          y1: Math.min(...ys),
          x2: house.rail.x1,
          y2: Math.max(...ys)
        }
      }
    }
  }
  const railLen = Math.abs(rail.x2 - rail.x1) + Math.abs(rail.y2 - rail.y1)
  if (!dimHouse && railLen > 1) {
    line(ctx, rail.x1, rail.y1, rail.x2, rail.y2, px(RAIL_W), pal.ink, pal)
    // 这台有孔被点中：汇总线也压一道强调色，端子线和吊线才连得起来
    if (hotSet !== undefined) {
      line(ctx, rail.x1, rail.y1, rail.x2, rail.y2, px(Math.max(RAIL_W / 2.4, 1.2)), hotColor, pal)
    }
  }

  // 端子引线 + 圆点 + 文字
  for (let i = 0; i < house.pins.length; i += 1) {
    const pin = house.pins[i]
    if (pin === undefined || pin.state !== '已用') continue

    const slot = house.slotOf[i] ?? -1
    const at = slot >= 0 ? house.dots[slot] : undefined
    if (at === undefined) continue

    // 功能视图：不在这条功能上的线整根淡下去，结构和孔位照常留着
    // （按功能「裁掉」结构就不再是线束图了，见 `docs/harness-board.md`）
    // 校验聚焦：不是这条提醒的孔，引线**不画** —— 只留要点的那几根
    const offFeature = house.hit !== null && house.hit[i] === false
    const offFocus = dimHouse || (hotSet !== undefined && !hotSet.has(pin.no))
    const hot = hotSet?.has(pin.no) ?? false
    /*
     * 「只看这条回路」：不在这条回路上的孔**一根都不画**。
     *
     * 不能只靠 `pinLineLook(..., 'feature')` 那档 0.16 淡显：淡线还是一条线，
     * 挨着命中线并排走的时候，人照样会读成「这个孔也接了」。淡显留给普通功能视图 ——
     * 那里结构要全留着（一台不命中就整台淡掉，看不出这台挂在哪一支上）。
     */
    if (pinLineHidden(house, i)) continue
    const look = pinLineLook(hot, offFocus ? 'focus' : offFeature ? 'feature' : 'none')
    if (!look.draw) continue
    ctx.save()
    ctx.globalAlpha = look.opacity

    const color = pal.wire[pin.color] ?? pal.wireUnknown

    if (look.halo) {
      /*
       * 光晕：先铺一层半透明的强调色，再把本色线压上去。
       * 只加粗认不出来 —— 十几根同色线挨在一起，粗一倍还是同一片蓝。
       */
      ctx.save()
      ctx.globalAlpha = 0.26 * look.opacity
      if (vertical) line(ctx, at.x, at.y, at.x, house.rail.y1, look.width * 2.6, hotColor, pal)
      else line(ctx, at.x, at.y, house.rail.x1, at.y, look.width * 2.6, hotColor, pal)
      ctx.restore()
    }

    if (vertical) {
      line(ctx, at.x, at.y, at.x, house.rail.y1, px(look.width), color, pal)
    } else {
      line(ctx, at.x, at.y, house.rail.x1, at.y, px(look.width), color, pal)
    }
    dot(ctx, at.x, at.y, color, views.zoom, pal)

    ctx.font = LABEL_FONT
    ctx.fillStyle = pal.muted
    // 字只能占在这根端子线的长度里：放不下就截断信号名，不许压到隔壁那根线的字上
    const room = Math.max(Math.abs(at.x - house.rail.x1), Math.abs(at.y - house.rail.y1)) - 8
    const text = fitText(pinLabel(house, i), Math.max(room, 24), 8.5)
    if (vertical) {
      // 竖走：字头朝上，贴在这根线的左侧，从线的下端往上走
      const bottom = Math.max(at.y, house.rail.y1)
      ctx.save()
      ctx.translate(at.x - 3, bottom - 7)
      ctx.rotate(-Math.PI / 2)
      ctx.textAlign = 'left'
      ctx.textBaseline = 'bottom'
      ctx.fillText(text, 0, 0)
      ctx.restore()
    } else if (house.side === 'left') {
      // 横走朝右：文字贴在线的上方，从左往右
      ctx.textAlign = 'left'
      ctx.textBaseline = 'bottom'
      ctx.fillText(text, at.x + 7, at.y - 3.5)
    } else {
      // 横走朝左（主干右端那台）：文字仍从左往右读，右对齐回线内
      ctx.textAlign = 'right'
      ctx.textBaseline = 'bottom'
      ctx.fillText(text, at.x - 7, at.y - 3.5)
    }
    ctx.restore()
  }

  /*
   * 护套：跑道形（胶囊）+ 插合面的舌/凹。
   *
   * 公母靠轮廓本身区分，不靠颜色也不靠字标：公头（插头）在插合面那一侧**凸出一个圆角舌片**，
   * 母头（插座）在同一个位置**凹进一个口**。两件并排摆时凸对凹，一眼就能看出谁能插谁 ——
   * 这是图形该说的话，不该让人回头去查「角色」那一栏。
   *
   * 舌/凹**朝插合面那一侧**（下挂件朝下，上挂件和串在主干上的件朝上），不随左右两端的摆放旋转：
 * 它是符号的一部分（像极性的标记位），每台都朝同一个方向，一排看过去才好比。
   * 尺寸跟着护套走，窄件不至于把底边吃光。
   */
  pillPath(ctx, house)
  ctx.fillStyle = pal.houseFill
  ctx.fill()
  /*
   * 外框的实度按公母分两档，和孔圈同一个道理：公头（插头）是插进来的那一件，
   * 轮廓最实；母头退一档。角色没填的取中间色，不至于凭空宣称它是公是母。
   */
  const male = house.gender === 'male'
  ctx.strokeStyle = male ? pal.ink : pal.muted
  ctx.lineWidth = px(male ? 1.7 : 1.5)
  ctx.stroke()

  /*
   * 中轴结构线：只有**一排孔**的件才画。
   *
   * 一排时它从孔与孔的空隙里穿过去，是「这几个腔在同一根轴上」的意思；
   * 两列四行（8 孔竖件）画上去就成了一条横贯的切线，看着像护套被剖成两半。
   */
  const pr = pillRadius(house)
  if (house.grid.rows === 1 && house.w - pr * 2 > 8) {
    ctx.beginPath()
    ctx.moveTo(house.x + pr, house.y + house.h / 2)
    ctx.lineTo(house.x + house.w - pr, house.y + house.h / 2)
    ctx.strokeStyle = pal.pinEdge
    ctx.lineWidth = px(1)
    ctx.stroke()
  }

  /*
   * 孔位：白底圆环 + 孔号。孔底取**纸色**，所以孔看着是挖穿的空腔；
   * 边框按公母分档（公头 `muted`、母头 `pinEdge`），和外框的实度次序一致。
   *
   * 空置孔不画孔，只打一个叉：「这里没线」比「一个空圈」干净。
   */
  const R = Math.min(CELL_W, CELL_H) / 2 - 2
  for (let i = 0; i < house.pins.length; i += 1) {
    const pin = house.pins[i]
    if (pin === undefined) continue
    const cell = cavityCell(house.grid, i)
    const cx = house.x + HEAD_PAD + cell.col * CELL_W + CELL_W / 2
    const cy = house.y + HEAD_H + cell.row * CELL_H + CELL_H / 2
    if (pin.state !== '已用') {
      const arm = 3.8
      ctx.strokeStyle = pal.freePin
      ctx.lineWidth = px(1.1)
      ctx.beginPath()
      ctx.moveTo(cx - arm, cy - arm)
      ctx.lineTo(cx + arm, cy + arm)
      ctx.moveTo(cx + arm, cy - arm)
      ctx.lineTo(cx - arm, cy + arm)
      ctx.stroke()
      continue
    }
    const hot = hotSet?.has(pin.no) ?? false
    ctx.beginPath()
    ctx.arc(cx, cy, R, 0, Math.PI * 2)
    ctx.fillStyle = hot ? pal.hotFill : pal.sheet
    ctx.fill()
    ctx.strokeStyle = hot ? hotColor : male ? pal.muted : pal.pinEdge
    ctx.lineWidth = px(hot ? 2.1 : 1.2)
    ctx.stroke()
    ctx.font = LABEL_FONT
    ctx.textAlign = 'center'
    ctx.textBaseline = 'middle'
    ctx.fillStyle = pal.ink
    ctx.fillText(pin.no, cx, cy)
  }

  // 编号 / 型号：画在护套**外面**、插合面那一侧，图形本体只留孔
  pillTitle(ctx, house, pal)

  /*
   * 电气校验报了错的接插件：右上角一个红色三角。
   *
   * 画在这台的外框上，不画在孔里 —— 错往往是「这台有一个孔不对」，但看图的先要知道是哪台。
   */
  if (views.flagged?.has(house.id) ?? false) {
    const size = 7
    ctx.beginPath()
    ctx.moveTo(house.x + house.w - size, house.y - 1)
    ctx.lineTo(house.x + house.w + 1, house.y - 1)
    ctx.lineTo(house.x + house.w + 1, house.y + size - 2)
    ctx.closePath()
    ctx.fillStyle = pal.danger
    ctx.fill()
  }

  ctx.textAlign = 'left'
  ctx.textBaseline = 'alphabetic'
  ctx.restore()
}

/**
 * 分支点：主干上的一个空心环 + 断面数字（`A 3·17` = 从这里分出 3 根、主干继续 17 根）。
 *
 * 标签往右下滑，避开上方那排段长数字，也避开竖直的吊线。断面不闭合的点画成红环：
 * 那是数据的错，不是画法的错，必须一眼看见。
 */
function drawBranches(
  ctx: CanvasRenderingContext2D,
  board: Board,
  view: BoardView,
  pal: BoardPalette
): void {
  const px = stroke(view.zoom)
  for (const item of board.branches) {
    const done = view.checked?.has(item.id) ?? false
    const color = done
      ? pal.ok
      : item.level === 'warn'
        ? pal.danger
        : item.level === 'info'
          ? pal.info
          : pal.ink
    ctx.beginPath()
    ctx.arc(item.x, TRUNK_Y, 4.6, 0, Math.PI * 2)
    ctx.fillStyle = done ? pal.ok : pal.sheet
    ctx.fill()
    ctx.strokeStyle = color
    ctx.lineWidth = px(1.6)
    ctx.stroke()

    ctx.font = DIM_FONT
    ctx.fillStyle = item.level === 'ok' || done ? pal.dimText : color
    ctx.textAlign = 'left'
    ctx.textBaseline = 'top'
    // 位置在模型里选过（避让线条/别的文字），这里不再自己定偏移
    ctx.fillText(`${done ? '\u2713' : ''}${item.short} ${item.own}\u00b7${item.along}`, item.labelX, item.labelY)
    if (item.remark.trim() !== '') {
      ctx.fillStyle = pal.muted
      ctx.fillText(item.remark.trim(), item.remarkX, item.remarkY)
    }

    /*
     * 名字只在鼠标停上去时出：`A` 是图纸上的位置记号，「分支点 A · 顶灯 A 总」是结构抽屉里那行名称。
     * 常显会把主干上方那排段长数字挤掉，所以按需出现；节点没起名字，就退一步写这里挂着哪几台。
     */
    if (view.branchFocus === item.id) {
      const full =
        item.name !== '' && item.name !== item.short && !item.name.endsWith(item.short) ? item.name : ''
      const more = item.devices.length > 4
      const devs = more ? `${item.devices.slice(0, 4).join(' ')} …` : item.devices.join(' ')
      const text = full !== '' && devs !== '' ? `${full} · ${devs}` : full !== '' ? full : devs
      if (text !== '') {
        ctx.font = DIM_FONT
        ctx.fillStyle = pal.muted
        ctx.textAlign = 'center'
        ctx.textBaseline = 'bottom'
        ctx.fillText(text, item.x, TRUNK_Y - 8)
      }
    }
  }
  ctx.textAlign = 'left'
  ctx.textBaseline = 'alphabetic'
}

/**
 * 主干分叉里没画进总图的那几支：一根虚线斜着岔出去，末端一个断口圈 + 一句话。
 *
 * 这不是「那里真有个岔口」，是「这里分成两路，图上只画了一路」。所以用虚线 + 断口，
 * 和真实线区别开；位置放主干上方（那行段长数字压在段的中间，分叉点正上方通常是空的），
 * 下方全是吊线和吊线长，挤不进去。
 */
function drawForks(
  ctx: CanvasRenderingContext2D,
  board: Board,
  view: BoardView,
  pal: BoardPalette
): void {
  if (board.forks.length === 0) return
  const px = stroke(view.zoom)
  for (const item of board.forks) {
    const tipX = item.x + 20
    const tipY = item.y - 30
    ctx.save()
    ctx.setLineDash([4, 3.5])
    ctx.strokeStyle = pal.info
    ctx.lineWidth = px(1.3)
    ctx.beginPath()
    ctx.moveTo(item.x + 1, item.y - 4)
    ctx.lineTo(tipX, tipY)
    ctx.stroke()
    ctx.restore()

    // 断口画空心：实心看着像「这里还接着一根线」
    ctx.beginPath()
    ctx.arc(tipX, tipY, 3.2, 0, Math.PI * 2)
    ctx.fillStyle = pal.sheet
    ctx.fill()
    ctx.strokeStyle = pal.info
    ctx.lineWidth = px(1.3)
    ctx.stroke()

    ctx.font = DIM_FONT
    ctx.fillStyle = pal.info
    ctx.textAlign = 'left'
    ctx.textBaseline = 'middle'
    ctx.fillText(item.label, tipX + 7, tipY)
  }
  ctx.textAlign = 'left'
  ctx.textBaseline = 'alphabetic'
}

/**
 * 二级分支点：母件外缘接一条短线，末端一个空心环（`A1`），下面那排接插件就从它起算。
 *
 * 主干只画一条横轴，一层吊线就够了；再往下一层没有横轴可挂，只能在母件脚下再点一个环。
 * 环画得比主干上的小（它是个「还不够一格」的小分叉），字贴右侧。
 */
function drawSideBranches(
  ctx: CanvasRenderingContext2D,
  board: Board,
  view: BoardView,
  pal: BoardPalette
): void {
  const px = stroke(view.zoom)
  for (const item of board.sideBranches) {
    const focused = view.sideFocus === item.label
    const ink = focused ? pal.accent : pal.ink
    line(ctx, item.x, item.fromY, item.x, item.y, px(1.5), ink, pal)
    // 下面并排几台时，环两侧各有一条竖线落在同一个高度：先把它们连起来，再盖一个环
    if (item.dxs.length > 1) {
      const lo = item.x + Math.min(...item.dxs)
      const hi = item.x + Math.max(...item.dxs)
      line(ctx, lo, item.y, hi, item.y, px(1.4), ink, pal)
    }
    ctx.beginPath()
    ctx.arc(item.x, item.y, 3.4, 0, Math.PI * 2)
    ctx.fillStyle = pal.sheet
    ctx.fill()
    ctx.strokeStyle = ink
    ctx.lineWidth = px(focused ? 2 : 1.5)
    ctx.stroke()

    ctx.font = DIM_FONT
    ctx.fillStyle = focused ? pal.accent : pal.dimText
    ctx.textAlign = 'left'
    ctx.textBaseline = 'top'
    ctx.fillText(item.mm === null ? item.label : `${item.label} ${item.mm}`, item.labelX, item.labelY)
    if (item.remark.trim() !== '') {
      ctx.fillStyle = focused ? pal.accent : pal.muted
      ctx.fillText(item.remark.trim(), item.remarkX, item.remarkY)
    }
  }
  ctx.textAlign = 'left'
  ctx.textBaseline = 'alphabetic'
}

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

/**
 * 并接点：一个**实心**小点，和分支点的空心环故意画得不一样。
 *
 * 分支点是几何分束（束在这里分成几股），并接点是电气压接（几根线在这里是通的）。
 * 两者常落在同一处，但看图的要一眼分得出来：空心环 = 这里分叉；实心点 = 这里压接。
 * 右边写「1→3」（进几根、出几根）——「进得少、出得多」正是并接点的定义。
 */
function drawSplices(
  ctx: CanvasRenderingContext2D,
  board: Board,
  view: BoardView,
  pal: BoardPalette
): void {
  for (const item of board.splices) {
    if (!item.placed) continue
    const focused = view.spliceFocus === item.id
    ctx.beginPath()
    ctx.arc(item.x, item.y, focused ? 4.2 : 3, 0, Math.PI * 2)
    ctx.fillStyle = focused ? pal.accent : pal.splice
    ctx.fill()
    ctx.font = DIM_FONT
    ctx.fillStyle = focused ? pal.accent : pal.splice
    ctx.textAlign = 'left'
    ctx.textBaseline = 'middle'
    const head = item.name === '' ? item.id : item.name
    const text = item.incoming + item.outgoing > 0 ? `${head} ${item.incoming}\u2192${item.outgoing}` : head
    ctx.fillText(text, item.x + 6, item.labelY)
  }
  ctx.textAlign = 'left'
  ctx.textBaseline = 'alphabetic'
}

/** 走线追踪里的并接点：只画被追的那几个，颜色跟着高亮走。 */
function drawTraceSplices(
  ctx: CanvasRenderingContext2D,
  board: Board,
  trace: NonNullable<BoardView['trace']>,
  pal: BoardPalette
): void {
  const color = traceStroke(pal, trace.color)
  for (const item of board.splices) {
    if (!item.placed || !trace.splices.has(item.id)) continue
    ctx.beginPath()
    ctx.arc(item.x, item.y, 4.4, 0, Math.PI * 2)
    ctx.fillStyle = color
    ctx.fill()
    ctx.beginPath()
    ctx.arc(item.x, item.y, 6.4, 0, Math.PI * 2)
    ctx.strokeStyle = color
    ctx.globalAlpha = 0.35
    ctx.lineWidth = 1.4
    ctx.stroke()
    ctx.globalAlpha = 1
    ctx.font = DIM_FONT
    ctx.fillStyle = color
    ctx.textAlign = 'left'
    ctx.textBaseline = 'middle'
    const head = item.name === '' ? item.id : item.name
    const text = item.incoming + item.outgoing > 0 ? `${head} ${item.incoming}\u2192${item.outgoing}` : head
    ctx.fillText(text, item.x + 7, item.labelY)
  }
  ctx.textAlign = 'left'
  ctx.textBaseline = 'alphabetic'
}

export function drawBoard(ctx: CanvasRenderingContext2D, board: Board, view: BoardView): void {
  const px = stroke(view.zoom)
  const pal = paletteFor(view.dark)
  const focus = activeFocusOf(view)
  const hotColor = focusColorOf(view, pal)
  const cuts = focusCutsOf(board, focus)

  /*
   * 主干：**分段画**，每段的笔宽就是这一段束的粗细。   *
   * 一根等粗的黑线看不出「A 之后只剩 17 根、F 之后只剩 4 根」——断面数字写了，
   * 但人的眼睛先看粗细。束径由这一段里所有线的截面算出（`bundleDia`），
   * 所以走到分叉点会缩下去，这是画法，也是事实。
   */
  if (board.runs.length > 0) {
    /*
     * 缩到 18% 时最细的一段只有 0.8 像素，不抬就消失；但**整组按同一个系数抬**，
     * 不能像 `px()` 那样逐段保底 —— 逐段抬高会把「20 根 5.6」和「4 根 4.2」
     * 一起抬到 1 像素，粗细差别正好被抹平，白画。
     */
    const thinnest = Math.min(...board.runs.map((run) => run.width))
    const lift = Math.min(Math.max(1, 1 / Math.max(view.zoom, 0.05) / thinnest), 3)
    /*
     * 校验提醒聚焦：只画这根导线真正经过的那几段，其余**不画**（`cuts.runs`）。
     * 一段都没填时不裁（`runs === null`）—— 那等于把主干整条抹掉，只剩两台孤岛。
     */
    for (const run of board.runs) {
      if (cuts.runs !== null && !cuts.runs.has(run.id)) continue
      const hot = focus !== undefined && cuts.runs !== null
      ctx.save()
      line(ctx, run.x1, board.trunk.y, run.x2, board.trunk.y, run.width * lift, pal.ink, pal)
      if (hot) {
        // 挑出来的段：中线再压一道高亮色（校验 = 强调蓝，走线 = 线色）
        line(ctx, run.x1, board.trunk.y, run.x2, board.trunk.y, Math.max(run.width / 2.6, 1.4), hotColor, pal)
      }
      ctx.restore()
    }
  } else {
    line(ctx, board.trunk.x1, board.trunk.y, board.trunk.x2, board.trunk.y, px(TRUNK_W), pal.ink, pal)
  }

  /*
   * 分支点出口到吊件的那条线，两种画法（`view.linkStyle`）：
   *
   * - 折线（默认）：先一条横线（`house.feed`）、再一条竖线下来。「先扎一段、再分下去」
   *   和实体线束的走向一致，几台并排时也不会互相穿过；
   * - 斜线：从分支点上直接斜插到汇总线，几台一起看就是一把扇子。老图纸（以及现场
   *   画草图）多半这么画，读起来一眼就是「同一个点分出去几条」。
   *
   * 两种都保留：模型里 `feed` / `drop` 都还在，切回去立刻是原样。
   */
  const diagonal = view.linkStyle === 'diagonal'
  /*
   * 聚焦时没被点到的那几台，吊线**不画** —— 只淡护套、吊线还留着，
   * 图上会出现一堆「悬空的黑线」，比不画更乱。
   */
  const dimHouseOf = (house: BoardHouse): boolean => cuts.dimHouses.has(house.id)
  /*
   * 反过来，**命中的台**的吊线压一道强调色中线：孔 → 端子线 → 汇总线 → 吊线 →
   * 那几段束，连成一条能顺着看的通路。只亮孔和束段、中间吊线仍是黑的，
   * 眼睛会在半路断掉（和「只看这条回路」观感不一致）。
   */
  const hotHouseOf = (house: BoardHouse): boolean =>
    focus !== undefined && focus.pins.has(house.id)
  const hotLinkW = Math.max(DROP_W / 2.4, 1.2)
  /*
   * 折线画法的「出口竖段」：基线 → 吊件横线（`FEED_GAP`）。
   *
   * 偶数台接同一个分支点时没有正中那台，它的直下竖线本来该盖住这 30 像素；
   * 少了它，一左一右两条横线都悬在离主干 30 的地方，看着就是「跟分支点断开」。
   *
   * 聚焦时只留**命中台用到的那根**出口竖段（`stemHot`）：把整层都藏掉的话，
   * 命中的吊线横段照样悬在离主干 30 的地方，图上就是「线走到一半消失」。
   * 别的出口竖段不画 —— 那是别人那一支的。
   */
  const stemHot = (stem: Board['stems'][number]): boolean =>
    board.houses.some(
      (house) =>
        !dimHouseOf(house) &&
        house.feed !== null &&
        Math.abs(house.feed.x1 - stem.x1) < 0.5 &&
        Math.abs(house.feed.y1 - stem.y2) < 0.5 &&
        Math.abs(house.baseY - stem.y1) < 0.5
    )
  if (!diagonal) {
    for (const stem of board.stems) {
      if (!cuts.others && !stemHot(stem)) continue
      line(ctx, stem.x1, stem.y1, stem.x2, stem.y2, px(DROP_W), pal.ink, pal)
      if (!cuts.others) line(ctx, stem.x1, stem.y1, stem.x2, stem.y2, px(hotLinkW), hotColor, pal)
    }
  }
  for (const house of board.houses) {
    if (dimHouseOf(house)) continue
    const drop = house.drop
    if (drop === null) continue
    const hotHouse = hotHouseOf(house)
    ctx.save()
    if (diagonal) {
      const originX = house.feed === null ? drop.x : house.feed.x1
      // 起点固定在基线上：`feed.y1` 是基线外 30 的那条线，从它起画会短一截、像断头
      line(ctx, originX, house.baseY, drop.x, drop.y1, px(DROP_W), pal.ink, pal)
      if (hotHouse) line(ctx, originX, house.baseY, drop.x, drop.y1, px(hotLinkW), hotColor, pal)
      ctx.restore()
      continue
    }
    const feed = house.feed
    if (feed !== null) line(ctx, feed.x1, feed.y1, feed.x2, feed.y2, px(DROP_W), pal.ink, pal)
    line(ctx, drop.x, drop.y1, drop.x, drop.y2, px(DROP_W), pal.ink, pal)
    if (hotHouse) {
      if (feed !== null) line(ctx, feed.x1, feed.y1, feed.x2, feed.y2, px(hotLinkW), hotColor, pal)
      line(ctx, drop.x, drop.y1, drop.x, drop.y2, px(hotLinkW), hotColor, pal)
    }
    ctx.restore()
  }

  // 落点圆头：斜线画法的落点在基线上（不从横线末端起），所以 y 取基线
  for (const house of board.houses) {
    if (dimHouseOf(house)) continue
    const drop = house.drop
    if (drop === null) continue
    /*
     * 落点正好是个分支点（主干上的、或母件脚下的子分支点），圆头交给那边画的环。
     * 有 `feed` 的吊件，落点不在主干上而是在横线末端 —— 真正的落点是横线起点，
     * 判断与圆头都按那个点算，否则主干上会多出一个没有意义的墩子。
     */
    const footX = house.feed === null ? drop.x : house.feed.x1
    const footY = diagonal ? house.baseY : drop.y2
    const onTrunk = Math.abs(house.baseY - TRUNK_Y) < 1
    /*
     * 主干上的吊件：落点是不是那个分支点，只看 x（分支点的环画在基线上）。
     * 有 `feed` 的吊件落点在横线末端，真正挂在分支点上的是横线起点，按起点判。
     * 二级分支的吊件才需要连 y 一起比 —— 子分支点有自己的一条基线。
     */
    const onBranch = onTrunk
      ? board.branches.some((item) => Math.abs(item.x - footX) < 1)
      : house.feed === null &&
        board.sideBranches.some(
          (item) => Math.abs(item.x - footX) < 1 && Math.abs(item.y - footY) < 1
        )
    if (onBranch) continue
    ctx.save()
    if (dimHouseOf(house)) ctx.globalAlpha = 0.12
    ctx.beginPath()
    // 主干粗了以后，2.2 的小圆头会被埋进束里：半径至少比束的半宽大一截
    ctx.arc(
      footX,
      footY,
      Math.max(2.2, onTrunk ? runWidthAt(board, footX) / 2 + 1.2 : 2.4, 1.2 / Math.max(view.zoom, 0.05)),
      0,
      Math.PI * 2
    )
    ctx.fillStyle = pal.ink
    ctx.fill()
    ctx.restore()
  }

  // 段长：主干上方居中，只写数字
  ctx.font = DIM_FONT
  ctx.fillStyle = pal.dimText
  ctx.textAlign = 'center'
  ctx.textBaseline = 'alphabetic'
  /*
   * 聚焦时一个数字都不写：段长是整条主干的账，这时主干只画了命中的那几段，
   * 留着数字会指到一段根本没画出来的线上（数字位置按原布局落）。
   */
  if (cuts.others) {
    for (const seg of board.segments) {
      if (seg.text === '') continue
      ctx.fillText(seg.text, seg.x, seg.y)
    }
  }

  // 吊线长：折线时竖排贴在吊线右侧；斜线时沿那条斜线摆（字跟着线走的，不是横躺在旁边）
  for (const house of board.houses) {
    if (dimHouseOf(house)) continue
    if (house.drop === null || house.drop.text === '') continue
    const drop = house.drop
    const slant = diagonal && house.feed !== null && Math.abs(drop.x - house.feed.x1) > 16
    ctx.save()
    if (slant) {
      const originX = house.feed!.x1
      const originY = house.baseY
      let angle = Math.atan2(drop.y1 - originY, drop.x - originX)
      // 超过 90° 就是「倒着写」，翻半圈回到可读的方向
      if (Math.abs(angle) > Math.PI / 2) angle += Math.PI
      ctx.translate((originX + drop.x) / 2, (originY + drop.y1) / 2)
      ctx.rotate(angle)
      ctx.textAlign = 'center'
      ctx.textBaseline = 'bottom'
      ctx.fillText(drop.text, 0, -3)
    } else {
      ctx.translate(drop.x + 5, (drop.y1 + drop.y2) / 2)
      ctx.rotate(-Math.PI / 2)
      ctx.textAlign = 'center'
      ctx.textBaseline = 'top'
      ctx.fillText(drop.text, 0, 0)
    }
    ctx.restore()
  }

  for (const house of board.houses) drawHouse(ctx, house, view, pal)
  /*
   * 分支环、并接点、断口是**别的几何信息**：聚焦一条回路时整层不画。
   * 留着它们（哪怕压淡）会让人以为「这个环也在这条回路上」——
   * 环说的是「这里分成几支」，不是「这根线从这里过」。
   */
  if (cuts.others) {
    drawBranches(ctx, board, view, pal)
    drawSideBranches(ctx, board, view, pal)
    drawSplices(ctx, board, view, pal)
    // 分叉符号画在最后：它压在分支环上方，被环盖住就看不见「还有一支没画」了
    drawForks(ctx, board, view, pal)
  } else if (view.trace !== undefined && view.trace.splices.size > 0) {
    // 走线追踪：分支环不属于「这根线」，但线端点压着的并接点要亮出来
    drawTraceSplices(ctx, board, view.trace, pal)
  }
  ctx.textAlign = 'left'
  ctx.textBaseline = 'alphabetic'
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
    if (Math.abs(x - item.x) <= tol && Math.abs(y - TRUNK_Y) <= tol * 1.2) return item
    if (x >= item.x - tol && x <= item.x + 44 + tol && y >= TRUNK_Y + 4 && y <= TRUNK_Y + 14 + tol) return item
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
export function runWidthAt(board: Board, x: number): number {
  const run = board.runs.find((item) => x >= item.x1 - 0.5 && x <= item.x2 + 0.5)
  return run === undefined ? TRUNK_W : run.width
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
    if (Math.abs(y - TRUNK_Y) > band) continue
    if (run.lenMm === null || run.lenMm <= 0) continue
    const span = run.x2 - run.x1
    const ratio = span <= 0 ? 0.5 : (x - run.x1) / span
    const at = Math.min(Math.max(Math.round(run.lenMm * ratio), 10), run.lenMm - 10)
    if (run.lenMm < 20) continue
    return { run, at }
  }
  return null
}
