/**
 * 整束原理图模型 / 自动布局 / 正交走线，以及图纸 / 模块 / 泳道（含网络优先）/ 接线图页面冒烟。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'

import type { DeviceRow, HarnessDoc, PowerDoc, WireDoc } from '../src/api/harness'
import type { SchematicBoardLayout } from '../src/api/schematic'

const mocks = vi.hoisted(() => ({
  listHarness: vi.fn(),
  loadHarness: vi.fn(),
  harnessWires: vi.fn(),
  harnessSchematic: vi.fn(),
  harnessPower: vi.fn(),
  harnessLogicalWires: vi.fn(async () => []),
  listDevices: vi.fn(),
  harnessSchematicLayout: vi.fn(),
  saveSchematicLayout: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn(),
  requestNav: vi.fn(),
  harnessProject: vi.fn(() => 'p-0003'),
  openSchematicWindow: vi.fn(async () => true),
  uiExtra: new Map<string, unknown>()
}))

vi.mock('../src/api/harness', () => ({
  listHarness: mocks.listHarness,
  loadHarness: mocks.loadHarness,
  harnessWires: mocks.harnessWires,
  harnessPower: mocks.harnessPower,
  harnessLogicalWires: mocks.harnessLogicalWires,
  listDevices: mocks.listDevices,
  harnessProject: mocks.harnessProject,
  exportBoardPng: vi.fn(),
  saveHarnessDrawingMeta: vi.fn(),
  emptyDrawingProps: () => ({}),
  emptyRevision: () => ({ version: 'A', date: '', description: '', by: '' })
}))
vi.mock('../src/api/boardWindow', () => ({
  openSchematicWindow: mocks.openSchematicWindow
}))
vi.mock('../src/api/schematic', () => ({
  harnessSchematic: mocks.harnessSchematic,
  harnessSchematicLayout: mocks.harnessSchematicLayout,
  saveSchematicLayout: mocks.saveSchematicLayout
}))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError, toastOk: mocks.toastOk }))
vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async (key: string) => {
    if (!mocks.uiExtra.has(key)) return null
    return JSON.parse(JSON.stringify(mocks.uiExtra.get(key)))
  }),
  uiExtraSet: vi.fn(async (key: string, value: unknown) => {
    if (value === null) mocks.uiExtra.delete(key)
    else mocks.uiExtra.set(key, JSON.parse(JSON.stringify(value)))
    return value
  })
}))
vi.mock('../src/ui/schematicExport', () => ({
  exportSchematicSvg: vi.fn(),
  exportSchematicPng: vi.fn(),
  schematicSvgMarkup: vi.fn(() => '<svg/>')
}))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({
    requestNav: mocks.requestNav,
    setStatus: vi.fn(),
    boardFullscreen: false,
    setBoardFullscreen: vi.fn()
  })
}))
vi.mock('../src/components/harness/BoardCanvas.vue', async () => {
  const { defineComponent, h } = await import('vue')
  return {
    default: defineComponent({
      name: 'BoardCanvas',
      props: {
        harnessId: { type: String, default: '' },
        title: { type: String, default: '' },
        reloadKey: { type: Number, default: 0 },
        standalone: { type: Boolean, default: false },
        readonly: { type: Boolean, default: false }
      },
      setup(props) {
        return () =>
          h('div', {
            class: 'mock-board',
            'data-harness': props.harnessId,
            'data-readonly': String(props.readonly)
          })
      }
    })
  }
})
vi.mock('../src/components/harness/HarnessSheet.vue', async () => {
  const { defineComponent, h } = await import('vue')
  return {
    default: defineComponent({
      name: 'HarnessSheet',
      props: {
        harnessId: { type: String, default: '' },
        reloadKey: { type: Number, default: 0 }
      },
      setup(props) {
        return () => h('div', { class: 'mock-sheet', 'data-harness': props.harnessId })
      }
    })
  }
})

import SchematicView from '../src/views/SchematicView.vue'
import { buildBoardModel } from '../src/ui/schematicBoard'
import { spliceBusHeight } from '../src/ui/schematicBoardSplice'
import {
  autoBoardLayout,
  buildBoardGeometry,
  mergeBoardLayout
} from '../src/ui/schematicBoardLayout'
import { buildNetTableLayout } from '../src/ui/schematicBoardNetTable'

function pin(no: string, signal: string, over: Record<string, unknown> = {}) {
  return {
    no,
    state: '已用',
    signal,
    code: '',
    desc: `${signal} 功能`,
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

const harness: HarnessDoc = {
  id: 'h-0001',
  code: 'HX-0102',
  name: '右风道线束',
  remark: '',
  drawings: [],
  progress: {} as HarnessDoc['progress'],
  connectors: [
    { id: 'c-0001', code: 'CN1', name: '主插头', deviceId: 'd-0001', role: '插头', model: 'DJ7081', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' },
    { id: 'c-0002', code: 'CN6A', name: '鼓风机插头', deviceId: 'd-0002', role: '插座', model: 'DJ7041', cavities: 1, mate: '', pinMap: '', sheets: [], remark: '' }
  ],
  pins: [
    {
      connector: 'c-0001',
      configs: {
        标准: [
          pin('1', 'KL30', { kind: '电源', fuse: 'f-0001' }),
          pin('2', 'GND', { kind: '接地', ground: 'gp-0001' })
        ]
      }
    },
    { connector: 'c-0002', configs: { 标准: [pin('1', 'BLW+')] } }
  ]
}

const wires: WireDoc = {
  wires: [
    { id: 'w-0001', no: 'W01', fromConnector: 'c-0001', fromPin: '1', fromNode: '', toConnector: '', toPin: '', toNode: 'n-0011', wire: 100, color: '红', color2: '', lengthMm: 350, lengthSrc: '实测', group: '', segments: [], remark: '' },
    { id: 'w-0002', no: 'W02', fromConnector: '', fromPin: '', fromNode: 'n-0011', toConnector: 'c-0002', toPin: '1', toNode: '', wire: 75, color: '红', color2: '白', lengthMm: 500, lengthSrc: '实测', group: '', segments: [], remark: '' }
  ],
  splices: [{ id: 'n-0011', name: 'J1' }],
  stats: { total: 2, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
  history: []
}

const power: PowerDoc = {
  fuses: [
    {
      fuse: { id: 'f-0001', code: 'F01', ratingMa: 15000, kind: '片式', upstream: 'BAT', place: '', remark: '' },
      members: [],
      loadMa: 15000,
      chain: ['F01', '常电 BAT'],
      sourceText: '常电 BAT',
      overload: false
    }
  ],
  grounds: [
    {
      ground: { id: 'gp-0001', code: 'G1', place: '左前轮罩', kind: '车身搭铁', mount: '螺栓搭铁', remark: '' },
      members: []
    }
  ],
  barePower: [],
  bareGround: [],
  problems: [],
  notes: [],
  unreadable: []
}

const devices: DeviceRow[] = [
  { id: 'd-0001', tag: 'A1', name: '控制器', category: '', systemTag: '', location: '', coord: '', remark: '' },
  { id: 'd-0002', tag: 'M1', name: '鼓风机', category: '', systemTag: '', location: '', coord: '', remark: '' }
]

describe('原理图模型与布局', () => {
  it('把接插件 / 并接点 / 保险丝 / 搭铁和归属线都生成出来', () => {
    const model = buildBoardModel({ harness, wires, power, devices })
    expect(model.nodes.map((n) => n.kind).sort()).toEqual(['connector', 'connector', 'fuse', 'ground', 'splice'])
    const spliceNode = model.nodes.find((n) => n.kind === 'splice')!
    expect(spliceNode.splicePorts).toEqual({ inCount: 1, outCount: 1 })
    expect(spliceNode.height).toBe(spliceBusHeight(1, 1))
    expect(model.nodes.find((n) => n.code === 'CN1')?.sub).toContain('A1 控制器')
    expect(model.wires).toHaveLength(2)
    expect(model.links.map((l) => l.kind).sort()).toEqual(['ground', 'supply'])
    expect(model.nets).toHaveLength(1)
    expect(model.nets[0].wires.sort()).toEqual(['w-0001', 'w-0002'])
    expect(model.nets[0].label).toBe('J1')
    expect(model.nets[0].signals).toContain('KL30')
    expect(model.issues).toHaveLength(0)
  })

  it('物理导线直接落器件端口 / 保险丝端子 / 搭铁点时也能上板', () => {
    const directDevices: DeviceRow[] = [
      ...devices,
      {
        id: 'd-bat2',
        tag: 'BAT',
        name: '蓄电池',
        category: '电源',
        systemTag: '',
        location: '',
        coord: '',
        remark: '',
        functional: {
          kind: 'source',
          ports: [{ id: 'B+', name: '正极', role: 'supply' }],
          links: [],
          positions: []
        }
      }
    ]
    const directWires: WireDoc = {
      ...wires,
      wires: [
        { ...wires.wires[0], toConnector: '', toPin: '', toNode: 'port:d-bat2:B+' },
        { ...wires.wires[1], fromNode: 'fuse:f-0001:OUT' },
        {
          ...wires.wires[0],
          id: 'w-0003',
          no: 'W03',
          toConnector: '',
          toPin: '',
          toNode: 'gnd:gp-0001'
        }
      ],
      splices: []
    }
    const model = buildBoardModel({ harness, wires: directWires, power, devices: directDevices })
    expect(model.wires.map((item) => item.id).sort()).toEqual(['w-0001', 'w-0002', 'w-0003'])
    expect(model.nodes.some((node) => node.key === 'device:d-bat2')).toBe(true)
    const portWire = model.wires.find((item) => item.id === 'w-0001')!
    expect(portWire.to).toEqual({ nodeKey: 'device:d-bat2', pin: 'B+' })
    expect(model.wires.find((item) => item.id === 'w-0002')!.from).toEqual({ nodeKey: 'fuse:f-0001' })
    expect(model.wires.find((item) => item.id === 'w-0003')!.to).toEqual({ nodeKey: 'ground:gp-0001' })
  })

  it('缺线径 / 缺端点会进校核问题', () => {
    const badWires: WireDoc = {
      ...wires,
      wires: [
        { ...wires.wires[0], wire: null },
        { ...wires.wires[1], toConnector: '', toPin: '', toNode: '' }
      ]
    }
    const model = buildBoardModel({ harness, wires: badWires, power, devices })
    expect(model.wires).toHaveLength(1)
    expect(model.issues.some((i) => i.id === 'wire:w-0001:size' && i.severity === 'warn')).toBe(true)
    expect(model.issues.some((i) => i.id === 'wire:w-0002:endpoint' && i.severity === 'error')).toBe(true)
  })

  it('图纸 / 模块 / 泳道自动布局不重叠，保存坐标优先、新元件自动补位', () => {
    const model = buildBoardModel({ harness, wires, power, devices })
    const sheet = autoBoardLayout(model, 'sheet')
    const blocks = autoBoardLayout(model, 'blocks')
    const lanes = autoBoardLayout(model, 'lanes')
    const keys = model.nodes.map((n) => n.key)
    expect(keys.every((k) => sheet[k] && blocks[k] && lanes[k])).toBe(true)
    for (const layout of [sheet, blocks, lanes]) {
      expect(new Set(keys.map((k) => `${layout[k].x},${layout[k].y}`)).size).toBe(keys.length)
    }
    expect(sheet[keys[0]]).not.toEqual(lanes[keys[0]])
    expect(blocks[keys[0]]).not.toEqual(lanes[keys[0]])
    // 传统图纸：电源 / 搭铁在左，主接插件在第二列，负载接插件在最后。
    const fuse = model.nodes.find((n) => n.kind === 'fuse')!
    const ground = model.nodes.find((n) => n.kind === 'ground')!
    const load = model.nodes.find((n) => n.code === 'CN6A')!
    expect(sheet[fuse.key].x).toBe(sheet[ground.key].x)
    expect(sheet[load.key].x).toBeGreaterThan(sheet[fuse.key].x)
    expect(sheet[load.key].x).toBeGreaterThan(blocks[fuse.key].x)
    const merged = mergeBoardLayout(model, 'sheet', { [keys[0]]: { x: 777, y: 333 } })
    expect(merged[keys[0]]).toEqual({ x: 777, y: 333 })
    expect(merged[keys[1]]).toEqual(sheet[keys[1]])
    const mergedBlocks = mergeBoardLayout(model, 'blocks', { [keys[0]]: { x: 666, y: 222 } })
    expect(mergedBlocks[keys[0]]).toEqual({ x: 666, y: 222 })
  })

  it('旧版面里并接点变高后，压住的已有元件会下移让位', () => {
    const model = buildBoardModel({ harness, wires, power, devices })
    const splice = model.nodes.find((n) => n.kind === 'splice')!
    const conn = model.nodes.find((n) => n.code === 'CN6A')!
    const merged = mergeBoardLayout(model, 'sheet', {
      [splice.key]: { x: 500, y: 112 },
      [conn.key]: { x: 500, y: 150 }
    })
    expect(merged[splice.key]).toEqual({ x: 500, y: 112 })
    expect(merged[conn.key]).toEqual({ x: 500, y: 112 + splice.height + 16 })
  })

  it('自动补位不会压在已有人工坐标上', () => {
    const model = buildBoardModel({ harness, wires, power, devices })
    const keys = model.nodes.map((n) => n.key)
    const auto = autoBoardLayout(model, 'sheet')
    const manual = { x: auto[keys[0]].x, y: auto[keys[0]].y }
    const merged = mergeBoardLayout(model, 'sheet', { [keys[1]]: manual })
    for (const key of keys) {
      if (key === keys[1]) continue
      const pos = merged[key]
      expect(Math.abs(pos.x - manual.x) > 80 || Math.abs(pos.y - manual.y) > 60).toBe(true)
    }
  })

  it('正交走线生成路径、图幅、模块四区与泳道带', () => {
    const model = buildBoardModel({ harness, wires, power, devices })
    for (const view of ['sheet', 'blocks', 'lanes'] as const) {
      const geo = buildBoardGeometry(model, autoBoardLayout(model, view), view)
      expect(geo.wires).toHaveLength(model.wires.length + model.links.length)
      expect(geo.wires.every((edge) => edge.d.startsWith('M ') && edge.d.includes('L '))).toBe(true)
      expect(geo.bounds.width).toBeGreaterThan(1000)
      if (view === 'sheet') {
        expect(geo.lanes).toHaveLength(0)
        expect(geo.blocks).toHaveLength(0)
      } else if (view === 'blocks') {
        expect(geo.lanes).toHaveLength(0)
        expect(geo.blocks.map((zone) => zone.no)).toEqual(['01', '02', '03', '04'])
        expect(geo.blocks.map((zone) => zone.label)).toEqual(['电源与保护', '主接插件', '并接分配', '负载接插件'])
      } else {
        expect(geo.blocks).toHaveLength(0)
        expect(geo.lanes.map((l) => l.key)).toEqual(['power', 'net', 'ground'])
      }
    }
  })

  it('网络优先轨道图按网络聚合，主干在左、分支在右且线号可定位', () => {
    const model = buildBoardModel({ harness, wires, power, devices })
    const table = buildNetTableLayout(model)
    expect(table.rows).toHaveLength(model.nets.length)
    expect(table.rows[0].wires).toHaveLength(2)
    expect(table.rows[0].totalMm).toBe(850)
    expect(table.height).toBeGreaterThanOrEqual(420)
    expect(table.width).toBe(1080)
    const row = table.rows[0]
    expect(row.nodes).toHaveLength(3)
    expect(row.edges.map((edge) => edge.wire.no)).toEqual(['W01', 'W02'])
    // 根节点在最左，第二列是并接点，第三列是负载接插件，保证从左到右读。
    const byKey = new Map(row.nodes.map((node) => [node.key, node]))
    const root = byKey.get('conn:c-0001#1')!
    const splice = byKey.get('node:n-0011')!
    const load = byKey.get('conn:c-0002#1')!
    expect(root.x).toBeLessThan(splice.x)
    expect(splice.x).toBeLessThan(load.x)
    expect(row.edges[0].wire.id).toBe('w-0001')
  })
})

describe('图纸 / 模块 / 泳道 / 接线图页面', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    mocks.uiExtra.clear()
    mocks.listHarness.mockResolvedValue([{ id: 'h-0001', code: 'HX-0102', name: '右风道线束', connectorCount: 2, remark: '' }])
    mocks.loadHarness.mockResolvedValue(harness)
    mocks.harnessWires.mockResolvedValue(wires)
    mocks.harnessPower.mockResolvedValue(power)
    mocks.listDevices.mockResolvedValue(devices)
    mocks.harnessSchematicLayout.mockResolvedValue({ sheet: {}, blocks: {}, lanes: {} })
    mocks.saveSchematicLayout.mockImplementation(async (_id: string, layout: SchematicBoardLayout) => layout)
    mocks.harnessSchematic.mockResolvedValue({
      connector: 'c-0001',
      code: 'CN1',
      model: 'DJ7081',
      cavities: 2,
      rows: [],
      spare: [],
      empty: [],
      dangling: [],
      notes: [],
      outline: []
    })
  })

  it('默认进原理图 / A3 图纸，A3 内可切四区模块预设，可切泳道（含网络优先）与接线图且不重复读数据', async () => {
    const wrapper = mount(SchematicView, { props: { initialMode: 'sheet' as const }, global: { plugins: [ElementPlus] } })
    await flushPromises()
    expect(wrapper.find('.mode-switch button.active').text()).toBe('原理图')
    expect(wrapper.find('.sub-mode-switch button.active').text()).toBe('A3 图纸')
    expect(wrapper.find('.board-workbench').exists()).toBe(true)
    expect(wrapper.find('svg.board-svg').attributes('data-view')).toBe('sheet')
    expect(wrapper.find('[data-chrome="sheet"]').text()).toContain('图例')
    expect(wrapper.text()).toContain('CN1')
    expect(wrapper.text()).toContain('F01')
    expect(wrapper.text()).toContain('G1')
    expect(mocks.loadHarness).toHaveBeenCalledTimes(1)

    expect(wrapper.findAll('.sub-mode-switch button').map((b) => b.text())).not.toContain('模块')
    const presetBtns = wrapper.findAll('.board-toolbar .sub-switch button')
    expect(presetBtns.map((b) => b.text())).toEqual(['标准横向', '四区模块'])
    const blocksBtn = presetBtns.find((b) => b.text() === '四区模块')!
    await blocksBtn.trigger('click')
    await flushPromises()
    expect(wrapper.find('svg.board-svg').attributes('data-view')).toBe('blocks')
    expect(wrapper.findAll('.board-svg [data-zone]')).toHaveLength(4)
    expect(wrapper.find('.board-svg').text()).toContain('01　电源与保护')
    expect(wrapper.find('.board-svg').text()).toContain('04　负载接插件')

    const lanesBtn = wrapper.findAll('.sub-mode-switch button').find((b) => b.text() === '泳道')!
    await lanesBtn.trigger('click')
    await flushPromises()
    expect(wrapper.find('svg.board-svg').attributes('data-view')).toBe('lanes')
    expect(wrapper.find('.board-svg').text()).toContain('01 电源 · 保护')
    expect(wrapper.find('.board-svg').text()).toContain('02 接插件 · 并接分配')
    expect(mocks.loadHarness).toHaveBeenCalledTimes(1)

    const netBtn = wrapper.findAll('.sub-switch button').find((b) => b.text() === '网络优先')!
    await netBtn.trigger('click')
    await flushPromises()
    expect(wrapper.find('.board-svg').text()).not.toContain('01 电源 · 保护')
    expect(wrapper.findAll('.board-svg .net-row')).toHaveLength(1)
    expect(wrapper.find('.board-svg').text()).toContain('J1')
    expect(wrapper.findAll('.tb-btn').some((b) => b.text() === '自动排布')).toBe(false)

    const wireBtn = wrapper.findAll('.mode-switch button').find((b) => b.text() === '接线图')!
    await wireBtn.trigger('click')
    await flushPromises()
    expect(mocks.harnessSchematic).toHaveBeenCalledTimes(1)
    expect(wrapper.find('.workspace').exists()).toBe(true)
    // 接线图缩放走 SVG 内部 <g> + 视口 viewBox，不再用 CSS transform 位图拉伸。
    expect(wrapper.find('.stage').exists()).toBe(false)
    const wireSvg = wrapper.find('.schematic-svg')
    expect(wireSvg.exists()).toBe(true)
    expect(wireSvg.attributes('viewBox')).toBe(`0 0 ${wireSvg.attributes('width')} ${wireSvg.attributes('height')}`)
    expect(wireSvg.attributes('preserveAspectRatio')).toBe('xMinYMin meet')
    expect(wrapper.find('.world-layer').attributes('transform')).toContain('scale(')
  })

  it('原理图工具栏「独立窗口」带当前项目 / 线束 / 模式开窗；独立窗口里按钮隐藏', async () => {
    const wrapper = mount(SchematicView, { props: { initialMode: 'sheet' as const }, global: { plugins: [ElementPlus] } })
    await flushPromises()
    mocks.openSchematicWindow.mockClear()
    const popout = wrapper.findAll('.toolbar button').find((b) => b.text() === '独立窗口')!
    expect(popout.exists()).toBe(true)
    await popout.trigger('click')
    await flushPromises()
    expect(mocks.openSchematicWindow).toHaveBeenCalledWith(
      'p-0003',
      'h-0001',
      'HX-0102 右风道线束',
      'sheet'
    )

    const lanesBtn = wrapper.findAll('.sub-mode-switch button').find((b) => b.text() === '泳道')!
    await lanesBtn.trigger('click')
    await flushPromises()
    await popout.trigger('click')
    await flushPromises()
    expect(mocks.openSchematicWindow).toHaveBeenLastCalledWith(
      'p-0003',
      'h-0001',
      'HX-0102 右风道线束',
      'lanes'
    )

    const standalone = mount(SchematicView, {
      props: { standalone: true },
      global: { plugins: [ElementPlus] }
    })
    await flushPromises()
    expect(standalone.findAll('.toolbar button').some((b) => b.text() === '独立窗口')).toBe(false)
  })

  it('顶部三板块：线束图可编辑打开画板，出图打开图纸文档，共用当前线束', async () => {
    const wrapper = mount(SchematicView, { props: { initialMode: 'sheet' as const }, global: { plugins: [ElementPlus] } })
    await flushPromises()

    const harnessBtn = wrapper.findAll('.mode-switch button').find((b) => b.text() === '线束图')!
    await harnessBtn.trigger('click')
    await flushPromises()
    expect(wrapper.find('.sub-mode-switch').exists()).toBe(false)
    const board = wrapper.find('.mock-board')
    expect(board.exists()).toBe(true)
    expect(board.attributes('data-harness')).toBe('h-0001')
    expect(board.attributes('data-readonly')).toBe('false')

    const exportBtn = wrapper.findAll('.mode-switch button').find((b) => b.text() === '出图')!
    await exportBtn.trigger('click')
    await flushPromises()
    expect(wrapper.find('.mock-sheet').attributes('data-harness')).toBe('h-0001')

    const schematicBtn = wrapper.findAll('.mode-switch button').find((b) => b.text() === '原理图')!
    await schematicBtn.trigger('click')
    await flushPromises()
    expect(wrapper.find('.sub-mode-switch').exists()).toBe(true)
    expect(wrapper.find('.board-workbench').exists()).toBe(true)
  })

  it('点导线进检查器；自动排布后可保存图纸 / 模块 / 泳道三套版面', async () => {
    const wrapper = mount(SchematicView, { props: { initialMode: 'sheet' as const }, global: { plugins: [ElementPlus] } })
    await flushPromises()
    // 默认只显示孔位线号标签，不绘制连线；点线号后展开整条通路并进检查器
    expect(wrapper.find('.edge-hit').exists()).toBe(false)
    const tag = wrapper.find('.pin-wire-tag')
    expect(tag.exists()).toBe(true)
    await tag.trigger('click')
    expect(wrapper.find('.edge-hit').exists()).toBe(true)
    expect(wrapper.find('[data-card="wire"]').text()).toContain('W01')

    const autoBtn = wrapper.findAll('.tb-btn').find((b) => b.text() === '自动排布')!
    await autoBtn.trigger('click')
    await flushPromises()
    // 自动排布先确认，并保留当前版面为可恢复版本
    const confirmBtn = document.querySelector('.el-message-box__btns .el-button--primary') as HTMLElement | null
    expect(confirmBtn).not.toBeNull()
    confirmBtn!.click()
    await flushPromises()
    expect(wrapper.findAll('.tb-btn').some((b) => b.text() === '撤销排布')).toBe(true)
    const saveBtn = wrapper.findAll('.tb-btn').find((b) => b.text().includes('保存版面'))!
    expect(saveBtn.attributes('disabled')).toBeUndefined()
    await saveBtn.trigger('click')
    await flushPromises()
    expect(mocks.saveSchematicLayout).toHaveBeenCalledTimes(1)
    const [id, layout] = mocks.saveSchematicLayout.mock.calls[0]
    expect(id).toBe('h-0001')
    expect(Object.keys(layout.sheet).length).toBe(5)
    expect(Object.keys(layout.blocks).length).toBe(5)
    expect(Object.keys(layout.lanes).length).toBe(5)
    expect(mocks.toastOk).toHaveBeenCalled()
  })

  it('原理图检查器悬浮在工作区里：可隐藏，隐藏后保留恢复入口', async () => {
    const wrapper = mount(SchematicView, { props: { initialMode: 'sheet' as const }, global: { plugins: [ElementPlus] } })
    await flushPromises()

    expect(wrapper.find('.board-right-host').exists()).toBe(true)
    const panel = wrapper.find('.board-right')
    expect(panel.exists()).toBe(true)
    expect(panel.isVisible()).toBe(true)
    expect(wrapper.find('.board-right .panel-head').attributes('title')).toContain('拖动')

    await wrapper.find('.panel-hide-btn').trigger('click')
    await nextTick()
    expect((panel.element as HTMLElement).style.display).toBe('none')
    const restore = wrapper.find('.floating-inspector-restore')
    expect(restore.exists()).toBe(true)
    expect(restore.text()).toContain('检查器')

    await restore.trigger('click')
    await nextTick()
    expect((panel.element as HTMLElement).style.display).toBe('')
    expect(wrapper.find('.floating-inspector-restore').exists()).toBe(false)
  })

  it('搜索能定位线号；锁定后方向键不移动，解锁后微调会让版面变脏', async () => {
    const wrapper = mount(SchematicView, {
      props: { initialMode: 'sheet' as const },
      attachTo: document.body,
      global: { plugins: [ElementPlus] }
    })
    await flushPromises()
    await wrapper.findAll('.tb-btn').find((b) => b.text() === '搜索')!.trigger('click')
    const input = wrapper.find('.board-search .search-input')
    await input.setValue('W01')
    await flushPromises()
    expect(wrapper.find('.search-hit').exists()).toBe(true)
    await wrapper.find('.search-hit').trigger('click')
    await flushPromises()
    expect(wrapper.find('[data-card="wire"]').text()).toContain('W01')
    expect(wrapper.find('.edge-hit').exists()).toBe(true)

    const node = wrapper.find('.board-node[data-node="conn:c-0001"]')
    await node.trigger('click')
    await wrapper.findAll('.tb-btn').find((b) => b.text().startsWith('锁定/解锁'))!.trigger('click')
    await flushPromises()
    expect(wrapper.find('.board-node.locked .node-lock').exists()).toBe(true)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }))
    await flushPromises()
    expect(wrapper.find('.dirty-dot').exists()).toBe(false)
    await wrapper.findAll('.tb-btn').find((b) => b.text().startsWith('解锁全部'))!.trigger('click')
    await flushPromises()
    expect(wrapper.find('.node-lock').exists()).toBe(false)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }))
    await flushPromises()
    expect(wrapper.find('.dirty-dot').exists()).toBe(true)
    wrapper.unmount()
  })

  it('右键菜单可锁定节点，小地图可开关，版面模板可保存并套用', async () => {
    const wrapper = mount(SchematicView, {
      props: { initialMode: 'sheet' as const },
      attachTo: document.body,
      global: { plugins: [ElementPlus] }
    })
    await flushPromises()
    expect(wrapper.find('.board-minimap').exists()).toBe(true)
    await wrapper.findAll('.tb-btn').find((b) => b.text() === '小地图')!.trigger('click')
    expect(wrapper.find('.board-minimap').exists()).toBe(false)
    await wrapper.findAll('.tb-btn').find((b) => b.text() === '小地图')!.trigger('click')
    expect(wrapper.find('.board-minimap').exists()).toBe(true)

    const node = wrapper.find('.board-node[data-node="conn:c-0001"]')
    await node.trigger('contextmenu', { clientX: 120, clientY: 120 })
    await flushPromises()
    const menu = document.querySelector('.ctx') as HTMLElement | null
    expect(menu).not.toBeNull()
    const lockBtn = [...menu!.querySelectorAll('.item')].find((el) => el.textContent?.includes('锁定选中')) as HTMLElement
    lockBtn.click()
    await flushPromises()
    expect(wrapper.find('.board-node.locked').exists()).toBe(true)

    await wrapper.findAll('.tb-btn').find((b) => b.text() === '版面模板')!.trigger('click')
    await flushPromises()
    expect(document.querySelector('.tpl-dialog')).not.toBeNull()
    const nameInput = document.querySelector('.tpl-save input') as HTMLInputElement
    nameInput.value = '标准版面'
    nameInput.dispatchEvent(new Event('input'))
    await flushPromises()
    ;(document.querySelector('.tpl-save .tpl-btn.primary') as HTMLElement).click()
    await flushPromises()
    expect(document.querySelector('.tpl-row')?.textContent).toContain('标准版面')
    ;(document.querySelector('.tpl-row .tpl-btn.primary') as HTMLElement).click()
    await flushPromises()
    const confirms = document.querySelectorAll('.el-message-box__btns .el-button--primary')
    const confirm = confirms[confirms.length - 1] as HTMLElement | undefined
    expect(confirm).not.toBeUndefined()
    // 确认框必须压在模板弹窗（3200）之上，否则会被弹窗遮住点不到；层级由 base.css 按此 class 抬到 4400
    const confirmOverlay = document.querySelector('.el-overlay.board-template-confirm') as HTMLElement | null
    expect(confirmOverlay).not.toBeNull()
    confirm!.click()
    await flushPromises()
    expect(wrapper.find('.dirty-dot').exists()).toBe(true)
    wrapper.unmount()
  })

  it('默认进入器件原理图，可切功能接口图 / A3 图纸 / 泳道', async () => {
    const wrapper = mount(SchematicView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    expect(wrapper.find('.dc-view').exists()).toBe(true)
    expect(wrapper.find('.dc-empty').text()).toContain('还没有带功能定义的器件')
    expect(wrapper.findAll('.mode-switch button').map((b) => b.text())).toEqual(['原理图', '接线图', '线束图', '读图', '出图'])
    const labels = wrapper.findAll('.sub-mode-switch button').map((b) => b.text())
    expect(labels[0]).toBe('器件原理图')
    expect(labels).toEqual(['器件原理图', '功能接口图', 'A3 图纸', '泳道', '绘制'])

    const functionalBtn = wrapper.findAll('.sub-mode-switch button').find((b) => b.text() === '功能接口图')!
    await functionalBtn.trigger('click')
    await flushPromises()
    expect(wrapper.find('.func-view').exists()).toBe(true)
    expect(wrapper.find('.func-svg').exists()).toBe(true)
    const firstRow = wrapper.find('.func-svg [data-fn-row="CN1.1"]')
    expect(firstRow.exists()).toBe(true)
    expect(firstRow.text()).toContain('CN1.1')
  })

  it('旧入口 initialMode=blocks 回落为 A3 图纸并默认启用四区模块预设', async () => {
    const wrapper = mount(SchematicView, { props: { initialMode: 'blocks' as never }, global: { plugins: [ElementPlus] } })
    await flushPromises()
    expect(wrapper.find('.sub-mode-switch button.active').text()).toBe('A3 图纸')
    expect(wrapper.find('svg.board-svg').attributes('data-view')).toBe('blocks')
    expect(wrapper.findAll('.board-svg [data-zone]')).toHaveLength(4)
  })

  it('选中线号后拖动接插件：连接线保持显示，并在松手前实时重算路径', async () => {
    const wrapper = mount(SchematicView, { props: { initialMode: 'sheet' as const }, global: { plugins: [ElementPlus] } })
    await flushPromises()
    await wrapper.find('.pin-wire-tag').trigger('click')
    await flushPromises()
    const wirePath = () => wrapper.findAll('.board-edge .edge-line').map((p) => p.attributes('d')).join('|')
    const before = wirePath()
    const node = wrapper.findAll('.board-node').find((n) => n.attributes('data-node') === 'conn:c-0002')!
    expect(node).toBeTruthy()
    node.element.dispatchEvent(new MouseEvent('pointerdown', { button: 0, clientX: 100, clientY: 100, bubbles: true }))
    window.dispatchEvent(new MouseEvent('pointermove', { clientX: 200, clientY: 180, bubbles: true }))
    await new Promise((resolve) => setTimeout(resolve, 80))
    await flushPromises()
    // 还没松手：线号选中态与连接线仍在，路径已经跟着接插件的新位置变了。
    expect(wrapper.find('.edge-hit').exists()).toBe(true)
    expect(wirePath()).not.toBe(before)
    window.dispatchEvent(new MouseEvent('pointerup', { clientX: 200, clientY: 180, bubbles: true }))
    await flushPromises()
    expect(wrapper.find('.edge-hit').exists()).toBe(true)
  })
})