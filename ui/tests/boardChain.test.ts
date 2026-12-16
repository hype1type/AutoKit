/**
 * 件连件：`接插件 → 分支点 → 接插件 → 接插件` 这种链，为什么以前只画出前面一两台。
 *
 * 根因在 `readPlacements` 的主干预走：它只沿「非接插件」的段走，**一遇到接插件就 break**。
 * 于是那台件后面的所有节点（另一个接插件、再往后的分支点）整棵不画，也不报错 ——
 * 图上只剩最前面一两台，看起来就是「生成不出图纸」。
 *
 * 现在的规则（§28）：
 * - 这台件**自己下面还有节点** → 它必须站在主干上（`on`，方块骑线），主干从它右边继续；
 * - 它是叶子（后面什么都没有）→ 摆到右延线上（`right`），到此为止；
 * - 分支点下面的**叶子**件仍是吊件（上 / 下），这条不许被上面的规则抢走。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import { TRUNK_Y, buildBoard, type BoardHouse, type BoardSource } from '../src/ui/harnessBoard/boardModel'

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
function seg(from: string, to: string, lengthMm: number | null, dir?: string): TreeSegmentRow {
  return { id: `s-${from}-${to}`, from, to, lengthMm, lengthSrc: '估算', wrap: '', dir }
}
function src(nodes: TreeNodeRow[], segments: TreeSegmentRow[], connectors: ConnectorRow[]): BoardSource {
  return { connectors, pins: [], wires: [], tree: { nodes, segments, problems: [] } }
}
function houseOf(houses: BoardHouse[], code: string): BoardHouse {
  const found = houses.find((item) => item.code === code)
  expect(found, `图上应该有 ${code}`).toBeTruthy()
  return found as BoardHouse
}
function overlap(a: BoardHouse, b: BoardHouse): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/** CN1 —350→ 分支点 A —400→ CN2 —300→ CN3：用户报的那种链。 */
function chainSource(): BoardSource {
  return src(
    [
      node('n1', '接插件', 'c1', 'HX.CN1'),
      node('na', '分支点', '', '分支点 A'),
      node('n2', '接插件', 'c2', 'HX.CN2'),
      node('n3', '接插件', 'c3', 'HX.CN3')
    ],
    [seg('n1', 'na', 350), seg('na', 'n2', 400), seg('n2', 'n3', 300)],
    [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3')]
  )
}

describe('件连件（接插件后面还接着接插件）', () => {
  it('链上的每一台都画出来：CN1 / CN2 / CN3 一台不少', () => {
    const board = buildBoard(chainSource(), { kind: 'all' })
    expect(board.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN2', 'CN3'])
  })

  it('中转那台骑在主干上（`on`），末端那台摆右延线（`right`）', () => {
    const board = buildBoard(chainSource(), { kind: 'all' })
    const mid = houseOf(board.houses, 'CN2')
    const tail = houseOf(board.houses, 'CN3')
    expect(mid.side).toBe('on')
    expect(tail.side).toBe('right')
    // 骑线：方块中心落在主干线上
    expect(mid.y + mid.h / 2).toBeCloseTo(TRUNK_Y, 5)
    // 顺序：CN2 在 CN1 右边，CN3 又在 CN2 右边
    expect(mid.x).toBeGreaterThan(houseOf(board.houses, 'CN1').x)
    expect(tail.x).toBeGreaterThan(mid.x)
  })

  it('骑线件的帘子从方块下缘出，不压在主干上', () => {
    const board = buildBoard(chainSource(), { kind: 'all' })
    const mid = houseOf(board.houses, 'CN2')
    expect(mid.rail.y1).toBeGreaterThan(mid.y + mid.h)
    expect(mid.rail.y1).toBeGreaterThan(TRUNK_Y)
  })

  it('中转那台只画一次：不会被「分支点扫孩子」再画一遍', () => {
    const board = buildBoard(chainSource(), { kind: 'all' })
    expect(board.houses.filter((item) => item.code === 'CN2')).toHaveLength(1)
  })

  it('两台直连（没有分支点）也要画出来', () => {
    const board = buildBoard(
      src(
        [node('n1', '接插件', 'c1'), node('n2', '接插件', 'c2')],
        [seg('n1', 'n2', 350)],
        [conn('c1', 'CN1'), conn('c2', 'CN2')]
      ),
      { kind: 'all' }
    )
    expect(board.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN2'])
    expect(houseOf(board.houses, 'CN2').side).toBe('right')
  })

  it('分支点下面两台叶子件仍然是吊件，不会被拽到主干上', () => {
    const board = buildBoard(
      src(
        [
          node('n1', '接插件', 'c1'),
          node('na', '分支点'),
          node('n2', '接插件', 'c2'),
          node('n3', '接插件', 'c3')
        ],
        [seg('n1', 'na', 350), seg('na', 'n2', 400), seg('na', 'n3', 400)],
        [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3')]
      ),
      { kind: 'all' }
    )
    const sides = [houseOf(board.houses, 'CN2').side, houseOf(board.houses, 'CN3').side]
    // 分支点下面的叶子件只可能是吊件（上/下）或末端右摆，**绝不能骑线**：
    // 骑线是「这台后面还接着东西」的标志，抢过来就等于把件连件的关系画错了。
    expect(sides.some((side) => side === 'up' || side === 'down')).toBe(true)
    expect(sides.every((side) => side !== 'on')).toBe(true)
  })

  it('件连件整条链上没有任何两台护套互相压住', () => {
    const board = buildBoard(chainSource(), { kind: 'all' })
    const list = board.houses
    for (let i = 0; i < list.length; i += 1) {
      for (let j = i + 1; j < list.length; j += 1) {
        expect(overlap(list[i], list[j]), `${list[i].code} 与 ${list[j].code} 压住了`).toBe(false)
      }
    }
  })

  it('链尾还能再分支：CN2 之后接分支点再接件，图也不断', () => {
    const board = buildBoard(
      src(
        [
          node('n1', '接插件', 'c1'),
          node('na', '分支点'),
          node('n2', '接插件', 'c2'),
          node('nb', '分支点'),
          node('n3', '接插件', 'c3')
        ],
        [seg('n1', 'na', 350), seg('na', 'n2', 400), seg('n2', 'nb', 300), seg('nb', 'n3', 200)],
        [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3')]
      ),
      { kind: 'all' }
    )
    expect(board.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN2', 'CN3'])
  })
})
describe('接插件名称：带进图纸的 BoardHouse', () => {
  it('连接件的「名称」原样落到图上那一台（空 = 空串，图纸退回显示型号）', () => {
    const source = chainSource()
    source.connectors[0].name = '行李架总插头'
    const board = buildBoard(source, { kind: 'all' })
    expect(houseOf(board.houses, 'CN1').name).toBe('行李架总插头')
    expect(houseOf(board.houses, 'CN2').name).toBe('')
  })
})
