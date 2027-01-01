/**
 * 走向小地图换算的钉子：
 * - 横向和纵向都要真实缩绘，不能再压回一维；
 * - 视口框和主画布平移 / 缩放对得上；
 * - 拖视口时保留抓取偏移，并夹在内容范围内，不能拖出空白。
 */
import { describe, expect, it } from 'vitest'

import {
  clampViewportTopLeft,
  contentFitsViewport,
  miniToWorld,
  miniTransform,
  viewIntersectsContent,
  viewportMiniRect,
  visibleWorldRect,
  worldToMini
} from '../src/ui/treeMinimap'

describe('小地图等比换算', () => {
  it('内容完整落进小地图，且等比缩放、居中', () => {
    const t = miniTransform(800, 300, 188, 104, 8)
    const topLeft = worldToMini(0, 0, t)
    const bottomRight = worldToMini(800, 300, t)

    expect(t.scale).toBeCloseTo((188 - 16) / 800)
    expect(topLeft.x).toBeGreaterThanOrEqual(8)
    expect(topLeft.y).toBeGreaterThanOrEqual(8)
    expect(bottomRight.x).toBeLessThanOrEqual(180)
    expect(bottomRight.y).toBeLessThanOrEqual(96)
    expect(bottomRight.x - topLeft.x).toBeCloseTo(800 * t.scale)
    expect(bottomRight.y - topLeft.y).toBeCloseTo(300 * t.scale)
    expect((bottomRight.y - topLeft.y) / (bottomRight.x - topLeft.x)).toBeCloseTo(300 / 800)
    expect((topLeft.x + bottomRight.x) / 2).toBeCloseTo(188 / 2)
    expect((topLeft.y + bottomRight.y) / 2).toBeCloseTo(104 / 2)
  })

  it('世界坐标往返小地图坐标不变（含上下分支的 y）', () => {
    const t = miniTransform(1200, 420, 188, 104)
    for (const [x, y] of [
      [0, 0],
      [140, 260],
      [960, 30],
      [1200, 420]
    ]) {
      const p = worldToMini(x, y, t)
      const back = miniToWorld(p.x, p.y, t)
      expect(back.x).toBeCloseTo(x)
      expect(back.y).toBeCloseTo(y)
    }
  })

  it('短而高的分支布局也能看到纵向差异', () => {
    const t = miniTransform(300, 600, 188, 104)
    const a = worldToMini(100, 50, t)
    const b = worldToMini(100, 520, t)
    expect(b.y - a.y).toBeGreaterThan(50)
  })
})

describe('小地图视口框', () => {
  it('主画布平移 / 缩放得到的内容视口是正确的世界坐标', () => {
    const view = visibleWorldRect(-200, -100, 2, 600, 400)
    expect(view).toEqual({ x: 100, y: 50, width: 300, height: 200 })
  })

  it('视口框按内容求交后映射，不会超出小地图内容区', () => {
    const t = miniTransform(1000, 400, 188, 104)
    const view = { x: -200, y: 100, width: 600, height: 500 }
    const rect = viewportMiniRect(view, 1000, 400, t)
    const origin = worldToMini(0, 100, t)
    const rightEdge = worldToMini(400, 400, t)

    expect(rect.x).toBeCloseTo(origin.x)
    expect(rect.y).toBeCloseTo(origin.y)
    expect(rect.x + rect.width).toBeCloseTo(rightEdge.x)
    expect(rect.y + rect.height).toBeCloseTo(rightEdge.y)
  })

  it('视口完全离开内容时，视口框面积为 0', () => {
    const t = miniTransform(1000, 400, 188, 104)
    const rect = viewportMiniRect({ x: 1500, y: 0, width: 300, height: 200 }, 1000, 400, t)
    expect(rect.width).toBe(0)
    expect(rect.height).toBe(0)
  })

  it('整棵树在视口内才判定为可自动收起', () => {
    expect(contentFitsViewport({ x: -10, y: -5, width: 1100, height: 500 }, 1000, 400)).toBe(true)
    expect(contentFitsViewport({ x: 100, y: -5, width: 1100, height: 500 }, 1000, 400)).toBe(false)
    expect(contentFitsViewport({ x: 0, y: 0, width: 800, height: 200 }, 1000, 400)).toBe(false)
  })

  it('切布局后能识别旧视口是否还压在内容上', () => {
    expect(viewIntersectsContent({ x: 0, y: 0, width: 300, height: 200 }, 1000, 400)).toBe(true)
    expect(viewIntersectsContent({ x: 2000, y: 0, width: 300, height: 200 }, 1000, 400)).toBe(false)
    expect(viewIntersectsContent({ x: 0, y: 800, width: 300, height: 200 }, 1000, 400)).toBe(false)
  })
})

describe('小地图拖视口', () => {
  it('内容比视口大时，夹在 [0, 内容 - 视口] 之间', () => {
    expect(clampViewportTopLeft(400, 150, 300, 200, 1000, 400)).toEqual({ x: 400, y: 150 })
    expect(clampViewportTopLeft(-80, 999, 300, 200, 1000, 400)).toEqual({ x: 0, y: 200 })
  })

  it('视口比内容还大时，居中而不是贴着左上角', () => {
    expect(clampViewportTopLeft(120, 80, 500, 300, 400, 200)).toEqual({ x: -50, y: -50 })
  })
})
