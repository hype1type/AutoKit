import { describe, expect, it } from 'vitest'
import { clampWheelBurst, normalizeWheelDelta, wheelZoomFactor } from '../src/ui/wheelZoom'

describe('wheelZoom', () => {
  it('按滚轮方向缩放：向上放大、向下缩小', () => {
    expect(wheelZoomFactor(-100)).toBeGreaterThan(1)
    expect(wheelZoomFactor(100)).toBeLessThan(1)
    expect(wheelZoomFactor(0)).toBe(1)
    expect(wheelZoomFactor(100) * wheelZoomFactor(-100)).toBeCloseTo(1, 10)
  })

  it('把行 / 页模式增量统一换算成像素', () => {
    expect(normalizeWheelDelta(3, 0)).toBe(3)
    expect(normalizeWheelDelta(3, 1)).toBe(48)
    expect(normalizeWheelDelta(1, 2)).toBe(100)
    expect(normalizeWheelDelta(1000, 0)).toBe(240)
    expect(normalizeWheelDelta(-1000, 0)).toBe(-240)
    expect(normalizeWheelDelta(Number.NaN)).toBe(0)
  })

  it('触控板细碎增量只产生细小缩放，不再每个事件固定跳 10%', () => {
    const tiny = wheelZoomFactor(-1)
    expect(tiny).toBeGreaterThan(1)
    expect(tiny).toBeLessThan(1.005)
    expect(wheelZoomFactor(1)).toBeLessThan(1)
    // 等价总增量的多帧细碎缩放，与一次较大增量接近（平滑连续）
    expect(wheelZoomFactor(-2, 0, 0.01)).toBeCloseTo(wheelZoomFactor(-1, 0, 0.01) ** 2, 10)
  })

  it('单帧累计倍率夹在 2/3 ~ 1.5 之间，异常设备不会缩飞', () => {
    expect(clampWheelBurst(10)).toBe(1.5)
    expect(clampWheelBurst(0.01)).toBeCloseTo(1 / 1.5, 10)
    expect(clampWheelBurst(1.2)).toBe(1.2)
    expect(clampWheelBurst(Number.NaN)).toBe(1)
  })
})
