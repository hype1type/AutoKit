/**
 * 节点模块冒烟：拓扑节点清单 / 新建 / 段中插入 / 保存，
 * 以及 NodeView 外壳的线束加载、并接点页签与跨模块跳转。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'

const mocks = vi.hoisted(() => {
  const store: Record<string, unknown> = {
    pendingNav: null,
    requestNav: vi.fn(async () => true),
    setTool: vi.fn(async () => true),
    capabilities: { multiWindow: true }
  }
  store.consumeNav = vi.fn((tool: string) => {
    const intent = store.pendingNav as { tool: string } | null
    if (!intent || intent.tool !== tool) return null
    store.pendingNav = null
    return intent
  })
  return {
    store,
    harnessTree: vi.fn(),
    saveHarnessTree: vi.fn(),
    saveHarnessExtras: vi.fn(),
    seedHarnessTree: vi.fn(),
    harnessWires: vi.fn(),
    listHarness: vi.fn(),
    loadHarness: vi.fn(),
    saveHarnessSplices: vi.fn(),
    confirmAction: vi.fn(async () => true),
    toastOk: vi.fn(),
    toastError: vi.fn(),
    setLeaveGuard: vi.fn(),
    clearLeaveGuard: vi.fn()
  }
})

vi.mock('../src/api/harness', () => ({
  harnessTree: mocks.harnessTree,
  saveHarnessTree: mocks.saveHarnessTree,
  saveHarnessExtras: mocks.saveHarnessExtras,
  seedHarnessTree: mocks.seedHarnessTree,
  harnessWires: mocks.harnessWires,
  listHarness: mocks.listHarness,
  loadHarness: mocks.loadHarness,
  saveHarnessSplices: mocks.saveHarnessSplices
}))
vi.mock('../src/api/ipc', () => ({
  errorText: (err: unknown) => String(err)
}))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))
vi.mock('../src/ui/leaveGuard', () => ({
  setLeaveGuard: mocks.setLeaveGuard,
  clearLeaveGuard: mocks.clearLeaveGuard
}))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => mocks.store
}))

import NodeTopologyPanel from '../src/components/nodes/NodeTopologyPanel.vue'
import NodeCreateForm from '../src/components/nodes/NodeCreateForm.vue'
import TreeCanvas from '../src/components/harness/TreeCanvas.vue'
import TreeInspector from '../src/components/harness/TreeInspector.vue'
import TreeExtrasPanel from '../src/components/harness/TreeExtrasPanel.vue'
import SplicePanel from '../src/components/harness/SplicePanel.vue'
import NodeView from '../src/views/NodeView.vue'
import {
  branchPointWarnings,
  childCountOf,
  topologyParentChoices,
  topologyRows,
  topologySegmentChoices
} from '../src/ui/nodeModule'
import {
  buildTopologyGraph,
  buildTopologyPaths,
  groupTopologyNodes,
  layoutTopologyTree,
  topologyViewLabel
} from '../src/ui/nodeTopologyViews'
import { emptyWire } from '../src/ui/harnessWire'

const CONNECTOR = {
  id: 'c-1',
  code: 'CN1',
  name: '主插头',
  model: 'X-2',
  cavities: 2
} as unknown as ConnectorRow

const NODES: TreeNodeRow[] = [
  { id: 'n-0001', kind: '接插件', connector: 'c-1', name: '', remark: '', coord: '' },
  { id: 'n-0002', kind: '分支点', connector: '', name: '', remark: '', coord: '' },
  { id: 'n-0003', kind: '过孔', connector: '', name: '', remark: '', coord: '' },
  { id: 'n-0004', kind: '固定点', connector: '', name: '卡扣点', remark: '', coord: '' }
]

const SEGMENTS: TreeSegmentRow[] = [
  { id: 's-0001', from: 'n-0001', to: 'n-0002', lengthMm: 1000, lengthSrc: '实测', wrap: '' },
  { id: 's-0002', from: 'n-0002', to: 'n-0003', lengthMm: 300, lengthSrc: '实测', wrap: '' },
  { id: 's-0003', from: 'n-0002', to: 'n-0004', lengthMm: 200, lengthSrc: '实测', wrap: '' }
]

const TREE = { nodes: NODES, segments: SEGMENTS, problems: [] }

const HARNESS_ROW = { id: 'h-0001', code: 'HX-0101', name: '主线束' }

function harnessDoc(id = 'h-0001') {
  return {
    id,
    code: id === 'h-0001' ? 'HX-0101' : 'HX-0102',
    name: '主线束',
    drawings: [],
    remark: '',
    connectors: [CONNECTOR],
    pins: [],
    progress: {
      connectors: 1,
      missingPins: 0,
      pinsWithoutSignal: 0,
      blankPins: 0,
      reservedPins: 0
    }
  }
}

function wireDoc() {
  const wire = { ...emptyWire(), id: 'w-0001', no: 'W01' }
  const stats = {
    total: 1,
    noWire: 0,
    noLength: 0,
    noLengthSrc: 0,
    dangling: 0,
    duplicateNo: 0
  }
  return { wires: [wire], splices: [{ id: 'n-0009', name: 'S1' }], stats, history: [] }
}

beforeEach(() => {
  vi.clearAllMocks()
  mocks.store.pendingNav = null
  mocks.harnessTree.mockResolvedValue(TREE)
  mocks.saveHarnessTree.mockImplementation(
    async (_id: string, nodes: TreeNodeRow[], segments: TreeSegmentRow[]) => ({
      nodes,
      segments,
      problems: []
    })
  )
  mocks.saveHarnessExtras.mockImplementation(async () => ({
    fixedPoints: [],
    protections: [],
    attachments: [],
    segmentTable: []
  }))
  mocks.seedHarnessTree.mockResolvedValue(TREE)
  ;(globalThis as unknown as { ResizeObserver: unknown }).ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  mocks.harnessWires.mockResolvedValue(wireDoc())
  mocks.listHarness.mockResolvedValue([HARNESS_ROW])
  mocks.loadHarness.mockImplementation(async (id: string) => harnessDoc(id))
  mocks.saveHarnessSplices.mockImplementation(async (_id: string, splices: Array<{ id: string; name: string }>) => ({
    ...wireDoc(),
    splices
  }))
})

function mountTopology() {
  return mount(NodeTopologyPanel, {
    props: { harnessId: 'h-0001', connectors: [CONNECTOR] },
    global: { plugins: [ElementPlus] }
  })
}

function mountNodeView() {
  return mount(NodeView, {
    global: {
      plugins: [ElementPlus],
      stubs: {
        NodeTopologyPanel: true,
        SplicePanel: true
      }
    }
  })
}

describe('节点模块纯函数', () => {
  it('拓扑节点按走向层级排序，排除接插件与并接点', () => {
    const withSplice: TreeNodeRow[] = [
      ...NODES,
      { id: 'n-0099', kind: '并接点', connector: '', name: 'S1', remark: '', coord: '' }
    ]
    const rows = topologyRows(withSplice, SEGMENTS, [CONNECTOR])
    expect(rows.map((row) => row.id)).toEqual(['n-0002', 'n-0003', 'n-0004'])
    expect(rows.map((row) => row.depth)).toEqual([1, 2, 2])
    expect(rows[0].name).toBe('分支点 A')
    expect(rows[0].parentName).toBe('接插件 · CN1')
    expect(rows[0].childCount).toBe(2)
    expect(rows[1].name).toBe('过孔（未命名）')
    expect(rows[2].name).toBe('固定点 · 卡扣点')
  })


  it('分支点至少有两条下级去向；分支点下挂分支点合法，只要两边都真正分叉', () => {
    const base: TreeNodeRow[] = [
      { id: 'n-0001', kind: '接插件', connector: 'c-1', name: '', remark: '', coord: '' },
      { id: 'n-0002', kind: '分支点', connector: '', name: '', remark: '', coord: '' },
      { id: 'n-0003', kind: '分支点', connector: '', name: '', remark: '', coord: '' }
    ]
    const chain: TreeSegmentRow[] = [
      { id: 's-0001', from: 'n-0001', to: 'n-0002', lengthMm: 100, lengthSrc: '实测', wrap: '' },
      { id: 's-0002', from: 'n-0002', to: 'n-0003', lengthMm: 100, lengthSrc: '实测', wrap: '' }
    ]
    expect(childCountOf(base, chain, 'n-0002')).toBe(1)
    const warnings = branchPointWarnings(base, chain, [CONNECTOR])
    expect(warnings.some((item) => item.includes('分支点 A') && item.includes('只有 1 条下级去向'))).toBe(true)
    expect(warnings.some((item) => item.includes('分支点 B') && item.includes('还没有下级去向'))).toBe(true)

    // A 分叉出 B 和过孔 C，B 再分叉出两个末端：多级分支合法，不报结构警告。
    const nodes: TreeNodeRow[] = [
      ...base,
      { id: 'n-0004', kind: '过孔', connector: '', name: '', remark: '', coord: '' },
      { id: 'n-0005', kind: '固定点', connector: '', name: '', remark: '', coord: '' },
      { id: 'n-0006', kind: '固定点', connector: '', name: '', remark: '', coord: '' }
    ]
    const segments: TreeSegmentRow[] = [
      ...chain,
      { id: 's-0003', from: 'n-0002', to: 'n-0004', lengthMm: 100, lengthSrc: '实测', wrap: '' },
      { id: 's-0004', from: 'n-0003', to: 'n-0005', lengthMm: 100, lengthSrc: '实测', wrap: '' },
      { id: 's-0005', from: 'n-0003', to: 'n-0006', lengthMm: 100, lengthSrc: '实测', wrap: '' }
    ]
    expect(branchPointWarnings(nodes, segments, [CONNECTOR])).toEqual([])
  })

  it('上级候选包含接插件节点，段中插入只列出已填长度的分支段', () => {
    const parents = topologyParentChoices(NODES, SEGMENTS, [CONNECTOR])
    expect(parents.map((item) => item.value)).toEqual(['n-0001', 'n-0002', 'n-0003', 'n-0004'])
    expect(parents[0].label).toContain('接插件 · CN1')

    const withBlank = [
      ...SEGMENTS,
      { id: 's-0009', from: 'n-0003', to: 'n-0004', lengthMm: null, lengthSrc: '', wrap: '' }
    ]
    const choices = topologySegmentChoices(NODES, withBlank, [CONNECTOR])
    expect(choices.map((item) => item.value)).toEqual(['s-0001', 's-0002', 's-0003'])
    expect(choices[0].label).toContain('1000 mm')
  })
})

describe('拓扑节点页签', () => {
  it('列拓扑节点、选中后改属性，并能新建父下级后保存整棵走向树', async () => {
    const wrapper = mountTopology()
    await flushPromises()
    const rows = wrapper.findAll('.nt-row')
    expect(rows).toHaveLength(3)
    expect(rows[0].text()).toContain('分支点 A')
    expect(rows[2].text()).toContain('固定点 · 卡扣点')
    expect(wrapper.text()).toContain('3 个拓扑节点 · 1 个接插件节点')
    expect(wrapper.emitted('update:count')?.at(-1)).toEqual([3])
    expect(wrapper.emitted('update:dirty')?.at(-1)).toEqual([false])

    await rows[0].trigger('click')
    // 查看视图只读：不挂 TreeInspector，只给只读详情和「在走向中编辑」入口。
    expect(wrapper.findComponent({ name: 'TreeInspector' }).exists()).toBe(false)
    expect(wrapper.find('.nt-side').text()).toContain('分支点 A')

    const createButton = wrapper.findAll('button').find((node) => node.text().includes('新建节点'))
    await createButton!.trigger('click')
    expect(wrapper.find('.nc-form').exists()).toBe(true)
    // 新建节点属于结构编辑：自动切到「走向」视图，画布加侧边属性抽屉。
    expect(wrapper.findComponent({ name: 'TreeCanvas' }).exists()).toBe(true)
    expect(wrapper.find('.route-drawer').exists()).toBe(false)
    await wrapper.find('.nc-form').trigger('submit')
    await flushPromises()
    expect(wrapper.findComponent({ name: 'TreeInspector' }).exists()).toBe(true)
    // 切回清单确认新的分支点已进入同一份草稿。
    await wrapper.findAll('.nt-view-tab').find((item) => item.text() === '清单')!.trigger('click')
    expect(wrapper.findAll('.nt-row')).toHaveLength(4)
    expect(wrapper.emitted('update:dirty')?.at(-1)).toEqual([true])
    expect(mocks.saveHarnessTree).not.toHaveBeenCalled()

    const saveButton = wrapper.findAll('button').find((node) => node.text().includes('保存走向'))
    await saveButton!.trigger('click')
    await flushPromises()
    expect(mocks.saveHarnessTree).toHaveBeenCalledTimes(1)
    expect(mocks.saveHarnessExtras).toHaveBeenCalledTimes(1)
    const [harnessId, nodes, segments] = mocks.saveHarnessTree.mock.calls[0]
    expect(harnessId).toBe('h-0001')
    expect(nodes).toHaveLength(5)
    expect(segments).toHaveLength(4)
    // 新建前选中的是分支点 A（n-0002），新节点上级必须是它，而不是上级列表第一个（接插件）。
    const added = nodes.find((node: TreeNodeRow) => !NODES.some((item) => item.id === node.id))!
    expect(segments.find((segment: TreeSegmentRow) => segment.to === added.id)?.from).toBe('n-0002')
    expect(wrapper.emitted('update:dirty')?.at(-1)).toEqual([false])
    expect(mocks.toastOk).toHaveBeenCalled()
  })

  it('新建表单打开期间切换选中节点，上级默认跟随当前选中节点', async () => {
    const wrapper = mountTopology()
    await flushPromises()
    const rows = wrapper.findAll('.nt-row')
    await rows[2].trigger('click')
    const createButton = wrapper.findAll('button').find((node) => node.text().includes('新建节点'))
    await createButton!.trigger('click')
    expect(wrapper.find('.nc-form').exists()).toBe(true)
    const form = wrapper.findComponent(NodeCreateForm)
    expect(form.props('preferredParentId')).toBe('n-0004')
    await wrapper.find('.nc-form').trigger('submit')
    await flushPromises()
    const saveButton = wrapper.findAll('button').find((node) => node.text().includes('保存走向'))
    await saveButton!.trigger('click')
    await flushPromises()
    const [, nodes, segments] = mocks.saveHarnessTree.mock.calls[0]
    const added = nodes.find((node: TreeNodeRow) => !NODES.some((item) => item.id === node.id))!
    expect(segments.find((segment: TreeSegmentRow) => segment.to === added.id)?.from).toBe('n-0004')
  })

  it('段中插入按 mm 拆分分支段，生成新的分支点', async () => {
    const wrapper = mountTopology()
    await flushPromises()
    const createButton = wrapper.findAll('button').find((node) => node.text().includes('新建节点'))
    await createButton!.trigger('click')
    const splitTab = wrapper.findAll('.nc-mode').find((node) => node.text().includes('段中插入'))
    await splitTab!.trigger('click')
    const input = wrapper.find('.nc-form input[type="number"]')
    expect(input.exists()).toBe(true)
    await input.setValue('400')
    await wrapper.find('.nc-form').trigger('submit')
    await flushPromises()

    // 段中插入后仍在走向视图；切回清单检查同一份草稿。
    await wrapper.findAll('.nt-view-tab').find((item) => item.text() === '清单')!.trigger('click')
    expect(wrapper.findAll('.nt-row')).toHaveLength(4)
    const saveButton = wrapper.findAll('button').find((node) => node.text().includes('保存走向'))
    await saveButton!.trigger('click')
    await flushPromises()
    const [, nodes, segments] = mocks.saveHarnessTree.mock.calls[0]
    expect(nodes).toHaveLength(5)
    expect(segments).toHaveLength(4)
    const lengths = segments
      .map((segment: TreeSegmentRow) => segment.lengthMm)
      .sort((a: number | null, b: number | null) => (a ?? 0) - (b ?? 0))
    expect(lengths).toEqual([200, 300, 400, 600])
  })

  it('空走向显示铺一版入口，点按钮按接插件铺树', async () => {
    mocks.harnessTree.mockResolvedValue({ nodes: [], segments: [], problems: [] })
    mocks.seedHarnessTree.mockResolvedValue(TREE)
    const wrapper = mountTopology()
    await flushPromises()
    expect(wrapper.text()).toContain('还没有走向节点')
    const seed = wrapper.findAll('button').find((node) => node.text().includes('按接插件铺一版'))
    await seed!.trigger('click')
    await flushPromises()
    expect(mocks.seedHarnessTree).toHaveBeenCalledWith('h-0001', false)
    expect(wrapper.findAll('.nt-row')).toHaveLength(3)
  })

  it('空走向且没有可铺接插件时，可以新建一个起点节点', async () => {
    mocks.harnessTree.mockResolvedValue({ nodes: [], segments: [], problems: [] })
    const wrapper = mount(NodeTopologyPanel, {
      props: { harnessId: 'h-0001', connectors: [] },
      global: { plugins: [ElementPlus] }
    })
    await flushPromises()
    expect(wrapper.findAll('button').some((node) => node.text().includes('按接插件铺一版'))).toBe(false)
    const createButton = wrapper.findAll('button').find((node) => node.text().includes('新建节点'))
    await createButton!.trigger('click')
    expect(wrapper.find('.nc-mode').text()).toContain('新建起点')
    await wrapper.find('.nc-form input[placeholder="留空自动发字母"]').setValue('主线起点')
    await wrapper.find('.nc-form').trigger('submit')
    await flushPromises()
    await wrapper.findAll('.nt-view-tab').find((item) => item.text() === '清单')!.trigger('click')
    expect(wrapper.findAll('.nt-row')).toHaveLength(1)
    expect(wrapper.find('.nt-row').text()).toContain('主线起点')
    expect(wrapper.emitted('update:dirty')?.at(-1)).toEqual([true])

    const saveButton = wrapper.findAll('button').find((node) => node.text().includes('保存走向'))
    await saveButton!.trigger('click')
    await flushPromises()
    const [, nodes, segments] = mocks.saveHarnessTree.mock.calls[0]
    expect(nodes[0].name).toBe('主线起点')
    expect(segments).toHaveLength(0)
  })
})


  it('走向视图：画布铺满，属性与工艺附件放右侧抽屉，选中后按需打开、可关闭', async () => {
    const wrapper = mountTopology()
    await flushPromises()
    await wrapper.findAll('.nt-view-tab').find((item) => item.text() === '走向')!.trigger('click')
    expect(wrapper.find('.route-body').exists()).toBe(true)
    expect(wrapper.find('.route-main').exists()).toBe(true)
    expect(wrapper.find('.route-drawer').exists()).toBe(false)
    expect(wrapper.find('.hsplit').exists()).toBe(false)

    wrapper.findComponent(TreeCanvas).vm.$emit('pick', { kind: 'node', id: 'n-0002' })
    await wrapper.vm.$nextTick()
    expect(wrapper.find('.route-drawer').exists()).toBe(true)
    expect(wrapper.findComponent(TreeInspector).exists()).toBe(true)

    await wrapper.findAll('button').find((node) => node.text() === '工艺与附件')!.trigger('click')
    expect(wrapper.findComponent(TreeExtrasPanel).exists()).toBe(true)
    await wrapper.find('.rd-close').trigger('click')
    expect(wrapper.find('.route-drawer').exists()).toBe(false)
  })

  it('走向画布右键 / 长按菜单：动作由父组件落到现有草稿动作，加下级时抽屉不抢开', async () => {
    const wrapper = mountTopology()
    await flushPromises()
    await wrapper.findAll('.nt-view-tab').find((item) => item.text() === '走向')!.trigger('click')
    const canvas = wrapper.findComponent(TreeCanvas)

    canvas.vm.$emit('command', { kind: 'props', target: 'node', id: 'n-0002' })
    await wrapper.vm.$nextTick()
    expect(wrapper.find('.route-drawer').exists()).toBe(true)
    expect(wrapper.findComponent(TreeInspector).props('selectedId')).toBe('n-0002')

    await wrapper.find('.rd-close').trigger('click')
    canvas.vm.$emit('command', { kind: 'addChild', target: 'node', id: 'n-0002' })
    await wrapper.vm.$nextTick()
    expect(wrapper.find('.nc-form').exists()).toBe(true)
    expect(wrapper.findComponent(NodeCreateForm).props('preferredParentId')).toBe('n-0002')
    expect(wrapper.find('.route-drawer').exists()).toBe(false)

    await wrapper.find('.nc-form').trigger('submit')
    await flushPromises()
    await wrapper.findAll('.nt-view-tab').find((item) => item.text() === '清单')!.trigger('click')
    expect(wrapper.findAll('.nt-row')).toHaveLength(4)
  })

  it('走向问题列表：可定位的问题点击后选中目标并收起问题浮层', async () => {
    mocks.harnessTree.mockResolvedValue({
      nodes: [
        { id: 'n-0001', kind: '接插件', connector: 'c-1', name: '', remark: '', coord: '' },
        { id: 'n-0002', kind: '分支点', connector: '', name: '', remark: '', coord: '' },
        { id: 'n-0003', kind: '过孔', connector: '', name: '', remark: '', coord: '' }
      ],
      segments: [
        { id: 's-0001', from: 'n-0001', to: 'n-0002', lengthMm: 100, lengthSrc: '实测', wrap: '' },
        { id: 's-0002', from: 'n-0002', to: 'n-0003', lengthMm: 100, lengthSrc: '实测', wrap: '' }
      ],
      problems: []
    })
    const wrapper = mountTopology()
    await flushPromises()
    await wrapper.findAll('.nt-view-tab').find((item) => item.text() === '走向')!.trigger('click')
    expect(wrapper.find('.pill.warn').text()).toContain('处待核')
    await wrapper.find('.pill.warn').trigger('click')
    const links = wrapper.findAll('.plink')
    expect(links.length).toBeGreaterThan(0)
    const canvas = wrapper.findComponent(TreeCanvas)
    const before = canvas.emitted('pick')?.length ?? 0
    await links[0].trigger('click')
    const picks = canvas.emitted('pick') ?? []
    expect(picks.length).toBe(before + 1)
    expect(picks.at(-1)?.[0]).toEqual({ kind: 'node', id: 'n-0002' })
    expect(wrapper.find('.plist').exists()).toBe(false)
    expect(wrapper.find('.route-drawer').exists()).toBe(true)
  })

  it('分支点还没有其他下级时也允许继续续接分支点（只保留警告，不硬拦）', async () => {
    mocks.harnessTree.mockResolvedValue({
      nodes: [
        { id: 'n-0001', kind: '接插件', connector: 'c-1', name: '', remark: '', coord: '' },
        { id: 'n-0002', kind: '分支点', connector: '', name: '分支点 A', remark: '', coord: '' }
      ],
      segments: [
        { id: 's-0001', from: 'n-0001', to: 'n-0002', lengthMm: 100, lengthSrc: '实测', wrap: '' }
      ],
      problems: []
    })
    const wrapper = mountTopology()
    await flushPromises()
    await wrapper.find('.nt-row').trigger('click')
    await wrapper.findAll('button').find((node) => node.text().includes('新建节点'))!.trigger('click')
    expect(wrapper.find('.nc-form').exists()).toBe(true)
    await wrapper.find('.nc-form').trigger('submit')
    await flushPromises()
    expect(mocks.toastError).not.toHaveBeenCalled()
    await wrapper.findAll('.nt-view-tab').find((item) => item.text() === '清单')!.trigger('click')
    expect(wrapper.findAll('.nt-row')).toHaveLength(2)
    expect(wrapper.emitted('update:dirty')?.at(-1)).toEqual([true])
    await wrapper.findAll('button').find((node) => node.text().includes('保存走向'))!.trigger('click')
    await flushPromises()
    const [, nodes, segments] = mocks.saveHarnessTree.mock.calls[0]
    expect(nodes).toHaveLength(3)
    const added = nodes.find((node: TreeNodeRow) => !['n-0001', 'n-0002'].includes(node.id))!
    expect(added.kind).toBe('分支点')
    expect(segments.find((segment: TreeSegmentRow) => segment.to === added.id)?.from).toBe('n-0002')
  })

describe('节点模块外壳', () => {
  it('默认进入拓扑节点页签，并把线束与接插件传给面板', async () => {
    const wrapper = mountNodeView()
    await flushPromises()
    expect(wrapper.find('.np-tab.active').text()).toContain('拓扑节点')
    expect(mocks.loadHarness).toHaveBeenCalledWith('h-0001')
    expect(mocks.harnessWires).toHaveBeenCalledWith('h-0001')
    const panel = wrapper.findComponent(NodeTopologyPanel)
    expect(panel.exists()).toBe(true)
    expect(panel.props('harnessId')).toBe('h-0001')
    expect(panel.props('connectors')).toHaveLength(1)
    expect(wrapper.find('.np-meta').text()).toContain('1 接插件')
    expect(mocks.setLeaveGuard).toHaveBeenCalledTimes(1)
  })

  it('带 splices 意图进入并接点页签，新增后保存走 saveHarnessSplices', async () => {
    mocks.store.pendingNav = { tool: 'nodes', harnessId: 'h-0001', tab: 'splices' }
    const wrapper = mountNodeView()
    await flushPromises()
    expect(wrapper.find('.np-tab.active').text()).toContain('并接点')
    const panel = wrapper.findComponent(SplicePanel)
    expect(panel.exists()).toBe(true)
    expect(panel.props('splices')).toHaveLength(1)

    panel.vm.$emit('add')
    await wrapper.vm.$nextTick()
    panel.vm.$emit('save')
    await flushPromises()
    expect(mocks.saveHarnessSplices).toHaveBeenCalledTimes(1)
    expect(mocks.saveHarnessSplices.mock.calls[0][1]).toHaveLength(2)
    expect(mocks.toastOk).toHaveBeenCalled()
  })

  it('走向由节点模块内部承载：route 意图直接切到走向视图，线束清单入口仍带当前线束跳转', async () => {
    mocks.store.pendingNav = { tool: 'nodes', harnessId: 'h-0001', tab: 'route' }
    const wrapper = mountNodeView()
    await flushPromises()
    const panel = wrapper.findComponent(NodeTopologyPanel)
    expect(panel.props('viewMode')).toBe('route')
    panel.vm.$emit('open-harness')
    await flushPromises()
    expect(mocks.store.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0001',
      tab: 'pins'
    })
  })

  it('没有线束时显示引导，点按钮走线束清单', async () => {
    mocks.listHarness.mockResolvedValueOnce([])
    const wrapper = mountNodeView()
    await flushPromises()
    expect(wrapper.text()).toContain('还没有线束')
    const go = wrapper.findAll('button').find((node) => node.text().includes('去线束清单'))
    await go!.trigger('click')
    expect(mocks.store.setTool).toHaveBeenCalledWith('harness')
  })
})

describe('拓扑节点多视图', () => {
  it('纯函数：走向树图、路径链、分组与布局都以同一份树推导', () => {
    const graph = buildTopologyGraph(NODES, SEGMENTS, [CONNECTOR])
    expect(graph.rootIds).toEqual(['n-0001'])
    expect(graph.nodes.map((node) => node.kind)).toEqual(['接插件', '分支点', '过孔', '固定点'])
    expect(graph.nodes[0].label).toBe('CN1')
    expect(graph.nodes[1].label).toBe('A')
    expect(graph.nodes[2].label).toBe('未命名')
    expect(graph.nodes[3].label).toBe('卡扣点')
    expect(graph.leaves.sort()).toEqual(['n-0003', 'n-0004'])

    const paths = buildTopologyPaths(graph)
    expect(paths).toHaveLength(2)
    expect(paths.map((path) => path.nodes.map((node) => node.id))).toEqual([
      ['n-0001', 'n-0002', 'n-0003'],
      ['n-0001', 'n-0002', 'n-0004']
    ])
    expect(paths.map((path) => path.totalMm)).toEqual([1300, 1200])
    expect(paths.every((path) => !path.missingLength)).toBe(true)

    const groups = groupTopologyNodes(graph)
    expect(groups.map((group) => [group.kind, group.nodes.length])).toEqual([
      ['分支点', 1],
      ['过孔', 1],
      ['固定点', 1]
    ])

    const layout = layoutTopologyTree(graph)
    expect(layout.nodes).toHaveLength(4)
    const branch = layout.nodes.find((node) => node.id === 'n-0002')!
    const grommet = layout.nodes.find((node) => node.id === 'n-0003')!
    expect(branch.depth).toBe(1)
    expect(grommet.depth).toBe(2)
    expect(grommet.x).toBeGreaterThan(branch.x)
    expect(layout.width).toBeGreaterThan(0)
    expect(layout.height).toBeGreaterThan(0)
  })

  it('路径链遇到缺长度段时标部分未填，分叉按叶节点拆链，并忽略自环与并接点', () => {
    const withBad: TreeNodeRow[] = [
      ...NODES,
      { id: 'n-0099', kind: '并接点', connector: '', name: 'S1', remark: '', coord: '' }
    ]
    const segments: TreeSegmentRow[] = [
      ...SEGMENTS,
      { id: 's-0009', from: 'n-0004', to: 'n-0004', lengthMm: 500, lengthSrc: '实测', wrap: '' },
      { id: 's-0010', from: 'n-0003', to: 'n-0001', lengthMm: 100, lengthSrc: '实测', wrap: '' }
    ]
    // 缺长度段挂在额外分支上
    const nodes: TreeNodeRow[] = [
      ...withBad,
      { id: 'n-0005', kind: '固定点', connector: '', name: '备用点', remark: '', coord: '' }
    ]
    segments.push({ id: 's-0011', from: 'n-0002', to: 'n-0005', lengthMm: null, lengthSrc: '', wrap: '' })
    const graph = buildTopologyGraph(nodes, segments, [CONNECTOR])
    const paths = buildTopologyPaths(graph)
    expect(paths).toHaveLength(3)
    const missing = paths.find((path) => path.leafId === 'n-0005')!
    expect(missing.missingLength).toBe(true)
    expect(missing.totalMm).toBe(1000)
    expect(paths.some((path) => path.nodes.some((node) => node.kind === '并接点'))).toBe(false)
    expect(paths.some((path) => path.nodes.some((node) => node.id === 'n-0009'))).toBe(false)
    expect(buildTopologyGraph(nodes, segments, [CONNECTOR]).rootIds).toEqual(['n-0001'])
  })

  it('短名称按类型角标省略重复类型前缀', () => {
    const labels = new Map([['n-0002', 'A']])
    expect(topologyViewLabel(NODES[0], [CONNECTOR], labels)).toBe('CN1')
    expect(topologyViewLabel(NODES[1], [CONNECTOR], labels)).toBe('A')
    expect(topologyViewLabel(NODES[3], [CONNECTOR], labels)).toBe('卡扣点')
    expect(
      topologyViewLabel(
        { id: 'n-0100', kind: '分支点', connector: '', name: '主线分支', remark: '', coord: '' },
        [CONNECTOR],
        labels
      )
    ).toBe('主线分支')
  })

  it('面板可在六种视图间切换，图形 / 表格 / 路径链 / 分组卡片共享选中', async () => {
    const wrapper = mountTopology()
    await flushPromises()

    const tabs = wrapper.findAll('.nt-view-tab')
    expect(tabs.map((tab) => tab.text())).toEqual(['清单', '树形图', '正交拓扑', '表格', '路径链', '分组卡片', '走向'])
    const pickView = async (label: string) => {
      const tab = wrapper.findAll('.nt-view-tab').find((item) => item.text() === label)
      await tab!.trigger('click')
    }

    await pickView('树形图')
    expect(wrapper.find('.tg-svg').exists()).toBe(true)
    expect(wrapper.findAll('.tg-node')).toHaveLength(4)
    // 树形图节点顺序与走向一致：接插件、分支点、过孔、固定点
    await wrapper.findAll('.tg-node')[1].trigger('click')
    expect(wrapper.find('.nt-side').text()).toContain('分支点 A')

    await pickView('正交拓扑')
    expect(wrapper.findAll('.tg-edge')).toHaveLength(3)
    expect(wrapper.find('.nt-side').text()).toContain('分支点 A')

    await pickView('表格')
    expect(wrapper.findAll('.ntv-table tbody tr')).toHaveLength(3)
    await wrapper.findAll('.ntv-table tbody tr')[2].trigger('click')
    expect(wrapper.find('.nt-side').text()).toContain('卡扣点')

    await pickView('路径链')
    expect(wrapper.findAll('.ntv-path-card')).toHaveLength(2)
    expect(wrapper.text()).toContain('1,300 mm')
    expect(wrapper.text()).toContain('1,200 mm')
    await wrapper.findAll('.ntv-chip.topology')[0].trigger('click')
    expect(wrapper.find('.nt-side').text()).toContain('分支点 A')

    await pickView('分组卡片')
    expect(wrapper.findAll('.ntv-card-group')).toHaveLength(3)
    expect(wrapper.findAll('.ntv-card-group h3').map((item) => item.text())).toEqual([
      '分支点',
      '过孔',
      '固定点'
    ])
    expect(wrapper.findAll('.ntv-node-card')).toHaveLength(3)
    await wrapper.findAll('.ntv-node-card')[1].trigger('click')
    expect(wrapper.find('.nt-side').text()).toContain('过孔')
    expect(wrapper.find('.ntv-node-card.selected').text()).toContain('未命名')

    await pickView('清单')
    expect(wrapper.findAll('.nt-row')).toHaveLength(3)
    expect(wrapper.find('.nt-row.active').text()).toContain('过孔')
  })
})

