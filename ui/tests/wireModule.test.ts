/**
 * 导线模块冒烟：显式逻辑导线页的加载 / 筛选 / 保存错误 / 跳转器件，
 * 以及 WireView 对新模块两个页签与跨页跳转意图的接线。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { DeviceRow, LogicalWireRow, WireRow } from '../src/api/harness'

const mocks = vi.hoisted(() => {
  const store: Record<string, unknown> = {
    pendingNav: null,
    requestNav: vi.fn(),
    setTool: vi.fn(),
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
    harnessLogicalWires: vi.fn(),
    listDevices: vi.fn(),
    saveHarnessLogicalWires: vi.fn(),
    listHarness: vi.fn(),
    loadHarness: vi.fn(),
    harnessWires: vi.fn(),
    harnessTree: vi.fn(),
    harnessGroups: vi.fn(),
    saveHarnessGroups: vi.fn(),
    harnessPower: vi.fn(),
    saveHarnessWires: vi.fn(),
    saveHarnessSplices: vi.fn(),
    restoreHarnessWires: vi.fn(),
    confirmAction: vi.fn(async () => true),
    toastOk: vi.fn(),
    toastError: vi.fn(),
    setLeaveGuard: vi.fn(),
    clearLeaveGuard: vi.fn()
  }
})

vi.mock('../src/api/harness', () => ({
  harnessLogicalWires: mocks.harnessLogicalWires,
  listDevices: mocks.listDevices,
  saveHarnessLogicalWires: mocks.saveHarnessLogicalWires,
  listHarness: mocks.listHarness,
  loadHarness: mocks.loadHarness,
  harnessWires: mocks.harnessWires,
  harnessTree: mocks.harnessTree,
  harnessGroups: mocks.harnessGroups,
  saveHarnessGroups: mocks.saveHarnessGroups,
  harnessPower: mocks.harnessPower,
  saveHarnessWires: mocks.saveHarnessWires,
  saveHarnessSplices: mocks.saveHarnessSplices,
  restoreHarnessWires: mocks.restoreHarnessWires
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

import LogicalWirePanel from '../src/components/wires/LogicalWirePanel.vue'
import WireTable from '../src/components/harness/WireTable.vue'
import WireView from '../src/views/WireView.vue'
import { emptyWire } from '../src/ui/harnessWire'

const DEVICES: DeviceRow[] = [
  {
    id: 'd-1',
    tag: 'A1',
    name: '电源',
    category: '电源',
    systemTag: '',
    location: '',
    coord: '',
    remark: '',
    functional: {
      kind: 'power',
      ports: [{ id: 'p1', name: 'B+', role: 'out' }],
      links: [],
      positions: []
    }
  },
  {
    id: 'd-2',
    tag: 'F1',
    name: '保险丝',
    category: '保险丝',
    systemTag: '',
    location: '',
    coord: '',
    remark: '',
    functional: {
      kind: 'fuse',
      ports: [{ id: 'in', name: 'IN', role: 'in' }],
      links: [],
      positions: []
    }
  }
]

const EXISTING: LogicalWireRow[] = [
  {
    id: 'lw-0001',
    code: 'W01',
    fromDevice: 'd-1',
    fromPort: 'p1',
    toDevice: 'd-2',
    toPort: 'in',
    remark: '常电进保险丝'
  }
]

const HARNESS_ROW = { id: 'h-0001', code: 'HX-0101', name: '主线束' }

function harnessDoc() {
  return {
    id: 'h-0001',
    code: 'HX-0101',
    name: '主线束',
    drawings: [],
    remark: '',
    connectors: [],
    pins: [],
    progress: {
      connectors: 0,
      missingPins: 0,
      pinsWithoutSignal: 0,
      blankPins: 0,
      reservedPins: 0
    }
  }
}

beforeEach(() => {
  vi.clearAllMocks()
  mocks.store.pendingNav = null
  mocks.listDevices.mockResolvedValue(DEVICES)
  mocks.harnessLogicalWires.mockResolvedValue(EXISTING)
  mocks.saveHarnessLogicalWires.mockImplementation(async (wires: LogicalWireRow[]) =>
    wires.map((wire, index) => ({ ...wire, id: wire.id || `lw-${String(index + 1).padStart(4, '0')}` }))
  )
  mocks.listHarness.mockResolvedValue([HARNESS_ROW])
  mocks.loadHarness.mockResolvedValue(harnessDoc())
  mocks.harnessWires.mockResolvedValue({ wires: [], splices: [], stats: null, history: [] })
  mocks.harnessTree.mockResolvedValue(null)
  mocks.harnessGroups.mockResolvedValue({ groups: [], problems: [], notes: [], unassigned: 0 })
  mocks.harnessPower.mockResolvedValue({ fuses: [], grounds: [], boxes: [] })
})

function mountPanel(props: Record<string, unknown> = {}) {
  return mount(LogicalWirePanel, {
    props,
    global: { plugins: [ElementPlus] }
  })
}

describe('显式逻辑导线页', () => {
  it('加载后显示已有导线与状态，点跳转发出器件 id', async () => {
    const wrapper = mountPanel()
    await flushPromises()
    const values = wrapper.findAll('input').map((input) => (input.element as HTMLInputElement).value)
    expect(values).toContain('W01')
    expect(values).toContain('常电进保险丝')
    expect(wrapper.text()).toContain('已用于原理图')
    expect(wrapper.emitted('update:count')?.at(-1)).toEqual([1])
    // 已加载全部线束 / 电源并推导物理路径：没有物理孔位时明确标为仅逻辑连接，不装作贯通。
    const path = wrapper.find('.lw-path')
    expect(path.exists()).toBe(true)
    expect(path.text()).toContain('物理实现路径')
    expect(path.text()).toContain('仅逻辑连接')
    expect(path.find('.lw-path-notes').text()).toContain('没有绑定物理孔位')

    await wrapper.find('.lw-jump').trigger('click')
    expect(wrapper.emitted('open-device')?.[0]).toEqual(['d-1'])
  })

  it('新增行标待填写，保存失败显示后端错误，成功后回填并清脏', async () => {
    const wrapper = mountPanel()
    await flushPromises()
    await wrapper.findAll('button').find((node) => node.text().includes('添加一条'))!.trigger('click')
    expect(wrapper.findAll('.lw-card')).toHaveLength(2)
    expect(wrapper.text()).toContain('待填写')

    mocks.saveHarnessLogicalWires.mockRejectedValueOnce('逻辑导线 第 2 条的起点器件不存在：（空）')
    await wrapper.findAll('button').find((node) => node.text().includes('保存（2）'))!.trigger('click')
    await flushPromises()
    expect(wrapper.find('.lw-error').text()).toContain('起点器件不存在')
    expect(wrapper.emitted('saved')).toBeUndefined()

    mocks.saveHarnessLogicalWires.mockResolvedValueOnce([EXISTING[0]])
    await wrapper.findAll('button').find((node) => node.text().includes('保存（2）'))!.trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.lw-card')).toHaveLength(1)
    expect(wrapper.emitted('saved')?.[0]?.[0]).toEqual([EXISTING[0]])
    expect(mocks.toastOk).toHaveBeenCalled()
  })

  it('按器件过滤没有命中时给出空态，focusKey 变化后应用新的过滤', async () => {
    const wrapper = mountPanel({ focusDeviceId: 'd-missing', focusKey: 1 })
    await flushPromises()
    expect(wrapper.text()).toContain('显示 0 / 1 条')
    expect(wrapper.text()).toContain('没有符合筛选条件的导线')
    expect(wrapper.text()).toContain('d-missing（器件已不存在）')

    await wrapper.setProps({ focusDeviceId: '', focusKey: 2 })
    await flushPromises()
    expect(wrapper.text()).toContain('显示 1 / 1 条')
  })
})

function mountWireView() {
  return mount(WireView, {
    global: {
      plugins: [ElementPlus],
      stubs: {
        WireTable: true,
        SplicePanel: true,
        GroupPanel: true,
        LogicalWirePanel: true
      }
    }
  })
}

describe('导线模块外壳', () => {
  it('带 logical 意图进入时切到显式逻辑页签并带上器件过滤', async () => {
    mocks.store.pendingNav = { tool: 'wires', tab: 'logical', deviceId: 'd-1' }
    const wrapper = mountWireView()
    await flushPromises()
    const active = wrapper.find('.wp-tab.active')
    expect(active.text()).toContain('显式逻辑导线')
    const panel = wrapper.findComponent(LogicalWirePanel)
    expect(panel.exists()).toBe(true)
    expect(panel.props('focusDeviceId')).toBe('d-1')
    expect(panel.props('focusKey')).toBe(1)
  })

  it('旧的 harness + splices 意图转发到节点模块，不在这里落空', async () => {
    mocks.store.pendingNav = { tool: 'wires', harnessId: 'h-0001', tab: 'splices' }
    mountWireView()
    await flushPromises()
    expect(mocks.store.requestNav).toHaveBeenCalledWith({
      tool: 'nodes',
      harnessId: 'h-0001',
      tab: 'splices'
    })
    expect(mocks.loadHarness).not.toHaveBeenCalledWith('h-0001')
  })

  it('物理导线页的并接点入口带线束跳到节点模块', async () => {
    const wrapper = mountWireView()
    await flushPromises()
    const table = wrapper.findComponent(WireTable)
    table.vm.$emit('splices')
    await flushPromises()
    expect(mocks.store.requestNav).toHaveBeenCalledWith({
      tool: 'nodes',
      harnessId: 'h-0001',
      tab: 'splices'
    })
  })

  it('带 wireId 意图进入物理页签时把定位传给导线表', async () => {
    const row: WireRow = {
      ...emptyWire(),
      id: 'w-0001',
      no: 'W01',
      fromConnector: 'c-0001',
      fromPin: '1',
      toConnector: 'c-0002',
      toPin: '1'
    }
    mocks.listHarness.mockResolvedValue([HARNESS_ROW])
    mocks.harnessWires.mockResolvedValue({ wires: [row], splices: [], stats: null, history: [] })
    mocks.store.pendingNav = { tool: 'wires', harnessId: 'h-0001', tab: 'wires', wireId: 'w-0001' }
    const wrapper = mountWireView()
    await flushPromises()
    const table = wrapper.findComponent(WireTable)
    expect(table.exists()).toBe(true)
    expect(table.props('focusWireId')).toBe('w-0001')
    expect(table.props('focusKey')).toBe(1)
  })

  it('没有线束时显示引导，点按钮走线束清单', async () => {
    mocks.listHarness.mockResolvedValueOnce([])
    const wrapper = mountWireView()
    await flushPromises()
    expect(wrapper.text()).toContain('还没有线束')
    const go = wrapper.findAll('button').find((node) => node.text().includes('去线束清单'))
    await go!.trigger('click')
    expect(mocks.store.setTool).toHaveBeenCalledWith('harness')
  })
})

describe('导线表跨页定位', () => {
  it('目标导线在长表末尾时也能滚进渲染窗口并高亮', async () => {
    const rows: WireRow[] = Array.from({ length: 40 }, (_, index) => ({
      ...emptyWire(),
      id: `w-${String(index + 1).padStart(4, '0')}`,
      no: `W${String(index + 1).padStart(2, '0')}`
    }))
    const wrapper = mount(WireTable, {
      props: {
        rows,
        splices: [],
        groups: [],
        wireGroups: [],
        options: [],
        history: [],
        issues: [],
        stats: {
          total: rows.length,
          noWire: 0,
          noLength: 0,
          noLengthSrc: 0,
          duplicateNo: 0,
          dangling: 0
        },
        canUndo: false,
        canRedo: false,
        focusWireId: 'w-0040',
        focusKey: 1
      },
      global: {
        plugins: [ElementPlus],
        stubs: {
          WireRowCells: {
            props: ['wire'],
            template: '<tr class="wire-row" v-bind="$attrs"><td class="cell-no">{{ wire.no }}</td></tr>'
          }
        }
      }
    })
    await flushPromises()
    await wrapper.vm.$nextTick()
    const focused = wrapper.find('.wire-row.focus')
    expect(focused.exists()).toBe(true)
    expect(focused.find('.cell-no').text()).toBe('W40')
    expect((wrapper.find('.wire-scroll').element as HTMLElement).scrollTop).toBeGreaterThan(0)
  })
})
