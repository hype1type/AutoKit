/**
 * 回路图三栏工作台的接线冒烟。
 *
 * 布局、筛选、统计在 `ui/schematic.ts` 测；这里只钉编译期看不出来的几件事：
 * 首屏自己去读、目录显示名称、画布画出行/备用虚线/并接点、点对象进检查器、
 * 能跳去导线模块 / 孔位表、下钻对端后能返回、搜索与「仅看问题」真的收行。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { SchematicDoc } from '../src/api/schematic'

const mocks = vi.hoisted(() => ({
  listHarness: vi.fn(),
  loadHarness: vi.fn(),
  harnessWires: vi.fn(),
  harnessSchematic: vi.fn(),
  harnessPower: vi.fn(),
  harnessLogicalWires: vi.fn(async (): Promise<Array<{ id: string; code: string; fromDevice: string; fromPort: string; toDevice: string; toPort: string; remark: string }>> => []),
  listDevices: vi.fn(),
  harnessSchematicLayout: vi.fn(),
  saveSchematicLayout: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn(),
  requestNav: vi.fn()
}))

vi.mock('../src/api/harness', () => ({
  listHarness: mocks.listHarness,
  loadHarness: mocks.loadHarness,
  harnessWires: mocks.harnessWires,
  harnessPower: mocks.harnessPower,
  harnessLogicalWires: mocks.harnessLogicalWires,
  listDevices: mocks.listDevices,
  harnessProject: () => 'p-0003',
  exportBoardPng: vi.fn(),
  saveHarnessDrawingMeta: vi.fn(),
  emptyDrawingProps: () => ({}),
  emptyRevision: () => ({ version: 'A', date: '', description: '', by: '' })
}))
vi.mock('../src/api/boardWindow', () => ({
  openSchematicWindow: vi.fn(async () => true)
}))
vi.mock('../src/api/schematic', () => ({
  harnessSchematic: mocks.harnessSchematic,
  harnessSchematicLayout: mocks.harnessSchematicLayout,
  saveSchematicLayout: mocks.saveSchematicLayout
}))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError, toastOk: mocks.toastOk }))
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
      setup() {
        return () => h('div', { class: 'mock-board' })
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
      setup() {
        return () => h('div', { class: 'mock-sheet' })
      }
    })
  }
})

import SchematicView from '../src/views/SchematicView.vue'

const outline = [
  { id: 'c-0001', code: 'CN6A', name: '仪表插头', model: 'DJ7041-1.5-21', role: '插头', cavities: 4, used: 3, wired: 2, spare: 1, empty: 0, dangling: 0, issues: 1 },
  { id: 'c-0002', code: 'CN1', name: '车身插头', model: 'DJ7081-6.3-21', role: '插座', cavities: 8, used: 7, wired: 2, spare: 0, empty: 0, dangling: 0, issues: 0 }
]

function doc(over: Partial<SchematicDoc> = {}): SchematicDoc {
  return {
    connector: 'c-0001',
    code: 'CN6A',
    name: '仪表插头',
    model: 'DJ7041-1.5-21',
    role: '插头',
    device: 'A1 组合仪表',
    mate: 'CN1',
    cavities: 4,
    rows: [
      {
        near: { no: '1', signal: 'SPD_OUT', desc: '车速信号输出(624*8)', kind: '信号', wireReq: 75 },
        far: { no: '3', signal: 'SPD', desc: '', kind: '信号', wireReq: 75 },
        farConnector: 'c-0002',
        farCode: 'CN1',
        wire: {
          id: 'w-0001',
          no: 'C1',
          size: 75,
          color: '蓝',
          color2: '',
          group: 'P1',
          lengthMm: 420,
          lengthSrc: '实测',
          remark: '',
          groupName: 'CAN',
          groupKind: '双绞',
          groupPitchMm: 20,
          groupShield: ''
        },
        outward: true,
        farNode: null
      },
      {
        near: { no: '4', signal: 'REV_PWR', desc: '倒车电源输出 12V', kind: '电源', wireReq: 75 },
        far: { no: '4', signal: 'REV', desc: '', kind: '信号', wireReq: 75 },
        farConnector: 'c-0002',
        farCode: 'CN1',
        wire: {
          id: 'w-0002',
          no: 'E',
          size: 75,
          color: '白',
          color2: '蓝',
          group: '',
          lengthMm: null,
          lengthSrc: '',
          remark: '',
          groupName: '',
          groupKind: '',
          groupPitchMm: null,
          groupShield: ''
        },
        outward: true,
        farNode: null
      }
    ],
    spare: [{ no: '3', signal: '', desc: '备用', kind: '信号', wireReq: null }],
    empty: [],
    dangling: [],
    notes: [],
    issues: [
      {
        id: 'wire:w-0002:size',
        severity: 'error',
        targetKind: 'wire',
        target: 'w-0002',
        title: '线径与孔位要求不一致',
        detail: '4 号孔要求 0.75 的线，实际是 0.5（E）'
      }
    ],
    outline,
    ...over
  }
}

function mountView() {
  return mount(SchematicView, {
    props: { initialMode: 'wire' as const },
    global: { plugins: [ElementPlus] }
  })
}

beforeEach(() => {
  vi.clearAllMocks()
  mocks.listHarness.mockResolvedValue([
    { id: 'h-0003', code: 'HX-0101', name: '仪表线束（演示）', connectorCount: 4, remark: '' }
  ])
  mocks.harnessSchematic.mockResolvedValue(doc())
  mocks.harnessPower.mockResolvedValue({
    fuses: [],
    grounds: [],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  })
  mocks.listDevices.mockResolvedValue([])
  mocks.harnessSchematicLayout.mockResolvedValue({ sheet: {}, lanes: {} })
  mocks.saveSchematicLayout.mockImplementation(async (_id: string, layout: unknown) => layout)
  mocks.loadHarness.mockResolvedValue({
    id: 'h-0003',
    code: 'HX-0101',
    name: '仪表线束（演示）',
    remark: '',
    drawings: [],
    progress: {},
    connectors: [
      { id: 'c-0001', code: 'CN6A', name: '仪表插头', deviceId: '', role: '插头', model: 'DJ7041-1.5-21', cavities: 4, mate: 'CN1', pinMap: '', sheets: [], remark: '' },
      { id: 'c-0002', code: 'CN1', name: '车身插头', deviceId: '', role: '插座', model: 'DJ7081-6.3-21', cavities: 8, mate: 'CN6A', pinMap: '', sheets: [], remark: '' }
    ],
    pins: [
      { connector: 'c-0001', configs: { 标准: [{ no: '1', state: '已用', signal: 'SPD_OUT', code: '', desc: '车速信号输出(624*8)', descSrc: '', kind: '信号', dir: '', currentMa: null, wire: 75, terminal: '', fuse: '', ground: '', remark: '' }] } },
      { connector: 'c-0002', configs: { 标准: [{ no: '3', state: '已用', signal: 'SPD', code: '', desc: '', descSrc: '', kind: '信号', dir: '', currentMa: null, wire: 75, terminal: '', fuse: '', ground: '', remark: '' }] } }
    ]
  })
  mocks.harnessWires.mockResolvedValue({
    wires: [
      { id: 'w-0001', no: 'C1', fromConnector: 'c-0001', fromPin: '1', fromNode: '', toConnector: 'c-0002', toPin: '3', toNode: '', wire: 75, color: '蓝', color2: '', lengthMm: 420, lengthSrc: '实测', group: 'P1', segments: [], remark: '' },
      { id: 'w-0002', no: 'E', fromConnector: 'c-0001', fromPin: '4', fromNode: '', toConnector: 'c-0002', toPin: '4', toNode: '', wire: 75, color: '白', color2: '蓝', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' }
    ],
    splices: [],
    stats: {},
    history: []
  })
})

describe('回路图三栏', () => {
  it('首屏读线束并画出目录、画布与检查器', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(mocks.listHarness).toHaveBeenCalled()
    expect(mocks.harnessSchematic).toHaveBeenCalledWith('h-0003', '')
    expect(wrapper.find('svg').exists()).toBe(true)
    expect(wrapper.find('.directory').text()).toContain('CN6A')
    expect(wrapper.find('.directory').text()).toContain('仪表插头')
    expect(wrapper.find('.directory').text()).toContain('CN1')
    expect(wrapper.find('.child-nav').exists()).toBe(false)
  })

  it('线号、线径、功能描述、对端孔号都画在图上', async () => {
    const wrapper = mountView()
    await flushPromises()
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('C1-0.75 [P1]')
    expect(texts).toContain('E-0.75')
    expect(texts).toContain('车速信号输出(624*8)')
    expect(texts).toContain('CN1.3')
    expect(wrapper.find('.doc-head').text()).not.toBe('')
  })

  it('备用孔画成虚线并标「备用」，不混进导线行', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.findAll('line.spare-line')).toHaveLength(1)
    expect(wrapper.find('.extra-row').text()).toContain('备用孔')
    expect(wrapper.find('.extra-row').text()).toContain('备用 · 不接线')
  })

  it('端子正视图按真实孔号铺满孔位，点已接线孔选中导线', async () => {
    const wrapper = mountView()
    await flushPromises()
    const panel = wrapper.find('.terminal-panel')
    expect(panel.text()).toContain('端子正视图')
    expect(panel.findAll('.pin-tile')).toHaveLength(4)
    const wired = panel.findAll('.pin-tile').find((node) => node.classes().includes('pin-wired'))
    expect(wired).toBeTruthy()
    await wired!.trigger('click')
    expect(wrapper.find('.insp-detail').text()).toContain('C1')
  })

  it('点导线进检查器，能看到参数并能跳去导线模块修改', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.findAll('rect.hit.near-hit')[0].trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('C1')
    expect(detail.text()).toContain('0.75')
    expect(detail.text()).toContain('CN1.3')
    expect(detail.text()).toContain('实测')
    expect(detail.text()).toContain('420 mm')

    const go = wrapper.findAll('button').find((node) => node.text().includes('去导线修改'))
    await go!.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'wires',
      harnessId: 'h-0003',
      tab: 'wires',
      wireId: 'w-0001'
    })
  })

  it('点备用孔进检查器，能跳去孔位表', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('rect.hit.extra-hit').trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('备用孔')
    expect(detail.text()).toContain('CN6A.3')
    const go = wrapper.findAll('button').find((node) => node.text().includes('去孔位表修改'))
    await go!.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0003',
      connector: 'c-0001',
      tab: 'pins'
    })
  })

  it('右侧概览列出结构化校核问题，点开能定位到导线', async () => {
    const wrapper = mountView()
    await flushPromises()
    const overview = wrapper.find('.insp-overview')
    expect(overview.text()).toContain('线径与孔位要求不一致')
    expect(overview.text()).toContain('导线 E')
    await wrapper.find('.issue-item').trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('线径与孔位要求不一致')
    expect(detail.text()).toContain('4 号孔要求 0.75 的线')
  })

  it('搜索只剩命中的导线，备用行一起收起来', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('.search-input').setValue('C1')
    await flushPromises()
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('C1-0.75 [P1]')
    expect(texts).not.toContain('E-0.75')
    expect(wrapper.findAll('line.spare-line')).toHaveLength(0)
    expect(wrapper.findAll('.wire-row')).toHaveLength(1)
  })

  it('「仅看问题」只留出问题的导线，并给问题导线打错误标', async () => {
    const wrapper = mountView()
    await flushPromises()
    const toggle = wrapper.findAll('button').find((node) => node.text().includes('仅看问题'))
    await toggle!.trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.wire-row')).toHaveLength(1)
    expect(wrapper.find('.wire-row').text()).toContain('E-0.75')
    expect(wrapper.find('.wire-row').classes()).toContain('sev-error')
    expect(wrapper.findAll('line.spare-line')).toHaveLength(0)
  })

  it('目录点另一只接插件会重读它的回路图', async () => {
    const wrapper = mountView()
    await flushPromises()
    const other = wrapper.findAll('.dir-item').find((node) => node.text().includes('CN1'))
    await other!.trigger('click')
    expect(mocks.harnessSchematic).toHaveBeenCalledWith('h-0003', 'c-0002')
  })

  it('点对端卡片下钻，出现返回按钮，返回回到原接插件', async () => {
    mocks.harnessSchematic.mockImplementation(async (_harnessId: string, connector: string) => {
      if (connector === 'c-0002') return doc({ connector: 'c-0002', code: 'CN1', name: '车身插头', role: '插座' })
      return doc()
    })
    const wrapper = mountView()
    await flushPromises()
    await wrapper.findAll('rect.hit.far-hit')[0].trigger('click')
    await flushPromises()
    expect(mocks.harnessSchematic).toHaveBeenLastCalledWith('h-0003', 'c-0002')
    const back = wrapper.findAll('button').find((node) => node.text().includes('返回 CN6A'))
    expect(back).toBeTruthy()
    await back!.trigger('click')
    await flushPromises()
    expect(mocks.harnessSchematic).toHaveBeenLastCalledWith('h-0003', 'c-0001')
  })
})

describe('接线图逻辑投影（第 5 阶段）', () => {
  it('孔位行旁有逻辑关联小标，底部画出逻辑导线物理路径，点导线检查器能看到关联', async () => {
    mocks.listDevices.mockResolvedValue([
      {
        id: 'd-1',
        tag: 'ECU',
        name: '控制器',
        category: '',
        systemTag: '',
        location: '',
        coord: '',
        remark: '',
        functional: { kind: 'module', ports: [{ id: 'A1', name: '雾灯输出', role: 'out' }], links: [], positions: [] }
      },
      {
        id: 'd-2',
        tag: 'LAMP',
        name: '雾灯',
        category: '',
        systemTag: '',
        location: '',
        coord: '',
        remark: '',
        functional: { kind: 'module', ports: [{ id: 'B1', name: '正极', role: 'in' }], links: [], positions: [] }
      }
    ])
    mocks.harnessLogicalWires.mockResolvedValue([
      { id: 'lw-1', code: 'L01', fromDevice: 'd-1', fromPort: 'A1', toDevice: 'd-2', toPort: 'B1', remark: '' }
    ])
    mocks.loadHarness.mockResolvedValue({
      id: 'h-0003',
      code: 'HX-0101',
      name: '仪表线束（演示）',
      remark: '',
      drawings: [],
      progress: {},
      connectors: [
        { id: 'c-0001', code: 'CN6A', name: '仪表插头', deviceId: '', role: '插头', model: 'DJ7041-1.5-21', cavities: 4, mate: 'CN1', pinMap: '', sheets: [], remark: '' },
        { id: 'c-0002', code: 'CN1', name: '车身插头', deviceId: '', role: '插座', model: 'DJ7081-6.3-21', cavities: 8, mate: 'CN6A', pinMap: '', sheets: [], remark: '' }
      ],
      pins: [
        {
          connector: 'c-0001',
          configs: {
            标准: [
              { no: '1', state: '已用', signal: 'SPD_OUT', code: '', desc: '车速信号输出(624*8)', descSrc: '', kind: '信号', dir: '', currentMa: null, wire: 75, terminal: '', fuse: '', fuseTerminal: '', ground: '', deviceId: 'd-1', devicePort: 'A1', remark: '' },
              { no: '2', state: '已用', signal: 'KL30', code: '', desc: '', descSrc: '', kind: '电源', dir: '', currentMa: null, wire: 75, terminal: '', fuse: 'f-1', fuseTerminal: 'OUT', ground: '', deviceId: '', devicePort: '', remark: '' },
              { no: '4', state: '已用', signal: 'REV_PWR', code: '', desc: '', descSrc: '', kind: '电源', dir: '', currentMa: null, wire: 75, terminal: '', fuse: '', fuseTerminal: '', ground: '', deviceId: '', devicePort: '', remark: '' }
            ]
          }
        },
        {
          connector: 'c-0002',
          configs: {
            标准: [
              { no: '3', state: '已用', signal: 'SPD', code: '', desc: '', descSrc: '', kind: '信号', dir: '', currentMa: null, wire: 75, terminal: '', fuse: '', fuseTerminal: '', ground: '', deviceId: 'd-2', devicePort: 'B1', remark: '' }
            ]
          }
        }
      ]
    })
    mocks.harnessPower.mockResolvedValue({
      fuses: [
        {
          fuse: { id: 'f-1', code: 'F01', ratingMa: 15000, kind: '', upstream: 'BAT', place: '', remark: '' },
          members: [],
          loadMa: 0,
          chain: [],
          sourceText: '常电 BAT',
          overload: false
        }
      ],
      grounds: [],
      barePower: [],
      bareGround: [],
      problems: [],
      notes: [],
      unreadable: []
    })
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.find('.pin-logical-mark').text()).toContain('ECU.A1 · L01')
    const projectionText = wrapper.find('.logical-projection').text()
    expect(projectionText).toContain('逻辑投影')
    expect(projectionText).toContain('L01')
    expect(projectionText).toContain('物理贯通')
    expect(projectionText).toContain('导线 C1')
    expect(wrapper.findAll('.pin-logical-dot')).toHaveLength(2)

    await wrapper.findAll('rect.hit.near-hit')[0].trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('逻辑关联')
    expect(detail.text()).toContain('ECU.A1')
    expect(detail.text()).toContain('L01')
    expect(detail.text()).toContain('物理贯通')
  })

  it('备用孔的逻辑关联也能在检查器里看到完整路径卡与未贯通原因', async () => {
    mocks.listDevices.mockResolvedValue([
      {
        id: 'd-1', tag: 'ECU', name: '控制器', category: '', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'module', ports: [{ id: 'A1', name: '输出', role: 'out' }], links: [], positions: [] }
      },
      {
        id: 'd-2', tag: 'LAMP', name: '雾灯', category: '', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'module', ports: [{ id: 'B1', name: '正极', role: 'in' }], links: [], positions: [] }
      }
    ])
    mocks.harnessLogicalWires.mockResolvedValue([
      { id: 'lw-1', code: 'L01', fromDevice: 'd-1', fromPort: 'A1', toDevice: 'd-2', toPort: 'B1', remark: '' }
    ])
    const pinRow = (no: string, over: Record<string, unknown> = {}) => ({
      no, state: '已用', signal: '', code: '', desc: '', descSrc: '', kind: '信号', dir: '', currentMa: null, wire: 75,
      terminal: '', fuse: '', fuseTerminal: '', ground: '', deviceId: '', devicePort: '', remark: '', ...over
    })
    mocks.loadHarness.mockResolvedValue({
      id: 'h-0003', code: 'HX-0101', name: '仪表线束（演示）', remark: '', drawings: [], progress: {},
      connectors: [
        { id: 'c-0001', code: 'CN6A', name: '仪表插头', deviceId: '', role: '插头', model: 'DJ7041-1.5-21', cavities: 4, mate: 'CN1', pinMap: '', sheets: [], remark: '' },
        { id: 'c-0002', code: 'CN1', name: '车身插头', deviceId: '', role: '插座', model: 'DJ7081-6.3-21', cavities: 8, mate: 'CN6A', pinMap: '', sheets: [], remark: '' }
      ],
      pins: [
        {
          connector: 'c-0001',
          configs: {
            标准: [
              pinRow('1'),
              pinRow('3', { state: '备用', deviceId: 'd-1', devicePort: 'A1' })
            ]
          }
        },
        { connector: 'c-0002', configs: { 标准: [pinRow('3', { deviceId: 'd-2', devicePort: 'B1' })] } }
      ]
    })
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.find('.logical-projection').text()).toContain('物理图不连通')
    await wrapper.find('rect.hit.extra-hit').trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('逻辑关联')
    expect(detail.find('.logic-path-card').text()).toContain('ECU.A1 → LAMP.B1')
    expect(detail.find('.logic-path-notes').text()).toContain('物理图里不连通')
  })

  it('线束列表读取失败时只关掉路径投影，不把显式逻辑导线误报成仅逻辑连接', async () => {
    mocks.listHarness.mockReset()
    mocks.listHarness.mockResolvedValueOnce([
      { id: 'h-0003', code: 'HX-0101', name: '仪表线束（演示）', connectorCount: 4, remark: '' }
    ])
    mocks.listHarness.mockRejectedValue(new Error('线束列表读取失败'))
    mocks.listDevices.mockResolvedValue([
      {
        id: 'd-1', tag: 'ECU', name: '控制器', category: '', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'module', ports: [{ id: 'A1', name: '输出', role: 'out' }], links: [], positions: [] }
      },
      {
        id: 'd-2', tag: 'LAMP', name: '雾灯', category: '', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'module', ports: [{ id: 'B1', name: '正极', role: 'in' }], links: [], positions: [] }
      }
    ])
    mocks.harnessLogicalWires.mockResolvedValue([
      { id: 'lw-1', code: 'L01', fromDevice: 'd-1', fromPort: 'A1', toDevice: 'd-2', toPort: 'B1', remark: '' }
    ])
    const pinRow = (no: string, over: Record<string, unknown> = {}) => ({
      no, state: '已用', signal: '', code: '', desc: '', descSrc: '', kind: '信号', dir: '', currentMa: null, wire: 75,
      terminal: '', fuse: '', fuseTerminal: '', ground: '', deviceId: '', devicePort: '', remark: '', ...over
    })
    mocks.loadHarness.mockResolvedValue({
      id: 'h-0003', code: 'HX-0101', name: '仪表线束（演示）', remark: '', drawings: [], progress: {},
      connectors: [
        { id: 'c-0001', code: 'CN6A', name: '仪表插头', deviceId: '', role: '插头', model: 'DJ7041-1.5-21', cavities: 4, mate: 'CN1', pinMap: '', sheets: [], remark: '' },
        { id: 'c-0002', code: 'CN1', name: '车身插头', deviceId: '', role: '插座', model: 'DJ7081-6.3-21', cavities: 8, mate: 'CN6A', pinMap: '', sheets: [], remark: '' }
      ],
      pins: [
        { connector: 'c-0001', configs: { 标准: [pinRow('1', { deviceId: 'd-1', devicePort: 'A1' })] } },
        { connector: 'c-0002', configs: { 标准: [pinRow('3', { deviceId: 'd-2', devicePort: 'B1' })] } }
      ]
    })
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.find('.pin-logical-mark').text()).toContain('ECU.A1')
    expect(wrapper.find('.pin-logical-mark').text()).not.toContain('L01')
    expect(wrapper.find('.logical-projection').exists()).toBe(false)
    expect(wrapper.text()).not.toContain('仅逻辑连接')
  })
})

describe('并接点圆点与分支（§23）', () => {
  it('对端是并接点时画圆点组、标「466 · 3 路」，不画对端框；点开能看全部分支', async () => {
    const base = doc()
    const withSplice: SchematicDoc = {
      ...base,
      rows: [
        {
          near: { no: '1', signal: 'KL30', desc: '常电', kind: '电源', wireReq: 75 },
          far: { no: '', signal: '', desc: '', kind: '', wireReq: null },
          farConnector: '',
          farCode: '466',
          wire: { id: 'w-0001', no: '466A', size: 75, color: '红', color2: '', group: '' },
          outward: true,
          farNode: {
            id: 'n-0001',
            label: '466',
            wires: 3,
            branches: [
              { connector: 'c-0001', code: 'CN6A', pin: '1', wire: '466A', wireId: 'w-0001' },
              { connector: 'c-0002', code: 'CN1', pin: '2', wire: '466B', wireId: 'w-0002' },
              { connector: '', code: '搭铁 gp-0001', pin: '', wire: '466C', wireId: 'w-0003' }
            ]
          }
        }
      ],
      spare: [],
      empty: [],
      dangling: []
    }
    mocks.harnessSchematic.mockResolvedValue(withSplice)
    const wrapper = mountView()
    await flushPromises()

    expect(wrapper.findAll('circle.junction')).toHaveLength(1)
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('466 · 3 路')
    expect(texts).toContain('点击查看 3 路分支')
    expect(wrapper.findAll('.far-card')).toHaveLength(0)

    await wrapper.find('.splice-group').trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('466')
    expect(detail.text()).toContain('全部分支')
    expect(detail.text()).toContain('CN1.2')
    expect(detail.text()).toContain('搭铁 gp-0001')
  })

  it('在并接点分支里点另一只接插件会下钻', async () => {
    const base = doc()
    const withSplice: SchematicDoc = {
      ...base,
      rows: [
        {
          near: { no: '1', signal: 'KL30', desc: '常电', kind: '电源', wireReq: null },
          far: { no: '', signal: '', desc: '', kind: '', wireReq: null },
          farConnector: '',
          farCode: '466',
          wire: { id: 'w-0001', no: '466A', size: 75, color: '红', color2: '', group: '' },
          outward: true,
          farNode: {
            id: 'n-0001',
            label: '466',
            wires: 2,
            branches: [
              { connector: 'c-0001', code: 'CN6A', pin: '1', wire: '466A', wireId: 'w-0001' },
              { connector: 'c-0002', code: 'CN1', pin: '2', wire: '466B', wireId: 'w-0002' }
            ]
          }
        }
      ],
      spare: [],
      empty: [],
      dangling: []
    }
    mocks.harnessSchematic.mockImplementation(async (_harnessId: string, connector: string) => {
      if (connector === 'c-0002') return doc({ connector: 'c-0002', code: 'CN1', name: '车身插头', role: '插座' })
      return withSplice
    })
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('.splice-group').trigger('click')
    const branch = wrapper.findAll('.branch-item').find((node) => node.text().includes('CN1.2'))
    await branch!.trigger('click')
    await flushPromises()
    expect(mocks.harnessSchematic).toHaveBeenLastCalledWith('h-0003', 'c-0002')
  })
})

describe('全束搜索与交互', () => {
  it('全束搜索能跳另一只接插件，并压入返回栈', async () => {
    mocks.harnessSchematic.mockImplementation(async (_harnessId: string, connector: string) => {
      if (connector === 'c-0002') return doc({ connector: 'c-0002', code: 'CN1', name: '车身插头', role: '插座' })
      return doc()
    })
    const wrapper = mountView()
    await flushPromises()
    const input = wrapper.find('.ss-input')
    await input.trigger('focus')
    expect(wrapper.find('.ss-panel').text()).toContain('导线 2')
    await input.setValue('车身插头')
    await flushPromises()
    expect(wrapper.find('.ss-hit').text()).toContain('接插件')
    await wrapper.find('.ss-hit').trigger('mousedown')
    await flushPromises()
    expect(mocks.harnessSchematic).toHaveBeenLastCalledWith('h-0003', 'c-0002')
    expect(wrapper.find('.doc-head').text()).toContain('CN1')
    const back = wrapper.findAll('button').find((node) => node.text().includes('返回 CN6A'))
    expect(back).toBeTruthy()
  })

  it('命中当前图里的导线只选中，不重读，也不留筛选', async () => {
    const wrapper = mountView()
    await flushPromises()
    const before = mocks.harnessSchematic.mock.calls.length
    await wrapper.find('.search-input').setValue('C1')
    await flushPromises()
    const input = wrapper.find('.ss-input')
    await input.trigger('focus')
    await input.setValue('E')
    await flushPromises()
    await wrapper.find('.ss-hit').trigger('mousedown')
    await flushPromises()
    expect(mocks.harnessSchematic.mock.calls.length).toBe(before)
    expect(wrapper.find('.wire-row.selected').text()).toContain('E-0.75')
    // 图内筛选被清空，两根线都在
    expect(wrapper.findAll('.wire-row')).toHaveLength(2)
  })

  it('Ctrl+K 聚焦全束搜索，Enter 选中命中的孔位导线', async () => {
    const wrapper = mountView()
    await flushPromises()
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true }))
    await flushPromises()
    expect(wrapper.find('.ss-panel').exists()).toBe(true)
    await wrapper.find('.ss-input').setValue('CN6A.1')
    await flushPromises()
    expect(wrapper.find('.ss-hit').text()).toContain('CN6A.1')
    await wrapper.find('.ss-input').trigger('keydown', { key: 'Enter' })
    await flushPromises()
    expect(wrapper.find('.wire-row.selected').text()).toContain('C1-0.75')
  })

  it('画布快捷键：+ 放大、Esc 取消选中，导线行带悬停底色层', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.findAll('.wire-row .row-hover')).toHaveLength(2)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '1' }))
    await flushPromises()
    expect(wrapper.find('.zoom-label').text()).toBe('100%')
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '+' }))
    await flushPromises()
    expect(wrapper.find('.zoom-label').text()).toBe('115%')
    await wrapper.findAll('rect.hit.near-hit')[0].trigger('click')
    expect(wrapper.find('.wire-row.selected').exists()).toBe(true)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    await flushPromises()
    expect(wrapper.find('.wire-row.selected').exists()).toBe(false)
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '0' }))
    await flushPromises()
    expect(wrapper.find('.zoom-label').text()).not.toBe('115%')
  })
})