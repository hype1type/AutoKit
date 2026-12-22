/**
 * 图片查看器的坐标换算（纯函数）。
 *
 * 这一套以前全在 `ImageCanvas.vue` 里，靠「滚轮滚一下、框一块、看框有没有歪」验证。
 * 里面有三套坐标系，混一次就是「框选位置整体偏一格」那种只有肉眼能发现的 bug：
 *
 * | 坐标系 | 用在哪 |
 * |---|---|
 * | 屏幕（画布 CSS 像素） | 指针事件 |
 * | 转正后位图像素 | 裁剪框：交给后端，后端按同一个旋转角裁 |
 * | 源图像素 | 读数、放大镜——**没转过的**那张图 |
 *
 * 旋转角只影响「转正后」这一层：屏幕上看到的永远是转过之后的图，所以换算里
 * 旋转只出现在 `screenToSource`（要退回未旋转的源图）。
 */

export interface Size {
  w: number
  h: number
}

/**
 * 一个视图状态：画布尺寸 + 缩放 + 平移 + 旋转角。
 *
 * `tx / ty` 是「图心相对画布中心」的偏移（画布坐标，像素）。
 * 图心在屏幕上的位置 = `(cw/2 + tx, ch/2 + ty)`。
 */
export interface ViewFrame {
  cw: number
  ch: number
  scale: number
  tx: number
  ty: number
  rot: number
}

export interface Point {
  x: number
  y: number
}

export interface Rect extends Point {
  w: number
  h: number
}

/**
 * 指针事件的 `clientX / clientY` → 画布本地 CSS 像素。
 *
 * 页面字号会通过 CSS `zoom` 缩放整个内容区；这时 `getBoundingClientRect()` 拿到的是
 * 缩放后的尺寸，而 canvas 的绘图坐标仍是本地 CSS 像素。两者差一个缩放比，不除的话
 * 十字光标、放大镜和裁剪框都会按比例跑在鼠标前面。
 */
export function clientToCanvas(
  client: Point,
  bounds: { left: number; top: number; width: number; height: number },
  canvas: Size
): Point {
  const sx = canvas.w > 0 && bounds.width > 0 ? bounds.width / canvas.w : 1
  const sy = canvas.h > 0 && bounds.height > 0 ? bounds.height / canvas.h : 1
  return { x: (client.x - bounds.left) / sx, y: (client.y - bounds.top) / sy }
}

/** 图心在画布上的位置。 */
export function viewCenter(frame: ViewFrame): Point {
  return { x: frame.cw / 2 + frame.tx, y: frame.ch / 2 + frame.ty }
}

/** 转 90° / 270° 时宽高对调。 */
export function rotatedSize(bitmapW: number, bitmapH: number, rot: number): Size {
  return rot % 180 === 0 ? { w: bitmapW, h: bitmapH } : { w: bitmapH, h: bitmapW }
}

/**
 * 默认视图：**按宽度适应**。
 *
 * 为什么不是「整页装进窗口」：标准件手册的图多是竖长条 + 高清扫描，整页装下来字小到
 * 看不清；按宽度铺满、纵向超出的部分靠滚轮上下看，才是看扫描件的正常姿势。
 * 纵向超出时**贴顶**（先看正文开头），没超出才居中。
 */
export function fitView(cw: number, ch: number, size: Size): { scale: number; tx: number; ty: number } {
  if (size.w === 0 || size.h === 0) return { scale: 1, tx: 0, ty: 0 }
  const scale = Math.min(cw / size.w, 1) * 0.98
  const shownH = size.h * scale
  return { scale, tx: 0, ty: shownH <= ch ? 0 : (shownH - ch) / 2 }
}

/**
 * 别让图被拖出视野：允许拖到「只剩一小条」的程度，再多就拉回来。
 *
 * 图比画布大时最多拖到边对齐；图比画布小时不允许拖（留白就好）——
 * 所以上限是 `max(0, 超出的一半) + 40`。
 */
export function clampPan(
  tx: number,
  ty: number,
  size: Size,
  scale: number,
  cw: number,
  ch: number
): { tx: number; ty: number } {
  if (size.w === 0 || size.h === 0) return { tx, ty }
  const maxX = Math.max(0, (size.w * scale - cw) / 2) + 40
  const maxY = Math.max(0, (size.h * scale - ch) / 2) + 40
  return {
    tx: Math.min(maxX, Math.max(-maxX, tx)),
    ty: Math.min(maxY, Math.max(-maxY, ty))
  }
}

/** 缩放上下限：放到 16 倍够看印刷网点了，再大只是糊。 */
export const MIN_SCALE = 0.05
export const MAX_SCALE = 16

/**
 * 以某个屏幕点为锚缩放：**光标下面那个点缩放前后不动**。
 *
 * `t' = p - (p - c) * k`，其中 `c` 是图心、`k` 是新旧比例。
 * 这不是「缩放后顺便居中」——以光标为中心和以图心为中心，手感完全不同。
 */
export function zoomAt(
  frame: ViewFrame,
  factor: number,
  at: Point,
  size: Size
): { scale: number; tx: number; ty: number } {
  const next = Math.min(MAX_SCALE, Math.max(MIN_SCALE, frame.scale * factor))
  const k = next / frame.scale
  const c = viewCenter(frame)
  const tx = at.x - (at.x - c.x) * k - frame.cw / 2
  const ty = at.y - (at.y - c.y) * k - frame.ch / 2
  const clamped = clampPan(tx, ty, size, next, frame.cw, frame.ch)
  return { scale: next, ...clamped }
}

/** 屏幕 → **转正后**位图像素（裁剪框用这套坐标交给后端）。 */
export function screenToRotated(frame: ViewFrame, size: Size, at: Point): Point {
  const c = viewCenter(frame)
  return {
    x: (at.x - c.x) / frame.scale + size.w / 2,
    y: (at.y - c.y) / frame.scale + size.h / 2
  }
}

/** 转正后位图像素 → 屏幕。 */
export function rotatedToScreen(frame: ViewFrame, size: Size, at: Point): Point {
  const c = viewCenter(frame)
  return {
    x: c.x + (at.x - size.w / 2) * frame.scale,
    y: c.y + (at.y - size.h / 2) * frame.scale
  }
}

/**
 * 屏幕 → **源图**像素（读数、放大镜用）。
 *
 * 源图是没转过的那张，所以要多一步：先把偏移按 `-rot` 转回去，再除以缩放。
 */
export function screenToSource(
  frame: ViewFrame,
  bitmap: Size,
  at: Point
): Point {
  const c = viewCenter(frame)
  const rad = (-frame.rot * Math.PI) / 180
  const dx = at.x - c.x
  const dy = at.y - c.y
  const rx = dx * Math.cos(rad) - dy * Math.sin(rad)
  const ry = dx * Math.sin(rad) + dy * Math.cos(rad)
  return {
    x: rx / frame.scale + bitmap.w / 2,
    y: ry / frame.scale + bitmap.h / 2
  }
}

/** 把点夹进图内（框拖出图外时不能留下负坐标）。 */
export function clampToImage(point: Point, size: Size): Point {
  return {
    x: Math.min(size.w, Math.max(0, point.x)),
    y: Math.min(size.h, Math.max(0, point.y))
  }
}

/** 两个对角点 → 正矩形。 */
export function rectBetween(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(a.x - b.x),
    h: Math.abs(a.y - b.y)
  }
}
