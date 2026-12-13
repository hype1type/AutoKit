/**
 * 吊线下面的吊线：分支点再分支，任意深都要画出来。
 *
 * 以前只画到第二层，第三层的接插件在图上**静默消失** —— 数据在、图上看不到，这是最坏的一种
 * 错（人以为那条支路不存在）。这里钉三件事：
 * 1. 三层、四层都还在图上（接插件块真的被摆出来了）；
 * 2. 环的名字逐层串起来（`A1` → `A1.1`），能对着结构里那个分支点的名字看；
 * 3. 环挂在母件外缘，不是挂在主干上：母件本身也是吊线接插件时，一层比一层更远。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import { buildBoard, type BoardSource } from '../src/ui/harnessBoard/boardModel'

function conn(id: string, code: string, cavities: number): ConnectorRow {
  return {
    id,
    code,
    deviceId: '',
    role: '',
    model: '',
    cavities,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function node(id: string, kind: string, connector = '', name = ''): TreeNodeRow {
  return { id, kind, connector, name, coord: '' }
}

function segment(from: string, to: string, lengthMm: number | null): TreeSegmentRow {
  return { id: `s-${from}-${to}`, from, to, lengthMm, lengthSrc: '估算', wrap: '' }
}

/**
 * 主干：CN1 —800→ A —700→ B —900→ CN6（B 是主干最后一个分支点，末端接插件摆右端）
 * 吊线：A —250→ CN2 —60→ A1 —150→ CN3 —50→ A1.1 —140→ CN4
 *                              └—150→ CN5
 * 另一个分支点 B 挂一台 CN7，好让 A 不是最后一支（最后一支会被摆到主干右端）
 */
function source(): BoardSource {
  const connectors = [
    conn('c1', 'CN1', 4),
    conn('c2', 'CN2', 6),
    conn('c3', 'CN3', 4),
    conn('c4', 'CN4', 2),
    conn('c5', 'CN5', 2),
    conn('c6', 'CN6', 4),
    conn('c7', 'CN7', 2)
  ]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('na', '分支点', '', '分支点 A'),
    node('n2', '接插件', 'c2', 'HX.CN2'),
    node('na1', '分支点', '', '分支点 A1'),
    node('n3', '接插件', 'c3', 'HX.CN3'),
    node('na11', '分支点', '', '分支点 A1.1'),
    node('n4', '接插件', 'c4', 'HX.CN4'),
    node('n5', '接插件', 'c5', 'HX.CN5'),
    node('nb', '分支点', '', '分支点 B'),
    node('n7', '接插件', 'c7', 'HX.CN7'),
    node('n6', '接插件', 'c6', 'HX.CN6')
  ]
  const segments = [
    segment('n1', 'na', 800),
    segment('na', 'nb', 700),
    segment('nb', 'n6', 900),
    segment('na', 'n2', 250),
    segment('n2', 'na1', 60),
    segment('na1', 'n3', 150),
    segment('n3', 'na11', 50),
    segment('na11', 'n4', 140),
    segment('na1', 'n5', 150),
    segment('nb', 'n7', 220)
  ]
  return {
    connectors,
    pins: [],
    wires: [],
    tree: { nodes, segments, problems: [] }
  }
}

describe('吊线再分支', () => {
  it('第三层的接插件在图上真的有块', () => {
    const board = buildBoard(source(), { kind: 'all' })
    const codes = board.houses.map((item) => item.code)
    expect(codes).toContain('CN2')
    expect(codes).toContain('CN3')
    expect(codes).toContain('CN4')
  })

  it('每一层的环都在，名字逐层串起来', () => {
    const board = buildBoard(source(), { kind: 'all' })
    const labels = board.sideBranches.map((item) => item.label)
    expect(labels).toContain('A1')
    expect(labels).toContain('A1.1')
  })

  it('环挂在母件外缘，一层比一层远', () => {
    const board = buildBoard(source(), { kind: 'all' })
    const first = board.sideBranches.find((item) => item.label === 'A1')
    const second = board.sideBranches.find((item) => item.label === 'A1.1')
    expect(first).toBeDefined()
    expect(second).toBeDefined()
    // A1 挂在 CN2 上，A1.1 又挂在 CN3 上 —— 母件不是主干上的接插件，环也跟着往外走
    expect(first!.parent).toBe('c2')
    expect(second!.parent).toBe('c3')
    expect(second!.y).not.toBe(first!.y)
  })
})
