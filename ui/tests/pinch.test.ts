/**
 * 双指捏合的纯换算（ui/pinch.ts）。
 */
import { describe, expect, it } from 'vitest'

import { pinchMetrics, pinchZoomValue } from '../src/ui/pinch'

describe('pinchMetrics', () => {
  it('取两指中点与间距', () => {
    const m = pinchMetrics(100, 200, 140, 230)
    expect(m.midX).toBe(120)
    expect(m.midY).toBe(215)
    expect(m.dist).toBe(50)
  })
})

describe('pinchZoomValue', () => {
  it('按间距比例缩放并保留四位小数', () => {
    expect(pinchZoomValue(1, 100, 150, 0.2, 2.6)).toBe(1.5)
    expect(pinchZoomValue(1, 200, 100, 0.2, 2.6)).toBe(0.5)
    expect(pinchZoomValue(1, 100, 133, 0.2, 2.6)).toBe(1.33)
  })

  it('小倍率下的小幅捏合不会被取整抹平', () => {
    // 20% 时手指只张开 0.5%：两位小数会原地不动（0.201 → 0.2），四位应能反映出来
    expect(pinchZoomValue(0.2, 1000, 1005, 0.2, 2.6)).toBe(0.201)
    expect(pinchZoomValue(1, 100, 100.4, 0.2, 2.6)).toBe(1.004)
  })

  it('夹在上下限内', () => {
    expect(pinchZoomValue(1, 100, 1000, 0.2, 2.6)).toBe(2.6)
    expect(pinchZoomValue(1, 100, 1, 0.2, 2.6)).toBe(0.2)
  })

  it('起始间距为 0 或非法时保持原缩放', () => {
    expect(pinchZoomValue(1.25, 0, 100, 0.2, 2.6)).toBe(1.25)
    expect(pinchZoomValue(1.25, 100, 0, 0.2, 2.6)).toBe(1.25)
    expect(pinchZoomValue(Number.NaN, 100, 120, 0.2, 2.6)).toBe(Number.NaN)
  })
})