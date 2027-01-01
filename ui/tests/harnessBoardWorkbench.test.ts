import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { nextTick } from 'vue'

import HarnessBoardWorkbench from '../src/components/harness/HarnessBoardWorkbench.vue'
import { harnessTree, harnessWires, loadHarness, saveHarnessSplices, saveHarnessTree } from '../src/api/harness'
import { uiExtraGet, uiExtraSet } from '../src/api/uiExtra'
import { saveHarnessBoardLayout } from '../src/api/schematic'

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

const platformState = vi.hoisted(() => ({ android: false }))
vi.mock('../src/ui/platform', () => ({
  isAndroidClient: () => platformState.android
}))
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
  saveHarnessSplices: vi.fn(async () => ({ wires: [], splices: [] })),
  saveHarnessExtras: vi.fn(async () => ({ fixedPoints: [], protections: [], attachments: [] })),
  seedHarnessTree: vi.fn(async () => tree)
}))
vi.mock('../src/api/connectorLibrary', () => ({ listConnectorParts: vi.fn(async () => []) }))
vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => null),
  uiExtraSet: vi.fn(async () => undefined)
}))
vi.mock('../src/api/schematic', () => ({
  getHarnessBoardLayout: vi.fn(async () => null),
  saveHarnessBoardLayout: vi.fn(async () => null)
}))
vi.mock('../src/api/boardWindow', () => ({ openBoardWindow: vi.fn(async () => undefined) }))
vi.mock('../src/ui/feedback', () => ({
  toastError: vi.fn(),
  toastOk: vi.fn(),
  confirmAction: vi.fn(async () => true)
}))

const stubs = {
  DrawingMetaDialog: true,
  ContextMenu: {
    name: 'ContextMenu',
    props: ['open', 'x', 'y', 'items', 'header', 'width', 'subWidth', 'hoverDelay'],
    emits: ['pick', 'close'],
    template: '<div class="ctx-stub"></div>'
  },
  SchematicBoardMinimap: true,
  SchematicBoardRulers: true,
  HarnessSchematicLayer: {
    name: 'HarnessSchematicLayer',
    props: [
      'board',
      'frame',
      'dark',
      'selectedNodeKey',
      'selectedKeys',
      'selectedEdgeId',
      'selectedPinKey',
      'selectedWireId',
      'viewMode',
      'wireMode',
      'flagged',
      'showPinLabels',
      'editStructure',
      'connectMode',
      'connectSourceKey',
      'connectTargetKeys',
      'reparentTargetKey',
      'dragGhost'
    ],
    template:
      '<g class="diagram-layer-stub" :data-houses="board.houses.length" :data-selected="(selectedKeys || []).join(\',\')" :data-runs="board.edges.length" :data-branches="board.branches.length" :data-dark="String(Boolean(dark))" :data-labels="String(Boolean(showPinLabels))" :data-edit="String(Boolean(editStructure))" :data-connect="String(Boolean(connectMode))" :data-connect-source="connectSourceKey || \'\'" :data-connect-targets="(connectTargetKeys || []).join(\',\')" :data-wire="selectedWireId" :data-view="viewMode" :data-mode="wireMode"></g>'
  }
}

