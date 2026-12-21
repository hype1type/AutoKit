import { describe, expect, it } from 'vitest'

import type { BoardNode } from '../src/ui/schematicBoard'
import {
  countSplicePorts,
  planSplicePorts,
  spliceBusChannelXs,
  spliceBusGeometry,
  spliceBusHeight,
  spliceNodeGeometry
} from '../src/ui/schematicBoardSplice'

function stubNode(key: string, kind: BoardNode['kind'], width = 110, height = 44): BoardNode {
  return {
    key,
    kind,
    id: key,
    code: key,
    name: key,
    sub: '',
    width,
    height,
    rows: [{ pin: '1', signal: 'S1', desc: '', kind: '', fuse: '', ground: '' }],
    rating: '',
    detail: '',
    order: 0
  }
}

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

  it('上下邻居为主时并接点翻成横向母线排，端口落在上下两侧', () => {
    const splice = stubNode('node:j1', 'splice', 110, 44)
    const topA = stubNode('conn:t0', 'connector', 110, 94)
    const topB = stubNode('conn:t1', 'connector', 110, 94)
    const bottom = stubNode('conn:b0', 'connector', 110, 94)
    const byKey = new Map<string, BoardNode>([
      [splice.key, splice],
      [topA.key, topA],
      [topB.key, topB],
      [bottom.key, bottom]
    ])
    const positions = {
      [splice.key]: { x: 300, y: 200 },
      [topA.key]: { x: 300, y: 10 },
      [topB.key]: { x: 300, y: 90 },
      [bottom.key]: { x: 300, y: 420 }
    }
    const links = [
      { key: 'w:t0', from: { nodeKey: topA.key }, to: { nodeKey: splice.key } },
      { key: 'w:t1', from: { nodeKey: topB.key }, to: { nodeKey: splice.key } },
      { key: 'w:b0', from: { nodeKey: splice.key }, to: { nodeKey: bottom.key } }
    ]
    const plan = planSplicePorts(links, byKey, positions)
    expect(plan.nodes.get(splice.key)).toEqual({
      orientation: 'horizontal',
      sideCounts: { left: 0, right: 0, top: 2, bottom: 1 }
    })
    const geo = spliceNodeGeometry(110, 44, plan.nodes.get(splice.key)!)
    expect(geo.orientation).toBe('horizontal')
    expect(geo.barRight - geo.barX).toBeGreaterThan(28)
    expect(geo.sides.top).toHaveLength(2)
    expect(geo.sides.bottom).toHaveLength(1)
    expect(geo.sides.top.every((point) => Math.abs(point.y - geo.bodyTop) < 1e-6)).toBe(true)
    expect(geo.sides.bottom[0].y).toBeCloseTo(geo.bodyBottom)
    expect(geo.sides.top[0].x).toBeLessThan(geo.sides.top[1].x)
  })

  it('竖向母线柱：右下方很远的接插件仍算右侧分支，不会被误分到底部', () => {
    const splice = stubNode('node:j1', 'splice', 110, 158)
    const left = stubNode('conn:l', 'connector', 110, 94)
    const rightLow = stubNode('conn:r', 'connector', 110, 94)
    const byKey = new Map<string, BoardNode>([
      [splice.key, splice],
      [left.key, left],
      [rightLow.key, rightLow]
    ])
    const positions = {
      [splice.key]: { x: 300, y: 120 },
      [left.key]: { x: 60, y: 140 },
      [rightLow.key]: { x: 620, y: 620 }
    }
    const plan = planSplicePorts(
      [
        { key: 'w:l', from: { nodeKey: left.key }, to: { nodeKey: splice.key } },
        { key: 'w:r', from: { nodeKey: splice.key }, to: { nodeKey: rightLow.key } }
      ],
      byKey,
      positions
    )
    expect(plan.nodes.get(splice.key)).toEqual({
      orientation: 'vertical',
      sideCounts: { left: 1, right: 1, top: 0, bottom: 0 }
    })
  })
})