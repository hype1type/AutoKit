/**
 * 线束画布的视口换算（纯函数）：缩放、平移、适应窗口、屏幕 → 世界坐标。
 *
 * 不读组件 ref、不碰 canvas：只吃当前视口和数字，返回新的视口或坐标，方便单测。
 */
export interface BoardViewState {
  zoom: number
  panX: number
  panY: number
}

export interface BoardBoundsLike {
  x1: number
  y1: number
  x2: number
  y2: number
}

export const MIN_ZOOM = 0.06
export const MAX_ZOOM = 8

/** 以画布内某一点 (sx, sy) 为锚点缩放：锚点下的世界坐标保持不动。 */
export function zoomAround(view: BoardViewState, sx: number, sy: number, factor: number): void {
  const next = Math.min(Math.max(view.zoom * factor, MIN_ZOOM), MAX_ZOOM)
  const k = next / view.zoom
  view.panX = sx - (sx - view.panX) * k
  view.panY = sy - (sy - view.panY) * k
  view.zoom = next
}

/** 适应窗口：整张图居中，四周留 56px；最大放大到 2.2 倍，空画布回退到 1 倍。 */
export function fitBoardView(bounds: BoardBoundsLike, w: number, h: number): BoardViewState {
  if (w <= 0 || h <= 0) return { zoom: 1, panX: 0, panY: 0 }
  const bw = Math.max(bounds.x2 - bounds.x1, 40)
  const bh = Math.max(bounds.y2 - bounds.y1, 40)
  const raw = Math.min((w - 56) / bw, (h - 56) / bh, 2.2)
  const zoom = Math.max(raw, MIN_ZOOM)
  return {
    zoom,
    panX: (w - bw * zoom) / 2 - bounds.x1 * zoom,
    panY: (h - bh * zoom) / 2 - bounds.y1 * zoom
  }
}

/** 画布内坐标 → 世界坐标（托平移 + 缩放）。 */
export function worldPoint(view: BoardViewState, sx: number, sy: number): { x: number; y: number } {
  return {
    x: (sx - view.panX) / view.zoom,
    y: (sy - view.panY) / view.zoom
  }
}