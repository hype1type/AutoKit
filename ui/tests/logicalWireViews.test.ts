import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'

import type { DeviceRow, HarnessDoc, LogicalWireRow, PowerDoc, WireDoc } from '../src/api/harness'
import { buildElectricalModel } from '../src/ui/electricalModel'
import { buildBoardModel } from '../src/ui/schematicBoard'
import { autoBoardLayout, buildBoardGeometry } from '../src/ui/schematicBoardLayout'
import { planFunctionalPages } from '../src/ui/schematicPagePlanner'
import { schematicPalette } from '../src/ui/schematicStyle'
import FunctionalPagePaper from '../src/components/schematic/FunctionalPagePaper.vue'

function pin(no: string, over: Record<string, unknown> = {}) {
  return {
    no,
    state: '已用',
    signal: '',
    code: '',
    desc: '',
    descSrc: '',
    kind: '信号',
    dir: '',
    currentMa: null,
    wire: 75,
    terminal: '',
    fuse: '',
    ground: '',
    remark: '',
    ...over
  }
}

function fixture() {
  const harness: HarnessDoc = {
    id: 'h-lw',
    code: 'HX-LW',
    name: '显式导线视图测试线束',
    remark: '',
    drawings: [],
    progress: { connectors: 2, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
    connectors: [
      { id: 'c-src', code: 'X1', name: '电源插头', deviceId: 'd-src', role: '插头', model: 'M1', cavities: 3, mate: '', pinMap: '', sheets: [], remark: '' },
      { id: 'c-sw', code: 'X2', name: '开关插头', deviceId: 'd-sw', role: '插头', model: 'M2', cavities: 3, mate: '', pinMap: '', sheets: [], remark: '' }
    ],
    pins: [
      {
        connector: 'c-src',
        configs: { 标准: [pin('1', { signal: 'KL30', deviceId: 'd-src', devicePort: 'B+' }), pin('2', { signal: 'GND', deviceId: 'd-src', devicePort: 'B-' })] }
      },
      {
        connector: 'c-sw',
        configs: { 标准: [pin('1', { signal: 'SW_IN', deviceId: 'd-sw', devicePort: '1' }), pin('2', { signal: 'SW_OUT', deviceId: 'd-sw', devicePort: '2' }), pin('3', { signal: 'SW_AUX', deviceId: 'd-sw', devicePort: '3' })] }
      }
    ]
  }
  const wires: WireDoc = {
    wires: [
      { id: 'w-1', no: 'W01', fromConnector: 'c-src', fromPin: '1', fromNode: '', toConnector: 'c-sw', toPin: '1', toNode: '', wire: 75, color: '红', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' }
    ],
    splices: [],
    stats: { total: 1, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
    history: []
  }
  const power: PowerDoc = {
    fuses: [],
    grounds: [],
    boxes: [],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  }
  const devices: DeviceRow[] = [
    {
      id: 'd-src',
      tag: 'BAT1',
      name: '蓄电池',
      category: '电源',
      systemTag: '电源',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'source',
        ports: [{ id: 'B+', name: '正极', role: 'supply' }, { id: 'B-', name: '负极', role: 'ground' }],
        links: [],
        positions: []
      }
    },
    {
      id: 'd-sw',
      tag: 'S1',
      name: '灯光开关',
      category: '开关',
      systemTag: '灯光',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'switch',
        ports: [{ id: '1', name: '公共端', role: 'common' }, { id: '2', name: '近光', role: 'out' }, { id: '3', name: '远光', role: 'out' }],
        links: [],
        positions: []
      }
    }
  ]
  const logicalWires: LogicalWireRow[] = [
    { id: 'lw-0001', code: 'W-LOG1', fromDevice: 'd-src', fromPort: 'B-', toDevice: 'd-sw', toPort: '3', remark: '负极跨接' }
  ]
  return { harness, wires, power, devices, logicalWires }
}

describe('显式逻辑导线全视图展示', () => {
  it('A3 图纸与泳道把显式导线画成 logical 归属线，并带编号标签', () => {
    const { harness, wires, power, devices, logicalWires } = fixture()
    const electrical = buildElectricalModel({ harness, wires, power, devices, logicalWires })
    const model = buildBoardModel({ harness, wires, power, devices, electrical })
    const logical = model.links.filter((link) => link.kind === 'logical')
    expect(logical).toHaveLength(1)
    expect(logical[0].from).toEqual({ nodeKey: 'conn:c-src', pin: '2' })
    expect(logical[0].to).toEqual({ nodeKey: 'conn:c-sw', pin: '3' })
    expect(logical[0].label).toContain('W-LOG1')
    expect(logical[0].label).toContain('负极跨接')

    for (const view of ['sheet', 'lanes'] as const) {
      const positions = autoBoardLayout(model, view)
      const geometry = buildBoardGeometry(model, positions, view)
      const edge = geometry.wires.find((item) => item.kind === 'logical')
      expect(edge).toBeTruthy()
      expect(edge!.label).toContain('W-LOG1')
      expect(edge!.points.length).toBeGreaterThan(1)
    }
  })

  it('显式导线端点落不到画板节点时给出警告，不把线画到错误位置', () => {
    const { harness, wires, power, devices, logicalWires } = fixture()
    const floating: DeviceRow = {
      id: 'd-float',
      tag: 'K9',
      name: '悬浮继电器',
      category: '',
      systemTag: '',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'relay',
        ports: [{ id: '30', name: '公共端', role: 'common' }],
        links: [],
        positions: []
      }
    }
    const model = buildBoardModel({
      harness,
      wires,
      power,
      devices: [...devices, floating],
      logicalWires: [{ ...logicalWires[0], toDevice: 'd-float', toPort: '30' }]
    })
    expect(model.links.filter((link) => link.kind === 'logical')).toHaveLength(0)
    expect(model.issues.some((issue) => issue.title === '显式导线端点没落到图上')).toBe(true)
  })

  it('功能接口图新增「显式逻辑导线」页，器件卡端口行带显式导线编号与并网网络', () => {
    const { harness, wires, power, devices, logicalWires } = fixture()
    const electrical = buildElectricalModel({ harness, wires, power, devices, logicalWires })
    const plan = planFunctionalPages(electrical)
    const page = plan.pages.find((item) => item.kind === 'logical')!
    expect(page).toBeTruthy()
    expect(page.title).toBe('显式逻辑导线')
    const symbol = page.symbols[0]
    expect(symbol.title).toBe('W-LOG1')
    expect(symbol.subtitle).toContain('负极跨接')
    expect(symbol.rows.map((row) => row.signal)).toEqual(['BAT1.B-', 'S1.3'])
    expect(symbol.rows.every((row) => row.netId !== '' && row.netLabel !== '')).toBe(true)

    const allDeviceRows = plan.pages.flatMap((p) => p.symbols).filter((s) => s.kind === 'device')
    const batRow = allDeviceRows
      .find((s) => s.title.includes('BAT1'))!
      .rows.find((row) => row.label === 'B-')!
    expect(batRow.detail).toContain('显式导线 W-LOG1')
    expect(batRow.wires).toContain('W-LOG1')
    expect(batRow.netId).not.toBe('')

    const wrapper = mount(FunctionalPagePaper, {
      props: {
        page,
        palette: schematicPalette(false),
        total: plan.total,
        harnessCode: 'HX-LW',
        harnessName: '显式导线视图测试线束',
        activeNet: ''
      }
    })
    expect(wrapper.find('[data-functional-page="logical"]').exists()).toBe(true)
    expect(wrapper.text()).toContain('显式逻辑导线')
    expect(wrapper.text()).toContain('W-LOG1')
  })
})