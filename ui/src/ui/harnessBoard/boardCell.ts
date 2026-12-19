const HEAD_FONT = '600 9.5px Consolas, "Microsoft YaHei", monospace'
const SUB_FONT = '8px Consolas, "Microsoft YaHei", monospace'

/**
 * 接插件块的文字 / 药丸几何：孔号截断、线规文字、护套圆角路径与标题。
 *
 * 只吃 ctx / BoardHouse / 调色板，不读视口、不碰状态。
 */
import type { BoardHouse } from './boardModel'
import type { BoardPalette } from './boardPalette'
import { WIRE_COLOR_CODES } from '../harnessWire'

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
  // 0.2 / AN-05：图面颜色用代号（R / BK / R/W），中文色名留在录入表里
  const colorMain = pin.color === '' ? '' : (WIRE_COLOR_CODES[pin.color] ?? pin.color)
  const colorSecond = pin.color2 === '' ? '' : (WIRE_COLOR_CODES[pin.color2] ?? pin.color2)
  const colorText = colorMain === '' ? '' : colorSecond === '' ? colorMain : `${colorMain}/${colorSecond}`
  const color = colorText === '' ? '' : ` ${colorText}`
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
export function pillRadius(house: BoardHouse): number {
  return Math.min(house.h / 2, house.w / 2 - 6, 24)
}

/**
 * 护套轮廓：跑道形 + 插合面的舌（公）/ 凹（母）。
 *
 * 舌/凹宽度不超过底边直段：窄到只剩一列孔的件也要留得出两边的直边，
 * 不然整条底边都被口吃掉，看起来像被啃了一角。
 */
export function pillPath(ctx: CanvasRenderingContext2D, house: BoardHouse): void {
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
export function pillTitle(ctx: CanvasRenderingContext2D, house: BoardHouse, pal: BoardPalette): void {
  const cx = house.x + house.w / 2
  const cy = house.y + house.h / 2
  /*
   * 三行：编号、名称（有才写）、型号（始终显示，空写 —）。
   * 以前名称有值时型号被吞掉；用户要在图上直接认件号，所以型号固定占一行。
   */
  const code = house.code
  const name = house.name.trim()
  const model = house.model.trim()
  // 0.2 AN-08：名称缺失也要显式占位，不能只剩编号让人猜这个插件干嘛的
  const subLines = [name !== '' ? name : '（未填名称）', model === '' ? '\u2014' : model]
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

