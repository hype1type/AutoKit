/**
 * 回路图全束搜索索引的纯函数测试。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, PinRow, PinSetRow, SpliceRow, WireRow } from '../src/api/harness'
import { buildSchematicSearchIndex, countByKind, searchSchematic } from '../src/ui/schematicSearch'

function connector(over: Partial<ConnectorRow> & { id: string }): ConnectorRow {
  return {
    code: over.id,
    name: '',
    deviceId: '',
    role: '',
    model: '',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: '',
    ...over
  }
}

function pin(no: string, over: Partial<PinRow> = {}): PinRow {
  return {
    no,
    state: '空置',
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
    ...over
  }
}

function wire(over: Partial<WireRow> & { id: string }): WireRow {
  return {
    no: over.id,
    fromConnector: '',
    fromPin: '',
    fromNode: '',
    toConnector: '',
    toPin: '',
    toNode: '',
    wire: 75,
    color: '',
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments: [],
    remark: '',
    ...over
  }
}

const connectors: ConnectorRow[] = [
  connector({ id: 'c1', code: 'CN1', name: '仪表插头', model: 'DJ7021', role: '插头' }),
  connector({ id: 'c2', code: 'CN2', model: 'AMP-2P', role: '插座' })
]

const pins: PinSetRow[] = [
  {
    connector: 'c1',
    configs: {
      标准: [
        pin('1', { state: '已用', signal: 'SPD', desc: '车速信号' }),
        pin('2', { state: '空置' })
      ]
    }
  },
  {
    connector: 'c2',
    configs: {
      标准: [pin('1', { state: '已用', signal: 'IGN' }), pin('2', { state: '已用', signal: 'GND' })]
    }
  }
]

const wires: WireRow[] = [
  wire({
    id: 'w1',
    no: 'C1',
    fromConnector: 'c1',
    fromPin: '1',
    toConnector: 'c2',
    toPin: '1',
    color: '白',
    color2: '蓝',
    remark: '仪表主线'
  }),
  wire({ id: 'w2', no: '466', fromConnector: 'c2', fromPin: '2', toNode: 's1', color: '红' })
]

const splices: SpliceRow[] = [{ id: 's1', name: 'S101' } as SpliceRow]

const index = buildSchematicSearchIndex({ connectors, pins, wires, splices })

describe('buildSchematicSearchIndex', () => {
  it('把接插件、导线、孔位、并接点全部摊平并统计类型', () => {
    expect(index).toHaveLength(2 + 2 + 4 + 1)
    expect(countByKind(index)).toEqual({ wire: 2, pin: 4, connector: 2, splice: 1 })
  })

  it('接插件名称空时显示回编号，名称有则带名称', () => {
    const c1 = index.find((item) => item.key === 'connector:c1')
    const c2 = index.find((item) => item.key === 'connector:c2')
    expect(c1?.title).toContain('CN1 · 仪表插头')
    expect(c2?.title).toBe('CN2')
    expect(c1?.selection).toBeNull()
  })

  it('导线子标题含两端 编号.孔号 与并接点名，跳本端接插件', () => {
    const w1 = index.find((item) => item.key === 'wire:w1')
    expect(w1?.title).toContain('C1')
    expect(w1?.title).toContain('0.75')
    expect(w1?.sub).toBe('CN1.1 → CN2.1')
    expect(w1?.connectorId).toBe('c1')
    expect(w1?.selection).toEqual({ kind: 'wire', id: 'w1' })
    const w2 = index.find((item) => item.key === 'wire:w2')
    expect(w2?.sub).toContain('并接点 S101')
  })

  it('有导线的孔位选中导线，空孔位选中孔本身', () => {
    const wired = index.find((item) => item.key === 'pin:c1:1')
    const empty = index.find((item) => item.key === 'pin:c1:2')
    expect(wired?.selection).toEqual({ kind: 'wire', id: 'w1' })
    expect(empty?.selection).toEqual({ kind: 'pin', pin: '2' })
  })

  it('并接点挂在有导线的接插件上', () => {
    const s1 = index.find((item) => item.key === 'splice:s1')
    expect(s1?.selection).toEqual({ kind: 'splice', id: 's1' })
    expect(s1?.connectorId).toBe('c2')
    expect(s1?.title).toContain('S101')
  })
})

describe('searchSchematic', () => {
  it('空查询返回空', () => {
    expect(searchSchematic(index, '')).toEqual([])
    expect(searchSchematic(index, '   ')).toEqual([])
  })

  it('按线号搜，精确命中排最前', () => {
    const hits = searchSchematic(index, 'C1')
    expect(hits[0].key).toBe('wire:w1')
  })

  it('按端子代号 / 功能描述能搜到孔位和导线', () => {
    const hits = searchSchematic(index, '车速')
    const keys = hits.map((item) => item.key)
    expect(keys).toContain('pin:c1:1')
    expect(keys).toContain('wire:w1')
  })

  it('按接插件名称、型号都能搜到接插件', () => {
    expect(searchSchematic(index, '仪表插头')[0].key).toBe('connector:c1')
    expect(searchSchematic(index, 'AMP-2P')[0].key).toBe('connector:c2')
  })

  it('按 编号.孔号 能搜到对应孔位', () => {
    const hits = searchSchematic(index, 'CN1.2')
    expect(hits[0].key).toBe('pin:c1:2')
    expect(hits[0].selection).toEqual({ kind: 'pin', pin: '2' })
  })

  it('按并接点名能搜到并接点', () => {
    const hits = searchSchematic(index, 'S101')
    expect(hits[0].key).toBe('splice:s1')
  })

  it('多个词是 AND 关系', () => {
    const both = searchSchematic(index, '白 蓝')
    expect(both.map((item) => item.key)).toContain('wire:w1')
    expect(searchSchematic(index, '白 不存在')).toEqual([])
  })

  it('limit 生效', () => {
    expect(searchSchematic(index, 'CN', 1)).toHaveLength(1)
  })
})