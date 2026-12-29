/**
 * 电气校验（DRC）：六类确定性错各钉一条。
 *
 * 这一层的价值全在「只报确定的错」：数据不全（孔位没填、配对件空着）不报，
 * 否则界面天天一片红，人就学会无视它。
 */
import { describe, expect, it } from 'vitest'

import type {
  ConnectorRow,
  FuseRow,
  PinRow,
  PinSetRow,
  TreeSegmentRow,
  TreeNodeRow,
  WireRow
} from '../src/api/harness'
import { checkHarness, type CheckInput } from '../src/ui/harnessCheck'

function conn(id: string, code: string, cavities: number, mate = ''): ConnectorRow {
  return {
    id,
    code,
    name: '',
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
  return {
    connectors,
    pins,
    wires: over.wires ?? [],
    splices: over.splices ?? [],
    tree: over.tree ?? null,
    terminals: over.terminals ?? [],
    grounds: over.grounds ?? [],
    fuses: over.fuses ?? []
  }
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
    // 短路要列出真正短在一起的孔，聚焦时图纸只亮这几根线（pins 留空会退化成整台全亮）
    expect([...hit!.pins].sort()).toEqual(['CN1-1', 'CN1-2', 'CN2-1'])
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

/**
 * 第二批：结构上成不成立、孔排了却没接线、一个螺栓压太多根。
 *
 * 这三条都不是「电气上通不通」，而是「这束线做出来会怎样」：
 * 空支做成空管、已用孔空着装不上端子、一个搭铁点压 8 根压不紧。
 */
describe('分支点与工艺', () => {
  const node = (id: string, kind: string, connector = '', name = ''): TreeNodeRow => ({
    id,
    kind,
    connector,
    name: name === '' ? id : name,
    coord: ''
  })
  const seg = (id: string, from: string, to: string): TreeSegmentRow => ({
    id,
    from,
    to,
    lengthMm: null,
    lengthSrc: '',
    wrap: ''
  })

  it('分支点只连了一段：报 branch-single（它不构成分支）', () => {
    const input = base({
      tree: {
        nodes: [node('n1', '接插件', 'c1'), node('n2', '分支点', '', '分支点 A')],
        segments: [seg('s1', 'n1', 'n2')],
        problems: []
      }
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'branch-single')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('分支点 A')
    expect(hit!.level).toBe('warn')
  })


  it('非根分支点只有上级 + 一个下级：只有一条下级去向，仍报 branch-single', () => {
    const input = base({
      tree: {
        nodes: [
          node('n1', '接插件', 'c1'),
          node('n2', '分支点', '', '分支点 A'),
          node('n3', '分支点', '', '分支点 B'),
          node('n4', '接插件', 'c2')
        ],
        segments: [
          seg('s1', 'n1', 'n2'),
          seg('s2', 'n2', 'n3'),
          seg('s3', 'n3', 'n4')
        ],
        problems: []
      }
    })
    const hits = checkHarness(input).filter((issue) => issue.rule === 'branch-single')
    expect(hits).toHaveLength(2)
    expect(hits.every((hit) => hit.level === 'warn')).toBe(true)
    expect(hits.map((hit) => hit.title).join('\n')).toContain('分支点 A 只有 1 条下级去向')
    expect(hits.map((hit) => hit.title).join('\n')).toContain('分支点 B 只有 1 条下级去向')
  })

  it('分支点某一支走到头没有接插件：报 branch-dead', () => {
    const input = base({
      pins: [pinsOf('c1', [pin('1', 'B+')]), pinsOf('c2', [pin('1', 'B+')])],
      tree: {
        nodes: [
          node('n1', '接插件', 'c1'),
          node('n2', '分支点', '', '分支点 A'),
          node('n4', '接插件', 'c2'),
          node('n5', '分支点', '', '分支点 X'),
          node('n6', '分支点', '', '分支点 Y')
        ],
        // A 有三个方向：CN1、CN2、还有一条走 X → Y 就没下文了
        segments: [seg('s1', 'n1', 'n2'), seg('s2', 'n2', 'n4'), seg('s3', 'n2', 'n5'), seg('s4', 'n5', 'n6')],
        problems: []
      }
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'branch-dead')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('分支点 A')
    expect(hit!.title).toContain('分支点 X')
    // 结论自己带段：这条在图上要能点得出来（没孔也没台）
    expect(hit!.segments).toEqual(['s3', 's4'])
  })

  it('三支都落到接插件：两条分支规则都不报', () => {
    const input = base({
      tree: {
        nodes: [
          node('n1', '接插件', 'c1'),
          node('n2', '分支点', '', '分支点 A'),
          node('n3', '接插件', 'c2'),
          node('n4', '接插件', 'c3'),
          node('n5', '接插件', 'c4')
        ],
        segments: [seg('s1', 'n1', 'n2'), seg('s2', 'n2', 'n3'), seg('s3', 'n2', 'n4'), seg('s4', 'n2', 'n5')],
        problems: []
      }
    })
    expect(rules(input)).not.toContain('branch-dead')
    expect(rules(input)).not.toContain('branch-single')
  })

  it('标着「已用」+ 信号名，却没有一根线：报 pin-unwired', () => {
    const input = base({
      pins: [pinsOf('c1', [pin('1', 'B+'), pin('2', 'GND')]), pinsOf('c2', [pin('1', 'B+')])],
      wires: [wire('w1', 'c1', '1', 'c2', '1')]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'pin-unwired')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('CN1-2')
    expect(hit!.level).toBe('warn')
  })

  it('一根线都没有的束：不报 pin-unwired（还没开始画，不是错）', () => {
    const input = base({ wires: [] })
    expect(rules(input)).not.toContain('pin-unwired')
  })

  it('一个搭铁点压超过 6 个孔：报 gnd-crowded，记在工艺里', () => {
    const rows = Array.from({ length: 7 }, (_, index) => pin(String(index + 1), 'GND', '已用', 'gp-0001'))
    const input = base({
      connectors: [conn('c1', 'CN1', 8)],
      pins: [pinsOf('c1', rows)]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'gnd-crowded')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('gp-0001')
    expect(hit!.title).toContain('7')
    expect(hit!.family).toBe('manufacturing')
  })

  it('压在限值以内（6 个）：不报 gnd-crowded', () => {
    const rows = Array.from({ length: 6 }, (_, index) => pin(String(index + 1), 'GND', '已用', 'gp-0001'))
    const input = base({
      connectors: [conn('c1', 'CN1', 8)],
      pins: [pinsOf('c1', rows)]
    })
    expect(rules(input)).not.toContain('gnd-crowded')
  })

  /* ---------- 搭铁的固定形式（§49） ---------- */

  const groundOf = (mount: string) => ({
    id: 'gp-0001',
    code: 'G1',
    place: '左前轮罩内螺柱',
    kind: '车身搭铁',
    mount,
    remark: ''
  })

  it('快插搭铁只有 2 个孔位：压 3 根就要报', () => {
    const rows = Array.from({ length: 3 }, (_, index) => pin(String(index + 1), 'GND', '已用', 'gp-0001'))
    const input = base({
      connectors: [conn('c1', 'CN1', 8)],
      pins: [pinsOf('c1', rows)],
      wires: [],
      grounds: [groundOf('快插搭铁')]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'gnd-crowded')
    expect(hit).toBeDefined()
    expect(hit!.detail).toContain('快插搭铁')
    expect(hit!.detail).toContain('最多 2 根')
  })

  it('拧在螺纹孔里：4 根就报（丝牙浅，叠不了那么厚）', () => {
    const rows = Array.from({ length: 4 }, (_, index) => pin(String(index + 1), 'GND', '已用', 'gp-0001'))
    const input = base({
      connectors: [conn('c1', 'CN1', 8)],
      pins: [pinsOf('c1', rows)],
      grounds: [groundOf('螺纹孔搭铁')]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'gnd-crowded')
    expect(hit).toBeDefined()
    expect(hit!.detail).toContain('最多 3 根')
  })

  it('同一个螺栓上 4 根不报（螺栓搭铁能叠 6 根）', () => {
    const rows = Array.from({ length: 4 }, (_, index) => pin(String(index + 1), 'GND', '已用', 'gp-0001'))
    const input = base({
      connectors: [conn('c1', 'CN1', 8)],
      pins: [pinsOf('c1', rows)],
      grounds: [groundOf('螺栓搭铁')]
    })
    expect(rules(input)).not.toContain('gnd-crowded')
  })

  it('没填固定形式：按螺栓搭铁判，不因缺字段就报满屏', () => {
    const rows = Array.from({ length: 4 }, (_, index) => pin(String(index + 1), 'GND', '已用', 'gp-0001'))
    const input = base({
      connectors: [conn('c1', 'CN1', 8)],
      pins: [pinsOf('c1', rows)],
      grounds: [{ ...groundOf(''), mount: '' }]
    })
    expect(rules(input)).not.toContain('gnd-crowded')
  })

  /* ---------- 搭铁点当端点（§48） ---------- */

  it('导线以搭铁点为端点：不算悬空，两个地经车身是通的', () => {
    const input = base({
      pins: [pinsOf('c1', [pin('1', 'GND')]), pinsOf('c2', [pin('1', 'GND')])],
      wires: [
        wire('w1', 'c1', '1', '', '', '', 'gnd:gp-0001'),
        wire('w2', 'c2', '1', '', '', '', 'gnd:gp-0001')
      ]
    })
    expect(rules(input)).not.toContain('wire-orphan')
    // 两个 GND 孔各压在同一颗螺栓上 —— 地类网经车身穿透，不该报「断成 2 段」
    expect(rules(input)).not.toContain('net-open')
  })

  it('搭铁点只被导线指着（没孔填它）时，也接到车身上', () => {
    const input = base({
      pins: [pinsOf('c1', [pin('1', 'GND')]), pinsOf('c2', [pin('1', 'GND')])],
      wires: [
        wire('w1', 'c1', '1', '', '', '', 'gnd:gp-0009'),
        wire('w2', 'c2', '1', '', '', '', 'gnd:gp-0009')
      ]
    })
    expect(rules(input)).not.toContain('net-open')
  })

  it('导线压在螺栓上也算拥挤：6 个孔 + 1 根线 = 7', () => {
    const rows = Array.from({ length: 6 }, (_, index) => pin(String(index + 1), 'GND', '已用', 'gp-0001'))
    const input = base({
      connectors: [conn('c1', 'CN1', 8), conn('c2', 'CN2', 2)],
      pins: [pinsOf('c1', rows), pinsOf('c2', [pin('1', 'GND')])],
      wires: [wire('w9', 'c2', '1', '', '', '', 'gnd:gp-0001')],
      grounds: [
        { id: 'gp-0001', code: 'G1', place: '左前轮罩内螺柱', kind: '车身搭铁', mount: '螺栓搭铁', remark: '' }
      ]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'gnd-crowded')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('7')
    // 结论里写编号与位置，不写内部 id
    expect(hit!.title).toContain('G1 · 左前轮罩内螺柱')
    expect(hit!.pins).toContain('w9')
    expect(hit!.connectors).toEqual(['c1'])
  })
})

/**
 * 第三批：DFM（压接、端子电流、线径载流）。
 *
 * 三条都只看「这个孔自己」：孔上写了系列、线径、负载，能不能配成一套。
 * 不进连通图，所以 family 一律 manufacturing。
 */
describe('压接与载流', () => {
  /** 库里的一条端子。线径是 `mm² × 100`。 */
  const term = (code: string, series: string, lo: number, hi: number, amp: number | null = null) => ({
    code,
    name: code,
    group: 'DG',
    kind: '端子' as const,
    series,
    cavities: null,
    gender: '插座',
    wireLo: lo,
    wireHi: hi,
    currentMa: amp,
    sealing: '',
    fits: [],
    remark: ''
  })
  /** 只改一个孔的字段，别的照 base。 */
  const withPin = (over: Partial<PinRow>, terminals: ReturnType<typeof term>[]) =>
    base({
      connectors: [conn('c1', 'CN1', 4)],
      pins: [pinsOf('c1', [{ ...pin('1', 'B+'), ...over }])],
      wires: [],
      terminals
    })

  it('线径压不进这个系列：报 pin-terminal-fit（error）', () => {
    const hit = checkHarness(withPin({ terminal: '6.3', wire: 250 }, [term('DJ621-A', '6.3', 50, 100)]))
      .find((issue) => issue.rule === 'pin-terminal-fit')
    expect(hit).toBeDefined()
    expect(hit!.level).toBe('error')
    expect(hit!.family).toBe('manufacturing')
    expect(hit!.title).toContain('2.50 mm²')
    // 结论要说清库里的范围，人才知道往哪改
    expect(hit!.detail).toContain('0.50~1.00 mm²')
  })

  it('落在同系列任一件的区间里：不报（系列里有多档线径尺寸）', () => {
    const input = withPin({ terminal: '6.3', wire: 75 }, [
      term('DJ621-BIG', '6.3', 100, 150),
      term('DJ621-SMALL', '6.3', 50, 100)
    ])
    expect(rules(input)).not.toContain('pin-terminal-fit')
  })

  it('系列在库里一件都没有：不报（是库没录，不是这个孔错了）', () => {
    const input = withPin({ terminal: '9.5', wire: 250 }, [term('DJ621-A', '6.3', 50, 100)])
    expect(rules(input)).not.toContain('pin-terminal-fit')
  })

  it('负载超过端子额定电流：报 pin-terminal-amp', () => {
    const hit = checkHarness(
      withPin({ terminal: '1.5', wire: 50, currentMa: 9000 }, [term('DJ621-1.5A', '1.5', 35, 75, 8000)])
    ).find((issue) => issue.rule === 'pin-terminal-amp')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('9.0 A')
    expect(hit!.title).toContain('8.0 A')
  })

  it('端子没填额定电流：不报 pin-terminal-amp（没填不等于扛得住）', () => {
    const input = withPin({ terminal: '6.3', wire: 100, currentMa: 30000 }, [term('DJ621-A', '6.3', 50, 150)])
    expect(rules(input)).not.toContain('pin-terminal-amp')
  })

  it('负载超过线径成束载流量：报 pin-wire-amp', () => {
    // 0.75 mm² 成束 = 9.8 A；10 A 就超了
    const hit = checkHarness(withPin({ wire: 75, currentMa: 10000 }, [])).find(
      (issue) => issue.rule === 'pin-wire-amp'
    )
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('10.0 A')
    expect(hit!.title).toContain('9.8 A')
  })

  it('负载在载流量以内：不报 pin-wire-amp', () => {
    const input = withPin({ wire: 150, currentMa: 10000 }, [])
    expect(rules(input)).not.toContain('pin-wire-amp')
  })
})

/**
 * 第四批：扇出汇总（`pin-fanout-amp`）与保险丝匹配（`fuse-match`）。
 *
 * 前三批都只看「这个孔自己」。这两条顺着连通体把下游几个孔的负载加回来，
 * 再拿合计去比主干孔的线径与端子额定；保险丝则比「负载 × 1.25」与「最细导线的载流量」。
 */
describe('扇出汇总与保险丝匹配', () => {
  /** 库里的一条端子件。 */
  const part = (code: string, series: string, amp: number | null) => ({
    code,
    name: code,
    group: 'DG',
    kind: '端子' as const,
    series,
    cavities: null,
    gender: '插座',
    wireLo: 50,
    wireHi: 150,
    currentMa: amp,
    sealing: '',
    fits: [],
    remark: ''
  })

  const fuseOf = (ratingMa: number | null, code = 'F01', id = 'f-0001'): FuseRow => ({
    id,
    code,
    ratingMa,
    kind: '片式',
    upstream: 'BAT',
    place: '',
    remark: ''
  })

  /** 一个孔 + 一个并接点 + 两个下游孔：CN1-1 →(并接点 J1)→ CN2-1 / CN3-1。 */
  const star = (opts: {
    trunk: number
    branch?: number
    loads: [number, number]
    rootCurrent?: number | null
    rootTerminal?: string
    rootFuse?: string
    rootDir?: string
    terminals?: ReturnType<typeof part>[]
    fuseRatings?: (number | null)[]
    fuseRef?: string
  }): CheckInput => {
    const branch = opts.branch ?? 75
    const root: PinRow = {
      ...pin('1', 'B+'),
      wire: opts.trunk,
      terminal: opts.rootTerminal ?? '',
      fuse: opts.rootFuse ?? '',
      dir: opts.rootDir ?? '出',
      currentMa: opts.rootCurrent ?? null
    }
    const load = (ma: number): PinRow => ({ ...pin('1', 'B+'), dir: '入', wire: branch, currentMa: ma })
    return base({
      connectors: [conn('c1', 'CN1', 2), conn('c2', 'CN2', 2), conn('c3', 'CN3', 2)],
      pins: [pinsOf('c1', [root]), pinsOf('c2', [load(opts.loads[0])]), pinsOf('c3', [load(opts.loads[1])])],
      wires: [
        { ...wire('w1', 'c1', '1', '', '', '', 'n1'), wire: opts.trunk },
        { ...wire('w2', '', '', 'c2', '1', 'n1', ''), wire: branch },
        { ...wire('w3', '', '', 'c3', '1', 'n1', ''), wire: branch }
      ],
      splices: [{ id: 'n1', name: 'J1' }],
      terminals: opts.terminals ?? [],
      fuses: (opts.fuseRatings ?? []).map((rating) => fuseOf(rating))
    })
  }

  // 注意：根孔填了 fuse 时，fixture 里 fuses 要一并给出才能走到 fuse-match；
  // 只验扇出汇总的用例 rootFuse 留空、靠「唯一一个方向=出」认根。

  it('下游两个孔各 6 A / 4 A，主干 0.75 mm²：合计 10 A 超过 9.8 A，报 pin-fanout-amp', () => {
    const hit = checkHarness(star({ trunk: 75, loads: [6000, 4000] })).find(
      (issue) => issue.rule === 'pin-fanout-amp'
    )
    expect(hit).toBeDefined()
    expect(hit!.family).toBe('manufacturing')
    expect(hit!.level).toBe('warn')
    expect(hit!.title).toContain('CN1-1')
    expect(hit!.title).toContain('10.0 A')
    expect(hit!.title).toContain('9.8 A')
    // 结论里要把下游是谁列出来，人才知道这 10 A 从哪来
    expect(hit!.detail).toContain('CN2-1 6.0 A')
    expect(hit!.detail).toContain('CN3-1 4.0 A')
  })

  it('孔上只填了单支（3 A）而下游合计 10 A：提示里点出这一格算少了', () => {
    const hit = checkHarness(star({ trunk: 75, loads: [6000, 4000], rootCurrent: 3000 })).find(
      (issue) => issue.rule === 'pin-fanout-amp'
    )
    expect(hit).toBeDefined()
    expect(hit!.detail).toContain('只算了单支')
  })

  it('孔上自己填的值已经超了载流量：pin-wire-amp 报过，pin-fanout-amp 不重复报', () => {
    // 声明 12 A（已经 > 9.8 A）会被 pin-wire-amp 抓到；下游合计 10 A 是同一件事
    const input = star({ trunk: 75, loads: [6000, 4000], rootCurrent: 12000 })
    const list = rules(input)
    expect(list).toContain('pin-wire-amp')
    expect(list).not.toContain('pin-fanout-amp')
  })

  it('下游合计在载流量以内（6 A ≤ 9.8 A）：不报 pin-fanout-amp', () => {
    expect(rules(star({ trunk: 75, loads: [3000, 3000] }))).not.toContain('pin-fanout-amp')
  })

  it('下游合计超过端子额定电流（10 A > 8 A）：报 pin-fanout-amp 并点名端子', () => {
    const hit = checkHarness(
      star({ trunk: 150, loads: [6000, 4000], rootTerminal: '1.5', terminals: [part('DJ621-1.5A', '1.5', 8000)] })
    ).find((issue) => issue.rule === 'pin-fanout-amp')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('8.0 A')
    expect(hit!.title).toContain('1.5 系列端子')
  })

  it('根认不出来（没有保险丝、方向也没有唯一的「出」）：不判，不猜', () => {
    const input = star({ trunk: 75, loads: [6000, 4000], rootDir: '入' })
    expect(rules(input)).not.toContain('pin-fanout-amp')
  })

  it('下游一个电流都没填：不判（数据不全）', () => {
    const input = star({ trunk: 75, loads: [0, 0] })
    expect(rules(input)).not.toContain('pin-fanout-amp')
  })

  it('根孔填了保险丝：即使方向标「入」也认它当根', () => {
    const hit = checkHarness(
      star({ trunk: 75, loads: [6000, 4000], rootDir: '入', rootFuse: 'f-0001', fuseRatings: [null] })
    ).find((issue) => issue.rule === 'pin-fanout-amp')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('10.0 A')
  })

  /* ---------- 保险丝匹配 ---------- */

  it('保险丝 15 A 保护到一根 0.5 mm²（成束 7.7 A）：报 fuse-match，线先烧保险还没断', () => {
    const hit = checkHarness(
      star({ trunk: 100, branch: 50, loads: [3000, 2000], rootFuse: 'f-0001', fuseRatings: [15000] })
    ).find((issue) => issue.rule === 'fuse-match')
    expect(hit).toBeDefined()
    expect(hit!.family).toBe('manufacturing')
    expect(hit!.title).toContain('F01')
    expect(hit!.title).toContain('15.0 A')
    expect(hit!.title).toContain('7.7 A')
  })

  it('保险丝 15 A 对下游合计 13 A 余量不够（需 16.3 A）：报 fuse-match', () => {
    const hit = checkHarness(
      star({
        trunk: 250,
        branch: 250,
        loads: [7000, 6000],
        rootFuse: 'f-0001',
        fuseRatings: [15000]
      })
    ).find((issue) => issue.rule === 'fuse-match')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('余量不够')
    expect(hit!.title).toContain('16.3 A')
  })

  it('保险丝 10 A、最细导线 1.0 mm²（11.2 A）、负载 5 A：不报 fuse-match', () => {
    const input = star({
      trunk: 100,
      branch: 100,
      loads: [3000, 2000],
      rootFuse: 'f-0001',
      fuseRatings: [10000]
    })
    expect(rules(input)).not.toContain('fuse-match')
  })

  it('保险丝额定电流没填：不判 fuse-match', () => {
    const input = star({ trunk: 100, branch: 50, loads: [3000, 2000], rootFuse: 'f-0001', fuseRatings: [null] })
    expect(rules(input)).not.toContain('fuse-match')
  })

  it('孔上写的是保险丝编号（F01）而不是 id：照样认', () => {
    const hit = checkHarness(
      star({ trunk: 100, branch: 50, loads: [3000, 2000], rootFuse: 'F01', fuseRatings: [15000] })
    ).find((issue) => issue.rule === 'fuse-match')
    expect(hit).toBeDefined()
  })

  it('物理导线直接落在保险丝端子上：fuse-match 也纳入保护范围', () => {
    const input = base({
      connectors: [conn('c1', 'CN1', 2)],
      pins: [pinsOf('c1', [{ ...pin('1', 'B+'), dir: '入', wire: 50, currentMa: 2000 }])],
      wires: [{ ...wire('w1', '', '', 'c1', '1'), fromNode: 'fuse:f-0001:OUT', wire: 50 }],
      fuses: [fuseOf(15000)]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'fuse-match')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('7.7 A')
    expect(hit!.detail).toContain('保险丝 f-0001 OUT')
  })
})

describe('导线线径：导线表与孔位表要对得上', () => {
  const gaugeCase = (fromWire: number | null, toWire: number | null, wireGauge: number | null) =>
    base({
      pins: [
        pinsOf('c1', [{ ...pin('1', 'B+'), wire: fromWire }]),
        pinsOf('c2', [{ ...pin('1', 'B+'), wire: toWire }])
      ],
      wires: [{ ...wire('w1', 'c1', '1', 'c2', '1'), wire: wireGauge }]
    })

  it('导线表 0.75 mm²、起点孔位 1.50 mm²：报 wire-gauge-mismatch，指明哪一端', () => {
    const hit = checkHarness(gaugeCase(150, 75, 75)).find((issue) => issue.rule === 'wire-gauge-mismatch')
    expect(hit).toBeDefined()
    expect(hit!.level).toBe('warn')
    expect(hit!.title).toContain('w1')
    expect(hit!.title).toContain('0.75 mm²')
    expect(hit!.title).toContain('CN1-1')
    expect(hit!.connectors).toEqual(['c1'])
    expect(hit!.pins).toEqual(['CN1-1'])
  })

  it('两端都不同：只报一条，两端都列出来', () => {
    const list = checkHarness(gaugeCase(150, 100, 75)).filter((issue) => issue.rule === 'wire-gauge-mismatch')
    expect(list).toHaveLength(1)
    expect(list[0].connectors).toEqual(['c1', 'c2'])
    expect(list[0].pins).toEqual(['CN1-1', 'CN2-1'])
  })

  it('导线表与两端孔位一致：不报', () => {
    expect(rules(gaugeCase(75, 75, 75))).not.toContain('wire-gauge-mismatch')
  })

  it('孔位线径没填（null）：不判这一端', () => {
    expect(rules(gaugeCase(null, 75, 75))).not.toContain('wire-gauge-mismatch')
  })

  it('导线表线径没填：不判', () => {
    expect(rules(gaugeCase(150, 150, null))).not.toContain('wire-gauge-mismatch')
  })
})

describe('导线表自身：自环、重号、缺线长，以及空信号、保险丝位置', () => {
  it('一根线的起点终点是同一个孔：报 wire-self-loop', () => {
    const input = base({ wires: [wire('w1', 'c1', '1', 'c1', '1')] })
    const hit = checkHarness(input).find((issue) => issue.rule === 'wire-self-loop')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('同一个孔')
    expect(hit!.pins).toEqual(['CN1-1'])
  })

  it('起点终点是同一个并接点：也报 wire-self-loop', () => {
    const input = base({ wires: [wire('w1', '', '', '', '', 'n-0001', 'n-0001')] })
    expect(rules(input)).toContain('wire-self-loop')
  })

  it('两根线同一个线号（忽略大小写）：报 wire-no-dup，说清用了几次', () => {
    const input = base({
      wires: [
        { ...wire('w1', 'c1', '1', 'c2', '1'), no: 'W0001' },
        { ...wire('w2', 'c1', '3', 'c2', '3'), no: 'w0001' }
      ]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'wire-no-dup')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('W0001')
    expect(hit!.title).toContain('2')
  })

  it('线号互不相同：不报 wire-no-dup', () => {
    const input = base({
      wires: [
        { ...wire('w1', 'c1', '1', 'c2', '1'), no: 'W0001' },
        { ...wire('w2', 'c1', '3', 'c2', '3'), no: 'W0002' }
      ]
    })
    expect(rules(input)).not.toContain('wire-no-dup')
  })

  it('导线没填线长（null / 0）：报 wire-length-missing', () => {
    const input = base({
      wires: [
        { ...wire('w1', 'c1', '1', 'c2', '1'), lengthMm: null },
        { ...wire('w2', 'c1', '3', 'c2', '3'), lengthMm: 0 }
      ]
    })
    const list = checkHarness(input).filter((issue) => issue.rule === 'wire-length-missing')
    expect(list).toHaveLength(2)
    expect(list[0].title).toContain('没填线长')
    expect(list[0].title).toContain('w1')
  })

  it('导线线长已填：不报 wire-length-missing', () => {
    const input = base({ wires: [wire('w1', 'c1', '1', 'c2', '1')] })
    expect(rules(input)).not.toContain('wire-length-missing')
  })

  it('孔上接了线但信号名空着：报 pin-signal-empty', () => {
    const input = base({ wires: [wire('w1', 'c1', '4', 'c2', '4')] })
    const hit = checkHarness(input).find((issue) => issue.rule === 'pin-signal-empty')
    expect(hit).toBeDefined()
    expect(hit!.pins).toEqual(['CN2-4'])
  })

  it('信号名空、但没接线：不报 pin-signal-empty', () => {
    const input = base({ wires: [wire('w1', 'c1', '1', 'c2', '1')] })
    expect(rules(input)).not.toContain('pin-signal-empty')
  })

  it('挂保险丝的孔标「入」、同一回路里却有没挂保险丝的「出」孔：报 fuse-side', () => {
    const input = base({
      pins: [
        pinsOf('c1', [{ ...pin('1', 'B+'), dir: '入', fuse: 'f-0001' }]),
        pinsOf('c2', [{ ...pin('1', 'B+'), dir: '出' }])
      ],
      wires: [wire('w1', 'c1', '1', 'c2', '1')],
      fuses: [{ id: 'f-0001', code: 'F01', ratingMa: 15000, kind: '片式', upstream: 'BAT', place: '', remark: '' }]
    })
    const hit = checkHarness(input).find((issue) => issue.rule === 'fuse-side')
    expect(hit).toBeDefined()
    expect(hit!.title).toContain('F01')
    expect(hit!.title).toContain('CN2-1')
  })

  it('挂保险丝的孔本身就是「出」（配电盒那一侧）：不报 fuse-side', () => {
    const input = base({
      pins: [
        pinsOf('c1', [{ ...pin('1', 'B+'), dir: '出', fuse: 'f-0001' }]),
        pinsOf('c2', [{ ...pin('1', 'B+'), dir: '入' }])
      ],
      wires: [wire('w1', 'c1', '1', 'c2', '1')],
      fuses: [{ id: 'f-0001', code: 'F01', ratingMa: 15000, kind: '片式', upstream: 'BAT', place: '', remark: '' }]
    })
    expect(rules(input)).not.toContain('fuse-side')
  })

  it('挂保险丝的孔标「入」、回路里没有别的「出」孔（电源从对插件来）：不报 fuse-side', () => {
    const input = base({
      pins: [
        pinsOf('c1', [{ ...pin('1', 'B+'), dir: '入', fuse: 'f-0001' }]),
        pinsOf('c2', [{ ...pin('1', 'B+'), dir: '入' }])
      ],
      wires: [wire('w1', 'c1', '1', 'c2', '1')],
      fuses: [{ id: 'f-0001', code: 'F01', ratingMa: 15000, kind: '片式', upstream: 'BAT', place: '', remark: '' }]
    })
    expect(rules(input)).not.toContain('fuse-side')
  })
})
