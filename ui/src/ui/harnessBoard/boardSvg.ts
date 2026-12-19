/**
 * 线束图导出 SVG（矢量图）。
 *
 * 为什么不是把 PNG 的分辨率调大：PNG 是位图，放大到一定倍数一定糊；工艺文件、图纸
 * 打印要的是「拉多大都清楚」。这里不改 `drawBoard` 的任何画法，只提供一个只记录
 * 绘图指令的「假 canvas」，让同一套绘制代码再跑一遍，把路径 / 文字写成 SVG 元素。
 *
 * 只实现 `boardDraw.ts` 实际用到的那部分 Canvas 2D API（见文件末尾的用到的指令）：
 * 这样做的另一个好处是**图纸改了，SVG 自动跟着变**，不会出现两套画法慢慢对不上。
 */
import type { Board } from './boardModel'
import { drawBoard, paletteFor, type BoardView } from './boardDraw'
import type { DrawingMeta } from '../drawingSheet'
import { chromeExportBounds, drawBoardChrome } from './boardChrome'

type Matrix = [number, number, number, number, number, number]

interface RecorderState {
  matrix: Matrix
  fillStyle: string
  strokeStyle: string
  lineWidth: number
  globalAlpha: number
  lineDash: number[]
  font: string
  textAlign: string
  textBaseline: string
}

const IDENTITY: Matrix = [1, 0, 0, 1, 0, 0]

function round(value: number): number {
  return Number.isFinite(value) ? Math.round(value * 1000) / 1000 : 0
}

function esc(text: string): string {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
}

function matrixText(m: Matrix): string {
  return `matrix(${m.map(round).join(' ')})`
}

function isIdentity(m: Matrix): boolean {
  return m[0] === 1 && m[1] === 0 && m[2] === 0 && m[3] === 1 && m[4] === 0 && m[5] === 0
}

/** 记录 Canvas 2D 调用并拼成 SVG 元素。 */
class SvgRecorder {
  private state: RecorderState = {
    matrix: [...IDENTITY] as Matrix,
    fillStyle: '#000000',
    strokeStyle: '#000000',
    lineWidth: 1,
    globalAlpha: 1,
    lineDash: [],
    font: '10px sans-serif',
    textAlign: 'start',
    textBaseline: 'alphabetic'
  }
  private stack: RecorderState[] = []
  private path = ''
  private curX = 0
  private curY = 0
  private hasPoint = false
  private subX = 0
  private subY = 0
  readonly elements: string[] = []

  get fillStyle(): string {
    return this.state.fillStyle
  }
  set fillStyle(value: string) {
    this.state.fillStyle = value
  }
  get strokeStyle(): string {
    return this.state.strokeStyle
  }
  set strokeStyle(value: string) {
    this.state.strokeStyle = value
  }
  get lineWidth(): number {
    return this.state.lineWidth
  }
  set lineWidth(value: number) {
    this.state.lineWidth = value
  }
  get globalAlpha(): number {
    return this.state.globalAlpha
  }
  set globalAlpha(value: number) {
    this.state.globalAlpha = value
  }
  get font(): string {
    return this.state.font
  }
  set font(value: string) {
    this.state.font = value
  }
  get textAlign(): string {
    return this.state.textAlign
  }
  set textAlign(value: string) {
    this.state.textAlign = value
  }
  get textBaseline(): string {
    return this.state.textBaseline
  }
  set textBaseline(value: string) {
    this.state.textBaseline = value
  }

  save(): void {
    this.stack.push({
      ...this.state,
      matrix: [...this.state.matrix] as Matrix,
      lineDash: [...this.state.lineDash]
    })
  }
  restore(): void {
    const prev = this.stack.pop()
    if (prev !== undefined) this.state = prev
  }

  translate(x: number, y: number): void {
    const m = this.state.matrix
    m[4] = m[0] * x + m[2] * y + m[4]
    m[5] = m[1] * x + m[3] * y + m[5]
  }
  scale(x: number, y: number): void {
    const m = this.state.matrix
    m[0] *= x
    m[1] *= x
    m[2] *= y
    m[3] *= y
  }
  rotate(rad: number): void {
    const m = this.state.matrix
    const c = Math.cos(rad)
    const s = Math.sin(rad)
    const a = m[0]
    const b = m[1]
    const cc = m[2]
    const d = m[3]
    m[0] = a * c + cc * s
    m[1] = b * c + d * s
    m[2] = -a * s + cc * c
    m[3] = -b * s + d * c
  }

  setLineDash(dash: number[]): void {
    this.state.lineDash = [...dash]
  }

