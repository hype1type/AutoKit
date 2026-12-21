/**
 * 原理图画板小地图的纯几何换算：世界坐标 ↔ 小地图坐标，以及当前屏幕视口在世界坐标里的矩形。
 */

export interface MinimapPoint {
  x: number
  y: number
}

export interface MinimapSize {
  width: number
  height: number
}

export interface MinimapFrame {
  scale: number
  offsetX: number
  offsetY: number
  bounds: { width: number; height: number }
  size: MinimapSize
  padding: number
}

export interface MinimapViewport {
  x: number
  y: number
  width: number
  height: number
}

export function minimapFrame(
  bounds: { width: number; height: number },
  size: MinimapSize,
  padding = 6
): MinimapFrame {
  const bw = Math.max(1, bounds.width)
  const bh = Math.max(1, bounds.height)
  const usableW = Math.max(1, size.width - padding * 2)
  const usableH = Math.max(1, size.height - padding * 2)
  const scale = Math.min(usableW / bw, usableH / bh)
  const offsetX = padding + (usableW - bw * scale) / 2
  const offsetY = padding + (usableH - bh * scale) / 2
  return {
    scale,
    offsetX,
    offsetY,
    bounds: { width: bw, height: bh },
    size: { width: size.width, height: size.height },
    padding
  }
}

export function worldToMinimap(point: MinimapPoint, frame: MinimapFrame): MinimapPoint {
  return {
    x: frame.offsetX + point.x * frame.scale,
    y: frame.offsetY + point.y * frame.scale
  }
}

export function minimapToWorld(point: MinimapPoint, frame: MinimapFrame): MinimapPoint {
  const scale = Math.max(1e-6, frame.scale)
  return {
    x: (point.x - frame.offsetX) / scale,
    y: (point.y - frame.offsetY) / scale
  }
}

export function viewportWorldRect(
  pan: MinimapPoint,
  zoom: number,
  stage: { w: number; h: number }
): MinimapViewport {
  const z = Math.max(0.01, zoom)
  return {
    x: -pan.x / z,
    y: -pan.y / z,
    width: Math.max(1, stage.w) / z,
    height: Math.max(1, stage.h) / z
  }
}

/** 让小地图点击到的世界点落到舞台中心。 */
export function panToCenter(
  world: MinimapPoint,
  zoom: number,
  stage: { w: number; h: number }
): MinimapPoint {
  return {
    x: stage.w / 2 - world.x * zoom,
    y: stage.h / 2 - world.y * zoom
  }
}