import { describe, expect, it } from 'vitest'
import { assignBranchSides } from '../src/ui/harnessBoard/branchSides'

describe('分支点四向接入分配', () => {
  it('四条边分到上下左右，对向两侧可共线', () => {
    const assigned = assignBranchSides({ x: 100, y: 100 }, [
      { edgeId: 'up', x: 100, y: 20 },
      { edgeId: 'down', x: 100, y: 180 },
      { edgeId: 'left', x: 20, y: 100 },
      { edgeId: 'right', x: 180, y: 100 }
    ])
    expect(Object.fromEntries(assigned)).toEqual({
      up: 'up',
      down: 'down',
      left: 'left',
      right: 'right'
    })
  })

  it('三条边按主要方向分配，不把相邻方向积压到同一侧', () => {
    const assigned = assignBranchSides({ x: 400, y: 300 }, [
      { edgeId: 'top', x: 400, y: 80 },
      { edgeId: 'right', x: 700, y: 300 },
      { edgeId: 'bottom', x: 400, y: 560 }
    ])
    expect(Object.fromEntries(assigned)).toEqual({ top: 'up', right: 'right', bottom: 'down' })
  })

  it('已有束边占用的侧不再分给出线口连线', () => {
    const assigned = assignBranchSides(
      { x: 100, y: 100 },
      [
        { edgeId: 'link-left', x: 10, y: 100 },
        { edgeId: 'link-down', x: 100, y: 190 }
      ],
      ['up', 'right']
    )
    expect(Object.fromEntries(assigned)).toEqual({ 'link-left': 'left', 'link-down': 'down' })
  })

  it('超过四个方向时结果仍然确定，不丢边', () => {
    const incidents = Array.from({ length: 6 }, (_, i) => ({
      edgeId: `e${i}`,
      x: 100 + Math.cos((i * Math.PI) / 3) * 50,
      y: 100 + Math.sin((i * Math.PI) / 3) * 50
    }))
    const first = assignBranchSides({ x: 100, y: 100 }, incidents)
    const second = assignBranchSides({ x: 100, y: 100 }, [...incidents].reverse())
    expect(first.size).toBe(6)
    for (const incident of incidents) expect(second.get(incident.edgeId)).toBe(first.get(incident.edgeId))
  })
})
