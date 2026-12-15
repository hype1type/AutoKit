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

function pin(no: string, signal: string, state = '已用', ground = ''): PinRow {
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
    ground,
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

  it('同一信号分属两段、中间没有线：报 net-open（局部网 = 错）', () => {
    const input = base({
      connectors: [conn('c1', 'CN1', 4), conn('c2', 'CN2', 4), conn('c3', 'CN3', 4), conn('c4', 'CN4', 4)],
      pins: [
        pinsOf('c1', [pin('1', 'SW')]),
        pinsOf('c2', [pin('1', 'SW')]),
        pinsOf('c3', [pin('1', 'SW')]),
        pinsOf('c4', [pin('1', 'SW')])
      ],
      // c1 ↔ c2 通、c3 ↔ c4 通，但这两段之间没有一根线：SW 断成两段
      wires: [wire('w1', 'c1', '1', 'c2', '1'), wire('w2', 'c3', '1', 'c4', '1')]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'net-open')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('SW')
    expect(hit!.title).toContain('2 段')
    expect(hit!.level).toBe('error')
  })

  it('电源 / 总线这类跨束网不闭合：只提醒，不当成错', () => {
    const input = base({
      connectors: [conn('c1', 'CN1', 4), conn('c2', 'CN2', 4), conn('c3', 'CN3', 4), conn('c4', 'CN4', 4)],
      pins: [
        pinsOf('c1', [pin('1', 'CAN-H')]),
        pinsOf('c2', [pin('1', 'CAN-H')]),
        pinsOf('c3', [pin('1', 'CAN-H')]),
        pinsOf('c4', [pin('1', 'CAN-H')])
      ],
      wires: [wire('w1', 'c1', '1', 'c2', '1'), wire('w2', 'c3', '1', 'c4', '1')]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'net-open')
    expect(hit).toBeDefined()
    expect(hit!.level).toBe('warn')
    expect(hit!.title).toContain('没闭合')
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

/**
 * 搭铁点与配对件对插：这两样过去都没进连通图，于是「地线断成 N 段」
 * 「对插的两台不连通」成了固定噪声。
 */
describe('搭铁点与对插', () => {
  /** 两处地各自成段，但都填了搭铁点。 */
  const grounded = (withGround: boolean): CheckInput =>
    base({
      connectors: [conn('c1', 'CN1', 4), conn('c2', 'CN2', 4)],
      pins: [
        pinsOf('c1', [pin('1', 'SW'), pin('2', 'GND', '已用', withGround ? 'gp-0001' : ''), pin('3', 'GND', '已用', withGround ? 'gp-0001' : '')]),
        pinsOf('c2', [pin('1', 'SW'), pin('2', 'GND', '已用', withGround ? 'gp-0002' : ''), pin('3', 'GND', '已用', withGround ? 'gp-0002' : '')])
      ],
      // 两处的 SW 通；两处的地各自在自己台内连着，但两处地之间没有线
      wires: [
        wire('w1', 'c1', '1', 'c2', '1'),
        wire('w2', 'c1', '2', 'c1', '3'),
        wire('w3', 'c2', '2', 'c2', '3')
      ]
    })

  it('两处地不在同一段，但都落在搭铁点上：不算断路', () => {
    expect(rules(grounded(true))).not.toContain('net-open')
  })

  it('一个搭铁点都没填：退回共用一个车身地，但要提示去填', () => {
    const issues = checkHarness(grounded(false))
    expect(issues.some((issue) => issue.rule === 'net-open')).toBe(false)
    const hint = issues.find((issue) => issue.rule === 'gnd-unset')
    expect(hint).toBeDefined()
    expect(hint!.level).toBe('warn')
    expect(hint!.detail).toContain('接地点')
  })

  it('搭铁点不穿透短路：两处地分属两个搭铁点，不会被判成短在一起', () => {
    const issues = checkHarness(grounded(true))
    expect(issues.some((issue) => issue.rule === 'net-short')).toBe(false)
  })

  it('信号线压到地线上：不许「经车身」变成通的 —— 那是短路到地，不是断路消失', () => {
    /*
     * IGN 两处各自压到一根 GND 线上。如果把地当成全局导体，IGN 会顺着车身
     * 「通」到另一处，断路就报不出来了 —— 而真实情况是 IGN 被搭铁短路，
     * 比断路更严重。所以非地类网只看物理连通。
     */
    const input = base({
      connectors: [conn('c1', 'CN1', 4), conn('c2', 'CN2', 4), conn('c3', 'CN3', 4)],
      pins: [
        pinsOf('c1', [pin('1', 'IGN', '已用', 'gp-0001')]),
        pinsOf('c2', [pin('1', 'GND', '已用', 'gp-0001'), pin('2', 'GND', '已用', 'gp-0002')]),
        pinsOf('c3', [pin('1', 'IGN', '已用', 'gp-0002')])
      ],
      wires: [wire('w1', 'c1', '1', 'c2', '1'), wire('w2', 'c3', '1', 'c2', '2')]
    })
    const issues = checkHarness(input)
    const open = issues.find((issue) => issue.rule === 'net-open')
    expect(open).toBeDefined()
    expect(open!.title).toContain('IGN')
    expect(issues.some((issue) => issue.rule === 'net-short')).toBe(true)
  })

  it('配对件对插后就是通的：两台互填配对件，中间不用再有导线', () => {
    const input = base({
      connectors: [conn('c1', 'CN1', 4, 'CN2'), conn('c2', 'CN2', 4, 'CN1'), conn('c3', 'CN3', 4), conn('c4', 'CN4', 4)],
      pins: [
        pinsOf('c1', [pin('1', 'B+')]),
        pinsOf('c2', [pin('1', 'B+')]),
        pinsOf('c3', [pin('1', 'B+')]),
        pinsOf('c4', [pin('1', 'B+')])
      ],
      // 只靠对插把 CN1 / CN2 连起来，两段 B+ 因此合成一段
      wires: [wire('w1', 'c1', '1', 'c3', '1'), wire('w2', 'c2', '1', 'c4', '1')]
    })
    expect(rules(input)).not.toContain('net-open')
  })

  it('孔号映射：对插按 `1-2` 连，不是按同号', () => {
    const c1 = { ...conn('c1', 'CN1', 4, 'CN2'), pinMap: '1-2' }
    const input = base({
      connectors: [c1, conn('c2', 'CN2', 4, 'CN1'), conn('c3', 'CN3', 4), conn('c4', 'CN4', 4)],
      pins: [
        pinsOf('c1', [pin('1', 'B+')]),
        pinsOf('c2', [pin('1', 'B+', '空置'), pin('2', 'B+')]),
        pinsOf('c3', [pin('1', 'B+')]),
        pinsOf('c4', [pin('1', 'B+')])
      ],
      wires: [wire('w1', 'c1', '1', 'c3', '1'), wire('w2', 'c2', '2', 'c4', '1')]
    })
    expect(rules(input)).not.toContain('net-open')
  })

  it('每条错都带 family，界面上按电气 / 工艺分组用', () => {
    const issues = checkHarness(grounded(false))
    expect(issues.length).toBeGreaterThan(0)
    expect(issues.every((issue) => issue.family === 'electrical')).toBe(true)
  })
})
