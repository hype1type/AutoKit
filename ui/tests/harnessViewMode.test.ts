import { beforeEach, describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick } from 'vue'

import type { ConnectorRow, PinRow, PinSetRow, TreeDoc, WireRow } from '../src/api/harness'
import {
  harnessViewLabel,
  normalizeHarnessViewMode,
  readHarnessViewMode,
  saveHarnessViewMode
} from '../src/ui/harnessBoard/harnessViewMode'
import { buildHarnessSchematicBoard } from '../src/ui/harnessBoard/schematicModel'
import { diagramFrameOf } from '../src/ui/harnessBoard/diagramDocument'
import HarnessSchematicLayer from '../src/components/harness/HarnessSchematicLayer.vue'

function connector(id: string, code: string, name: string): ConnectorRow {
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
    remark: ''
  }
}

function pinRow(no: string, used: boolean): PinRow {
  return {
    no,
    state: used ? '已用' : '空置',
    signal: used ? '30' : '',
    code: '',
    desc: '',
    descSrc: '',
    kind: '',
    dir: '',
    currentMa: null,
    wire: used ? 100 : null,
    terminal: '',
    fuse: '',
    ground: '',
    deviceId: '',
    devicePort: '',
    remark: ''
  }
}

function pinSet(connectorId: string, rows: PinRow[]): PinSetRow {
  return { connector: connectorId, configs: { 标准: rows } }
}

function fixture() {
  const connectors = [connector('cA', 'CA-01', '电源'), connector('cB', 'CB-01', '前灯')]
  const pins: PinSetRow[] = [
    pinSet('cA', [pinRow('1', true), pinRow('2', true), pinRow('3', true), pinRow('4', true)]),
    pinSet('cB', [pinRow('1', true), pinRow('2', false)])
  ]
  const tree: TreeDoc = {
    nodes: [
      { id: 'nA', kind: '接插件', connector: 'cA', name: '电源 1', remark: '', coord: '' },
      { id: 'nJ', kind: '分支点', connector: '', name: '分支点 A', remark: '', coord: '' },
      { id: 'nB', kind: '接插件', connector: 'cB', name: '前灯 1', remark: '', coord: '' }
    ],
    segments: [
      { id: 's1', from: 'nA', to: 'nJ', lengthMm: 350, lengthSrc: '图纸', wrap: '胶带' },
      { id: 's2', from: 'nJ', to: 'nB', lengthMm: 250, lengthSrc: '图纸', wrap: '胶带' }
    ],
    problems: []
  }
  const wires: WireRow[] = [
    {
      id: 'w1',
      no: 'W1',
      fromConnector: 'cA',
      fromPin: '1',
      fromNode: '',
      toConnector: 'cB',
      toPin: '1',
      toNode: '',
      wire: 100,
      color: '红',
      color2: '',
      lengthMm: null,
      lengthSrc: '',
      group: '',
      segments: [],
      remark: ''
    }
  ]
  return { connectors, pins, tree, wires, splices: [] }
}

