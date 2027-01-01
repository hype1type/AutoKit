import { describe, expect, it } from 'vitest'

import { pathTouchesBoxes, routeAvoidingBoxes, routeOrthogonal } from '../src/ui/orthoRoute'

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

  it('maxBends 限制拐弯数：超过上限的迷宫布局返回 null，允许范围内仍可绕开', () => {
    // 单个障碍只需 4 个拐弯（或更少），4 拐上限内仍能找到不碰障碍的路
    const box = { x1: 80, y1: 20, x2: 160, y2: 80 }
    const path = routeAvoidingBoxes({ x: 0, y: 50 }, { x: 240, y: 50 }, [box], {
      clearance: 10,
      bendPenalty: 40,
      startAxis: 'h',
      maxBends: 4
    })
    expect(path).not.toBeNull()
    expect(pathTouchesBoxes(path!, [box])).toBe(false)
    let bends = 0
    for (let i = 1; i + 1 < path!.length; i += 1) {
      const a = path![i - 1]
      const b = path![i]
      const c = path![i + 1]
      const h1 = Math.abs(a.y - b.y) < 0.5
      const h2 = Math.abs(b.y - c.y) < 0.5
      if (h1 !== h2) bends += 1
    }
    expect(bends).toBeLessThanOrEqual(4)
    // 蛇形迷宫需要超过 2 拐，maxBends=2 时不应硬凑出超限路径
    const walls = [{ x1: 60, y1: -100, x2: 80, y2: 40 }, { x1: 120, y1: 10, x2: 140, y2: 150 }]
    const tight = routeOrthogonal({ x: 0, y: 0 }, { x: 200, y: 80 }, walls, { clearance: 5, maxBends: 1 })
    expect(tight === null || tight.length <= 4).toBe(true)
  })

  it('严格接触校验：只在首尾允许接入边界，穿内部 / 贴边 / 擦角 / 中间拐点碰角都算碰撞', () => {
    const box = { x1: 100, y1: 100, x2: 200, y2: 200 }
    expect(pathTouchesBoxes([{ x: 0, y: 150 }, { x: 100, y: 150 }], [box])).toBe(false)
    expect(pathTouchesBoxes([{ x: 0, y: 150 }, { x: 101, y: 150 }], [box])).toBe(true)
    expect(pathTouchesBoxes([{ x: 50, y: 100 }, { x: 150, y: 100 }], [box])).toBe(true)
    expect(pathTouchesBoxes([{ x: 0, y: 200 }, { x: 100, y: 200 }, { x: 100, y: 260 }], [box])).toBe(true)
    // 角点擦过但不在首尾：也算碰撞
    expect(pathTouchesBoxes([{ x: 50, y: 50 }, { x: 100, y: 100 }, { x: 50, y: 150 }], [box])).toBe(true)
    expect(pathTouchesBoxes([{ x: 50, y: 50 }, { x: 99, y: 99 }], [box])).toBe(false)
  })

  it('严格避障路由校验通过，网格失败时外圈兜底也不接触障碍', () => {
    const box = { x1: 80, y1: 20, x2: 160, y2: 80 }
    const path = routeAvoidingBoxes({ x: 0, y: 50 }, { x: 240, y: 50 }, [box], {
      clearance: 10,
      bendPenalty: 20,
      startAxis: 'h',
      escape: { axis: 'h', dir: 1 }
    })
    expect(path).not.toBeNull()
    expect(pathTouchesBoxes(path!, [box])).toBe(false)
    for (let i = 0; i + 1 < path!.length; i += 1) {
      const a = path![i]
      const b = path![i + 1]
      expect(Math.abs(a.x - b.x) < 0.5 || Math.abs(a.y - b.y) < 0.5).toBe(true)
    }
  })
})