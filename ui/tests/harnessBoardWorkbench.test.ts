import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { nextTick } from 'vue'

import HarnessBoardWorkbench from '../src/components/harness/HarnessBoardWorkbench.vue'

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
  SchematicBoardContextMenu: true,
  SchematicBoardMinimap: true,
  SchematicBoardRulers: true
}

function fakeResizeObserver(): void {
  ;(globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = class {
    observe(): void {}
    disconnect(): void {}
  }
}

describe('线束图画板工作台', () => {
  it('单页现代线束图：端子线 / 原理图双模式，结构编辑并入同一画板', async () => {
    fakeResizeObserver()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    expect(wrapper.find('.hb-workbench').exists()).toBe(true)
    // 不再有「线束图 / 走向 / 拓扑图」三页签，改为接插件双显示模式
    expect(wrapper.findAll('.sub-switch')).toHaveLength(0)
    const modes = wrapper.findAll('.hb-mode-switch button').map((b) => b.text())
    expect(modes).toEqual(['端子线', '原理图'])

    // 默认端子线：公共画板 SVG 场景，节点按 terminal 模式渲染
    expect(wrapper.find('.hb-scene-svg').exists()).toBe(true)
    expect(wrapper.findAll('.harness-scene-node').length).toBeGreaterThan(0)
    expect(wrapper.find('.harness-scene-node.mode-terminal').exists()).toBe(true)
    expect(wrapper.find('.pin-row').exists()).toBe(true)
    expect(wrapper.findAll('button').some((b) => b.text() === '去走向编辑')).toBe(false)

    // 切原理图：同一场景、同一节点，只换成孔位表绘制
    const schematicBtn = wrapper.findAll('.hb-mode-switch button').find((b) => b.text() === '原理图')!
    await schematicBtn.trigger('click')
    await nextTick()
    expect(wrapper.find('.harness-scene-node.mode-schematic').exists()).toBe(true)
    expect(wrapper.find('.harness-scene-node.mode-terminal').exists()).toBe(false)

    // 结构编辑并入本页：打开后出现编辑条，可加分支点并产生未保存改动
    const editBtn = wrapper.findAll('button').find((b) => b.text() === '结构编辑')!
    await editBtn.trigger('click')
    await nextTick()
    expect(wrapper.find('.hb-editbar').exists()).toBe(true)
    const addBtn = wrapper.findAll('.hb-editbar button').find((b) => b.text() === '加分支点')!
    expect(addBtn.attributes('disabled')).toBeUndefined()
    await addBtn.trigger('click')
    await nextTick()
    expect(wrapper.text()).toContain('结构有改动')
    expect(wrapper.findAll('.hb-editbar button').some((b) => b.text().includes('保存结构'))).toBe(true)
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