/**
 * PDF 取图的槽位：名字、颜色、按槽位分批。
 *
 * 颜色写在这里而不是 CSS 变量里：同一套色要同时喂给 canvas（`fillStyle` /
 * `strokeStyle`）和 DOM（内联样式），canvas 读不到 CSS 变量还得绕一圈取计算样式。
 */
import type { PdfSlotBatch } from '../api/pdf'

/** 槽位顺序（也是 chips 的顺序）。 */
export const SLOTS = ['标准件', '技术条件', '规格'] as const
export type SlotName = (typeof SLOTS)[number]

/**
 * 三个槽位的强调色：圆点、chip 边框、画布上的框、左上角徽章必须是同一套色，
 * 否则「这块归哪儿」得靠读字。
 */
export const SLOT_COLORS: Record<SlotName, string> = {
  标准件: '#4a69bd',
  技术条件: '#2f9e6f',
  规格: '#c8863c'
}

export function isSlot(value: string): value is SlotName {
  return (SLOTS as readonly string[]).includes(value)
}

export interface BatchRect {
  page: number
  x: number
  y: number
  w: number
  h: number
  slot: SlotName
}

/**
 * 按槽位分组交给后端：同一槽位的几块在那边上下拼成一张图。
 *
 * 空槽位不传（后端按「有几个 slot 就返回几行」处理，传空组会让它以为要清掉那张图）。
 * 顺序跟 `SLOTS` 走，不跟用户框的先后走 —— 拼图的上下关系按槽位内部顺序，
 * 跨槽位之间没有关系，稳定顺序让结果可复现。
 */
export function planBatches(rects: BatchRect[]): PdfSlotBatch[] {
  return SLOTS.map((slot) => ({
    slot,
    rects: rects
      .filter((rect) => rect.slot === slot)
      .map((rect) => ({ page: rect.page, x: rect.x, y: rect.y, w: rect.w, h: rect.h }))
  })).filter((batch) => batch.rects.length > 0)
}

/** 画布上每块左上角的小徽章（点一下删掉这一块）。 */
export interface CropBadge {
  /** 在 `rects` 里的下标（删除时用）。 */
  index: number
  left: number
  top: number
  label: string
  color: string
}