describe('线束图视图模式', () => {
  beforeEach(() => {
    localStorage.clear()
  })

  it('视图偏好默认原理图，非法值回退，读写 localStorage 容错', () => {
    expect(normalizeHarnessViewMode('bundle')).toBe('bundle')
    expect(normalizeHarnessViewMode('schematic')).toBe('schematic')
    expect(normalizeHarnessViewMode('other')).toBe('schematic')
    expect(normalizeHarnessViewMode(null)).toBe('schematic')
    expect(harnessViewLabel('schematic')).toBe('原理图式线束图')
    expect(harnessViewLabel('bundle')).toBe('束线图')

    expect(readHarnessViewMode()).toBe('schematic')
    saveHarnessViewMode('bundle')
    expect(localStorage.getItem('carre-harness-view-mode')).toBe('bundle')
    expect(readHarnessViewMode()).toBe('bundle')
    localStorage.setItem('carre-harness-view-mode', 'bad')
    expect(readHarnessViewMode()).toBe('schematic')
  })

  it('束线图复用现有走向树：接插件为紧凑简图，默认出线口贴合简图边缘并带出线管', () => {
    const source = fixture()
    const schematic = buildHarnessSchematicBoard(source)
    const bundle = buildHarnessSchematicBoard(source, { viewMode: 'bundle' })

    expect(schematic.viewMode).toBe('schematic')
    expect(bundle.viewMode).toBe('bundle')
    // 同一批走向树边仍留在束线图里
    expect(bundle.edges.map((edge) => edge.id)).toEqual(['s1', 's2'])
    expect(bundle.houses.map((house) => house.id)).toEqual(['cA', 'cB'])

    const a0 = schematic.houses.find((item) => item.id === 'cA')!
    const a = bundle.houses.find((item) => item.id === 'cA')!
    expect(a.w).toBe(176)
    expect(a.h).toBe(34 + 2 * 18 + 8)
    expect(a.h).toBeLessThan(a0.h)
    expect(a.headerH).toBe(34)
    expect(a.rowH).toBe(18)
    // 一行只放 1 个孔或 2 条出线，最多不接端子线
    expect(a.pins).toHaveLength(4)
    const cellW = (a.w - 16) / 2
    expect(a.pins[0].x).toBeCloseTo(a.x + 8 + cellW / 2, 2)
    expect(a.pins[1].x).toBeCloseTo(a.x + 8 + cellW * 1.5, 2)
    expect(a.pins[0].y).toBeCloseTo(a.y + a.headerH + a.rowH / 2, 2)
    expect(a.pins[2].y).toBeCloseTo(a.y + a.headerH + a.rowH * 1.5, 2)
    // 束线图孔位不连端子线：孔坐标只作简图标识，rail 全部回到端口
    for (const pin of a.pins) {
      expect(pin.railX).toBeCloseTo(a.portX, 2)
      expect(pin.railY).toBeCloseTo(a.portY, 2)
    }

    // 默认出线口位于对应边中点（不再额外留端子汇总线间距）
    const expected =
      a.exitSide === 'left'
        ? { x: a.x, y: a.cy }
        : a.exitSide === 'right'
          ? { x: a.x + a.w, y: a.cy }
          : a.exitSide === 'up'
            ? { x: a.cx, y: a.y }
            : { x: a.cx, y: a.y + a.h }
    expect(a.portX).toBeCloseTo(expected.x, 2)
    expect(a.portY).toBeCloseTo(expected.y, 2)
    const defaultPort = bundle.bundlePorts.find((port) => port.connectorId === 'cA' && port.auto)!
    expect(defaultPort.x).toBeCloseTo(a.portX, 2)
    expect(defaultPort.y).toBeCloseTo(a.portY, 2)
    expect(defaultPort.side).toBe(a.exitSide)

    // 束线主干起止点直接接在接插件简图端口上
    const edge = bundle.edges.find((item) => item.id === 's1')!
    const start = edge.points[0]
    expect(Math.abs(start.x - a.portX) + Math.abs(start.y - a.portY)).toBeLessThan(0.6)
  })

  it('束线图隐藏端子线、汇总线与孔位表，只画接插件简图与出线圆点', async () => {
    const board = buildHarnessSchematicBoard(fixture(), { viewMode: 'bundle' })
    const frame = diagramFrameOf(board.bounds)
    const wrapper = mount(HarnessSchematicLayer, {
      props: { board, frame, viewMode: 'bundle', selectedWireId: 'w1' }
    })
    await nextTick()

    expect(wrapper.find('.hsl-layer').classes()).toContain('view-bundle')
    expect(wrapper.find('.hsl-layer').attributes('data-view-mode')).toBe('bundle')
    expect(wrapper.find('.hsl-terminals').exists()).toBe(false)
    expect(wrapper.findAll('.hsl-pin-row')).toHaveLength(0)
    expect(wrapper.find('.hsl-summary-rail').exists()).toBe(false)
    expect(wrapper.findAll('.hsl-house-simple')).toHaveLength(2)
    expect(wrapper.findAll('.hsl-house').every((item) => item.attributes('data-view') === 'bundle')).toBe(true)
    // 简图只保留孔号格，不再画全孔位表的信号 / 线号 / 端子代号
    expect(wrapper.findAll('.hsl-simple-pin')).toHaveLength(6)
    expect(wrapper.html()).not.toContain('端子代号')
    expect(wrapper.findAll('.hsl-port').length).toBeGreaterThanOrEqual(2)
    // 束线图下忽略单线追踪，主干仍在
    expect(wrapper.find('.hsl-edges').exists()).toBe(true)
    expect(wrapper.findAll('.hsl-trace-leg')).toHaveLength(0)
    const legend = wrapper.find('.hsl-legend').text()
    expect(legend).toContain('接插件')
    expect(legend).toContain('束线')
    expect(legend).toContain('出线口')

    await wrapper.setProps({ viewMode: 'schematic' })
    await nextTick()
    expect(wrapper.find('.hsl-terminals').exists()).toBe(true)
    expect(wrapper.findAll('.hsl-pin-row')).toHaveLength(6)
    expect(wrapper.findAll('.hsl-house-simple')).toHaveLength(0)

    // 未单独传 viewMode 时，图层跟随板模型的视图模式
    const fallback = mount(HarnessSchematicLayer, { props: { board, frame } })
    await nextTick()
    expect(fallback.find('.hsl-layer').attributes('data-view-mode')).toBe('bundle')
    expect(fallback.findAll('.hsl-house-simple')).toHaveLength(2)
  })
})
