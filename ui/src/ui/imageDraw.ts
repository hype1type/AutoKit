/**
 * 图片查看器的画法（纯绘制，不改状态）。
 *
 * 从 `ImageCanvas.vue` 里搬出来的：这些函数只吃 `ctx + 视图状态 + 数据`，
 * 没有一处读组件里的 ref，搬出去以后组件只剩「状态 + 事件」。
 *
 * 画的顺序有讲究（和旧版一致）：十字带 → 已提交的裁剪框 → 正在拖的选区 → 放大镜。
 * 裁剪框必须压在十字带上面，否则边界被高亮带盖住就判断不了有没有框到位。
 *
 * 颜色一律从 CSS 变量取：画布拿不到 `var()`，只能 `getComputedStyle` 算一次。
 */
import { rotatedToScreen, screenToSource, type Point, type Rect, type Size, type ViewFrame } from './imageView'

/** 一个已提交的裁剪框（画在图上的标记，坐标是**转正后**的像素）。 */
export interface CropMark {
  x: number
  y: number
  w: number
  h: number
  /** 边框颜色（按目标槽位区分）。 */
  color: string
  /** 徽章上的字（组号）。 */
  label: string
}

/** 点到的组号徽章（屏幕矩形）。 */
export interface BadgeBox extends Rect {
  index: number
}

/** 十字参考带的半宽（旧版 18px 宽的带，所以半宽 9）。 */
export const BAND_HALF = 9
/** 定位方框的半边长（旧版 LOCATOR = 11）。 */
export const LOCATOR = 11

/** 读一个 CSS 变量（画布拿不到 var()，只能算一次颜色）。 */
export function cssVar(name: string, fallback: string): string {
  const value = getComputedStyle(document.documentElement).getPropertyValue(name).trim()
  return value || fallback
}

/** 底图：按旋转角和缩放画出来。 */
export function drawBitmap(
  ctx: CanvasRenderingContext2D,
  bitmap: CanvasImageSource,
  bitmapSize: Size,
  frame: ViewFrame
): void {
  ctx.imageSmoothingEnabled = frame.scale < 2
  ctx.save()
  ctx.translate(frame.cw / 2 + frame.tx, frame.ch / 2 + frame.ty)
  ctx.rotate((frame.rot * Math.PI) / 180)
  ctx.scale(frame.scale, frame.scale)
  ctx.drawImage(bitmap, -bitmapSize.w / 2, -bitmapSize.h / 2, bitmapSize.w, bitmapSize.h)
  ctx.restore()
}

/** 已经提交的裁剪框：半透明填充 + 虚线边框 + 左上角组号徽章。 */
export function drawMarks(
  ctx: CanvasRenderingContext2D,
  frame: ViewFrame,
  size: Size,
  marks: CropMark[]
): BadgeBox[] {
  const boxes: BadgeBox[] = []
  if (marks.length === 0) return boxes
  ctx.save()
  marks.forEach((mark, index) => {
    const at = rotatedToScreen(frame, size, mark)
    const w = mark.w * frame.scale
    const h = mark.h * frame.scale
    if (w < 1 || h < 1) return
    ctx.fillStyle = `${mark.color}22`
    ctx.fillRect(at.x, at.y, w, h)
    ctx.strokeStyle = mark.color
    ctx.lineWidth = 1
    ctx.setLineDash([5, 3])
    ctx.strokeRect(at.x + 0.5, at.y + 0.5, w, h)
    ctx.setLineDash([])

    // 组号徽章：宽高按字数算，够放「12」这种两位组号
    ctx.font = 'bold 10px var(--font-mono, monospace)'
    const bw = Math.max(16, ctx.measureText(mark.label).width + 8)
    ctx.fillStyle = mark.color
    ctx.fillRect(at.x, at.y, bw, 14)
    ctx.fillStyle = '#ffffff'
    ctx.textBaseline = 'middle'
    ctx.fillText(mark.label, at.x + 4, at.y + 7.5)
    boxes.push({ index, x: at.x, y: at.y, w: bw, h: 14 })
  })
  ctx.restore()
  return boxes
}

/** 点到了哪个组号徽章（没点到就是 -1）。 */
export function badgeAt(boxes: BadgeBox[], at: Point): number {
  const hit = boxes.find(
    (box) => at.x >= box.x && at.x <= box.x + box.w && at.y >= box.y && at.y <= box.y + box.h
  )
  return hit ? hit.index : -1
}

/**
 * 十字参考带（旧版 `image_view::paint_snapshot` 的做法）。
 *
 * 为什么要「带」不是「线」：扫描件上本来就横一道竖一道，1px 虚线压在图上根本找不到；
 * 旧版是两条 18px 宽、12% 透明的色带跟着光标走，把所在那一行/那一列**高亮**出来，
 * 中间再套一个定位小方框 —— 比尺寸、对位都靠它。
 *
 * 钉住（单击）之后带子固定在那个点上（颜色变成提醒色、带四个小刻度），
 * 两只手分别在不同图上定位时互不干扰：每张图有自己的光标 / 钉住点。
 */
