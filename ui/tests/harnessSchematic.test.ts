import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'

import type { ConnectorRow, PinRow, PinSetRow, TreeDoc, WireRow } from '../src/api/harness'
import {
  buildHarnessSchematicBoard,
  harnessBoardLayoutKey,
  normalizeHarnessBoardLayout,
  schematicWireTrace
} from '../src/ui/harnessBoard/schematicModel'
import { diagramFrameOf } from '../src/ui/harnessBoard/diagramDocument'
import HarnessSchematicLayer from '../src/components/harness/HarnessSchematicLayer.vue'

function connector(id: string, code: string, name: string, extra: Partial<ConnectorRow> = {}): ConnectorRow {
  return {
    id,
    code,
    name,
    deviceId: '',
    role: '',
    model: `${code}-MODEL`,
    cavities: 4,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: '',
    ...extra
  }
}

function pinRow(no: string, extra: Partial<PinRow> = {}): PinRow {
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
    deviceId: '',
    devicePort: '',
    remark: '',
    ...extra
  }
}

function pinSet(connectorId: string, rows: PinRow[]): PinSetRow {
  return { connector: connectorId, configs: { 标准: rows } }
}

function wireRow(id: string, no: string, extra: Partial<WireRow> = {}): WireRow {
  return {
    id,
    no,
    fromConnector: '',
    fromPin: '',
    fromNode: '',
    toConnector: '',
    toPin: '',
    toNode: '',
    wire: 100,
    color: '红',
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments: [],
    remark: '',
    ...extra
  }
}

function fixture() {
  const connectors = [
    connector('cA', 'CA-01', '电源', { role: '插头', pinMap: 'A' }),
    connector('cB', 'CB-01', '前灯', { role: '插座', latch: '左' }),
    connector('cC', 'CC-01', '尾灯'),
    connector('cD', 'CD-01', '仪表')
  ]
  const pins: PinSetRow[] = [
    pinSet('cA', [
      pinRow('1', { state: '已用', signal: '30', terminal: 'T1', wire: 100 }),
      pinRow('2', { state: '已用', signal: '15', wire: 75 }),
      pinRow('3'),
      pinRow('4')
    ]),
    pinSet('cB', [
      pinRow('1', { state: '已用', signal: '30', wire: 100 }),
      pinRow('2', { state: '已用', signal: '31', wire: 100 }),
      pinRow('3'),
      pinRow('4')
    ]),
    pinSet('cC', [
      pinRow('1', { state: '已用', signal: '15', wire: 75 }),
      pinRow('2', { state: '已用', signal: '31', wire: 75 }),
      pinRow('3'),
      pinRow('4', { state: '空置' })
    ]),
    pinSet('cD', [
      pinRow('1', { state: '已用', signal: '31', wire: 75 }),
      pinRow('2'),
      pinRow('3'),
      pinRow('4')
    ])
  ]
  const tree: TreeDoc = {
    nodes: [
      { id: 'nA', kind: '接插件', connector: 'cA', name: '电源 1', remark: '', coord: '' },
      { id: 'nJ', kind: '分支点', connector: '', name: '分支点 A', remark: '主分支', coord: '' },
      { id: 'nB', kind: '接插件', connector: 'cB', name: '前灯 1', remark: '', coord: '' },
      { id: 'nC', kind: '接插件', connector: 'cC', name: '尾灯 1', remark: '', coord: '' },
      { id: 'nD', kind: '接插件', connector: 'cD', name: '仪表 1', remark: '', coord: '' }
    ],
    segments: [
      { id: 's1', from: 'nA', to: 'nJ', lengthMm: 600, lengthSrc: '图纸', wrap: '胶带' },
      { id: 's2', from: 'nJ', to: 'nB', lengthMm: 420, lengthSrc: '图纸', wrap: '胶带' },
      { id: 's3', from: 'nJ', to: 'nC', lengthMm: 380, lengthSrc: '图纸', wrap: '胶带' },
      { id: 's4', from: 'nJ', to: 'nD', lengthMm: 260, lengthSrc: '图纸', wrap: '胶带' }
    ],
    problems: []
  }
  const wires: WireRow[] = [
    wireRow('w1', 'W1', {
      fromConnector: 'cA',
      fromPin: '1',
      toConnector: 'cB',
      toPin: '1'
    }),
    wireRow('w2', 'W2', {
      fromConnector: 'cA',
      fromPin: '2',
      toConnector: 'cC',
      toPin: '1',
      color: '蓝',
      color2: '白',
      wire: 75
    }),
    wireRow('w3', 'W3', {
      fromConnector: 'cD',
      fromPin: '1',
      toNode: 'sp-1'
    }),
    wireRow('w4', 'W4', {
      fromConnector: 'cB',
      fromPin: '2',
      toNode: 'sp-1'
    }),
    wireRow('w5', 'W5', {
      fromNode: 'sp-1',
      toConnector: 'cC',
      toPin: '2'
    }),
    // 两端都落在分支点上的线：追踪单线时不能被当成并接点把两根线串起来。
    wireRow('w6', 'W6', {
      fromConnector: 'cA',
      fromPin: '3',
      toNode: 'nJ'
    }),
    wireRow('w7', 'W7', {
      fromConnector: 'cD',
      fromPin: '2',
      toNode: 'nJ'
    }),
    wireRow('w8', 'W8', {
      fromConnector: 'cA',
      fromPin: '4',
      toNode: 'gnd:G1'
    }),
    wireRow('w9', 'W9', {
      fromConnector: 'cB',
      fromPin: '3'
    })
  ]
  const splices = [{ id: 'sp-1', name: 'SP1' }]
  return { connectors, pins, tree, wires, splices }
}

