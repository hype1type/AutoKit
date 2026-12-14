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

function conn(id: string, code: string): ConnectorRow {
  return {
    id,
    code,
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