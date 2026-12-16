/**
 * 功能视图的「只看这条回路」。
 *
 * 不勾的时候功能视图只淡孔线、结构全留 —— 那是为了还能看出「这根线挂在哪一支上」。
 * 勾上之后整台都不沾这条信号的接插件必须**在布局阶段就滤掉**，不能等到画的时候跳过：
 * 左右游标、跨点避让、主干 `left/right`、画幅全靠 `kept` 算，画的时候跳过会留一地空洞。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, PinRow, PinSetRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import { buildBoard, type BoardSource } from '../src/ui/harnessBoard/boardModel'
import { pinLineHidden } from '../src/ui/harnessBoard/boardDraw'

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

function pin(no: string, patch: Partial<PinRow> = {}): PinRow {
  return {
    no,
    state: '已用',
    signal: '',
    code: '',
    desc: '',
    descSrc: '',
    kind: '',
    dir: '',
    currentMa: null,
    wire: null,
    terminal: '',
    fuse: '',
    ground: '',
    remark: '',
    ...patch
  }
}

function pinSet(connector: string, rows: PinRow[]): PinSetRow {
  return { connector, configs: { 标准: rows } }
}

/**
 * CN1 —350→ 分支点 A ─┬─ CN2（孔 1 = `SPD`）
 *                     └─ CN3（只有 `CAN_H`）
 *
 * 一条信号只在 CN2 上出现：勾了「只看这条回路」之后图上就只该剩 CN2。
 */
function source(): BoardSource {
  return {
    connectors: [conn('c1', 'CN1'), conn('c2', 'CN2'), conn('c3', 'CN3')],
    pins: [
      pinSet('c1', [pin('1', { signal: 'B+' }), pin('2')]),
      pinSet('c2', [pin('1', { signal: 'SPD' }), pin('2')]),
      pinSet('c3', [pin('1', { signal: 'CAN_H' }), pin('2')])
    ],
    wires: [],
    tree: {
      nodes: [
        node('n1', '接插件', 'c1', 'HX.CN1'),
        node('na', '分支点', '', '分支点 A'),
        node('n2', '接插件', 'c2', 'HX.CN2'),
        node('n3', '接插件', 'c3', 'HX.CN3')
      ],
      segments: [
        seg('n1', 'na', 350),
        { ...seg('na', 'n2', 400, '下'), id: 's-a' },
        { ...seg('na', 'n3', 400, '下'), id: 's-b' }
      ],
      problems: []
    }
  }
}