describe('原理图式线束图模型', () => {
  it('接插件按原理图符号输出全孔位，保留公母 / 防呆与孔内线号信息', () => {
    const source = fixture()
    const board = buildHarnessSchematicBoard(source)

    const ca = board.houses.find((item) => item.id === 'cA')!
    const cb = board.houses.find((item) => item.id === 'cB')!
    const cc = board.houses.find((item) => item.id === 'cC')!
    expect(ca.key).toBe('house:cA')
    expect(ca.gender).toBe('male')
    expect(ca.pinMap).toBe('A')
    expect(cb.gender).toBe('female')
    expect(cb.latch).toBe('左')
    expect(ca.pins).toHaveLength(4)
    expect(ca.pins.find((pin) => pin.no === '1')?.wireNo).toBe('W1')
    expect(ca.pins.find((pin) => pin.no === '1')?.signal).toBe('30')
    expect(ca.pins.find((pin) => pin.no === '1')?.terminal).toBe('T1')
    expect(ca.pins.find((pin) => pin.no === '1')?.color).toBe('红')
    // 空置孔不折叠：仍保留在孔位表里
    expect(cc.pins).toHaveLength(4)
    expect(cc.pins.find((pin) => pin.no === '4')).toMatchObject({ used: false, wireNo: '' })
    expect(board.edges.map((edge) => edge.id)).toEqual(['s1', 's2', 's3', 's4'])
    expect(board.runs).toBe(board.edges)
  })

  it('默认整束视图有束边与端子线；导线路径从孔位沿束中心线走到另一端', () => {
    const source = fixture()
    const board = buildHarnessSchematicBoard(source)
    const w1 = board.wireById.get('w1')!
    expect(w1).toBeDefined()
    expect(w1.from.kind).toBe('pin')
    expect(w1.to.kind).toBe('pin')
    const ca = board.houses.find((item) => item.id === 'cA')!
    const cb = board.houses.find((item) => item.id === 'cB')!
    const pinA1 = ca.pins.find((pin) => pin.no === '1')!
    const pinB1 = cb.pins.find((pin) => pin.no === '1')!
    expect(w1.points[0]).toEqual({ x: pinA1.x, y: pinA1.y })
    const last = w1.points[w1.points.length - 1]
    expect(last.x).toBeCloseTo(pinB1.x, 1)
    expect(last.y).toBeCloseTo(pinB1.y, 1)
    expect(w1.usedSegments).toEqual(['s1', 's2'])
    expect(w1.points.length).toBeGreaterThan(2)
  })

  it('位置覆盖与并接锚点会进入版面，并可归一化保存', () => {
    const source = fixture()
    const custom = buildHarnessSchematicBoard(source, {
      positions: {
        'house:cA': { x: 900, y: 480 },
        'branch:nJ': { x: 560, y: 360 },
        'splice:sp-1': { x: 640, y: 520 },
        'ground:G1': { x: 1200, y: 600 },
        'float:w9:to': { x: 120, y: 80 }
      },
      spliceAnchors: { 'sp-1': 'nA' }
    })
    const ca = custom.houses.find((item) => item.id === 'cA')!
    expect([ca.cx, ca.cy]).toEqual([900, 480])
    expect([ca.x, ca.y]).toEqual([900 - ca.w / 2, 480 - ca.h / 2])
    expect(custom.branches.find((item) => item.id === 'nJ')).toMatchObject({ x: 560, y: 360 })
    const splice = custom.splices.find((item) => item.id === 'sp-1')!
    expect(splice.anchorNodeId).toBe('nA')
    expect(splice.at).toBe('CA-01')
    expect([splice.x, splice.y]).toEqual([640, 520])
    expect(custom.grounds.find((item) => item.ref === 'G1')).toMatchObject({ x: 1200, y: 600 })
    expect(custom.floats.find((item) => item.key === 'float:w9:to')).toMatchObject({ x: 120, y: 80 })

    expect(harnessBoardLayoutKey('h1')).toBe('harness-board-layout-v2:h1')
    expect(
      normalizeHarnessBoardLayout({
        positions: {
          'house:cA': { x: 10, y: 20 },
          bad: { x: 'oops', y: 1 },
          nope: null
        },
        spliceAnchors: { 'sp-1': 'nA', ignored: 123 }
      })
    ).toEqual({
      positions: { 'house:cA': { x: 10, y: 20 } },
      spliceAnchors: { 'sp-1': 'nA' }
    })
  })

  it('接插件出线方向按邻居位置四向自动判定，手动覆盖优先且可归一化', () => {
    const source = fixture()
    const spread = {
      'house:cA': { x: 500, y: 160 },
      'branch:nJ': { x: 500, y: 760 },
      'house:cB': { x: 100, y: 1100 },
      'house:cC': { x: 900, y: 1100 },
      'house:cD': { x: 1500, y: 1100 },
      'splice:sp-1': { x: 1500, y: 1300 },
      'ground:G1': { x: 1500, y: 1450 }
    }
    const auto = buildHarnessSchematicBoard(source, { positions: spread })
    const caAuto = auto.houses.find((item) => item.id === 'cA')!
    expect(caAuto.exitSide).toBe('down')
    expect(caAuto.vertical).toBe(true)
    // 竖放：包围盒宽高互换，孔位成列、端子线竖直，汇总线在底部外侧
    expect(caAuto.w).toBe(caAuto.naturalH)
    expect(caAuto.h).toBe(caAuto.naturalW)
    expect(caAuto.portX).toBeCloseTo(caAuto.cx, 1)
    expect(caAuto.portY).toBeCloseTo(caAuto.y + caAuto.h + 96, 1)
    const caPins = caAuto.pins.filter((pin) => pin.used)
    expect(new Set(caPins.map((pin) => pin.y)).size).toBe(1)
    expect(caPins[0].y).toBeCloseTo(caAuto.y + caAuto.h, 1)
    expect(caPins[0].railY).toBeCloseTo(caAuto.portY, 1)
    expect(caPins[0].x).not.toBeCloseTo(caPins[1].x, 1)

    const manual = buildHarnessSchematicBoard(source, {
      positions: spread,
      exits: { 'house:cA': 'up', 'house:cB': 'left' }
    })
    const caManual = manual.houses.find((item) => item.id === 'cA')!
    const cbManual = manual.houses.find((item) => item.id === 'cB')!
    expect(caManual.exitSide).toBe('up')
    expect(caManual.vertical).toBe(true)
    expect(caManual.portX).toBeCloseTo(caManual.cx, 1)
    expect(caManual.portY).toBeCloseTo(caManual.y - 96, 1)
    expect(caManual.pins[0].y).toBeCloseTo(caManual.y, 1)
    expect(cbManual.exitSide).toBe('left')
    expect(cbManual.vertical).toBe(false)
    expect(cbManual.leadSide).toBe('left')

    const normalized = normalizeHarnessBoardLayout({
      exits: { 'house:cA': 'up', 'house:cB': 'bad', bad: 3 }
    })
    expect(normalized.exits).toEqual({ 'house:cA': 'up' })
    expect(normalizeHarnessBoardLayout({ exits: { bad: 'sideways' } })).toEqual({
      positions: {},
      spliceAnchors: {}
    })
  })

  it('单线追踪沿并接点扩展到同一电气网络的所有终点，不把树节点当并接点', () => {
    const source = fixture()
    const board = buildHarnessSchematicBoard(source)
    const trace = schematicWireTrace(board, 'w4')!
    expect(trace).not.toBeNull()
    expect(new Set(trace.wireIds)).toEqual(new Set(['w3', 'w4', 'w5']))
    expect(trace.junctionKeys).toContain('splice:sp-1')
    expect(trace.endpointPinKeys).toContain('house:cB#2')
    expect(trace.endpointPinKeys).toContain('house:cC#2')
    expect(trace.endpointPinKeys).toContain('house:cD#1')
    expect(trace.legs).toHaveLength(3)

    const branchTrace = schematicWireTrace(board, 'w6')!
    expect(branchTrace.wireIds).toEqual(['w6'])

    const groundTrace = schematicWireTrace(board, 'w8')!
    expect(groundTrace.endpointNodeKeys).toContain('ground:G1')
    const floatTrace = schematicWireTrace(board, 'w9')!
    expect(floatTrace.endpointNodeKeys).toContain('float:w9:to')
  })
})

