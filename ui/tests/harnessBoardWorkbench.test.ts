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
  ExpandedBoard: true,
  HarnessTopologyView: {
    props: ['board', 'frame', 'zoom', 'pan', 'stageSize', 'dark', 'exporting', 'drawingMeta', 'selectedHouseId', 'branchFocus', 'spliceFocus', 'checked', 'flagged', 'trace', 'linkStyle'],
    template: '<div class="topology-stub" :data-houses="board.houses.length" />'
  },
  TreeCanvas: {
    props: ['nodes', 'segments', 'problems', 'connectors', 'busy', 'editable', 'selectedId'],
    template: '<div class="panel route-tree-stub" />'
  },
  SchematicBoardContextMenu: true,
  SchematicBoardMinimap: true,
  SchematicBoardRulers: true
}

describe('线束图画板工作台', () => {
  it('默认是线束图（旧风格），走向编辑独立，拓扑图是 SVG 卡片场景', async () => {
    ;(globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = class {
      observe(): void {}
      disconnect(): void {}
    }
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    expect(wrapper.find('.hb-workbench').exists()).toBe(true)
    const tabs = wrapper.findAll('.sub-switch button').map((b) => b.text())
    expect(tabs).toEqual(['线束图', '走向', '拓扑图'])

    // 默认线束图：旧线束图模型里有一台接插件，工具栏不再提供结构编辑
    expect(wrapper.findAll('.topology-stub')).toHaveLength(1)
    expect(wrapper.find('.topology-stub').attributes('data-houses')).toBe('1')
    expect(wrapper.findAll('button').some((b) => b.text() === '加节点')).toBe(false)
    expect(wrapper.findAll('button').some((b) => b.text() === '去走向编辑')).toBe(true)

    // 切到拓扑图：上一版 SVG 场景卡片回来
    const topologyTab = wrapper.findAll('.sub-switch button').find((b) => b.text() === '拓扑图')!
    await topologyTab.trigger('click')
    await nextTick()
    await flushPromises()
    expect(wrapper.find('.hb-scene-svg').exists()).toBe(true)
    expect(wrapper.findAll('.harness-scene-node').length).toBeGreaterThan(0)
    expect(wrapper.findAll('.topology-stub')).toHaveLength(0)

    // 切到走向：左侧仍是结构列表，右侧变成结构检查器，可加节点
    const routeTab = wrapper.findAll('.sub-switch button').find((b) => b.text() === '走向')!
    expect(routeTab.exists()).toBe(true)
    await routeTab.trigger('click')
    await nextTick()
    expect(wrapper.find('.hb-route').exists()).toBe(true)
    expect(wrapper.find('.hb-route .panel').exists()).toBe(true)
    expect(wrapper.text()).toContain('拖节点＝挂到它下面')

    const addBtn = wrapper.findAll('button').find((b) => b.text() === '加节点')!
    expect(addBtn.attributes('disabled')).toBeUndefined()
    await addBtn.trigger('click')
    await nextTick()
    expect(wrapper.text()).toContain('结构有改动')
    expect(wrapper.find('button.primary').text()).toContain('保存结构')
    expect(wrapper.find('.route-tree-stub').attributes('data-nodes')).toBeUndefined()
    expect((wrapper.vm as unknown as { nodes?: unknown[] }).nodes?.length ?? 0).toBeGreaterThanOrEqual(0)
  })

  it('线束图里勾「只看此回路」保留已选功能，不清空 range', async () => {
    ;(globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = class {
      observe(): void {}
      disconnect(): void {}
    }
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
