/**
 * 滚轮 / 触控板缩放的纯换算。
 *
 * 旧实现每个 wheel 事件固定乘 1.1（或 1/1.1），触控板会在一帧里连发很多个很小的
 * deltaY，结果被当成连续「大格」缩放：画面来回跳、像抖动。这里按 deltaY 的实际
 * 大小做指数缩放，并统一 deltaMode（像素 / 行 / 页），再把单帧累计倍率夹在合理范围。
 */

const LINE_DELTA = 16
const PAGE_DELTA = 100
const MAX_PIXEL_DELTA = 240
const DEFAULT_SENSITIVITY = 0.0012

/** 归一化 wheel 增量到 CSS 像素，并限制单次极值，避免异常滚轮设备一次缩飞。 */
export function normalizeWheelDelta(deltaY: number, deltaMode = 0): number {
  if (!Number.isFinite(deltaY)) return 0
  const unit = deltaMode === 1 ? LINE_DELTA : deltaMode === 2 ? PAGE_DELTA : 1
  const px = deltaY * unit
  return Math.max(-MAX_PIXEL_DELTA, Math.min(MAX_PIXEL_DELTA, px))
}

/** 把一次 wheel 增量换算成缩放倍率：向上滚放大、向下滚缩小，小增量平滑过渡。 */
export function wheelZoomFactor(deltaY: number, deltaMode = 0, sensitivity = DEFAULT_SENSITIVITY): number {
  const px = normalizeWheelDelta(deltaY, deltaMode)
  if (px === 0) return 1
  return Math.exp(-px * sensitivity)
}

/** 一帧内累计多个 wheel 事件后的倍率，限制单帧跨度，防止触控板高速滑动造成跳变。 */
export function clampWheelBurst(factor: number): number {
  if (!Number.isFinite(factor) || factor <= 0) return 1
  return Math.min(1.5, Math.max(1 / 1.5, factor))
}
