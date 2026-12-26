/**
 * 双指捏合的纯换算（触摸画布缩放用）。
 *
 * 和 `imageView.ts` 的坐标换算同理：数学部分单独成纯函数才钉得住。
 */

export interface PinchMetrics {
  /** 两指中点（视口坐标，px）。 */
  midX: number
  midY: number
  /** 两指间距（px）。 */
  dist: number
}

export function pinchMetrics(ax: number, ay: number, bx: number, by: number): PinchMetrics {
  return {
    midX: (ax + bx) / 2,
    midY: (ay + by) / 2,
    dist: Math.hypot(ax - bx, ay - by)
  }
}

/**
 * 按两指间距比例求新缩放值，夹在 [min, max] 里。
 *
 * 只保留到 4 位小数：以前保留 2 位，在 20% 这类小倍率下每 0.01 就是 5% 的跳变，
 * 双指慢慢捏时看起来一格一格的；4 位够细腻，又不会让 DOM 变换串过长或抖动。
 */
export function pinchZoomValue(
  startZoom: number,
  startDist: number,
  dist: number,
  min: number,
  max: number
): number {
  if (startDist <= 0 || dist <= 0 || !Number.isFinite(startZoom)) return startZoom
  const next = startZoom * (dist / startDist)
  const clamped = Math.min(max, Math.max(min, next))
  return Math.round(clamped * 10000) / 10000
}