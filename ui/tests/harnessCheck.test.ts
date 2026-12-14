/**
 * 电气校验（DRC）：六类确定性错各钉一条。
 *
 * 这一层的价值全在「只报确定的错」：数据不全（孔位没填、配对件空着）不报，
 * 否则界面天天一片红，人就学会无视它。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, PinRow, PinSetRow, WireRow } from '../src/api/harness'
import { checkHarness, type CheckInput } from '../src/ui/harnessCheck'

function conn(id: string, code: string, cavities: number, mate = ''): ConnectorRow {
  return {
    id,
    code,
    deviceId: '',
    role: '',
    model: '',
    cavities,
    mate,
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function pin(no: string, signal: string, state = '已用'): PinRow {
  return {
    no,
    state,
    signal,
    code: '',
    desc: '',
    descSrc: '',
    kind: '',
    dir: '出',
    currentMa: null,
    wire: 150,
    terminal: '',
    fuse: '',
    ground: '',
    remark: ''
  }
}

function pinsOf(connector: string, rows: PinRow[]): PinSetRow {
  return { connector, configs: { 标准: rows } }
}

function wire(id: string, from: string, fromPin: string, to: string, toPin: string, fromNode = '', toNode = ''): WireRow {
  return {
    id,
    no: id,
    fromConnector: from,
    fromPin,
    fromNode,
    toConnector: to,
    toPin,
    toNode,
    wire: 150,
    color: '红',
    color2: '',
    lengthMm: 300,
    lengthSrc: '估算',
    group: '',
    segments: [],
    remark: ''
  }
}

function base(over: Partial<CheckInput>): CheckInput {
  const connectors = over.connectors ?? [conn('c1', 'CN1', 4), conn('c2', 'CN2', 4)]
  const pins = over.pins ?? [
    pinsOf('c1', [pin('1', 'B+'), pin('2', 'GND'), pin('3', 'CAN-H'), pin('4', 'CAN-L')]),
    pinsOf('c2', [pin('1', 'B+'), pin('2', 'GND'), pin('3', 'SW'), pin('4', '')])
  ]
  return { connectors, pins, wires: over.wires ?? [], splices: over.splices ?? [], tree: null }
}

const rules = (input: CheckInput): string[] => checkHarness(input).map((issue) => issue.rule)

describe('电气校验', () => {
  it('孔号超过孔数：报 pin-missing，且指出这台几孔', () => {
    const input = base({ wires: [wire('w1', 'c1', '1', 'c2', '9')] })
    const issues = checkHarness(input)
    const hit = issues.find((issue) => issue.rule === 'pin-missing')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('CN2')
    expect(hit!.detail).toContain('4 孔')
  })

  it('「预留」孔上接了线：报 pin-reserved（不当成错，只是提醒）', () => {
    const input = base({
      pins: [
        pinsOf('c1', [pin('1', 'B+')]),
        pinsOf('c2', [pin('1', 'B+'), pin('2', 'GND', '预留')])
      ],
      wires: [wire('w1', 'c1', '1', 'c2', '2')]
    })
    const issues = checkHarness(input)
    expect(issues.some((issue) => issue.rule === 'pin-reserved' && issue.level === 'warn')).toBe(true)
  })

  it('一个孔两根线：报 pin-duplicate', () => {
    const input = base({
      wires: [wire('w1', 'c1', '1', 'c2', '1'), wire('w2', 'c1', '1', 'c2', '3')]
    })
    expect(rules(input)).toContain('pin-duplicate')
  })

  it('同一信号分属两段、中间没有线：报 net-open', () => {
    const input = base({
      connectors: [conn('c1', 'CN1', 4), conn('c2', 'CN2', 4), conn('c3', 'CN3', 4), conn('c4', 'CN4', 4)],
      pins: [
        pinsOf('c1', [pin('1', 'B+')]),
        pinsOf('c2', [pin('1', 'B+')]),
        pinsOf('c3', [pin('1', 'B+')]),
        pinsOf('c4', [pin('1', 'B+')])
      ],
      // c1 ↔ c2 通、c3 ↔ c4 通，但这两段之间没有一根线：B+ 断成两段
      wires: [wire('w1', 'c1', '1', 'c2', '1'), wire('w2', 'c3', '1', 'c4', '1')]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'net-open')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('B+')
    expect(hit!.title).toContain('2 段')
  })

  it('B+ 和 GND 被一根线连起来：报 net-short', () => {
    const input = base({
      pins: [pinsOf('c1', [pin('1', 'B+'), pin('2', 'GND')]), pinsOf('c2', [pin('1', 'B+')])],
      wires: [wire('w1', 'c1', '1', 'c2', '1'), wire('w2', 'c1', '2', 'c2', '1')]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'net-short')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('B+')
    expect(hit!.title).toContain('GND')
  })

  it('配对件单边填了：报 mate-mismatch', () => {
    const input = base({
      connectors: [conn('c1', 'CN1', 4, 'CN2'), conn('c2', 'CN2', 4, '')]
    })
    expect(rules(input)).toContain('mate-mismatch')
  })

  it('并接点只挂一根线：报 splice-thin', () => {
    const input: CheckInput = base({
      splices: [{ id: 'ns1', name: 'S1' }],
      wires: [wire('w1', '', '', 'c2', '1', 'ns1')]
    })
    expect(rules(input)).toContain('splice-thin')
  })
})
