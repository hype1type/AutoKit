import { describe, expect, it } from 'vitest'

import { routeOrthogonal } from '../src/ui/orthoRoute'

function segmentCrossesBoxInterior(
  a: { x: number; y: number },
  b: { x: number; y: number },
  box: { x1: number; y1: number; x2: number; y2: number }
): boolean {
  const eps = 0.2
  if (Math.abs(a.y - b.y) < eps) {
    const y = a.y
    const lo = Math.min(a.x, b.x)
    const hi = Math.max(a.x, b.x)
    return y > box.y1 + eps && y < box.y2 - eps && hi > box.x1 + eps && lo < box.x2 - eps
  }
  const x = a.x
  const lo = Math.min(a.y, b.y)
  const hi = Math.max(a.y, b.y)
  return x > box.x1 + eps && x < box.x2 - eps && hi > box.y1 + eps && lo < box.y2 - eps
}

describe('正交可见性网格 A*', () => {
  it('直线未被挡住时返回首尾两点', () => {
    const path = routeOrthogonal({ x: 0, y: 50 }, { x: 200, y: 50 }, [])
    expect(path).toEqual([
      { x: 0, y: 50 },
      { x: 200, y: 50 }
    ])
  })

  it('被单个矩形挡住时绕开，不穿过障碍内部', () => {
    const box = { x1: 80, y1: 20, x2: 160, y2: 80 }
    const path = routeOrthogonal({ x: 0, y: 50 }, { x: 240, y: 50 }, [box], { clearance: 8 })
    expect(path).not.toBeNull()
    expect(path![0]).toEqual({ x: 0, y: 50 })
    expect(path![path!.length - 1]).toEqual({ x: 240, y: 50 })
    expect(path!.length).toBeGreaterThanOrEqual(4)
    for (let i = 0; i + 1 < path!.length; i++) {
      const a = path![i]
      const b = path![i + 1]
      const axisAligned = Math.abs(a.x - b.x) < 0.5 || Math.abs(a.y - b.y) < 0.5
      expect(axisAligned).toBe(true)
      expect(segmentCrossesBoxInterior(a, b, box)).toBe(false)
    }
  })

  it('两个障碍之间有空隙时从空隙穿过，而不是绕远路', () => {
    const top = { x1: 80, y1: 20, x2: 180, y2: 80 }
    const bottom = { x1: 80, y1: 120, x2: 180, y2: 180 }
    const path = routeOrthogonal({ x: 0, y: 100 }, { x: 260, y: 100 }, [top, bottom], {
      clearance: 8,
      bendPenalty: 20
    })
    expect(path).not.toBeNull()
    for (let i = 0; i + 1 < path!.length; i++) {
      expect(segmentCrossesBoxInterior(path![i], path![i + 1], top)).toBe(false)
      expect(segmentCrossesBoxInterior(path![i], path![i + 1], bottom)).toBe(false)
    }
    // 走中间走廊时纵向位移不应超过单个障碍高度，说明没有从最上面或最下面绕。
    const ys = path!.map((p) => p.y)
    expect(Math.max(...ys) - Math.min(...ys)).toBeLessThanOrEqual(40)
  })
})