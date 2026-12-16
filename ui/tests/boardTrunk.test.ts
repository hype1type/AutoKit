/**
 * 主干上的「过孔 / 固定点」：它们是路上的标记，不是分支。
 *
 * 以前 `readPlacements` 的主干只沿「子节点是分支点」的段走，遇到过孔就 break ——
 * 过孔后面那一整段接插件**静默消失**（数据在、图上看不到）。结构图那边把过孔
 * 画在主干上，图纸却断在过孔前，两张图的相对位置自然对不上。这里钉三件事：
 *
 * 1. 过孔后面的件照样画出来；
 * 2. 过孔**不**产生断面环（`branches` 里只有分支点）；
 * 3. 主干一直画到最后一个过路节点之后。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import { buildBoard, type BoardSource } from '../src/ui/harnessBoard/boardModel'

function conn(id: string, code: string): ConnectorRow {
  return {
    id,
    code,
    name: '',
    deviceId: '',
    role: '',
    model: '',
    cavities: 2,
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

/** CN1 —400→ 过孔 —400→ 分支点 A —300→ CN2 */
function source(): BoardSource {
  return {
    connectors: [conn('c1', 'CN1'), conn('c2', 'CN2')],
    pins: [],
    wires: [],
    tree: {
      nodes: [
        node('n1', '接插件', 'c1', 'HX.CN1'),
        node('nv', '过孔', '', '过孔 1'),
        node('na', '分支点', '', '分支点 A'),
        node('n2', '接插件', 'c2', 'HX.CN2')
      ],
      segments: [
        segment('n1', 'nv', 400),
        segment('nv', 'na', 400),
        segment('na', 'n2', 300)
      ],
      problems: []
    }
  }
}

describe('主干上的过孔', () => {
  it('过孔后面的接插件照样画出来（以前整段消失）', () => {
    const board = buildBoard(source(), { kind: 'all' })
    expect(board.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN2'])
  })

  it('过孔不产生断面环：只有分支点才有环', () => {
    const board = buildBoard(source(), { kind: 'all' })
    expect(board.branches.map((item) => item.id)).toEqual(['na'])
  })

  it('主干穿过过孔继续往右，不被截断', () => {
    const board = buildBoard(source(), { kind: 'all' })
    // 400 + 400 + 300 = 1100mm × 0.6 = 660px
    expect(board.trunk.x2 - board.trunk.x1).toBeGreaterThan(400)
    // 三段的段长标签都在图上
    expect(board.segments.map((item) => item.text)).toEqual(['400', '400', '300'])
  })
})