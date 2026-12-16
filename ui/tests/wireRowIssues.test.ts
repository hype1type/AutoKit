import { describe, expect, it } from 'vitest'

import type { ConnectorRow, PinSetRow, WireRow } from '../src/api/harness'
import {
  emptyWire,
  endpointGroups,
  flattenOptions,
  wireRowIssues
} from '../src/ui/harnessWire'

const connectors: ConnectorRow[] = [
  {
    id: 'c-0001',
    code: 'HX-01.C01',
    name: '',
    deviceId: '',
    role: '插座',
    model: 'DJ7021-6.3-21',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
]

const sets: PinSetRow[] = [
  {
    id: 's-0001',
    connector: 'c-0001',
    active: '标准',
    configs: {
      标准: [
        { no: '1', state: '已用', signal: 'KL30', code: '', desc: '', descSrc: '', kind: '', dir: '', currentMa: null, wire: null, terminal: '', seal: '', cavity: '', remark: '' },
        { no: '2', state: '已用', signal: 'GND', code: '', desc: '', descSrc: '', kind: '', dir: '', currentMa: null, wire: null, terminal: '', seal: '', cavity: '', remark: '' }
      ]
    }
  }
] as never

const options = flattenOptions(endpointGroups(connectors, sets))

function wire(no: string): WireRow {
  const row = emptyWire()
  row.no = no
  row.fromConnector = 'c-0001'
  row.fromPin = '1'
  row.toConnector = 'c-0001'
  row.toPin = '2'
  row.wire = 75
  row.lengthMm = 1200
  row.lengthSrc = '实测'
  return row
}

describe('逐行问题：钉到具体哪一根线和哪一格', () => {
  it('缺线径、缺长度来源、重复线号、终点失效各自落到对应格子', () => {
    const first = wire('W0001')
    first.wire = null
    first.lengthSrc = ''
    const second = wire('W0001')
    second.toPin = '9'
    second.lengthMm = null

    const list = wireRowIssues([first, second], options)
    // 合并的是「恰好这一行独有的问题」；重复线号本身也是问题
    expect(list[0].map((item) => item.field)).toEqual(['no', 'wire', 'lengthSrc'])
    expect(list[0].every((item) => item.level === 'bad')).toBe(true)
    const fields = list[1].map((item) => item.field)
    expect(fields).toContain('no')
    expect(fields).toContain('to')
    expect(list[1].find((item) => item.field === 'to')?.level).toBe('bad')
    expect(list[1].find((item) => item.field === 'length')?.level).toBe('warn')
  })

  it('正常导线没有问题', () => {
    expect(wireRowIssues([wire('W0002')], options)[0]).toEqual([])
  })

  it('起点终点相同标在两端', () => {
    const row = wire('W0003')
    row.toPin = '1'
    const items = wireRowIssues([row], options)[0]
    expect(items.some((item) => item.field === 'both' && item.text.includes('同一个孔'))).toBe(true)
  })
})