import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { nextTick } from 'vue'

import HarnessBoardWorkbench from '../src/components/harness/HarnessBoardWorkbench.vue'
import { uiExtraSet } from '../src/api/uiExtra'

const connectors = [
  {
    id: 'c-1',
    code: 'HX01',
    name: '顶灯',
    deviceId: '',
    role: '',
    model: '',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
]
const pins = [
  {
    connector: 'c-1',
    configs: {
      标准: [
        {
          no: '1',
          state: '已用',
          signal: '30',
          code: '30',
          desc: '',
          descSrc: '',
          kind: '',
          dir: '',
          currentMa: null,
          wire: 100,
          terminal: '',
          fuse: '',
          ground: '',
          remark: ''
        }
      ]
    }
  }
]
const tree = {
  nodes: [{ id: 'n-1', kind: '接插件', connector: 'c-1', name: '顶灯 1', remark: '', coord: '' }],
  segments: [],
  problems: []
}

vi.mock('../src/api/harness', () => ({
  loadHarness: vi.fn(async () => ({
    id: 'h-1',
    code: 'H01',
    name: '主线束',
    connectors,
    pins,
    drawings: [],
    drawingProps: {},
    revisions: []
  })),
  harnessTree: vi.fn(async () => tree),
  harnessWires: vi.fn(async () => ({ wires: [], splices: [] })),
  harnessPower: vi.fn(async () => ({ fuses: [], grounds: [], boxes: [] })),
  harnessProject: vi.fn(() => 'p-1'),
  saveHarnessTree: vi.fn(async () => tree),
  saveHarnessExtras: vi.fn(async () => ({ fixedPoints: [], protections: [], attachments: [] })),
  seedHarnessTree: vi.fn(async () => tree)
}))
vi.mock('../src/api/electric', () => ({ listElectric: vi.fn(async () => []) }))
vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => null),
  uiExtraSet: vi.fn(async () => undefined)
}))
vi.mock('../src/api/boardWindow', () => ({ openBoardWindow: vi.fn(async () => undefined) }))
vi.mock('../src/ui/feedback', () => ({
  toastError: vi.fn(),
  toastOk: vi.fn(),
  confirmAction: vi.fn(async () => true)
}))

const stubs = {
  DrawingMetaDialog: true,
  ContextMenu: true,
  SchematicBoardMinimap: true,
  SchematicBoardRulers: true,
  HarnessSchematicLayer: {
    props: [
      'board',
      'frame',
      'dark',
      'selectedNodeKey',
      'selectedKeys',
      'selectedEdgeId',
      'selectedPinKey',
      'selectedWireId',
      'wireMode',
      'flagged',
      'showPinLabels',
      'editStructure',
      'reparentTargetKey',
      'dragGhost'
    ],
    template:
      '<g class="diagram-layer-stub" :data-houses="board.houses.length" :data-runs="board.edges.length" :data-dark="String(Boolean(dark))" :data-labels="String(Boolean(showPinLabels))" :data-edit="String(Boolean(editStructure))"></g>'
  }
}

