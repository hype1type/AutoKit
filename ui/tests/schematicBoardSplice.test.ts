import { describe, expect, it } from 'vitest'

import { countSplicePorts, spliceBusChannelXs, spliceBusGeometry, spliceBusHeight } from '../src/ui/schematicBoardSplice'

describe('并接点总线柱几何', () => {
  it('节点高度随最多一侧端口数展开，至少保留原高度', () => {
    expect(spliceBusHeight(0, 0)).toBeGreaterThanOrEqual(44)
    expect(spliceBusHeight(2, 5)).toBeGreaterThan(spliceBusHeight(1, 1))
    expect(spliceBusHeight(5, 2)).toBe(spliceBusHeight(2, 5))
    expect(spliceBusHeight(1, 8)).toBeGreaterThan(spliceBusHeight(1, 5))
  })

  it('端口按 y 升序排开、落在柱体内部且左右共用同一柱体边界', () => {
    const height = spliceBusHeight(2, 5)
    const geo = spliceBusGeometry(110, height, 2, 5)
    expect(geo.barRight - geo.barX).toBe(28)
    expect(geo.inPortsY).toHaveLength(2)
    expect(geo.outPortsY).toHaveLength(5)
    for (const y of [...geo.inPortsY, ...geo.outPortsY]) {
      expect(y).toBeGreaterThanOrEqual(geo.bodyTop)
      expect(y).toBeLessThanOrEqual(geo.bodyBottom)
    }
    expect([...geo.outPortsY].sort((a, b) => a - b)).toEqual(geo.outPortsY)
    expect(geo.outPortsY[2]).toBeCloseTo(geo.centerY)
  })

  it('多根出线通道从右到左反排，且不越过最近目标', () => {
    const xs = spliceBusChannelXs(100, 300, 5, 34)
    expect(xs).toHaveLength(5)
    expect([...xs].sort((a, b) => b - a)).toEqual(xs)
    expect(xs[0]).toBe(134 + 4 * 18)
    expect(xs[4]).toBe(134)
    expect(Math.max(...xs)).toBeLessThan(300 - 26)
    expect(xs.every((x, i) => i === 0 || Math.abs(xs[i - 1] - x) <= 18 + 1e-6)).toBe(true)
  })

  it('按导线方向统计入 / 出端口数', () => {
    const counts = countSplicePorts(['j1'], [
      { from: { nodeKey: 'conn:a' }, to: { nodeKey: 'node:j1' } },
      { from: { nodeKey: 'node:j1' }, to: { nodeKey: 'conn:b' } },
      { from: { nodeKey: 'node:j1' }, to: { nodeKey: 'conn:c' } }
    ])
    expect(counts.get('j1')).toEqual({ inCount: 1, outCount: 2 })
  })
})