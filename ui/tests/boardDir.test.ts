/**
 * 分支段方向在**图纸**上的落法：`上` / `下` 决定这台吊在主干哪一侧，`右` 走右延线。
 *
 * 以前图纸只有一条规矩：分支点下面「上、下交替」，位置不由人定。结构图那边能选方向、
 * 图纸不认，就成了两张图各说各话。这里钉住映射本身：
 *
 * 1. 填「上」的件真的在主干上方，填「下」的真的在下方（不看先后顺序）；
 * 2. 同一侧挂两台要并排让开，不许叠在同一个 `at` 上（以前靠交替天然避开，一填方向就重合）；
 * 3. 填「右」的件落在该点的右延线上，长度还是按 `段长 × 0.6`；
 * 4. 没填方向的老数据，仍然是一上一下 —— 已经有测试盯着，这里只顺手复核一次。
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

function segment(from: string, to: string, lengthMm: number | null, dir?: string): TreeSegmentRow {
  return { id: `s-${from}-${to}`, from, to, lengthMm, lengthSrc: '估算', wrap: '', dir }
}

/** CN1 —400→ 分支点 A —300→ 分支点 B，A 下面按 `specs` 挂件。 */
function source(specs: TreeSegmentRow[], connectors: ConnectorRow[]): BoardSource {
  return {
    connectors,
    pins: [],
    wires: [],
    tree: {
      nodes: [
        node('n1', '接插件', 'c1', 'HX.CN1'),
        node('na', '分支点', '', '分支点 A'),
        node('nb', '分支点', '', '分支点 B'),
        ...connectors
          .filter((item) => item.id !== 'c1')
          .map((item) => node(`n-${item.id}`, '接插件', item.id, `HX.${item.code}`))
      ],
      segments: [segment('n1', 'na', 400), segment('na', 'nb', 300), ...specs],
      problems: []
    }
  }
}

function houseOf(houses: BoardHouse[], code: string): BoardHouse {
  const found = houses.find((item) => item.code === code)
  expect(found, `图上应该有 ${code}`).toBeTruthy()
  return found as BoardHouse
}

/** 两个护套方块相交吗（边贴边不算）。 */
function overlap(a: BoardHouse, b: BoardHouse): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

describe('图纸按分支段方向落位', () => {
  it('填「上」在上面、填「下」在下面，与填写顺序无关', () => {
    const board = buildBoard(
      source(
        [segment('na', 'n-c2', 200, '下'), segment('na', 'n-c3', 200, '上')],
        [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3')]
      ),
      { kind: 'all' }
    )
    const up = houseOf(board.houses, 'CN3')
    const down = houseOf(board.houses, 'CN2')
    expect(up.side).toBe('up')
    expect(down.side).toBe('down')
    // 上方：方块底边还在主干线之上；下方：顶边在主干线之下
    expect(up.y + up.h).toBeLessThan(TRUNK_Y)
    expect(down.y).toBeGreaterThan(TRUNK_Y)
  })

  it('同一侧挂两台：并排错开，不叠在一起', () => {
    const board = buildBoard(
      source(
        [segment('na', 'n-c2', 200, '上'), segment('na', 'n-c3', 200, '上')],
        [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3')]
      ),
      { kind: 'all' }
    )
    const one = houseOf(board.houses, 'CN2')
    const two = houseOf(board.houses, 'CN3')
    expect(one.side).toBe('up')
    expect(two.side).toBe('up')
    expect(overlap(one, two)).toBe(false)
    expect(Math.abs(one.trunkX - two.trunkX)).toBeGreaterThan(0)
  })

  it('填「右」：落在这个点的右延线上，横向距离按段长 × 0.6', () => {
    const board = buildBoard(
      source(
        [segment('na', 'n-c2', 200, '右')],
        [conn('c1', 'CN1'), conn('c2', 'CN2')]
      ),
      { kind: 'all' }
    )
    const far = houseOf(board.houses, 'CN2')
    expect(far.side).toBe('right')
    // 400mm × 0.6 = 240：A 在 240，件再往右 200 × 0.6 = 120
    expect(far.trunkX).toBeCloseTo(240 + 120, 5)
    // 右延线上的件与主干同高（居中对齐）
    expect(far.y + far.h / 2).toBeCloseTo(TRUNK_Y, 5)
  })

  it('没填方向时仍是一上一下（老数据零变化）', () => {
    const board = buildBoard(
      source(
        [segment('na', 'n-c2', 200), segment('na', 'n-c3', 200)],
        [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3')]
      ),
      { kind: 'all' }
    )
    const sides = [houseOf(board.houses, 'CN2').side, houseOf(board.houses, 'CN3').side]
    expect(sides.sort()).toEqual(['down', 'up'])
  })

  it('整幅图里没有任何两个护套互相压住（含主干末端那台）', () => {
    const board = buildBoard(
      source(
        [
          segment('na', 'n-c2', 200, '上'),
          segment('na', 'n-c3', 200, '下'),
          segment('na', 'n-c4', 200, '上'),
          segment('na', 'n-c5', 260, '右')
        ],
        [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3'), conn('c4', 'CN4'), conn('c5', 'CN5')]
      ),
      { kind: 'all' }
    )
    const list = board.houses
    expect(list.length).toBe(5)
    for (let i = 0; i < list.length; i += 1) {
      for (let j = i + 1; j < list.length; j += 1) {
        expect(
          overlap(list[i], list[j]),
          `${list[i].code} 与 ${list[j].code} 压住了`
        ).toBe(false)
      }
    }
  })
})