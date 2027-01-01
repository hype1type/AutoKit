/**
 * 走向画布的小地图换算（纯函数）。
 *
 * 小地图不是原来那条按 x 排点的一维概览：它按 `layoutFlow` 的二维坐标等比缩放，
 * 视口框也同时有横向和纵向。这里集中放「内容世界坐标 ⇄ 小地图像素」和拖动、夹紧，
 * 组件只负责画和转发指针。
 */

export interface MiniTransform {
  scale: number
  offsetX: number
  offsetY: number
  mapW: number
  mapH: number
}

export interface WorldViewport {
  x: number
  y: number
  width: number
  height: number
}

export interface MiniPoint {
  x: number
  y: number
}

/** 内容矩形等比放进小地图，四周留 pad，居中放置。 */
export function miniTransform(
  contentW: number,
  contentH: number,
  mapW: number,
  mapH: number,
  pad = 8
): MiniTransform {
  const w = Math.max(1, contentW)
  const h = Math.max(1, contentH)
  const innerW = Math.max(1, mapW - pad * 2)
  const innerH = Math.max(1, mapH - pad * 2)
  const scale = Math.min(innerW / w, innerH / h)
  return {
    scale,
    offsetX: (mapW - w * scale) / 2,
    offsetY: (mapH - h * scale) / 2,
    mapW,
    mapH
  }
}

export function worldToMini(x: number, y: number, t: MiniTransform): MiniPoint {
  return { x: t.offsetX + x * t.scale, y: t.offsetY + y * t.scale }
}

export function miniToWorld(x: number, y: number, t: MiniTransform): MiniPoint {
  return { x: (x - t.offsetX) / t.scale, y: (y - t.offsetY) / t.scale }
}

/** 屏幕平移 / 缩放（tx/ty 是屏幕像素）对应的内容可见区域。 */
export function visibleWorldRect(
  tx: number,
  ty: number,
  zoom: number,
  viewW: number,
  viewH: number
): WorldViewport {
  const k = zoom > 0 ? zoom : 1
  return {
    x: -tx / k,
    y: -ty / k,
    width: viewW / k,
    height: viewH / k
  }
}

/**
 * 视口在小地图里的框：先和内容矩形求交，再换到小地图像素。
 * 视口大于内容或暂时拖到内容外时，框只显示真正压在内容上的那部分。
 */
export function viewportMiniRect(
  view: WorldViewport,
  contentW: number,
  contentH: number,
  t: MiniTransform
): { x: number; y: number; width: number; height: number } {
  const cw = Math.max(1, contentW)
  const ch = Math.max(1, contentH)
  const x0 = Math.max(0, view.x)
  const y0 = Math.max(0, view.y)
  const x1 = Math.min(cw, view.x + view.width)
  const y1 = Math.min(ch, view.y + view.height)
  if (x1 <= x0 || y1 <= y0) return { x: 0, y: 0, width: 0, height: 0 }
  const p0 = worldToMini(x0, y0, t)
  return {
    x: p0.x,
    y: p0.y,
    width: (x1 - x0) * t.scale,
    height: (y1 - y0) * t.scale
  }
}

/** 当前视口是否已经完整包住整棵树（用于自动收起小地图）。 */
export function contentFitsViewport(
  view: WorldViewport,
  contentW: number,
  contentH: number,
  tolerance = 0.5
): boolean {
  return (
    view.x <= tolerance &&
    view.y <= tolerance &&
    view.x + view.width >= contentW - tolerance &&
    view.y + view.height >= contentH - tolerance
  )
}

/** 视口是否还没完全离开内容（切换线束 / 布局突变时用来判断要不要回家）。 */
export function viewIntersectsContent(
  view: WorldViewport,
  contentW: number,
  contentH: number
): boolean {
  return (
    view.x < contentW &&
    view.x + view.width > 0 &&
    view.y < contentH &&
    view.y + view.height > 0
  )
}

function clampAxis(position: number, viewSize: number, contentSize: number): number {
  if (contentSize <= viewSize) return (contentSize - viewSize) / 2
  return Math.min(Math.max(position, 0), contentSize - viewSize)
}

/**
 * 把视口左上角夹进内容范围。
 * 某个方向缩小到视口比内容还大时，那个方向就居中 —— 避免小地图拖出大片空白。
 */
export function clampViewportTopLeft(
  x: number,
  y: number,
  viewW: number,
  viewH: number,
  contentW: number,
  contentH: number
): MiniPoint {
  return {
    x: clampAxis(x, viewW, contentW),
    y: clampAxis(y, viewH, contentH)
  }
}
