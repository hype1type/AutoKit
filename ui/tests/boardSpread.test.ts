/**
 * 二级并排的间距：不能比这一排里最宽的护套还窄。
 *
 * 固定 132 时，4 列护套（`cav > 24`，宽 138）会压住相邻那台 —— 图上看着像一台，实际是三台，
 * 对孔号时就会对错。这里钉两件事：
 * 1. 宽护套并排时，间距按实际宽度让开（≥ 护套宽 + 26）；
 * 2. 普通护套还是老间距 132，不为极端情况把图撑开。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import { buildBoard, type BoardSource } from '../src/ui/harnessBoard/boardModel'

function conn(id: string, code: string, cavities: number): ConnectorRow {
  return {
    id,
    code,
    name: '',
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
 * 主干：CN1 —800→ A —700→ CN5（末端接插件摆主干右端）
 * 吊线：A —250→ CN2 —60→ A1 —150→ CN3、A1 —150→ CN4（CN3/CN4 并排在 A1 脚下）
 */
function source(cav: number): BoardSource {
  const connectors = [
    conn('c1', 'CN1', 4),
    conn('c2', 'CN2', 4),
    conn('c3', 'CN3', cav),
    conn('c4', 'CN4', cav),
    conn('c5', 'CN5', 4)
  ]
  const nodes = [
    node('n1', '接插件', 'c1', 'HX.CN1'),
    node('na', '分支点', '', '分支点 A'),
    node('n2', '接插件', 'c2', 'HX.CN2'),
    node('na1', '分支点', '', '分支点 A1'),
    node('n3', '接插件', 'c3', 'HX.CN3'),
    node('n4', '接插件', 'c4', 'HX.CN4'),
    node('n5', '接插件', 'c5', 'HX.CN5')
  ]
  const segments = [
    segment('n1', 'na', 800),
    segment('na', 'n5', 700),
    segment('na', 'n2', 250),
    segment('n2', 'na1', 60),
    segment('na1', 'n3', 150),
    segment('na1', 'n4', 150)
  ]
  return { connectors, pins: [], wires: [], tree: { nodes, segments, problems: [] } }
}

describe('二级并排间距', () => {
  it('4 列护套并排时让开，不压在一起', () => {
    const board = buildBoard(source(30), { kind: 'all' })
    const ring = board.sideBranches.find((item) => item.label === 'A1')
    expect(ring).toBeDefined()
    expect(ring!.dxs).toHaveLength(2)
    // 4 列：18 + 4×30 = 138，再加 26 的余量
    expect(Math.abs(ring!.dxs[1] - ring!.dxs[0])).toBeGreaterThanOrEqual(164)
  })

  it('普通护套按自身宽度让开，不白撑', () => {
    const board = buildBoard(source(4), { kind: 'all' })
    const ring = board.sideBranches.find((item) => item.label === 'A1')
    expect(ring!.dxs).toHaveLength(2)
    /*
     * 4 孔的护套排成一排 4 个（`cavityGrid` 的比例是 3:1），宽 15×2 + 4×24 = 126，
     * 已经超过 132 的老间距，所以按 126 + 26 = 152 让开。
     */
    expect(Math.abs(ring!.dxs[1] - ring!.dxs[0])).toBe(152)
  })
})
