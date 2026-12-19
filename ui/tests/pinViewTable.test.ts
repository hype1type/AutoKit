/**
 * 接插件孔位表只读视图的纯换算：线色/线径从导线表取，「去向」指向另一端。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, PinRow, PinSetRow, SpliceRow, WireRow } from '../src/api/harness'
import { pinViewRows, pinsOfSet, wireEndLabel } from '../src/ui/harnessBoard/pinTable'

function connector(id: string, code: string): ConnectorRow {
  return {
    id,
    code,
    name: '',
    deviceId: '',
    role: '',
    model: '',
    cavities: 4,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function pin(no: string, state: string, signal: string): PinRow {
  return {
    no,
    state,
    signal,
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
    remark: ''
  }
}

function wire(extra: Partial<WireRow>): WireRow {
  return {
    id: 'w1',
    no: 'W01',
    fromConnector: 'c1',
    fromPin: '1',
    fromNode: '',
    toConnector: 'c2',
    toPin: '2',
    toNode: '',
    wire: 150,
    color: '红',
    color2: '白',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments: [],
    remark: '',
    ...extra
  }
}

describe('孔位表只读视图', () => {
  it('线色/线径/线号以导线表为准，去向带对方孔号和信号', () => {
    const connectors = [connector('c1', 'CN1'), connector('c2', 'CN2')]
    const pinSets: PinSetRow[] = [
      { connector: 'c2', configs: { 标准: [pin('2', '已用', 'KL15')] } }
    ]
    const rows = pinViewRows(
      connectors[0],
      [pin('1', '已用', '点火'), pin('4', '空置', '')],
      [wire({})],
      connectors,
      [],
      pinSets
    )
    expect(rows[0]).toMatchObject({
      no: '1',
      color: '红',
      color2: '白',
      wire: 150,
      wireNo: 'W01',
      depart: 'CN2-2 KL15'
    })
    expect(rows[1]).toMatchObject({ no: '4', color: '', wireNo: '', depart: '', state: '空置' })
  })

  it('导线另一端是并接点 / 搭铁时，去向写成人能读的节点名', () => {
    const connectors = [connector('c1', 'CN1')]
    const splices: SpliceRow[] = [{ id: 'n1', name: '466' }]
    const rows = pinViewRows(
      connectors[0],
      [pin('1', '已用', ''), pin('2', '已用', '')],
      [
        wire({ fromNode: 'n1', fromConnector: '', fromPin: '', toNode: '', toConnector: 'c1', toPin: '1' }),
        wire({
          id: 'w2',
          no: 'W02',
          fromNode: 'gnd:G1',
          fromConnector: '',
          fromPin: '',
          toConnector: 'c1',
          toPin: '2',
          toNode: ''
        })
      ],
      connectors,
      splices
    )
    expect(rows[0].depart).toBe('并接点 466')
    expect(rows[1].depart).toBe('搭铁 G1')
  })

  it('wireEndLabel：没接任何东西返回空串', () => {
    expect(wireEndLabel(wire({ toConnector: '', toPin: '' }), 'to', [connector('c1', 'CN1')], [])).toBe('')
  })

  it('pinsOfSet：缺表返回空数组，有表取第一套配置', () => {
    expect(pinsOfSet(undefined)).toEqual([])
    const set: PinSetRow = { connector: 'c1', configs: { 标准: [pin('1', '已用', '')] } }
    expect(pinsOfSet(set).map((item) => item.no)).toEqual(['1'])
  })
})