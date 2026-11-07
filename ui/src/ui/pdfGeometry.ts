/**
 * PDF 取图的坐标几何：页面比例（0~1）⇄ 画布 CSS 坐标。
 *
 * 抽成纯函数是因为这套换算错了**不会报错**，只表现为「框的位置和眼睛看到的位置
 * 差一点」——旋转 90° 之后差得最明显，因为屏幕 x/y 和页面 x/y 不再是同一个方向。
 * 这里只吃数字、吐数字，能直接对着算。
 *
 * 术语：
 * - 源图（`srcW`/`srcH`）：后端 2.6 倍渲染出来的位图像素，**未旋转**。
 * - 页面比例（0~1，左上原点）：裁剪框存的就是它，跨屏幕尺寸/缩放都有效。
 * - 画布 CSS 坐标：鼠标事件拿到的那种。
 */

export interface Point {
  x: number
  y: number
}

/** 一块矩形在页面上的位置，全是比例。 */
export interface RatioRect {
  x: number
  y: number
  w: number
  h: number
}

/**
 * 页面在画布上的落点：画布中心 + 平移；缩放和旋转都揉进这一个结构，
 * 绘制与「屏幕 → 比例」共用它，两边不会各算一套而对不上。
 */
export interface Geometry {
  /** 页面（旋转后）的中心，画布 CSS 坐标。 */
  cx: number
  cy: number
  /** 源图 1 像素 → 画布 CSS 像素。 */
  scale: number
  /** 显示旋转，弧度（画布坐标里正角是顺时针）。 */
  rad: number
  /** 旋转后的显示宽高，画布 CSS 像素。 */
  dw: number
  dh: number
}

/** 缩放倍率（相对「整页适应」）的上下限：太小找不到图，太大就剩几个像素。 */
export const ZOOM_MIN = 0.2
export const ZOOM_MAX = 8

export interface Viewport {
  /** 画布 CSS 宽高。 */
  cw: number
  ch: number
  /** 相对整页适应的倍率。 */
  zoom: number
  panX: number
  panY: number
  /** 0 / 90 / 180 / 270。 */
  rotation: number
  /** 源图像素宽高（未旋转）。 */
  srcW: number
  srcH: number
}

export function clampZoom(value: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, value))
}

/** 按「宽高同时装得下」算整页适应后的倍率：竖版手册页只按宽度适应会露出中间一段。 */
export function fitScale(cw: number, ch: number, srcW: number, srcH: number, rotation: number): number {
  if (srcW <= 0 || srcH <= 0) return 0
  const swap = rotation % 180 !== 0
  const rw = swap ? srcH : srcW
  const rh = swap ? srcW : srcH
  return Math.min(cw / rw, ch / rh)
}

export function computeGeometry(vp: Viewport): Geometry {
  const rad = (vp.rotation * Math.PI) / 180
  const scale = fitScale(vp.cw, vp.ch, vp.srcW, vp.srcH, vp.rotation) * vp.zoom
  const swap = vp.rotation % 180 !== 0
  const rw = swap ? vp.srcH : vp.srcW
  const rh = swap ? vp.srcW : vp.srcH
  return {
    cx: vp.cw / 2 + vp.panX,
    cy: vp.ch / 2 + vp.panY,
    scale,
    rad,
    dw: rw * scale,
    dh: rh * scale
  }
}

/** 页面比例 → 画布 CSS 坐标。越界的比例也照算（拖动时把框夹回页面内要用）。 */
export function pageToScreen(u: number, v: number, g: Geometry, srcW: number, srcH: number): Point {
  const lx = (u - 0.5) * srcW * g.scale
  const ly = (v - 0.5) * srcH * g.scale
  const cos = Math.cos(g.rad)
  const sin = Math.sin(g.rad)
  return { x: g.cx + lx * cos - ly * sin, y: g.cy + lx * sin + ly * cos }
}

/** 画布 CSS 坐标 → 页面比例（可能越界，调用方自己夹到 0~1）。 */
export function screenToPage(x: number, y: number, g: Geometry, srcW: number, srcH: number): Point {
  if (g.scale <= 0 || srcW <= 0 || srcH <= 0) return { x: 0, y: 0 }
  const dx = (x - g.cx) / g.scale
  const dy = (y - g.cy) / g.scale
  const cos = Math.cos(-g.rad)
  const sin = Math.sin(-g.rad)
  const lx = dx * cos - dy * sin
  const ly = dx * sin + dy * cos
  return { x: lx / srcW + 0.5, y: ly / srcH + 0.5 }
}

export function clampToPage(point: Point): Point {
  return { x: Math.min(1, Math.max(0, point.x)), y: Math.min(1, Math.max(0, point.y)) }
}

/**
 * 平移能走多远：页面超出画布的那一半（滚轮刚好能滚到边缘），
 * 再各留 40% 让用户还能把页面拖偏一点看边角——但不至于整个拖出去找不回来。
 */
export function panLimit(g: Geometry, cw: number, ch: number): Point {
  return {
    x: Math.max(0, (g.dw - cw) / 2) + g.dw * 0.4,
    y: Math.max(0, (g.dh - ch) / 2) + g.dh * 0.4
  }
}

/** 滚轮能滚的距离：页面超出画布的那一半（整页模式就是 0，滚不动）。 */
export function panOverflow(g: Geometry, cw: number, ch: number): Point {
  return {
    x: Math.max(0, (g.dw - cw) / 2),
    y: Math.max(0, (g.dh - ch) / 2)
  }
}

/** 把平移量夹进合法范围（就地改传入对象，和原来一样）。 */
export function clampPan(pan: Point, g: Geometry, cw: number, ch: number): void {
  if (g.dw <= 0 || g.dh <= 0) return
  const limit = panLimit(g, cw, ch)
  pan.x = Math.min(limit.x, Math.max(-limit.x, pan.x))
  pan.y = Math.min(limit.y, Math.max(-limit.y, pan.y))
}

/** 拖动中两个角点 → 规整矩形（左下往右上拖也要得到正数宽高）。 */
export function rectBetween(from: Point, to: Point): RatioRect {
  return {
    x: Math.min(from.x, to.x),
    y: Math.min(from.y, to.y),
    w: Math.abs(from.x - to.x),
    h: Math.abs(from.y - to.y)
  }
}

/** `#4a69bd` / `#abc` → `rgba(...)`：画布上的半透明填充只能这么给。 */
export function hexToRgba(color: string, alpha: number): string {
  const hex = color.replace('#', '')
  const full =
    hex.length === 3
      ? hex
          .split('')
          .map((ch) => ch + ch)
          .join('')
      : hex
  const value = Number.parseInt(full, 16)
  if (full.length !== 6 || !Number.isFinite(value)) return color
  return `rgba(${(value >> 16) & 0xff}, ${(value >> 8) & 0xff}, ${value & 0xff}, ${alpha})`
}
