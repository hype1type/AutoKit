/**
 * 走线追踪纯函数：单根导线 / 一条信号名分别挑出哪些孔、束段、并接点。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, PinRow, PinSetRow, WireRow } from '../src/api/harness'
import {
  signalOfPin,
  traceEndsText,
  traceSignals,
  wireTraceOfSignal,
  wireTraceOfWire,
  type TraceContext
} from '../src/ui/harnessBoard/wireTrace'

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

function pin(no: string, signal: string, desc = ''): PinRow {
  return {
    no,
    state: signal === '' && desc === '' ? '空置' : '已用',
    signal,
    code: '',
    desc,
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

function wire(
  id: string,
  no: string,
  fromConnector: string,
  fromPin: string,
  toConnector: string,
  toPin: string,
  color: string,
  segments: string[],
  extra: Partial<WireRow> = {}
): WireRow {
  return {
    id,
    no,
    fromConnector,
    fromPin,
    fromNode: '',
    toConnector,
    toPin,
    toNode: '',
    wire: 150,
    color,
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments,
    remark: '',
    ...extra
  }
}

function ctx(): TraceContext {
  const pinSets: PinSetRow[] = [
    { connector: 'c1', configs: { 标准: [pin('1', '点火'), pin('2', '搭铁'), pin('3', '点火')] } },
    { connector: 'c2', configs: { 标准: [pin('2', '点火'), pin('4', '')] } }
  ]
  return {
    wires: [
      wire('w1', 'W01', 'c1', '1', 'c2', '2', '红', ['s1']),
      wire('w2', 'W02', 'c1', '3', 'c2', '4', '蓝', ['s2']),
      wire('w3', 'W03', '', '', 'c1', '2', '黑', ['s1', 's2'], { fromNode: 'n1' })
    ],
    pinSets,
    connectors: [connector('c1', 'CN1'), connector('c2', 'CN2')],
    splices: [{ id: 'n1', name: '466' }],
    tree: null
  }
}

describe('走线追踪', () => {
  it('单根导线：两端孔 + 束段 + 端点并接点，中线取自己的线色', () => {
    const c = ctx()
    const trace = wireTraceOfWire(c.wires[0], c)
    expect(trace.kind).toBe('wire')
    expect(trace.label).toBe('W01')
    expect(trace.color).toBe('红')
    expect([...(trace.focus.pins.get('c1') ?? [])]).toEqual(['1'])
    expect([...(trace.focus.pins.get('c2') ?? [])]).toEqual(['2'])
    expect([...trace.focus.segments]).toEqual(['s1'])
    expect(trace.splices.size).toBe(0)

    const withSplice = wireTraceOfWire(c.wires[2], c)
    expect([...withSplice.splices]).toEqual(['n1'])
    expect(withSplice.focus.pins.has('c1')).toBe(true)
  })

  it('信号名：把所有填了这个信号的孔都挑出来，再把它们上的线并起来', () => {
    const c = ctx()
    const trace = wireTraceOfSignal('点火', c)
    expect(trace).not.toBeNull()
    expect(trace?.kind).toBe('signal')
    expect([...(trace?.focus.pins.get('c1') ?? [])].sort()).toEqual(['1', '3'])
    expect([...(trace?.focus.pins.get('c2') ?? [])]).toEqual(['2'])
    // w1、w2 是「点火」孔上的线；w3 只接了「搭铁」孔，不能被带上
    expect(trace?.wireIds).toEqual(['w1', 'w2'])
    expect([...(trace?.focus.segments ?? [])].sort()).toEqual(['s1', 's2'])
    // 两根线颜色不同 → 不强行取某一个颜色，交给画布退回强调色
    expect(trace?.color).toBe('')
  })

  it('信号名不存在 / 为空：返回 null，不瞎挑', () => {
    const c = ctx()
    expect(wireTraceOfSignal('', c)).toBeNull()
    expect(wireTraceOfSignal('不存在的信号', c)).toBeNull()
  })

  it('信号名口径：优先 signal，空时退到功能描述', () => {
    expect(signalOfPin({ signal: ' KL15 ', desc: '点火' })).toBe('KL15')
    expect(signalOfPin({ signal: '', desc: '留空 备用' })).toBe('留空 备用')
  })

  it('traceSignals：按名字去重计数并排序', () => {
    const list = traceSignals(ctx())
    expect(list).toEqual([
      { name: '搭铁', count: 1 },
      { name: '点火', count: 3 }
    ])
  })

  it('traceEndsText：接插件 / 并接点都写成人能读的端点', () => {
    const c = ctx()
    expect(traceEndsText(c.wires[0], c)).toBe('CN1-1 → CN2-2')
    expect(traceEndsText(c.wires[2], c)).toBe('并接点 466 → CN1-2')
  })

  it('traceEndsText：接插件有名称时跟在编号-孔号后面，空名称不加尾巴', () => {
    const c = ctx()
    c.connectors = [
      { ...connector('c1', 'CN1'), name: '仪表插头' },
      { ...connector('c2', 'CN2'), name: '  ' }
    ]
    expect(traceEndsText(c.wires[0], c)).toBe('CN1-1 仪表插头 → CN2-2')
    expect(traceEndsText(c.wires[2], c)).toBe('并接点 466 → CN1-2 仪表插头')
  })
})