describe('原理图式线束图层', () => {
  function mountLayer(extra: Record<string, unknown> = {}) {
    const board = buildHarnessSchematicBoard(fixture())
    const frame = diagramFrameOf(board.bounds)
    return mount(HarnessSchematicLayer, {
      props: {
        board,
        frame,
        ...extra
      }
    })
  }

  it('显示全孔位、公母、防呆与端子线，默认保留束边', () => {
    const wrapper = mountLayer()
    const html = wrapper.html()
    expect(html).toContain('CA-01')
    expect(html).toContain('公')
    expect(html).toContain('防呆 A')
    expect(html).toContain('W1')
    // 孔里展示端子代号（signal 字段）
    expect(html).toContain('>30<')
    expect(wrapper.findAll('.hsl-pin-row')).toHaveLength(16)
    expect(wrapper.findAll('.hsl-terminal').length).toBeGreaterThan(0)
    expect(wrapper.find('.hsl-edges').exists()).toBe(true)

    // 接插件行字段顺序与原理图一致：孔号 → 信号 → 线号
    const rowHtml = wrapper.findAll('.hsl-pin-row')[0].html()
    expect(rowHtml.indexOf('>1<')).toBeGreaterThan(-1)
    expect(rowHtml.indexOf('>1<')).toBeLessThan(rowHtml.indexOf('>30<'))
    expect(rowHtml.indexOf('>30<')).toBeLessThan(rowHtml.indexOf('>W1<'))

    // 端子线上标线径和颜色（单色 / 双色）
    expect(html).toContain('1mm² 红')
    expect(html).toContain('0.75mm² 蓝/白')
  })

  it('束级走线会绕开其它接插件矩形（正交避障）', () => {
    const source = fixture()
    const custom = buildHarnessSchematicBoard(source, {
      positions: {
        'house:cA': { x: 100, y: 400 },
        'branch:nJ': { x: 300, y: 400 },
        'house:cC': { x: 600, y: 400 },
        'house:cB': { x: 900, y: 400 },
        'house:cD': { x: 600, y: 760 }
      }
    })
    const auto = buildHarnessSchematicBoard(fixture())
    for (const board of [auto, custom]) {
      for (const edge of board.edges) {
        for (let i = 0; i + 1 < edge.points.length; i += 1) {
          const a = edge.points[i]
          const b = edge.points[i + 1]
          // 取线段上不止中点：按端点覆盖检查（正交段沿 x 或 y 扫描几个采样点）
          for (const t of [0.25, 0.5, 0.75]) {
            const px = a.x + (b.x - a.x) * t
            const py = a.y + (b.y - a.y) * t
            for (const house of board.houses) {
              if (house.key === edge.fromKey || house.key === edge.toKey) continue
              const inside = px > house.x && px < house.x + house.w && py > house.y && py < house.y + house.h
              expect(inside).toBe(false)
            }
          }
        }
      }
    }
  })

  it('选中单线时隐藏总线，三种单线显示模式生效，双色线用双色虚线', async () => {
    const board = buildHarnessSchematicBoard(fixture())
    const frame = diagramFrameOf(board.bounds)
    const wrapper = mount(HarnessSchematicLayer, {
      props: { board, frame, selectedWireId: 'w2', wireMode: 'faint' }
    })
    await nextTick()
    expect(wrapper.find('.hsl-edges').exists()).toBe(false)
    expect(wrapper.findAll('.hsl-trace-leg')).toHaveLength(1)
    expect(wrapper.findAll('.hsl-trace-leg polyline[stroke-dasharray]')).toHaveLength(2)
    // 极浅淡显：无关接插件仍在，透明到很浅
    expect(wrapper.findAll('.hsl-house')).toHaveLength(4)
    const dimmed = wrapper.findAll('.hsl-house.dimmed')
    expect(dimmed.length).toBeGreaterThan(0)
    expect(dimmed[0].attributes('opacity')).toBe('0.07')

    await wrapper.setProps({ wireMode: 'hide' })
    await nextTick()
    expect(wrapper.findAll('.hsl-house').length).toBeLessThan(4)

    await wrapper.setProps({ wireMode: 'solo' })
    await nextTick()
    expect(wrapper.findAll('.hsl-house')).toHaveLength(0)
    expect(wrapper.find('.hsl-solo-markers').exists()).toBe(true)
    expect(wrapper.findAll('.hsl-trace-leg')).toHaveLength(1)
  })

  it('上 / 下出线时接插件竖放，孔位成列、端子线竖直、文字随符号旋转', () => {
    const board = buildHarnessSchematicBoard(fixture(), {
      exits: { 'house:cA': 'up', 'house:cB': 'down' }
    })
    const frame = diagramFrameOf(board.bounds)
    const wrapper = mount(HarnessSchematicLayer, {
      props: { board, frame }
    })
    const cA = board.houses.find((item) => item.id === 'cA')!
    const cB = board.houses.find((item) => item.id === 'cB')!
    expect(cA.exitSide).toBe('up')
    expect(cB.exitSide).toBe('down')
    expect(cA.vertical).toBe(true)
    expect(cB.vertical).toBe(true)
    // 孔位改为竖列（同一 x 上的孔线），端子线竖直从边缘到顶 / 底汇总线
    const usedA = cA.pins.filter((pin) => pin.used)
    expect(new Set(usedA.map((pin) => pin.x)).size).toBe(usedA.length)
    expect(new Set(usedA.map((pin) => pin.y)).size).toBe(1)
    expect(usedA[0].y).toBeCloseTo(cA.y, 1)
    expect(usedA[0].railY).toBeCloseTo(cA.y - 96, 1)
    const usedB = cB.pins.filter((pin) => pin.used)
    expect(usedB[0].y).toBeCloseTo(cB.y + cB.h, 1)
    expect(usedB[0].railY).toBeCloseTo(cB.y + cB.h + 96, 1)

    // 符号本体旋转 -90°，孔位 / 表头等文字随符号一起转向
    const houseA = wrapper.find('.hsl-house[data-node="house:cA"]')
    expect(houseA.attributes('data-vertical')).toBe('true')
    expect(houseA.find('.hsl-house-symbol').attributes('transform')).toBe(`translate(0 ${cA.h}) rotate(-90)`)
    // 端子线标注也竖排旋转
    const verticalSpecs = wrapper.findAll('.hsl-terminal-spec.vertical')
    expect(verticalSpecs.length).toBeGreaterThanOrEqual(2)
    expect(verticalSpecs[0].attributes('transform')).toMatch(/^rotate\(-90 /)
    // 汇总线改为横向（y1 === y2）
    const railA = wrapper.find('.hsl-summary-rail[data-node="house:cA"]')
    expect(railA.attributes('y1')).toBe(railA.attributes('y2'))
    expect(railA.attributes('x1')).not.toBe(railA.attributes('x2'))
  })

  it('同一电气网络追踪多根线时按束内通道并行分轨，选中线保持在中心', async () => {
    const board = buildHarnessSchematicBoard(fixture())
    const frame = diagramFrameOf(board.bounds)
    const wrapper = mount(HarnessSchematicLayer, {
      props: { board, frame, selectedWireId: 'w4', wireMode: 'faint' }
    })
    await nextTick()
    const legs = wrapper.findAll('.hsl-trace-leg')
    expect(legs).toHaveLength(3)
    const pointsOf = (wireId: string): string =>
      legs.find((leg) => leg.attributes('data-wire') === wireId)!.find('polyline').attributes('points')!
    expect(pointsOf('w4')).toBe(board.wireById.get('w4')!.points.map((p) => `${p.x},${p.y}`).join(' '))
    expect(pointsOf('w3')).not.toBe(pointsOf('w4'))
    expect(pointsOf('w5')).not.toBe(pointsOf('w4'))
    expect(pointsOf('w3')).not.toBe(pointsOf('w5'))
  })
})