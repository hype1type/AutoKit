import { describe, expect, it } from 'vitest'

import {
  expandedInputOf,
  layoutExpanded,
  pointAlong,
  protectionColor,
  slicePath,
  type ExpandedInput
} from '../src/ui/harnessBoard/expandedBoard'

const node = (id: string, name = id) => ({ id, kind: '分支点', connector: '', name, remark: '', coord: '' })

function sample(): ExpandedInput {
  return {
    nodes: [node('n-1', '起点'), node('n-2', '中段'), node('n-3', '末端')],
    segments: [
      { id: 's-1', from: 'n-1', to: 'n-2', lengthMm: 300, lengthSrc: '实测', wrap: '', dir: 'right' },
      { id: 's-2', from: 'n-2', to: 'n-3', lengthMm: 600, lengthSrc: '实测', wrap: '', dir: 'right' }
    ],
    fixedPoints: [
      { id: 'fp-1', segmentId: 's-2', positionMm: 300, kind: '卡扣', code: 'CL-01', name: '', orientation: '', remark: '' }
    ],
    protections: [
      { id: 'pr-1', segmentId: 's-2', startMm: 0, endMm: 300, material: '波纹管', spec: 'AD13', color: '黑', overlapPct: 50, remark: '' }
    ]
  }
}

describe('expandedBoard 展开图布局', () => {
  it('长度比例模式：水平跨度与段长成正比', () => {
    const layout = layoutExpanded(sample(), 'proportional')
    const s1 = layout.segments.find((s) => s.id === 's-1')!
    const s2 = layout.segments.find((s) => s.id === 's-2')!
    expect(s1.proportional).toBe(true)
    expect(s2.proportional).toBe(true)
    const span1 = Math.abs(s1.path[1].x - s1.path[0].x)
    const span2 = Math.abs(s2.path[1].x - s2.path[0].x)
    expect(span2 / span1).toBeCloseTo(2, 2)
    // 比例只受统一缩放影响：最长路径占目标跨度
    expect(layout.proportional).toBe(true)
  })

  it('等长示意模式：每段水平跨度相等且标记不按比例', () => {
    const layout = layoutExpanded(sample(), 'equal')
    const span1 = Math.abs(layout.segments[0].path[1].x - layout.segments[0].path[0].x)
    const span2 = Math.abs(layout.segments[1].path[1].x - layout.segments[1].path[0].x)
    expect(span1).toBeCloseTo(span2, 3)
    expect(layout.proportional).toBe(false)
  })

  it('固定点按段里程落在路径上，包覆按起止切出子路径', () => {
    const layout = layoutExpanded(sample(), 'proportional')
    const fp = layout.fixed[0]
    const pr = layout.protections[0]
    expect(fp.guessed).toBe(false)
    expect(fp.label).toBe('CL-01')
    const seg = layout.segments.find((s) => s.id === 's-2')!
    const mid = pointAlong(seg.path, 0.5)
    expect(fp.x).toBeCloseTo(mid.x, 1)
    expect(fp.y).toBeCloseTo(mid.y, 1)
    expect(pr.guessed).toBe(false)
    expect(pr.path.length).toBeGreaterThanOrEqual(2)
    expect(pr.material).toBe('波纹管')
  })

  it('未填长度的段明确提示并按中位数占位，不伪装成实测比例', () => {
    const input = sample()
    input.segments[1].lengthMm = null
    const layout = layoutExpanded(input, 'proportional')
    expect(layout.proportional).toBe(false)
    expect(layout.notes.some((n) => n.level === 'warn' && n.text.includes('未填长度'))).toBe(true)
  })

  it('工艺约束：固定点间距超过 600mm、包覆超段长均给出提醒', () => {
    const input = sample()
    input.fixedPoints!.push(
      { id: 'fp-2', segmentId: 's-2', positionMm: 1000, kind: '卡扣', code: 'CL-02', name: '', orientation: '', remark: '' }
    )
    input.protections![0].endMm = 900
    const layout = layoutExpanded(input, 'proportional')
    expect(layout.notes.some((n) => n.text.includes('相邻固定点间距'))).toBe(true)
    expect(layout.notes.some((n) => n.text.includes('超出分支段'))).toBe(true)
  })

  it('slicePath 取子路径、pointAlong 端点正确', () => {
    const path = [
      { x: 0, y: 0 },
      { x: 100, y: 0 },
      { x: 100, y: 100 }
    ]
    expect(pointAlong(path, 0)).toEqual({ x: 0, y: 0 })
    expect(pointAlong(path, 1)).toEqual({ x: 100, y: 100 })
    const mid = pointAlong(path, 0.5)
    expect(mid.x).toBe(100)
    expect(mid.y).toBe(0)
    const sub = slicePath(path, 0.25, 0.75)
    expect(sub[0]).toEqual({ x: 50, y: 0 })
    expect(sub[sub.length - 1]).toEqual({ x: 100, y: 50 })
  })

  it('expandedInputOf 缺省 extras 时返回空数组；保护色按材料区分', () => {
    const input = expandedInputOf({ nodes: [], segments: [], problems: [] })
    expect(input.fixedPoints).toEqual([])
    expect(input.protections).toEqual([])
    expect(protectionColor('波纹管')).not.toBe(protectionColor('胶带'))
  })
})