describe('功能视图：只看这条回路', () => {
  it('不勾：结构全留，只把不相关的孔标出来（hit）', () => {
    const board = buildBoard(source(), { kind: 'feature', value: 'SPD' })
    expect(board.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN2', 'CN3'])
    const c2 = board.houses.find((item) => item.code === 'CN2')
    expect(c2?.hit).toEqual([true, false])
    // 整台都没命中的不标 hit：那会把整台都画淡，看不出结构
    expect(board.houses.find((item) => item.code === 'CN3')?.hit).toBeNull()
  })

  it('勾上：整台不沾这条信号的接插件连位置一起消失', () => {
    const board = buildBoard(source(), { kind: 'feature', value: 'SPD', only: true })
    expect(board.houses.map((item) => item.code)).toEqual(['CN2'])
    expect(board.houses[0].hit).toEqual([true, false])
  })

  it('勾上后主干和画幅跟着收，不留空场地', () => {
    const all = buildBoard(source(), { kind: 'feature', value: 'SPD' })
    const only = buildBoard(source(), { kind: 'feature', value: 'SPD', only: true })
    expect(only.bounds.x2 - only.bounds.x1).toBeLessThan(all.bounds.x2 - all.bounds.x1)
    // 主干仍留挂点前一小截，不然看不出这台挂在主干的哪儿
    expect(only.trunk.x1).toBeLessThan(only.houses[0].x + only.houses[0].w / 2)
  })

  it('一台都不命中时不做裁剪：空图比多画几台更糟', () => {
    const board = buildBoard(source(), { kind: 'feature', value: '不存在', only: true })
    expect(board.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN2', 'CN3'])
  })

  it('只有功能描述没填信号名时，按功能描述也能认出来', () => {
    const data = source()
    data.pins = [
      pinSet('c1', [pin('1', { desc: '常电电源' })]),
      pinSet('c2', [pin('1', { signal: 'SPD' })]),
      pinSet('c3', [pin('1', { desc: '常电电源' })])
    ]
    const board = buildBoard(data, { kind: 'feature', value: '常电电源', only: true })
    expect(board.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN3'])
  })
})

/**
 * 只看回路时，台内也不能再留「别的线」。
 *
 * 以前只滤台不滤孔：不相关的端子线淡到 0.16 还画着、汇总线按全部已用孔排开，
 * 于是图上那台看着像「这条回路在这儿还接了别的东西」—— 端子线旁边多一条淡线、
 * 汇合点上下各多出一截空线。
 */
describe('功能视图：只看这条回路时台内也收干净', () => {
  const four = (): BoardSource => {
    const data = source()
    data.connectors = [conn('c1', 'CN1'), { ...conn('c2', 'CN2'), cavities: 4 }]
    data.pins = [
      pinSet('c1', [pin('1', { signal: 'B+' })]),
      pinSet('c2', [pin('1', { signal: 'X' }), pin('2', { signal: 'SPD' }), pin('3', { signal: 'X' }), pin('4', { signal: 'X' })])
    ]
    return data
  }

  it('命中一个孔：汇总线只到挂点，不多也不少（不越过挂点、也不断开）', () => {
    const board = buildBoard(four(), { kind: 'feature', value: 'SPD', only: true })
    const house = board.houses.find((item) => item.code === 'CN2')
    expect(house).toBeDefined()
    // 挂点是结构定的：过滤视图不许把它挪到孔底下，否则那条折线被拉直
    expect(house!.drop?.x).toBe(house!.trunkX)
    const dot = house!.dots[1]
    expect([house!.rail.x1, house!.rail.x2]).toEqual([Math.min(dot.x, house!.trunkX), Math.max(dot.x, house!.trunkX)])
    // 命中孔不在挂点正下方时，中间那条横线就是真实的折弯，长度必须大于 0
    expect(Math.abs(house!.rail.x2 - house!.rail.x1)).toBeGreaterThan(0)
  })

  it('命中两个孔：汇总线跨这两个孔，且仍要含挂点', () => {
    const data = four()
    data.pins[1] = pinSet('c2', [
      pin('1', { signal: 'SPD' }),
      pin('2', { signal: 'X' }),
      pin('3', { signal: 'SPD' }),
      pin('4', { signal: 'X' })
    ])
    const board = buildBoard(data, { kind: 'feature', value: 'SPD', only: true })
    const house = board.houses.find((item) => item.code === 'CN2')!
    const xs = [house.dots[0].x, house.dots[2].x, house.trunkX]
    expect([house.rail.x1, house.rail.x2]).toEqual([Math.min(...xs), Math.max(...xs)])
    expect(house.drop?.x).toBe(house.trunkX)
  })

  it('不勾「只看」时不收：汇总线还是按全部已用孔排', () => {
    const all = buildBoard(four(), { kind: 'feature', value: 'SPD' })
    const house = all.houses.find((item) => item.code === 'CN2')!
    expect(house.only).toBe(false)
    const length = Math.abs(house.rail.x2 - house.rail.x1) + Math.abs(house.rail.y2 - house.rail.y1)
    expect(length).toBeGreaterThan(0)
  })

  it('台内的不相关端子线：只看时整根不画（不是淡下去）', () => {
    const board = buildBoard(four(), { kind: 'feature', value: 'SPD', only: true })
    const house = board.houses.find((item) => item.code === 'CN2')!
    // 孔 1/3/4 不在回路里：一根都不画；孔 2 是命中孔，照常画
    expect([0, 1, 2, 3].map((index) => pinLineHidden(house, index))).toEqual([true, false, true, true])
  })

  it('普通功能视图仍按淡显处理：线还在，只是淡', () => {
    const board = buildBoard(four(), { kind: 'feature', value: 'SPD' })
    const house = board.houses.find((item) => item.code === 'CN2')!
    expect([0, 1, 2, 3].map((index) => pinLineHidden(house, index))).toEqual([false, false, false, false])
  })
})