  beginPath(): void {
    this.path = ''
    this.hasPoint = false
  }
  private ensurePoint(x: number, y: number): void {
    if (!this.hasPoint) {
      this.path += `M${round(x)} ${round(y)}`
      this.hasPoint = true
      this.subX = x
      this.subY = y
    }
  }
  moveTo(x: number, y: number): void {
    this.path += `M${round(x)} ${round(y)}`
    this.hasPoint = true
    this.curX = x
    this.curY = y
    this.subX = x
    this.subY = y
  }
  lineTo(x: number, y: number): void {
    this.ensurePoint(x, y)
    this.path += `L${round(x)} ${round(y)}`
    this.curX = x
    this.curY = y
  }
  closePath(): void {
    if (!this.hasPoint) return
    this.path += 'Z'
    this.curX = this.subX
    this.curY = this.subY
  }
  quadraticCurveTo(cx: number, cy: number, x: number, y: number): void {
    this.ensurePoint(cx, cy)
    this.path += `Q${round(cx)} ${round(cy)} ${round(x)} ${round(y)}`
    this.curX = x
    this.curY = y
  }

  /**
   * 圆弧：拆成每段不超过 90° 的 SVG `A` 指令，整圆也能画（首尾相接）且不会退化。
   * 绘图里的空心环、实心点、护套圆角全靠它。
   */
  arc(cx: number, cy: number, r: number, start: number, end: number, anticlockwise = false): void {
    if (!(r > 0)) return
    let delta = end - start
    if (!anticlockwise) {
      while (delta < 0) delta += Math.PI * 2
      if (delta === 0) return
      if (delta > Math.PI * 2) delta = Math.PI * 2
    } else {
      while (delta > 0) delta -= Math.PI * 2
      if (delta === 0) return
      if (delta < -Math.PI * 2) delta = -Math.PI * 2
    }
    const sx = cx + r * Math.cos(start)
    const sy = cy + r * Math.sin(start)
    if (!this.hasPoint) {
      this.moveTo(sx, sy)
    } else if (Math.abs(this.curX - sx) > 1e-6 || Math.abs(this.curY - sy) > 1e-6) {
      this.lineTo(sx, sy)
    }
    const sweep = anticlockwise ? 0 : 1
    const pieces = Math.max(1, Math.ceil(Math.abs(delta) / (Math.PI / 2)))
    const step = delta / pieces
    let angle = start
    for (let i = 0; i < pieces; i += 1) {
      angle += step
      const ex = cx + r * Math.cos(angle)
      const ey = cy + r * Math.sin(angle)
      this.path += `A${round(r)} ${round(r)} 0 0 ${sweep} ${round(ex)} ${round(ey)}`
      this.curX = ex
      this.curY = ey
    }
  }

  /** 圆角矩形的转角：用切点 + 圆弧补出真实的圆角，别用近似把圆角画扁。 */
  arcTo(x1: number, y1: number, x2: number, y2: number, r: number): void {
    if (!this.hasPoint) {
      this.moveTo(x1, y1)
      return
    }
    const p0x = this.curX
    const p0y = this.curY
    if (r <= 0) {
      this.lineTo(x1, y1)
      return
    }
    const len1 = Math.hypot(p0x - x1, p0y - y1)
    const len2 = Math.hypot(x2 - x1, y2 - y1)
    if (len1 < 1e-9 || len2 < 1e-9) {
      this.lineTo(x1, y1)
      return
    }
    const v1x = (p0x - x1) / len1
    const v1y = (p0y - y1) / len1
    const v2x = (x2 - x1) / len2
    const v2y = (y2 - y1) / len2
    const dot = Math.max(-1, Math.min(1, v1x * v2x + v1y * v2y))
    const angle = Math.acos(dot)
    if (angle < 1e-9 || Math.PI - angle < 1e-9) {
      this.lineTo(x1, y1)
      return
    }
    const dist = r / Math.tan(angle / 2)
    const t1x = x1 + v1x * dist
    const t1y = y1 + v1y * dist
    const t2x = x1 + v2x * dist
    const t2y = y1 + v2y * dist
    const bx = v1x + v2x
    const by = v1y + v2y
    const blen = Math.hypot(bx, by) || 1
    const toCenter = r / Math.sin(angle / 2)
    const cx = x1 + (bx / blen) * toCenter
    const cy = y1 + (by / blen) * toCenter
    this.lineTo(t1x, t1y)
    const cross = v1x * v2y - v1y * v2x
    const a1 = Math.atan2(t1y - cy, t1x - cx)
    const a2 = Math.atan2(t2y - cy, t2x - cx)
    this.arc(cx, cy, r, a1, a2, cross > 0)
  }

