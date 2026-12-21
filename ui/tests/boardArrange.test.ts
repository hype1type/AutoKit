import { describe, expect, it } from 'vitest'

import {
  alignRects,
  boundingBox,
  computeGuideSnap,
  distributeRects,
  gridSnapDelta,
  nodesInMarquee,
  rulerStep,
  rulerTicks,
  type BoardRect
} from '../src/ui/boardArrange'

const a: BoardRect = { key: 'a', x: 10, y: 20, width: 40, height: 20 }
const b: BoardRect = { key: 'b', x: 100, y: 80, width: 60, height: 30 }
const c: BoardRect = { key: 'c', x: 220, y: 160, width: 20, height: 10 }

describe('boardArrange 框选 / 对齐 / 等距', () => {
  it('与选框相交的元件都选中，没碰到的不选', () => {
    const hits = nodesInMarquee([a, b, c], { x1: 45, y1: 35, x2: 130, y2: 100 })
    expect(hits).toEqual(['a', 'b'])
    expect(nodesInMarquee([a, b], { x1: 500, y1: 500, x2: 600, y2: 600 })).toEqual([])
  })

  it('左 / 右 / 水平居中按选区包围盒对齐', () => {
    expect(alignRects([a, b], 'left')).toEqual({ b: { x: 10, y: 80 } })
    expect(alignRects([a, b], 'right')).toEqual({ a: { x: 120, y: 20 } })
    // 包围盒 x: 10..160，中线 85；a 中心 30 → 65，b 中心 130 → 55
    expect(alignRects([a, b], 'hcenter')).toEqual({
      a: { x: 65, y: 20 },
      b: { x: 55, y: 80 }
    })
    expect(alignRects([a, b], 'top')).toEqual({ b: { x: 100, y: 20 } })
    expect(alignRects([a, b], 'bottom')).toEqual({ a: { x: 10, y: 90 } })
    expect(alignRects([a], 'left')).toEqual({})
  })

  it('水平等距保留首尾，中间间隙相等', () => {
    const out = distributeRects([a, b, c], 'h')
    // 首 a x=10..50，尾 c 220..240；总跨 230，宽合计 120，两段间隙各 55 → b.x = 105
    expect(out.b.x).toBeCloseTo(105, 5)
    expect(out.a).toBeUndefined()
    expect(out.c).toBeUndefined()
  })

  it('垂直等距同理，数量不足 3 不动作', () => {
    const out = distributeRects([a, b, c], 'v')
    // 高合计 60，总跨 150，两段间隙 45 → b.y = 20+20+45 = 85
    expect(out.b.y).toBeCloseTo(85, 5)
    expect(distributeRects([a, b], 'v')).toEqual({})
  })
})

describe('boardArrange 拖动吸附', () => {
  it('接近其它元件边 / 中线时给出修正量并返回参考线', () => {
    const moving: BoardRect = { key: 'm', x: 103, y: 200, width: 40, height: 20 }
    const stationary: BoardRect = { key: 's', x: 100, y: 40, width: 60, height: 30 }
    const snap = computeGuideSnap([moving], [stationary], 6)
    // x: m 左边 103 对 s 左边 100 → dx=-3；y 距离太远不吸附
    expect(snap.dx).toBeCloseTo(-3, 5)
    expect(snap.guides.x).toContain(100)
    expect(snap.dy).toBe(0)
  })

  it('超出阈值不吸附，返回空参考线', () => {
    const moving: BoardRect = { key: 'm', x: 500, y: 500, width: 40, height: 20 }
    const stationary: BoardRect = { key: 's', x: 10, y: 10, width: 40, height: 20 }
    const snap = computeGuideSnap([moving], [stationary], 6)
    expect(snap.dx).toBe(0)
    expect(snap.dy).toBe(0)
    expect(snap.guides).toEqual({ x: [], y: [] })
  })

  it('网格吸附整体平移，已有参考线的轴跳过', () => {
    const rects = [
      { key: 'a', x: 12, y: 13, width: 20, height: 20 },
      { key: 'b', x: 41, y: 17, width: 20, height: 20 }
    ]
    expect(gridSnapDelta(rects, 5)).toEqual({ dx: -2, dy: 2 })
    expect(gridSnapDelta(rects, 5, true, false)).toEqual({ dx: 0, dy: 2 })
    expect(gridSnapDelta(rects, 5, true, true)).toEqual({ dx: 0, dy: 0 })
    expect(boundingBox(rects)).toEqual({ x1: 12, y1: 13, x2: 61, y2: 37 })
  })
})

describe('boardArrange 标尺刻度', () => {
  it('按缩放选择屏幕间距足够的主刻度', () => {
    expect(rulerStep(1)).toBe(100)
    expect(rulerStep(0.5)).toBe(200)
    expect(rulerStep(2)).toBe(50)
  })

  it('只返回可见范围内的刻度，位置按 pan / zoom 换算', () => {
    const ticks = rulerTicks(20, 200, 1, 50)
    expect(ticks.map((tick) => tick.value)).toEqual([0, 50, 100, 150])
    expect(ticks[0].pos).toBe(20)
    expect(ticks[1].pos).toBe(70)
    expect(rulerTicks(0, 0, 1, 50)).toEqual([])
  })
})