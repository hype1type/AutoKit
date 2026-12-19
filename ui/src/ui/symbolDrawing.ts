/**
 * 符号绘制器的纯函数：网格吸附、命中测试、图元平移。
 *
 * 坐标统一 24×24；拖动时按 0.5 栅格吸附，保证与内置符号的网格一致。
 */

import type { SymbolElement } from './symbolLibrary'

export type DrawTool = 'select' | 'line' | 'polyline' | 'rect' | 'circle' | 'arc' | 'text'

export interface ToolSpec {
  id: DrawTool
  label: string
  hint: string
}

export const DRAW_TOOLS: ToolSpec[] = [
  { id: 'select', label: '选择', hint: '点选图元，拖动移动，Delete 删除' },
  { id: 'line', label: '直线', hint: '按住拖动画一条直线' },
  { id: 'polyline', label: '折线', hint: '逐点单击，双击 / 回车完成' },
  { id: 'rect', label: '矩形', hint: '按住拖动画矩形' },
  { id: 'circle', label: '圆', hint: '从圆心按住拖到圆周' },
  { id: 'arc', label: '圆弧', hint: '按住拖动：起点到终点的半圆' },
  { id: 'text', label: '文字', hint: '先填文字内容，再点画布放置' }
]

export function snap(v: number, step = 0.5): number {
  if (step <= 0) return v
  return Math.round(v / step) * step
}

export function clamp24(v: number): number {
  return Math.max(0, Math.min(24, v))
}

/** 把画布像素坐标换算成 24×24 符号坐标（已吸附 + 限幅）。 */
export function toSymbolPoint(
  clientX: number,
  clientY: number,
  rect: { left: number; top: number; width: number; height: number },
  grid = 0.5
): [number, number] {
  const px = ((clientX - rect.left) / rect.width) * 24
  const py = ((clientY - rect.top) / rect.height) * 24
  return [clamp24(snap(px, grid)), clamp24(snap(py, grid))]
}

function distToSegment(px: number, py: number, ax: number, ay: number, bx: number, by: number): number {
  const dx = bx - ax
  const dy = by - ay
  const len2 = dx * dx + dy * dy
  if (len2 === 0) return Math.hypot(px - ax, py - ay)
  const t = Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / len2))
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy))
}

/** 点在不在图元附近（容差按符号坐标系，0.8 ≈ 线宽的一半多一点）。 */
export function hitTestElement(el: SymbolElement, px: number, py: number, tol = 0.8): boolean {
  const x = el.x ?? 0
  const y = el.y ?? 0
  switch (el.kind) {
    case 'line':
      return distToSegment(px, py, x, y, el.x2 ?? 0, el.y2 ?? 0) <= tol
    case 'rect': {
      const w = el.w ?? 0
      const h = el.h ?? 0
      const edges: [number, number, number, number][] = [
        [x, y, x + w, y],
        [x + w, y, x + w, y + h],
        [x + w, y + h, x, y + h],
        [x, y + h, x, y]
      ]
      return edges.some(([ax, ay, bx, by]) => distToSegment(px, py, ax, ay, bx, by) <= tol)
    }
    case 'circle': {
      const d = Math.hypot(px - x, py - y)
      return Math.abs(d - (el.r ?? 0)) <= tol
    }
    case 'polyline': {
      const pts = el.points ?? []
      for (let i = 0; i + 1 < pts.length; i++) {
        if (distToSegment(px, py, pts[i][0], pts[i][1], pts[i + 1][0], pts[i + 1][1]) <= tol) return true
      }
      return false
    }
    case 'arc': {
      const x2 = el.x2 ?? 0
      const y2 = el.y2 ?? 0
      if (distToSegment(px, py, x, y, x2, y2) <= tol) return true
      // 半圆弧的拱高 = 弦长的一半：用矩形包围盒近似，点在其边缘附近就算命中
      const r = Math.hypot(x2 - x, y2 - y) / 2
      return Math.abs(Math.hypot(px - (x + x2) / 2, py - (y + y2) / 2) - r) <= tol * 2
    }
    case 'text': {
      const size = el.size ?? 5
      const half = Math.max(size * 0.35, ((el.text ?? '').length * size * 0.32) / 2)
      return px >= x - half - tol && px <= x + half + tol && py >= y - size && py <= y + size * 0.25 + tol
    }
    default:
      return false
  }
}

/** 最上层命中的图元下标；没有返回 -1。 */
export function topmostHit(elements: SymbolElement[], px: number, py: number): number {
  for (let i = elements.length - 1; i >= 0; i--) {
    if (hitTestElement(elements[i], px, py)) return i
  }
  return -1
}

/** 返回把图元平移 (dx, dy) 后的副本（限幅在 0–24 内）。 */
export function moveElement(el: SymbolElement, dx: number, dy: number): SymbolElement {
  if (el.kind === 'polyline') {
    return {
      ...el,
      points: (el.points ?? []).map((p) => [clamp24(p[0] + dx), clamp24(p[1] + dy)] as [number, number])
    }
  }
  const next: SymbolElement = {
    ...el,
    x: clamp24((el.x ?? 0) + dx),
    y: clamp24((el.y ?? 0) + dy)
  }
  if (el.kind === 'line' || el.kind === 'arc') {
    next.x2 = clamp24((el.x2 ?? 0) + dx)
    next.y2 = clamp24((el.y2 ?? 0) + dy)
  }
  return next
}

/** 图元的一句话描述（属性面板 / 撤销提示用）。 */
export function describeElement(el: SymbolElement): string {
  switch (el.kind) {
    case 'line':
      return `直线 (${el.x ?? 0}, ${el.y ?? 0}) → (${el.x2 ?? 0}, ${el.y2 ?? 0})`
    case 'rect':
      return `矩形 ${el.w ?? 0}×${el.h ?? 0} @ (${el.x ?? 0}, ${el.y ?? 0})`
    case 'circle':
      return `圆 r=${el.r ?? 0} @ (${el.x ?? 0}, ${el.y ?? 0})`
    case 'polyline':
      return `折线 ${el.points?.length ?? 0} 点`
    case 'arc':
      return `圆弧 (${el.x ?? 0}, ${el.y ?? 0}) → (${el.x2 ?? 0}, ${el.y2 ?? 0})`
    case 'text':
      return `文字「${el.text ?? ''}」`
    default:
      return '图元'
  }
}