function fakeResizeObserver(): void {
  ;(globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = class {
    observe(): void {}
    disconnect(): void {}
  }
}

describe('线束图画板工作台', () => {
  it('原理图式线束图为唯一主视图：孔位标注开关 + 结构编辑并入同一画板', async () => {
    fakeResizeObserver()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    expect(wrapper.find('.hb-workbench').exists()).toBe(true)
    // 不再有「线束图 / 走向 / 拓扑图」三页签，也不再保留双显示模式切换
    expect(wrapper.findAll('.sub-switch')).toHaveLength(0)
    expect(wrapper.find('.hb-mode-switch').exists()).toBe(false)
    expect(wrapper.text()).toContain('原理图式线束图')

    // 唯一 SVG 画板舞台承载原理图式线束图层（全孔位接插件 + 整束端子线 + 单线追踪）
    expect(wrapper.find('.hb-scene-svg').exists()).toBe(true)
    expect(wrapper.find('.hb-scene-svg').attributes('data-view')).toBe('schematic-harness')
    const layer = wrapper.find('.diagram-layer-stub')
    expect(layer.exists()).toBe(true)
    expect(Number(layer.attributes('data-houses'))).toBeGreaterThan(0)
    expect(Number(layer.attributes('data-runs'))).toBeGreaterThanOrEqual(0)
    expect(layer.attributes('data-labels')).toBe('true')
    expect(layer.attributes('data-edit')).toBe('false')

    // 原理图画板同款网格：默认显示，可一键显隐；导出由 exporting 控制不进入图纸
    expect(wrapper.find('.hb-paper-grid').exists()).toBe(true)
    const gridBtn = wrapper.findAll('button').find((b) => b.text() === '网格')!
    expect(gridBtn.classes()).toContain('active')
    await gridBtn.trigger('click')
    await nextTick()
    expect(wrapper.find('.hb-paper-grid').exists()).toBe(false)
    await gridBtn.trigger('click')
    await nextTick()
    expect(wrapper.find('.hb-paper-grid').exists()).toBe(true)

    // 孔位标注开关在工具栏上，可切换
    const labelBtn = wrapper.findAll('button').find((b) => b.text() === '孔位标注')!
    expect(labelBtn.classes()).toContain('active')
    await labelBtn.trigger('click')
    await nextTick()
    expect(wrapper.find('.diagram-layer-stub').attributes('data-labels')).toBe('false')
    expect(labelBtn.classes()).not.toContain('active')

    // 点左侧接插件：检查器给出只读孔位表
    const houseRow = wrapper.findAll('.hb-left .hb-row').find((b) => b.text().includes('HX01'))!
    await houseRow.trigger('click')
    await nextTick()
    await nextTick()
    expect(wrapper.find('.hb-pin-table').exists()).toBe(true)
    expect(wrapper.find('.hb-pin-table').text()).toContain('端子代号')

    // 结构编辑直接在当前端子接线视图进行：不换视图、不换舞台，可加分支点并产生未保存改动
    const editBtn = wrapper.findAll('button').find((b) => b.text() === '结构编辑')!
    await editBtn.trigger('click')
    await nextTick()
    await nextTick()
    expect(wrapper.find('.hb-editbar').exists()).toBe(true)
    expect(wrapper.find('.hb-scene-svg').exists()).toBe(true)
    expect(wrapper.find('.diagram-layer-stub').exists()).toBe(true)
    expect(wrapper.find('.diagram-layer-stub').attributes('data-edit')).toBe('true')
    const addBtn = wrapper.findAll('.hb-editbar button').find((b) => b.text() === '加分支点')!
    expect(addBtn.attributes('disabled')).toBeUndefined()
    await addBtn.trigger('click')
    await nextTick()
    expect(wrapper.text()).toContain('结构有改动')
    expect(wrapper.findAll('.hb-editbar button').some((b) => b.text().includes('保存结构'))).toBe(true)
  })

  it('接插件检查器可手动覆盖出线方向并随版面保存', async () => {
    fakeResizeObserver()
    vi.mocked(uiExtraSet).mockClear()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const houseRow = wrapper.findAll('.hb-left .hb-row').find((b) => b.text().includes('HX01'))!
    await houseRow.trigger('click')
    await nextTick()
    await nextTick()
    const select = wrapper.find('select.hb-exit-select')
    expect(select.exists()).toBe(true)
    expect((select.element as HTMLSelectElement).value).toBe('auto')
    await select.setValue('up')
    await flushPromises()
    await nextTick()
    expect(vi.mocked(uiExtraSet)).toHaveBeenLastCalledWith('harness-board-layout-v2:h-1', {
      exits: { 'house:c-1': 'up' }
    })
    expect((wrapper.find('select.hb-exit-select').element as HTMLSelectElement).value).toBe('up')

    await wrapper.find('select.hb-exit-select').setValue('auto')
    await flushPromises()
    expect(vi.mocked(uiExtraSet)).toHaveBeenLastCalledWith('harness-board-layout-v2:h-1', null)
  })

  it('线束图里勾「只看此回路」保留已选功能，不清空 range', async () => {
    fakeResizeObserver()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const kindSelect = wrapper.findAll('select.tb-select')[0]
    await kindSelect.setValue('feature')
    await nextTick()
    const featureSelect = wrapper.findAll('select.tb-select').find((s) => s.text().includes('30'))!
    await featureSelect.setValue('30')
    await nextTick()
    expect(wrapper.find('.hb-check').exists()).toBe(true)
    const box = wrapper.find('.hb-check input[type="checkbox"]')
    await box.setValue(true)
    await nextTick()
    await flushPromises()
    // 复选框还留着、功能值没被清空
    expect(wrapper.find('.hb-check').exists()).toBe(true)
    const selected = wrapper.findAll('select.tb-select').find((s) => s.text().includes('30'))!
    expect((selected.element as HTMLSelectElement).value).toBe('30')
    expect((box.element as HTMLInputElement).checked).toBe(true)
  })
})