function fakeResizeObserver(): void {
  ;(globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = class {
    observe(): void {}
    disconnect(): void {}
  }
}

describe('线束图画板工作台', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    localStorage.clear()
    platformState.android = false
    vi.mocked(saveHarnessSplices).mockClear()
    vi.mocked(saveHarnessTree).mockClear()
  })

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

    // 进结构编辑：不再显示旧的结构编辑条，用节点 / 画板右键菜单承接结构操作
    const editBtn = wrapper.findAll('button').find((b) => b.text() === '结构编辑')!
    await editBtn.trigger('click')
    await nextTick()
    await nextTick()
    expect(wrapper.find('.hb-editbar').exists()).toBe(false)
    expect(wrapper.find('.hb-scene-svg').exists()).toBe(true)
    expect(wrapper.find('.diagram-layer-stub').exists()).toBe(true)
    expect(wrapper.find('.diagram-layer-stub').attributes('data-edit')).toBe('true')

    // 长按/右键空白画板：画板菜单里有加分支点、重铺一版、撤销 / 重做等结构操作
    const openBlankMenu = async () => {
      await wrapper.find('.hb-stage').trigger('contextmenu', { clientX: 40, clientY: 40 })
      await nextTick()
      return wrapper.findComponent({ name: 'ContextMenu' })
    }
    const blankMenu = await openBlankMenu()
    const blankItems = blankMenu.props('items') as { kind?: string }[]
    expect(blankItems.some((item) => item.kind === 'add-branch')).toBe(true)
    expect(blankItems.some((item) => item.kind === 'seed-route')).toBe(true)
    expect(blankItems.some((item) => item.kind === 'undo')).toBe(true)
    blankMenu.vm.$emit('pick', 'add-branch')
    await nextTick()
    expect(wrapper.find('.diagram-layer-stub').attributes('data-branches')).toBe('1')
    // 连续创建分支点：选中的新分支点还没有其他下级，也允许继续串分支点（只保留检查警告）。
    const secondMenu = await openBlankMenu()
    secondMenu.vm.$emit('pick', 'add-branch')
    await nextTick()
    expect(wrapper.find('.diagram-layer-stub').attributes('data-branches')).toBe('2')
    expect(wrapper.text()).toContain('结构有改动')
    expect(wrapper.findAll('button').some((b) => b.text().includes('保存结构'))).toBe(true)
  })

  it('连线模式：点选源节点再点目标上级，复用走向草稿改上级并保存', async () => {
    fakeResizeObserver()
    vi.mocked(loadHarness).mockResolvedValueOnce({
      id: 'h-1',
      code: 'H01',
      name: '主线束',
      connectors: [
        connectors[0],
        { ...connectors[0], id: 'c-2', code: 'HX02', name: '尾灯' }
      ],
      pins: [],
      drawings: [],
      drawingProps: {},
      revisions: []
    } as never)
    vi.mocked(harnessTree).mockResolvedValueOnce({
      nodes: [
        { id: 'n-1', kind: '接插件', connector: 'c-1', name: '顶灯 1', remark: '', coord: '' },
        { id: 'n-2', kind: '接插件', connector: 'c-2', name: '尾灯 1', remark: '', coord: '' }
      ],
      segments: [],
      problems: []
    })
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const layer = () => wrapper.find('.diagram-layer-stub')
    expect(layer().attributes('data-runs')).toBe('0')
    // 连线模式是独立按钮：不先点「结构编辑」也能进，自动切入结构编辑
    const connectBtn = wrapper.findAll('button').find((b) => b.text() === '连线模式')!
    expect(connectBtn.classes()).not.toContain('active')
    await connectBtn.trigger('click')
    await nextTick()
    expect(connectBtn.classes()).toContain('active')
    expect(connectBtn.text()).toBe('退出连线')
    expect(layer().attributes('data-edit')).toBe('true')
    expect(layer().attributes('data-connect')).toBe('true')

    const layerVm = wrapper.findComponent({ name: 'HarnessSchematicLayer' }).vm
    layerVm.$emit('pick-node', 'house:c-1')
    await nextTick()
    expect(layer().attributes('data-connect-source')).toBe('house:c-1')
    expect(layer().attributes('data-connect-targets')).toBe('house:c-2')
    expect(wrapper.find('.hb-connect-tag').text()).toContain('起点：顶灯 1')

    layerVm.$emit('pick-node', 'house:c-2')
    await nextTick()
    expect(layer().attributes('data-runs')).toBe('1')
    expect(layer().attributes('data-connect-source')).toBe('')
    expect(wrapper.text()).toContain('结构有改动')

    await connectBtn.trigger('click')
    await nextTick()
    expect(layer().attributes('data-connect')).toBe('false')
  })

  it('接插件检查器可手动覆盖出线方向并随版面保存', async () => {
    fakeResizeObserver()
    vi.mocked(uiExtraSet).mockClear()
    vi.mocked(saveHarnessBoardLayout).mockClear()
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
    const findExitSelect = () =>
      wrapper
        .findAllComponents({ name: 'AppSelect' })
        .find((s) => s.find('button.app-select').classes().includes('hb-exit-select'))!
    const select = findExitSelect()
    expect(select.exists()).toBe(true)
    expect(select.props('value')).toBe('auto')
    // 查看态不准直接改：必须进入结构编辑
    expect(select.props('disabled')).toBe(true)
    const editBtn = wrapper.findAll('button').find((b) => b.text() === '结构编辑')!
    await editBtn.trigger('click')
    await nextTick()
    const editSelect = findExitSelect()
    expect(editSelect.props('disabled')).toBe(false)
    editSelect.vm.$emit('change', { target: { value: 'up' } })
    await flushPromises()
    await nextTick()
    expect(vi.mocked(saveHarnessBoardLayout)).toHaveBeenLastCalledWith('h-1', {
      exits: { 'house:c-1': 'up' }
    })
    expect(findExitSelect().props('value')).toBe('up')

    findExitSelect().vm.$emit('change', { target: { value: 'auto' } })
    await flushPromises()
    expect(vi.mocked(saveHarnessBoardLayout)).toHaveBeenLastCalledWith('h-1', null)
  })

  it('接插件检查器可新增 / 删除出线口，并作为版面数据保存', async () => {
    fakeResizeObserver()
    vi.mocked(uiExtraSet).mockClear()
    vi.mocked(saveHarnessBoardLayout).mockClear()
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
    expect(wrapper.findAll('.bp-card')).toHaveLength(1)
    expect(wrapper.find('.bp-note').text()).toContain('不进孔位表')
    // 查看态出线口只读，和出线方向一样进入结构编辑后才可新增 / 删除 / 连线
    expect(wrapper.find('.bp-add').exists()).toBe(false)
    expect((wrapper.find('.bp-field input').element as HTMLInputElement).disabled).toBe(true)
    expect(wrapper.find('.bp-link-add').exists()).toBe(false)

    const editBtn = wrapper.findAll('button').find((b) => b.text() === '结构编辑')!
    await editBtn.trigger('click')
    await nextTick()
    expect(wrapper.find('.bp-add').exists()).toBe(true)
    await wrapper.find('.bp-add').trigger('click')
    await flushPromises()
    await nextTick()
    expect(wrapper.findAll('.bp-card')).toHaveLength(2)
    const saved = vi.mocked(saveHarnessBoardLayout).mock.calls.at(-1)
    expect(saved?.[0]).toBe('h-1')
    const payload = saved?.[1] as { bundlePorts?: { id: string; connector: string; name: string; links: string[] }[] }
    expect(payload.bundlePorts).toHaveLength(1)
    expect(payload.bundlePorts?.[0]).toMatchObject({
      id: 'port-c-1-2',
      connector: 'c-1',
      name: '出线口 2',
      links: []
    })

    await wrapper.find('.bp-del').trigger('click')
    await flushPromises()
    await nextTick()
    expect(wrapper.findAll('.bp-card')).toHaveLength(1)
    expect(vi.mocked(saveHarnessBoardLayout)).toHaveBeenLastCalledWith('h-1', null)
  })

  it('点击分支点：检查器显示上下级思维导图，且上下级与相关信息只在结构编辑里可改', async () => {
    fakeResizeObserver()
    vi.mocked(harnessTree).mockResolvedValueOnce({
      nodes: [
        { id: 'n-1', kind: '接插件', connector: 'c-1', name: '顶灯 1', remark: '', coord: '' },
        { id: 'n-2', kind: '分支点', connector: '', name: '分支点 A', remark: '', coord: '' },
        { id: 'n-3', kind: '分支点', connector: '', name: '分支点 B', remark: '', coord: '' },
        { id: 'n-4', kind: '固定点', connector: '', name: '卡扣 1', remark: '', coord: '' }
      ],
      segments: [
        { id: 's-1', from: 'n-1', to: 'n-2', lengthMm: 300, lengthSrc: '图纸', wrap: '' },
        { id: 's-2', from: 'n-2', to: 'n-3', lengthMm: 200, lengthSrc: '图纸', wrap: '' },
        { id: 's-3', from: 'n-3', to: 'n-4', lengthMm: 100, lengthSrc: '图纸', wrap: '' }
      ],
      problems: []
    })
    const branchStub = {
      ...stubs,
      HarnessSchematicLayer: {
        props: stubs.HarnessSchematicLayer.props,
        template:
          '<g class="diagram-layer-stub"><button class="pick-branch" type="button" @click="$emit(\'pick-node\', \'branch:n-2\')">选分支</button></g>'
      }
    }
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs: branchStub }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    await wrapper.find('.pick-branch').trigger('click')
    await nextTick()
    const mindmap = wrapper.find('.hb-mindmap')
    expect(mindmap.exists()).toBe(true)
    expect(mindmap.text()).toContain('分支点 A')
    expect(mindmap.text()).toContain('顶灯 1')
    expect(mindmap.text()).toContain('分支点 B')
    expect(mindmap.text()).toContain('卡扣 1')
    expect(mindmap.find('.is-current').text()).toContain('分支点 A')

    // 查看态：节点信息渲染成紧凑只读摘要（不塞一堆禁用输入框），也不显示加下级和删除按钮
    expect(wrapper.find('.hb-field input[placeholder="如 分支点 A / 顶灯 1"]').exists()).toBe(false)
    const summary = wrapper.find('.hb-node-summary')
    expect(summary.exists()).toBe(true)
    expect(summary.text()).toContain('分支点 A')
    expect(summary.text()).toContain('顶灯 1')
    expect(summary.text()).toContain('上级节点')
    expect(wrapper.findAll('.hb-actions').some((el) => el.text().includes('加下级分支点'))).toBe(false)
    // 思维导图排在节点详情之后，而不是压在基础信息中间
    const nodeBlock = wrapper.find('.hb-node-block').element
    const mindmapEl = wrapper.find('.hb-mindmap').element
    expect(nodeBlock.compareDocumentPosition(mindmapEl) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()

    // 属性侧边栏：默认只读摘要，点「节点信息」里的编辑按钮单独切换只读 / 编辑
    const editBtn = wrapper.find('.hb-node-edit-btn')
    expect(editBtn.exists()).toBe(true)
    expect(editBtn.text()).toBe('编辑')
    await editBtn.trigger('click')
    await nextTick()
    expect(wrapper.find('.hb-node-edit-btn').text()).toBe('完成')
    expect((wrapper.find('.hb-field input[placeholder="如 分支点 A / 顶灯 1"]').element as HTMLInputElement).disabled).toBe(false)
    const editParent = wrapper
      .findAll('.hb-field')
      .find((field) => field.find('span').text() === '上级节点')!
      .findComponent({ name: 'AppSelect' })
    expect(editParent.props('disabled')).toBe(false)

    // 结构节点的加下级 / 删除仍归「结构编辑」模式管
    const structureBtn = wrapper.findAll('button').find((b) => b.text() === '结构编辑')!
    await structureBtn.trigger('click')
    await nextTick()
    expect(wrapper.findAll('.hb-actions').some((el) => el.text().includes('加下级分支点'))).toBe(true)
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

    const kindSelect = wrapper.findAllComponents({ name: 'AppSelect' })[0]
    kindSelect.vm.$emit('change', { target: { value: 'feature' } })
    await nextTick()
    const featureSelect = wrapper
      .findAllComponents({ name: 'AppSelect' })
      .find((s) => s.find('button.app-select').attributes('title') === '选一个功能 / 信号')!
    featureSelect.vm.$emit('change', { target: { value: '30' } })
    await nextTick()
    expect(wrapper.find('.hb-check').exists()).toBe(true)
    const box = wrapper.find('.hb-check input[type="checkbox"]')
    await box.setValue(true)
    await nextTick()
    await flushPromises()
    // 复选框还留着、功能值没被清空
    expect(wrapper.find('.hb-check').exists()).toBe(true)
    const selected = wrapper
      .findAllComponents({ name: 'AppSelect' })
      .find((s) => s.find('button.app-select').attributes('title') === '选一个功能 / 信号')!
    expect(selected.props('value')).toBe('30')
    expect((box.element as HTMLInputElement).checked).toBe(true)
  })

  it('检查器悬浮在工作区里：可隐藏，隐藏后保留恢复入口', async () => {
    fakeResizeObserver()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    expect(wrapper.find('.hb-inspector-host').exists()).toBe(true)
    const panel = wrapper.find('.hb-inspector-panel')
    expect(panel.exists()).toBe(true)
    expect(panel.isVisible()).toBe(true)
    expect(wrapper.find('.hb-side-head[title]').attributes('title')).toContain('拖动')

    await wrapper.find('.hb-hide-btn').trigger('click')
    await nextTick()
    // v-show 通过内联 display:none 隐藏面板
    expect((panel.element as HTMLElement).style.display).toBe('none')
    const restore = wrapper.find('.hb-inspector-restore')
    expect(restore.exists()).toBe(true)
    expect(restore.text()).toContain('检查器')

    await restore.trigger('click')
    await nextTick()
    expect((panel.element as HTMLElement).style.display).toBe('')
    expect(wrapper.find('.hb-inspector-restore').exists()).toBe(false)
  })

  it('左侧特征栏列出分支点与并接点，点击可定位并选中', async () => {
    fakeResizeObserver()
    vi.mocked(harnessTree).mockResolvedValueOnce({
      nodes: [
        { id: 'n-1', kind: '接插件', connector: 'c-1', name: '顶灯 1', remark: '', coord: '' },
        { id: 'n-2', kind: '分支点', connector: '', name: '分支点 A', remark: '', coord: '' }
      ],
      segments: [{ id: 's-1', from: 'n-1', to: 'n-2', lengthMm: 300, lengthSrc: '图纸', wrap: '' }],
      problems: []
    })
    vi.mocked(harnessWires).mockResolvedValueOnce({
      wires: [],
      splices: [{ id: 'sp-1', name: 'J1' }]
    } as never)
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const sections = wrapper.findAll('.hb-section')
    const branchSection = sections.find((s) => s.find('.hb-section-title').text().startsWith('分支点'))!
    expect(branchSection.exists()).toBe(true)
    expect(branchSection.find('.hb-section-title').text()).toContain('1')
    expect(branchSection.text()).toContain('分支点 A')
    await branchSection.find('.hb-row').trigger('click')
    await nextTick()
    expect(branchSection.find('.hb-row').classes()).toContain('active')
    expect(wrapper.find('.hb-card-kicker').text()).toContain('分支点')

    const spliceSection = sections.find((s) => s.find('.hb-section-title').text().startsWith('并接点'))!
    expect(spliceSection.exists()).toBe(true)
    expect(spliceSection.find('.hb-section-title').text()).toContain('1')
    expect(spliceSection.text()).toContain('J1')
    await spliceSection.find('.hb-row').trigger('click')
    await nextTick()
    expect(spliceSection.find('.hb-row').classes()).toContain('active')
    expect(wrapper.find('.hb-card-kicker').text()).toContain('并接点')
    expect(wrapper.find('.hb-card-title').text()).toContain('J1')
  })

  it('框选多选后拖动任一节点，整组一起平移并保持多选和连线重排', async () => {
    fakeResizeObserver()
    vi.mocked(loadHarness).mockResolvedValueOnce({
      id: 'h-1',
      code: 'H01',
      name: '主线束',
      connectors: [
        connectors[0],
        { ...connectors[0], id: 'c-2', code: 'HX02', name: '尾灯' }
      ],
      pins: [],
      drawings: [],
      drawingProps: {},
      revisions: []
    } as never)
    vi.mocked(uiExtraGet).mockResolvedValueOnce({
      positions: {
        'house:c-1': { x: 100, y: 100 },
        'house:c-2': { x: 300, y: 200 }
      }
    } as never)
    vi.mocked(uiExtraSet).mockClear()
    vi.mocked(saveHarnessBoardLayout).mockClear()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const layer = () => wrapper.find('.diagram-layer-stub')
    expect(Number(layer().attributes('data-houses'))).toBe(2)

    // Ctrl+A 选中全部接插件
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'a', ctrlKey: true, bubbles: true }))
    await nextTick()
    expect(layer().attributes('data-selected')).toBe('house:c-1,house:c-2')

    const layerVm = wrapper.findComponent({ name: 'HarnessSchematicLayer' }).vm
    layerVm.$emit('node-pointerdown', {
      key: 'house:c-1',
      event: {
        button: 0,
        shiftKey: false,
        altKey: false,
        clientX: 200,
        clientY: 200,
        preventDefault(): void {}
      }
    })
    await nextTick()
    window.dispatchEvent(new MouseEvent('pointermove', { clientX: 237, clientY: 223, altKey: true }))
    window.dispatchEvent(new MouseEvent('pointerup', { clientX: 237, clientY: 223, altKey: true }))
    await nextTick()
    await flushPromises()

    const saved = vi.mocked(saveHarnessBoardLayout).mock.calls.at(-1)?.[1] as {
      positions?: Record<string, { x: number; y: number }>
    }
    expect(saved?.positions).toBeTruthy()
    const p1 = saved.positions!['house:c-1']
    const p2 = saved.positions!['house:c-2']
    expect(p1).toBeTruthy()
    expect(p2).toBeTruthy()
    // 两个节点平移量一致，且确实移动了
    expect(p1.x - 100).toBeCloseTo(p2.x - 300, 3)
    expect(p1.y - 100).toBeCloseTo(p2.y - 200, 3)
    expect(Math.abs(p1.x - 100) + Math.abs(p1.y - 100)).toBeGreaterThan(0)
    // 拖动后多选状态仍在
    expect(layer().attributes('data-selected')).toContain('house:c-1')
    expect(layer().attributes('data-selected')).toContain('house:c-2')
    wrapper.unmount()
  })

  it('锁定显示后，选中节点与切换导线都不改变当前单线追踪状态', async () => {
    fakeResizeObserver()
    vi.mocked(harnessWires).mockResolvedValueOnce({
      wires: [
        {
          id: 'w-1',
          no: 'W01',
          fromConnector: 'c-1',
          fromPin: '1',
          fromNode: '',
          toConnector: '',
          toPin: '',
          toNode: '',
          wire: 100,
          color: '红',
          color2: '',
          lengthMm: 300,
          lengthSrc: '图纸',
          group: '',
          segments: [],
          remark: ''
        }
      ],
      splices: []
    } as never)
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    await wrapper.find('.hb-wire-row').trigger('click')
    await nextTick()
    const layer = () => wrapper.find('.diagram-layer-stub')
    expect(layer().attributes('data-wire')).toBe('w-1')
    const wireSelect = () =>
      wrapper
        .findAllComponents({ name: 'AppSelect' })
        .find((s) => {
          const button = s.find('button.app-select')
          return button.classes().includes('tb-select') && button.text().includes('单线')
        })!
    wireSelect().vm.$emit('update:modelValue', 'hide')
    await nextTick()
    expect(layer().attributes('data-mode')).toBe('hide')

    const lockBtn = wrapper.findAll('button').find((b) => b.text() === '锁定显示')!
    await lockBtn.trigger('click')
    await nextTick()
    expect(lockBtn.text()).toBe('已锁定显示')
    expect(lockBtn.classes()).toContain('active')
    expect(wireSelect().props('disabled')).toBe(true)
    expect(wrapper.text()).toContain('显示已锁定')

    // 选中 / 拖动节点（走 selectNodeByKey）：追踪与隐藏模式保持不变
    await wrapper.find('.hb-left .hb-row').trigger('click')
    await nextTick()
    expect(layer().attributes('data-wire')).toBe('w-1')
    expect(layer().attributes('data-mode')).toBe('hide')

    // 锁定期间再点同一根线也不会取消追踪
    await wrapper.find('.hb-wire-row').trigger('click')
    await nextTick()
    expect(layer().attributes('data-wire')).toBe('w-1')

    // Esc 先解锁但保留当前追踪，再按一次才真正取消
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    await nextTick()
    expect(layer().attributes('data-wire')).toBe('w-1')
    expect(wrapper.findAll('button').some((b) => b.text() === '锁定显示')).toBe(true)
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))
    await nextTick()
    expect(layer().attributes('data-wire')).toBe('')
    wrapper.unmount()
  })

  it('可切换原理图 / 束线图视图：隐藏孔位标注、保存本地偏好且不改版面数据', async () => {
    fakeResizeObserver()
    vi.mocked(uiExtraSet).mockClear()
    vi.mocked(saveHarnessBoardLayout).mockClear()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const layer = () => wrapper.find('.diagram-layer-stub')
    expect(layer().attributes('data-view')).toBe('schematic')
    expect(wrapper.findAll('button').some((b) => b.text() === '孔位标注')).toBe(true)

    const bundleBtn = wrapper.findAll('button').find((b) => b.text() === '束线图')!
    expect(bundleBtn.exists()).toBe(true)
    await bundleBtn.trigger('click')
    await flushPromises()
    await nextTick()
    await flushPromises()

    expect(layer().attributes('data-view')).toBe('bundle')
    expect(localStorage.getItem('carre-harness-view-mode')).toBe('bundle')
    expect(wrapper.findAll('button').some((b) => b.text() === '孔位标注')).toBe(false)
    expect(wrapper.text()).toContain('束线图')
    // 视图只是界面偏好：不写版面数据
    expect(vi.mocked(saveHarnessBoardLayout)).not.toHaveBeenCalled()

    const schematicBtn = wrapper.findAll('button').find((b) => b.text() === '原理图')!
    await schematicBtn.trigger('click')
    await flushPromises()
    await nextTick()
    expect(layer().attributes('data-view')).toBe('schematic')
    expect(localStorage.getItem('carre-harness-view-mode')).toBe('schematic')
    expect(wrapper.findAll('button').some((b) => b.text() === '孔位标注')).toBe(true)
    wrapper.unmount()
  })

  it('束线图下左侧导线列表、搜索导线与单线追踪入口一并收起', async () => {
    fakeResizeObserver()
    vi.mocked(harnessWires).mockResolvedValueOnce({
      wires: [
        {
          id: 'w-1',
          no: 'W01',
          fromConnector: 'c-1',
          fromPin: '1',
          fromNode: '',
          toConnector: '',
          toPin: '',
          toNode: '',
          wire: 100,
          color: '红',
          color2: '',
          lengthMm: 300,
          lengthSrc: '图纸',
          group: '',
          segments: [],
          remark: ''
        }
      ],
      splices: []
    } as never)
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    expect(wrapper.findAll('.hb-wire-row')).toHaveLength(1)
    const search = () => wrapper.find('input[type="search"]')
    await search().setValue('W01')
    await nextTick()
    expect(wrapper.find('.hb-search-list').text()).toContain('W01')

    const bundleBtn = wrapper.findAll('button').find((b) => b.text() === '束线图')!
    await bundleBtn.trigger('click')
    await flushPromises()
    await nextTick()
    expect(wrapper.findAll('.hb-wire-row')).toHaveLength(0)
    expect(wrapper.find('.hb-search-list').exists()).toBe(false)
    expect(search().attributes('placeholder')).not.toContain('导线')
    // 即使外部触发追踪也不会进入单线状态
    const layerVm = wrapper.findComponent({ name: 'HarnessSchematicLayer' }).vm
    layerVm.$emit('pick-wire', 'w-1')
    await nextTick()
    expect(wrapper.find('.diagram-layer-stub').attributes('data-wire')).toBe('')
    expect(wrapper.findAll('button').some((b) => b.text() === '锁定显示')).toBe(false)
    wrapper.unmount()
  })

  it('节点右键「改上级」是多级菜单，按节点类型分类', async () => {
    fakeResizeObserver()
    vi.mocked(loadHarness).mockResolvedValueOnce({
      id: 'h-1',
      code: 'H01',
      name: '主线束',
      connectors: [connectors[0], { ...connectors[0], id: 'c-2', code: 'HX02', name: '尾灯' }],
      pins,
      drawings: [],
      drawingProps: {},
      revisions: []
    } as never)
    vi.mocked(harnessTree).mockResolvedValueOnce({
      nodes: [
        { id: 'n-1', kind: '接插件', connector: 'c-1', name: '顶灯 1', remark: '', coord: '' },
        { id: 'n-2', kind: '分支点', connector: '', name: '分支点 A', remark: '', coord: '' },
        { id: 'n-3', kind: '分支点', connector: '', name: '', remark: '', coord: '' },
        { id: 'n-4', kind: '固定点', connector: '', name: '卡扣 1', remark: '', coord: '' },
        { id: 'n-5', kind: '接插件', connector: 'c-2', name: '尾灯 1', remark: '', coord: '' }
      ],
      segments: [
        { id: 's-1', from: 'n-1', to: 'n-2', lengthMm: 300, lengthSrc: '图纸', wrap: '' },
        { id: 's-2', from: 'n-1', to: 'n-3', lengthMm: 200, lengthSrc: '图纸', wrap: '' },
        { id: 's-3', from: 'n-1', to: 'n-4', lengthMm: 100, lengthSrc: '图纸', wrap: '' },
        { id: 's-4', from: 'n-1', to: 'n-5', lengthMm: 100, lengthSrc: '图纸', wrap: '' }
      ],
      problems: []
    })
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    await wrapper.findAll('button').find((b) => b.text() === '结构编辑')!.trigger('click')
    await nextTick()
    const layerVm = wrapper.findComponent({ name: 'HarnessSchematicLayer' }).vm
    layerVm.$emit('context-node', {
      key: 'branch:n-2',
      event: {
        clientX: 120,
        clientY: 90,
        preventDefault(): void {},
        stopPropagation(): void {}
      }
    })
    await nextTick()
    const items = wrapper.findComponent({ name: 'ContextMenu' }).props('items') as {
      kind?: string
      children?: { label?: string; children?: { label?: string }[] }[]
    }[]
    const reparent = items.find((item) => item.kind === 'reparent-menu')
    expect(reparent).toBeTruthy()
    expect(reparent!.children?.[0].label).toBe('作为起点（无上级）')
    const groups = (reparent!.children ?? []).filter((row) => Array.isArray(row.children))
    expect(groups.map((group) => group.label)).toEqual(['接插件', '固定点', '分支点'])
    expect(groups[0].children?.[0].label).toBe('尾灯 1')
    expect(groups[1].children?.[0].label).toBe('卡扣 1')
    // 没写名称的节点用节点号，不显示类型名
    expect(groups[2].children?.[0].label).toBe('n-3')
    wrapper.unmount()
  })

  it('结构编辑模式可删除并接点；查看态不提供删除入口', async () => {
    fakeResizeObserver()
    vi.mocked(harnessWires).mockResolvedValueOnce({
      wires: [],
      splices: [{ id: 'sp-1', name: '并接点 1' }]
    } as never)
    vi.mocked(saveHarnessSplices).mockResolvedValueOnce({ wires: [], splices: [] } as never)
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const layerVm = wrapper.findComponent({ name: 'HarnessSchematicLayer' }).vm
    layerVm.$emit('pick-node', 'splice:sp-1')
    await nextTick()
    await nextTick()
    expect(wrapper.text()).toContain('并接点 1')
    expect(wrapper.findAll('button').some((b) => b.text() === '删除并接点')).toBe(false)

    await wrapper.findAll('button').find((b) => b.text() === '结构编辑')!.trigger('click')
    await nextTick()
    const delBtn = wrapper.findAll('button').find((b) => b.text() === '删除并接点')!
    expect(delBtn.exists()).toBe(true)
    await delBtn.trigger('click')
    await flushPromises()
    expect(vi.mocked(saveHarnessSplices)).toHaveBeenCalledWith('h-1', [])
    wrapper.unmount()
  })

  it('节点属性侧栏的「操作」按钮可打开节点菜单，菜单可进入节点属性编辑', async () => {
    fakeResizeObserver()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const layerVm = wrapper.findComponent({ name: 'HarnessSchematicLayer' }).vm
    layerVm.$emit('pick-node', 'house:c-1')
    await nextTick()

    const moreBtn = wrapper.find('.hb-node-more-btn')
    expect(moreBtn.exists()).toBe(true)
    expect(moreBtn.text()).toBe('操作')
    await moreBtn.trigger('click')
    await nextTick()
    const menu = wrapper.findComponent({ name: 'ContextMenu' })
    expect(menu.props('open')).toBe(true)
    const items = menu.props('items') as { kind?: string; label?: string }[]
    expect(items.some((item) => item.kind === 'edit-node-props')).toBe(true)

    menu.vm.$emit('pick', 'edit-node-props')
    await nextTick()
    expect(wrapper.find('.hb-node-edit-btn').text()).toBe('完成')
    expect(
      (wrapper.find('.hb-field input[placeholder="如 分支点 A / 顶灯 1"]').element as HTMLInputElement).disabled
    ).toBe(false)
    wrapper.unmount()
  })

  it('长按打开节点菜单时会收掉未完成的节点拖动，松手不写版面', async () => {
    fakeResizeObserver()
    vi.mocked(saveHarnessBoardLayout).mockClear()
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    const layerVm = wrapper.findComponent({ name: 'HarnessSchematicLayer' }).vm
    layerVm.$emit('node-pointerdown', {
      key: 'house:c-1',
      event: {
        button: 0,
        shiftKey: false,
        altKey: false,
        clientX: 200,
        clientY: 200,
        preventDefault(): void {}
      }
    })
    await nextTick()
    window.dispatchEvent(new MouseEvent('pointermove', { clientX: 237, clientY: 223, altKey: true }))
    await nextTick()
    layerVm.$emit('context-node', {
      key: 'house:c-1',
      event: {
        clientX: 237,
        clientY: 223,
        preventDefault(): void {},
        stopPropagation(): void {}
      }
    })
    await nextTick()
    window.dispatchEvent(new MouseEvent('pointerup', { clientX: 237, clientY: 223 }))
    await flushPromises()
    expect(saveHarnessBoardLayout).not.toHaveBeenCalled()
    wrapper.unmount()
  })

  it('安卓「更多」补齐孔位标注、结构编辑、连线与保存入口，全屏时也能操作', async () => {
    fakeResizeObserver()
    platformState.android = true
    const topbarHost = document.createElement('div')
    topbarHost.id = 'drawing-topbar-actions'
    document.body.appendChild(topbarHost)
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()

    await wrapper.findAll('button').find((b) => b.text() === '更多')!.trigger('click')
    await nextTick()
    const labels = wrapper.findAll('.board-more button.menu-item').map((b) => b.text())
    expect(labels.some((text) => text.includes('孔位标注'))).toBe(true)
    expect(labels.some((text) => text.includes('结构编辑'))).toBe(true)
    expect(labels.some((text) => text.includes('连线模式'))).toBe(true)
    expect(labels.some((text) => text.includes('保存结构'))).toBe(true)
    wrapper.unmount()
    topbarHost.remove()
  })

  it('安卓框选：点框选后画板显示取消按钮，点取消退出并隐藏', async () => {
    fakeResizeObserver()
    platformState.android = true
    const topbarHost = document.createElement('div')
    topbarHost.id = 'drawing-topbar-actions'
    document.body.appendChild(topbarHost)
    const wrapper = mount(HarnessBoardWorkbench, {
      props: { harnessId: 'h-1' },
      global: { stubs }
    })
    await flushPromises()
    await nextTick()
    await flushPromises()
    expect(wrapper.find('.hb-marquee-cancel').exists()).toBe(false)

    await wrapper.findAll('button').find((b) => b.text() === '更多')!.trigger('click')
    await nextTick()
    await wrapper.findAll('button').find((b) => b.text() === '框选')!.trigger('click')
    await nextTick()
    expect(wrapper.find('.hb-marquee-cancel').exists()).toBe(true)

    await wrapper.find('.hb-marquee-cancel').trigger('click')
    await nextTick()
    expect(wrapper.find('.hb-marquee-cancel').exists()).toBe(false)
    wrapper.unmount()
    topbarHost.remove()
  })
})