  private paintAttrs(mode: 'fill' | 'stroke'): string {
    const m = this.state.matrix
    let attrs = ''
    if (!isIdentity(m)) attrs += ` transform="${matrixText(m)}"`
    if (mode === 'fill') {
      attrs += ` fill="${esc(this.state.fillStyle)}"`
      if (this.state.globalAlpha < 1) attrs += ` opacity="${round(this.state.globalAlpha)}"`
    } else {
      attrs += ` fill="none" stroke="${esc(this.state.strokeStyle)}" stroke-width="${round(this.state.lineWidth)}"`
      if (this.state.lineDash.length > 0) {
        attrs += ` stroke-dasharray="${this.state.lineDash.map(round).join(' ')}"`
      }
      if (this.state.globalAlpha < 1) attrs += ` opacity="${round(this.state.globalAlpha)}"`
    }
    return attrs
  }
  fill(): void {
    if (this.path === '') return
    this.elements.push(`<path d="${this.path}"${this.paintAttrs('fill')}/>`)
  }
  /** 色块：盲堵 ■ 等小块用；记成一条闭合路径，和 fill 同口径。 */
  fillRect(x: number, y: number, w: number, h: number): void {
    this.beginPath()
    this.moveTo(x, y)
    this.lineTo(x + w, y)
    this.lineTo(x + w, y + h)
    this.lineTo(x, y + h)
    this.closePath()
    this.fill()
  }
  stroke(): void {
    if (this.path === '') return
    this.elements.push(`<path d="${this.path}"${this.paintAttrs('stroke')}/>`)
  }

  fillText(text: string, x: number, y: number): void {
    if (text === '') return
    const m = this.state.matrix
    const match = /([\d.]+)px\s+(.+)$/.exec(this.state.font)
    const size = match === null ? 10 : Number(match[1])
    const family = match === null ? 'sans-serif' : match[2]
    const anchor = this.state.textAlign === 'center' ? 'middle' : this.state.textAlign === 'right' || this.state.textAlign === 'end' ? 'end' : 'start'
    const baseline =
      this.state.textBaseline === 'middle'
        ? 'central'
        : this.state.textBaseline === 'top'
          ? 'text-before-edge'
          : this.state.textBaseline === 'bottom'
            ? 'text-after-edge'
            : this.state.textBaseline === 'hanging'
              ? 'hanging'
              : 'alphabetic'
    let attrs = ''
    if (!isIdentity(m)) attrs += ` transform="${matrixText(m)}"`
    attrs += ` x="${round(x)}" y="${round(y)}" fill="${esc(this.state.fillStyle)}" font-size="${round(size)}" font-family="${esc(family)}" text-anchor="${anchor}" dominant-baseline="${baseline}"`
    if (this.state.globalAlpha < 1) attrs += ` opacity="${round(this.state.globalAlpha)}"`
    this.elements.push(`<text${attrs}>${esc(text)}</text>`)
  }
}

/**
 * 把整张线束图画成一份独立的 SVG 字符串。
 *
 * - `viewBox` 就是模型 bounds，SVG 放大到任何倍数都由查看器重新光栅化，不会糊；
 * - 固定**浅色纸**（和导出 PNG 同一条口径）：拿去印工艺文件、贴报告，不能跟着界面主题变黑；
 * - 不导出交互态（hover / 选中 / 校验聚焦），只导出当前范围与视图画出来的那张图。
 */
export function boardToSvg(board: Board, view: BoardView = { zoom: 1 }, meta?: DrawingMeta): string {
  const frame = meta === undefined ? board.bounds : chromeExportBounds(board.bounds, meta)
  const { x1, y1, x2, y2 } = frame
  const w = Math.max(1, x2 - x1)
  const h = Math.max(1, y2 - y1)
  const rec = new SvgRecorder()
  const ctx = rec as unknown as CanvasRenderingContext2D
  const sheet = paletteFor(false).sheet
  // 图框先画、内容后画：底部面板在内容 bounds 之外，不会和内容互相覆盖
  if (meta !== undefined) drawBoardChrome(ctx, board.bounds, meta)
  drawBoard(ctx, board, { ...view, dark: false, zoom: 1 })
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    `<svg xmlns="http://www.w3.org/2000/svg" width="${round(w)}" height="${round(h)}" viewBox="${round(x1)} ${round(y1)} ${round(w)} ${round(h)}">`,
    `<rect x="${round(x1)}" y="${round(y1)}" width="${round(w)}" height="${round(h)}" fill="${sheet}"/>`,
    ...rec.elements,
    '</svg>',
    ''
  ].join('\n')
}