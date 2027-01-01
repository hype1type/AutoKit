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
import { pathTouchesBoxes } from '../src/ui/orthoRoute'
import { schematicPalette } from '../src/ui/schematicStyle'
import HarnessSchematicLayer from '../src/components/harness/HarnessSchematicLayer.vue'

/** 走线必须横平竖直，且不允许同一直线上掉头（分轨平移会把掉头变成斜线）。 */
function orthogonalWithoutBacktrack(points: { x: number; y: number }[]): boolean {
  for (let i = 0; i < points.length - 1; i += 1) {
    const dx = Math.abs(points[i + 1].x - points[i].x)
    const dy = Math.abs(points[i + 1].y - points[i].y)
    if (dx > 0.5 && dy > 0.5) return false
  }
  for (let i = 1; i < points.length - 1; i += 1) {
    const a = points[i - 1]
    const b = points[i]
    const c = points[i + 1]
    const sameX = Math.abs(a.x - b.x) < 0.5 && Math.abs(b.x - c.x) < 0.5
    const sameY = Math.abs(a.y - b.y) < 0.5 && Math.abs(b.y - c.y) < 0.5
    if (sameX && (b.y - a.y) * (c.y - b.y) < -1e-6) return false
    if (sameY && (b.x - a.x) * (c.x - b.x) < -1e-6) return false
  }
  return true
}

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
    expect(w1.points[0].x).toBeCloseTo(pinA1.x, 1)
    expect(w1.points[0].y).toBeCloseTo(pinA1.y, 1)
    const last = w1.points[w1.points.length - 1]
    expect(last.x).toBeCloseTo(pinB1.x, 1)
    expect(last.y).toBeCloseTo(pinB1.y, 1)
    expect(w1.usedSegments).toEqual(['s1', 's2'])
    expect(w1.points.length).toBeGreaterThan(2)
  })

  it('并接点导线直接接到目标孔位，不绕回并接锚点分支', () => {
    const source = fixture()
    const board = buildHarnessSchematicBoard(source, {
      positions: {
        'house:cA': { x: 160, y: 180 },
        'branch:nJ': { x: 500, y: 180 },
        'house:cB': { x: 840, y: 180 },
        'house:cC': { x: 500, y: 760 },
        'house:cD': { x: 840, y: 760 },
        'splice:sp-1': { x: 720, y: 820 }
      },
      spliceAnchors: { 'sp-1': 'nJ' }
    })
    const splice = board.splices.find((item) => item.id === 'sp-1')!
    const cc = board.houses.find((item) => item.id === 'cC')!
    const pin2 = cc.pins.find((item) => item.no === '2')!
    const w5 = board.wireById.get('w5')!
    expect(w5.points[0].x).toBeCloseTo(splice.x, 1)
    expect(w5.points[0].y).toBeCloseTo(splice.y, 1)
    const last = w5.points[w5.points.length - 1]
    expect(last.x).toBeCloseTo(pin2.x, 1)
    expect(last.y).toBeCloseTo(pin2.y, 1)
    // 旧路径会先绕到上方 nJ 锚点再折返；新路径只在并接点与目标孔位附近走
    expect(Math.min(...w5.points.map((point) => point.y))).toBeGreaterThanOrEqual(pin2.y - 30)
    expect(w5.points.some((point) => Math.abs(point.x - 500) < 1 && Math.abs(point.y - 180) < 1)).toBe(false)
    expect(orthogonalWithoutBacktrack(w5.points)).toBe(true)
  })

  it('并接点接往下出线孔位时从外侧接入，不越过孔位再折返', () => {
    const board = buildHarnessSchematicBoard(fixture(), {
      positions: {
        'house:cA': { x: 160, y: 180 },
        'branch:nJ': { x: 500, y: 180 },
        'house:cB': { x: 840, y: 180 },
        'house:cC': { x: 500, y: 760 },
        'house:cD': { x: 840, y: 760 },
        'splice:sp-1': { x: 220, y: 820 }
      },
      exits: { 'house:cC': 'down' },
      spliceAnchors: { 'sp-1': 'nJ' }
    })
    const cc = board.houses.find((item) => item.id === 'cC')!
    const pin2 = cc.pins.find((item) => item.no === '2')!
    const w5 = board.wireById.get('w5')!
    expect(cc.exitSide).toBe('down')
    expect(pin2.y).toBeCloseTo(cc.y + cc.h, 1)
    const last = w5.points[w5.points.length - 1]
    expect(last.x).toBeCloseTo(pin2.x, 1)
    expect(last.y).toBeCloseTo(pin2.y, 1)
    expect(orthogonalWithoutBacktrack(w5.points)).toBe(true)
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
    // 方案 B：卡片尺寸不随方向变化，始终为自然宽高；仅端点与汇总线移到顶 / 底边
    expect(caAuto.w).toBe(caAuto.naturalW)
    expect(caAuto.h).toBe(caAuto.naturalH)
    expect(caAuto.portX).toBeCloseTo(caAuto.cx, 1)
    expect(caAuto.portY).toBeCloseTo(caAuto.y + caAuto.h + 68, 1)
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
    expect(caManual.portX).toBeCloseTo(caManual.cx, 1)
    expect(caManual.portY).toBeCloseTo(caManual.y - 68, 1)
    expect(caManual.pins[0].y).toBeCloseTo(caManual.y, 1)
    expect(cbManual.exitSide).toBe('left')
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

  it('端子线在浅 / 深色纸上都有对比底衬，双色线同时画第二色虚线', () => {
    const source = fixture()
    const w1 = source.wires.find((item) => item.id === 'w1')!
    w1.color = '白'
    w1.color2 = ''
    const w2 = source.wires.find((item) => item.id === 'w2')!
    w2.color = '白'
    w2.color2 = '黑'
    const board = buildHarnessSchematicBoard(source)
    const frame = diagramFrameOf(board.bounds)

    const light = mount(HarnessSchematicLayer, { props: { board, frame, dark: false } })
    const lightPal = schematicPalette(false)
    expect(light.findAll('.hsl-terminal-halo')).toHaveLength(light.findAll('.hsl-terminal').length)
    const whiteTerminal = light.find('.hsl-terminal[data-wire-id="w1"]')
    expect(whiteTerminal.exists()).toBe(true)
    expect(whiteTerminal.find('.hsl-terminal-halo').attributes('stroke')).toBe(lightPal.borderStrong)
    expect(whiteTerminal.findAll('line').some((line) => line.attributes('stroke') === '#ffffff')).toBe(true)
    const dualTerminal = light.find('.hsl-terminal[data-wire-id="w2"]')
    expect(dualTerminal.find('line[stroke-dasharray="7 6"]').attributes('stroke')).toBe('#1f2430')

    const dark = mount(HarnessSchematicLayer, { props: { board, frame, dark: true } })
    expect(dark.find('.hsl-terminal-halo').attributes('stroke')).toBe(schematicPalette(true).borderStrong)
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

  it('横向连到接插件背面时沿符号外缘拐一小段，不从接插件卡片中穿过', () => {
    const source = fixture()
    const board = buildHarnessSchematicBoard(source, {
      exits: { 'house:cA': 'left' },
      positions: {
        'house:cA': { x: 200, y: 320 },
        'branch:nJ': { x: 560, y: 320 },
        'house:cB': { x: 760, y: 120 },
        'house:cC': { x: 760, y: 520 },
        'house:cD': { x: 1000, y: 320 }
      }
    })
    const edge = board.edges.find((item) => item.id === 's1')!
    expect(orthogonalWithoutBacktrack(edge.points)).toBe(true)
    for (let i = 0; i + 1 < edge.points.length; i += 1) {
      const a = edge.points[i]
      const b = edge.points[i + 1]
      for (const t of [0.25, 0.5, 0.75]) {
        const px = a.x + (b.x - a.x) * t
        const py = a.y + (b.y - a.y) * t
        for (const house of board.houses) {
          const inside = px > house.x && px < house.x + house.w && py > house.y && py < house.y + house.h
          expect(inside).toBe(false)
        }
      }
    }
    // 不再是穿过卡片的一条直线，而是绕到卡片外缘的小拐线。
    expect(edge.points.length).toBeGreaterThan(2)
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

  it('单线追踪经过并接点时，隐藏其余 / 只留端点模式下并接点仍显示且只保留一套', async () => {
    const board = buildHarnessSchematicBoard(fixture())
    const frame = diagramFrameOf(board.bounds)
    const wrapper = mount(HarnessSchematicLayer, {
      props: { board, frame, selectedWireId: 'w4', wireMode: 'hide' }
    })
    await nextTick()
    const splice = wrapper.find('.hsl-splice[data-node="splice:sp-1"]')
    expect(splice.exists()).toBe(true)
    expect(splice.attributes('opacity')).toBe('1')

    await wrapper.setProps({ wireMode: 'solo' })
    await nextTick()
    const soloSplice = wrapper.find('.hsl-splice[data-node="splice:sp-1"]')
    expect(soloSplice.exists()).toBe(true)
    expect(soloSplice.attributes('opacity')).toBe('1')
    // 只留端点模式给其它节点画的是圆点标记；并接点已显示完整卡片，不能再叠一个重复标记
    expect(wrapper.find('.hsl-solo-markers').text()).not.toContain('SP1')
  })

  it('上 / 下出线时卡片不旋转，尺寸与行布局不变，只有端点移到顶 / 底边、端子线竖直', () => {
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
    // 方案 B：四向共用同一张卡片，宽高始终是自然尺寸，符号不做任何旋转
    expect([cA.w, cA.h]).toEqual([cA.naturalW, cA.naturalH])
    expect([cB.w, cB.h]).toEqual([cB.naturalW, cB.naturalH])
    const houseA = wrapper.find('.hsl-house[data-node="house:cA"]')
    expect(houseA.attributes('data-exit')).toBe('up')
    expect(houseA.find('.hsl-house-symbol').attributes('transform')).toBeUndefined()
    // 孔位端点沿顶 / 底边均布：不同 x、同一 y；端子线竖直从边缘到顶 / 底汇总线
    const usedA = cA.pins.filter((pin) => pin.used)
    expect(new Set(usedA.map((pin) => pin.x)).size).toBe(usedA.length)
    expect(new Set(usedA.map((pin) => pin.y)).size).toBe(1)
    expect(usedA[0].y).toBeCloseTo(cA.y, 1)
    expect(usedA[0].railY).toBeCloseTo(cA.y - 68, 1)
    const usedB = cB.pins.filter((pin) => pin.used)
    expect(usedB[0].y).toBeCloseTo(cB.y + cB.h, 1)
    expect(usedB[0].railY).toBeCloseTo(cB.y + cB.h + 68, 1)
    // 端子线标注沿竖直方向旋转
    const verticalSpecs = wrapper.findAll('.hsl-terminal-spec.vertical')
    expect(verticalSpecs.length).toBeGreaterThanOrEqual(2)
    expect(verticalSpecs[0].attributes('transform')).toMatch(/^rotate\(-90 /)
    // 汇总线横跨到最外侧端子线 / 端口为止，不再向两端多留多余线头
    const railA = wrapper.find('.hsl-summary-rail[data-node="house:cA"]')
    expect(railA.attributes('y1')).toBe(railA.attributes('y2'))
    expect(railA.attributes('x1')).not.toBe(railA.attributes('x2'))
    const railXs = [cA.portX, ...usedA.map((pin) => pin.railX)]
    expect(Number(railA.attributes('x1'))).toBeCloseTo(Math.min(...railXs), 1)
    expect(Number(railA.attributes('x2'))).toBeCloseTo(Math.max(...railXs), 1)
    const railB = wrapper.find('.hsl-summary-rail[data-node="house:cB"]')
    const usedBxs = usedB.map((pin) => pin.railX)
    const railBxs = [cB.portX, ...usedBxs]
    expect(Number(railB.attributes('x1'))).toBeCloseTo(Math.min(...railBxs), 1)
    expect(Number(railB.attributes('x2'))).toBeCloseTo(Math.max(...railBxs), 1)
    expect(houseA.findAll('.hsl-pin-row')).toHaveLength(4)
    expect(houseA.findAll('.hsl-endpoint')).toHaveLength(4)
  })

  it('表头清楚标注完整型号与公母头徽标', () => {
    const board = buildHarnessSchematicBoard(fixture())
    const frame = diagramFrameOf(board.bounds)
    const wrapper = mount(HarnessSchematicLayer, { props: { board, frame } })
    const ca = wrapper.find('.hsl-house[data-node="house:cA"]').html()
    expect(ca).toContain('公头')
    expect(ca).toContain('型号 CA-01-MODEL')
    expect(ca).toContain('防呆 A')
    // 每行只在边缘有一组彩色端点，不再卡片内重复画一套线色圆点
    const caHouse = wrapper.find('.hsl-house[data-node="house:cA"]')
    expect(caHouse.findAll('circle').length).toBe(caHouse.findAll('circle.hsl-endpoint').length)
    const cb = wrapper.find('.hsl-house[data-node="house:cB"]').html()
    expect(cb).toContain('母头')
    expect(cb).toContain('锁扣 左')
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
    // 并轨偏移后的追踪线同样不能接触任何接插件卡片。
    const boxes = board.houses.map((house) => ({
      x1: house.x,
      y1: house.y,
      x2: house.x + house.w,
      y2: house.y + house.h
    }))
    for (const leg of legs) {
      const pts = leg
        .find('polyline')
        .attributes('points')!
        .trim()
        .split(/\s+/)
        .map((pair) => {
          const [x, y] = pair.split(',').map(Number)
          return { x, y }
        })
      expect(pathTouchesBoxes(pts, boxes), `追踪线 ${leg.attributes('data-wire')}`).toBe(false)
    }
  })
})

describe('走线不得接触接插件矩形', () => {
  const boxesOf = (board: ReturnType<typeof buildHarnessSchematicBoard>) =>
    board.houses.map((house) => ({
      x1: house.x,
      y1: house.y,
      x2: house.x + house.w,
      y2: house.y + house.h
    }))

  function expectAllRoutesSafe(board: ReturnType<typeof buildHarnessSchematicBoard>, label: string) {
    const boxes = boxesOf(board)
    for (const edge of board.edges) {
      expect(pathTouchesBoxes(edge.points, boxes), `${label} 边 ${edge.id}`).toBe(false)
    }
    for (const wire of board.wirePaths) {
      expect(pathTouchesBoxes(wire.points, boxes), `${label} 导线 ${wire.wireId}`).toBe(false)
    }
    for (const link of board.bundlePortLinks) {
      expect(pathTouchesBoxes(link.points, boxes), `${label} 出线口连线 ${link.id}`).toBe(false)
    }
  }

  it('原理图视角与束线图视角：所有束边、单线路径、出线口连线都不穿/不贴/不擦接插件', () => {
    const custom = {
      positions: {
        'house:cA': { x: 100, y: 400 },
        'branch:nJ': { x: 300, y: 400 },
        'house:cC': { x: 600, y: 400 },
        'house:cB': { x: 900, y: 400 },
        'house:cD': { x: 600, y: 760 }
      },
      exits: { 'house:cA': 'up' as const, 'house:cC': 'left' as const }
    }
    for (const viewMode of ['schematic', 'bundle'] as const) {
      expectAllRoutesSafe(buildHarnessSchematicBoard(fixture(), { viewMode }), `${viewMode} auto`)
      expectAllRoutesSafe(buildHarnessSchematicBoard(fixture(), { viewMode, ...custom }), `${viewMode} custom`)
    }
  })

  it('斜线样式遇到接插件阻挡时也必须退回正交避障，不能直线穿卡', () => {
    const board = buildHarnessSchematicBoard(fixture(), {
      linkStyle: 'diagonal',
      positions: {
        'branch:nJ': { x: 100, y: 400 },
        'house:cA': { x: 500, y: 400 },
        'house:cB': { x: 900, y: 400 },
        'house:cC': { x: 900, y: 760 },
        'house:cD': { x: 1200, y: 400 }
      }
    })
    expectAllRoutesSafe(board, 'diagonal')
    const crossing = board.edges.find((edge) => edge.fromKey === 'branch:nJ' && edge.toKey === 'house:cB')!
    expect(crossing.points.some((point) => Math.abs(point.y - 400) > 20)).toBe(true)
  })

  it('束线图单线追踪只从卡片边缘出线口走线，不从卡片内部孔格穿出', () => {
    const board = buildHarnessSchematicBoard(fixture(), {
      viewMode: 'bundle',
      positions: {
        'house:cA': { x: 100, y: 400 },
        'branch:nJ': { x: 300, y: 400 },
        'house:cC': { x: 600, y: 400 },
        'house:cB': { x: 900, y: 400 },
        'house:cD': { x: 600, y: 760 }
      }
    })
    expectAllRoutesSafe(board, 'bundle')
    // 束线图里孔号格在卡片内部，导线路径的接插件端必须落在卡片边缘出线口，而不是内部孔格。
    for (const wire of board.wirePaths) {
      for (const [role, end] of [
        ['from', wire.from],
        ['to', wire.to]
      ] as const) {
        if (end.kind !== 'pin') continue
        const house = board.houses.find((item) => item.key === end.nodeKey)!
        const endpoint = role === 'from' ? wire.points[0] : wire.points[wire.points.length - 1]
        expect(endpoint.x, `${wire.wireId} 接插件端 x`).toBeCloseTo(house.portX, 1)
        expect(endpoint.y, `${wire.wireId} 接插件端 y`).toBeCloseTo(house.portY, 1)
      }
    }
  })

  it('分支点按相邻接插件方位分配四向接入：竖向排布竖着进出、横向排布横着进出', () => {
    const board = buildHarnessSchematicBoard(fixture(), {
      positions: {
        'branch:nJ': { x: 400, y: 300 },
        'house:cC': { x: 400, y: 60 },
        'house:cB': { x: 400, y: 560 },
        'house:cA': { x: 80, y: 300 },
        'house:cD': { x: 760, y: 300 }
      }
    })
    const branch = board.branches.find((item) => item.id === 'nJ')!
    const edge = (id: string) => board.edges.find((item) => item.id === id)!
    const nearBranch = (id: string): { points: { x: number; y: number }[]; index: number } => {
      const points = edge(id).points
      const first = points[0]
      const last = points[points.length - 1]
      const atStart = Math.hypot(first.x - branch.x, first.y - branch.y) <= Math.hypot(last.x - branch.x, last.y - branch.y)
      return atStart ? { points, index: 0 } : { points, index: points.length - 1 }
    }
    for (const [id, orientation] of [
      ['s3', 'vertical'],
      ['s2', 'vertical'],
      ['s1', 'horizontal'],
      ['s4', 'horizontal']
    ] as const) {
      const { points, index } = nearBranch(id)
      const next = points[index === 0 ? 1 : index - 1]
      const tip = points[index]
      if (orientation === 'vertical') {
        expect(Math.abs(tip.x - next.x), `${id} 接入分支点应为竖段`).toBeLessThan(0.5)
        expect(Math.abs(tip.y - next.y), `${id} 接入分支点应为竖段`).toBeGreaterThan(0)
      } else {
        expect(Math.abs(tip.y - next.y), `${id} 接入分支点应为横段`).toBeLessThan(0.5)
        expect(Math.abs(tip.x - next.x), `${id} 接入分支点应为横段`).toBeGreaterThan(0)
      }
    }
    // 上下两条接入前应处在分支点的同一竖线附近，左右两条应处在同一横线附近。
    for (const id of ['s2', 's3']) {
      const tip = nearBranch(id)
      const near = tip.points[tip.index === 0 ? 1 : tip.index - 1]
      expect(Math.abs(near.x - branch.x), `${id} 竖直接入 x`).toBeLessThan(0.5)
    }
    for (const id of ['s1', 's4']) {
      const tip = nearBranch(id)
      const near = tip.points[tip.index === 0 ? 1 : tip.index - 1]
      expect(Math.abs(near.y - branch.y), `${id} 横向接入 y`).toBeLessThan(0.5)
    }
  })
})