export function drawCrosshair(
  ctx: CanvasRenderingContext2D,
  frame: ViewFrame,
  at: Point,
  pinned: boolean
): void {
  const half = BAND_HALF
  const accent = cssVar('--accent', '#4a69bd')
  const attention = cssVar('--spec-attention', '#d93b30')
  const tint = pinned ? attention : accent
  // 带子本身压得很淡（20%），但中间补一根**实心细线**：
  // 只有半透明带子时，扫一眼根本看不清落点在哪一行 / 哪一列（用户实测「没做出来」）。
  ctx.save()
  ctx.fillStyle = `${tint}33`
  ctx.fillRect(0, at.y - half, frame.cw, half * 2)
  ctx.fillRect(at.x - half, 0, half * 2, frame.ch)
  ctx.fillStyle = tint
  ctx.fillRect(0, Math.round(at.y), frame.cw, 1)
  ctx.fillRect(Math.round(at.x), 0, 1, frame.ch)

  const locator = LOCATOR
  ctx.strokeStyle = tint
  ctx.lineWidth = 1
  ctx.strokeRect(at.x - locator + 0.5, at.y - locator + 0.5, locator * 2, locator * 2)
  if (pinned) {
    // 四个小刻度：一眼看出这个十字是「钉住的」
    ctx.fillStyle = tint
    for (const [dx, dy, w, h] of [
      [-locator - 8, -1, 8, 2],
      [locator, -1, 8, 2],
      [-1, -locator - 8, 2, 8],
      [-1, locator, 2, 8]
    ]) {
      ctx.fillRect(at.x + dx, at.y + dy, w, h)
    }
  }
  ctx.restore()
}

/** 正在拖的裁剪框：像素坐标画的时候再换成屏幕坐标（滚轮挪了画面也不会画错）。 */
export function drawCropSelection(
  ctx: CanvasRenderingContext2D,
  frame: ViewFrame,
  size: Size,
  rect: Rect
): void {
  const a = rotatedToScreen(frame, size, rect)
  const b = rotatedToScreen(frame, size, { x: rect.x + rect.w, y: rect.y + rect.h })
  ctx.save()
  ctx.fillStyle = 'rgba(74,105,189,0.12)'
  ctx.fillRect(a.x, a.y, b.x - a.x, b.y - a.y)
  ctx.strokeStyle = '#4a69bd'
  ctx.lineWidth = 1
  ctx.setLineDash([5, 3])
  ctx.strokeRect(a.x + 0.5, a.y + 0.5, b.x - a.x, b.y - a.y)
  ctx.restore()
}

/** 放大镜：跟随光标，默认 3 倍，128px 见方，贴着边时自己往里收。 */
export function drawMagnifier(
  ctx: CanvasRenderingContext2D,
  frame: ViewFrame,
  bitmap: CanvasImageSource,
  bitmapSize: Size,
  at: Point,
  boxSize = 128,
  zoom = 3
): void {
  if (at.x < 0 || at.y < 0 || at.x > frame.cw || at.y > frame.ch) return
  const p = screenToSource(frame, bitmapSize, at)
  if (p.x < 0 || p.y < 0 || p.x > bitmapSize.w || p.y > bitmapSize.h) return

  const left = Math.min(Math.max(at.x - boxSize / 2, 2), frame.cw - boxSize - 2)
  const top = Math.min(Math.max(at.y - boxSize / 2, 2), frame.ch - boxSize - 2)

  ctx.save()
  ctx.beginPath()
  ctx.rect(left, top, boxSize, boxSize)
  ctx.clip()
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(left, top, boxSize, boxSize)
  ctx.translate(at.x, at.y)
  ctx.rotate((frame.rot * Math.PI) / 180)
  ctx.scale(zoom * frame.scale, zoom * frame.scale)
  ctx.translate(-p.x, -p.y)
  ctx.drawImage(bitmap, 0, 0, bitmapSize.w, bitmapSize.h)
  ctx.restore()

  ctx.save()
  ctx.strokeStyle = '#212121'
  ctx.lineWidth = 1
  ctx.strokeRect(left + 0.5, top + 0.5, boxSize, boxSize)
  // 中心十字，说明放大镜在看哪个像素
  ctx.strokeStyle = 'rgba(217,59,48,0.8)'
  ctx.beginPath()
  ctx.moveTo(at.x - 6, at.y)
  ctx.lineTo(at.x + 6, at.y)
  ctx.moveTo(at.x, at.y - 6)
  ctx.lineTo(at.x, at.y + 6)
  ctx.stroke()
  ctx.restore()
}
