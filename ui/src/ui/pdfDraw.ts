/**
 * 把「位图 + 若干裁剪框」画到一张 2D 画布上。
 *
 * 抽出来是为了让绘图表达式能单独对着看：这里所有线宽 / 虚线间隔都得除以
 * `geometry.scale`（坐标系已经被放大过，不折回去放大时框线会变成粗黑边），
 * 而 canvas 画错了不报错、只是难看 —— 留在组件里没测试、也没法一眼核对。
 */
import { hexToRgba, type Geometry, type RatioRect } from './pdfGeometry'
import { SLOT_COLORS, type SlotName } from './pdfSlots'

export interface SceneRect extends RatioRect {
  slot: SlotName
}

export interface SceneInput {
  ctx: CanvasRenderingContext2D
  /** 设备像素比：位图按它放大，不然高分屏上糊。 */
  dpr: number
  /** 画布 CSS 宽高。 */
  cw: number
  ch: number
  bitmap: ImageBitmap
  geometry: Geometry
  /** 当前页已提交的框（别的页上的框翻回去才看得见，这里不该出现）。 */
  rects: SceneRect[]
  /** 拖动中的虚线框；松手就没了，所以只有这里画。 */
  live: RatioRect | null
  /** 虚线框的颜色（取主题强调色）。 */
  accent: string
}

export function drawScene(input: SceneInput): void {
  const { ctx, dpr, cw, ch, bitmap, geometry } = input
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  ctx.clearRect(0, 0, cw, ch)
  if (geometry.scale <= 0) return

  const paint = (rect: RatioRect, color: string, dashed: boolean): void => {
    const x = rect.x * bitmap.width
    const y = rect.y * bitmap.height
    const w = rect.w * bitmap.width
    const h = rect.h * bitmap.height
    ctx.fillStyle = hexToRgba(color, dashed ? 0.12 : 0.16)
    ctx.fillRect(x, y, w, h)
    ctx.strokeStyle = color
    ctx.lineWidth = (dashed ? 1.5 : 1.2) / geometry.scale
    ctx.setLineDash(dashed ? [6 / geometry.scale, 4 / geometry.scale] : [])
    ctx.strokeRect(x, y, w, h)
  }

  ctx.save()
  // 坐标系搬到页面上（含旋转 + 缩放 + 平移）：之后一律用「页面像素」说话
  ctx.translate(geometry.cx, geometry.cy)
  ctx.rotate(geometry.rad)
  ctx.scale(geometry.scale, geometry.scale)
  ctx.translate(-bitmap.width / 2, -bitmap.height / 2)

  ctx.imageSmoothingEnabled = true
  ctx.drawImage(bitmap, 0, 0)

  // 白纸压在浅底上，不描边看不出页面边界
  ctx.strokeStyle = 'rgba(0, 0, 0, 0.22)'
  ctx.lineWidth = 1 / geometry.scale
  ctx.setLineDash([])
  ctx.strokeRect(0, 0, bitmap.width, bitmap.height)

  for (const rect of input.rects) paint(rect, SLOT_COLORS[rect.slot], false)
  if (input.live) paint(input.live, input.accent, true)

  ctx.setLineDash([])
  ctx.restore()
}
