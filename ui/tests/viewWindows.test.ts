/**
 * 原理图独立窗口（`SchematicWindow.vue`）与走向独立窗口（`TreeWindow.vue`）。
 *
 * 守四件事：启动先设回项目再挂视图；主窗口再次点「独立窗口」只换上下文不重开；
 * 窗口切回焦点只让内容重读；走向窗口先读接插件再挂编辑器。
 */
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  schematicContext: vi.fn(),
  treeContext: vi.fn(),
  setHarnessProject: vi.fn(),
  loadHarness: vi.fn(),
  uiState: vi.fn(),
  reportError: vi.fn(),
  listen: vi.fn(),
  onFocusChanged: vi.fn()
}))

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ onFocusChanged: mocks.onFocusChanged })
}))
vi.mock('@tauri-apps/api/event', () => ({ listen: mocks.listen }))
vi.mock('../src/api/boardWindow', () => ({
  schematicWindowContext: mocks.schematicContext,
  treeWindowContext: mocks.treeContext
}))
vi.mock('../src/api/harness', () => ({
  setHarnessProject: mocks.setHarnessProject,
  loadHarness: mocks.loadHarness
}))
vi.mock('../src/api/settings', () => ({ uiState: mocks.uiState }))
vi.mock('../src/ui/errors', () => ({ reportError: mocks.reportError }))
vi.mock('../src/views/SchematicView.vue', async () => {
  const { defineComponent, h } = await import('vue')
  return {
    default: defineComponent({
      name: 'SchematicView',
      props: {
        initialHarness: { type: String, default: '' },
        initialMode: { type: String, default: 'sheet' },
        standalone: { type: Boolean, default: false },
        reloadKey: { type: Number, default: 0 }
      },
      setup(props) {
        return () =>
          h(
            'div',
            { class: 'mock-schematic' },
            `${props.initialHarness}|${props.initialMode}|${props.standalone}|${props.reloadKey}`
          )
      }
    })
  }
})
vi.mock('../src/components/harness/TreeEditor.vue', async () => {
  const { defineComponent, h } = await import('vue')
  return {
    default: defineComponent({
      name: 'TreeEditor',
      props: {
        harnessId: { type: String, default: '' },
        title: { type: String, default: '' },
        connectors: { type: Array, default: () => [] },
        reloadKey: { type: Number, default: 0 },
        active: { type: Boolean, default: true },
        standalone: { type: Boolean, default: false }
      },
      setup(props) {
        return () =>
          h(
            'div',
            { class: 'mock-tree' },
            `${props.harnessId}|${props.connectors.length}|${props.title}|${props.standalone}|${props.reloadKey}`
          )
      }
    })
  }
})

const { default: SchematicWindow } = await import('../src/SchematicWindow.vue')
const { default: TreeWindow } = await import('../src/TreeWindow.vue')

let handlers: Record<string, (event: { payload: unknown }) => void> = {}
let focusHandlers: ((event: { payload: boolean }) => void)[] = []
let wrappers: ReturnType<typeof mount>[] = []

beforeEach(() => {
  wrappers = []
  handlers = {}
  focusHandlers = []
  mocks.schematicContext.mockReset()
  mocks.treeContext.mockReset()
  mocks.setHarnessProject.mockClear()
  mocks.loadHarness.mockReset()
  mocks.uiState.mockResolvedValue({ themeDark: false, colorScheme: 'blue' })
  mocks.reportError.mockClear()
  mocks.listen.mockImplementation(async (name: string, handler: (event: { payload: unknown }) => void) => {
    handlers[name] = handler
    return () => undefined
  })
  mocks.onFocusChanged.mockImplementation(async (handler: (event: { payload: boolean }) => void) => {
    focusHandlers.push(handler)
    return () => undefined
  })
  mocks.schematicContext.mockResolvedValue({
    project: 'p-0003',
    harness: 'h-0001',
    title: 'HX-0102 右风道线束',
    mode: 'lanes'
  })
  mocks.treeContext.mockResolvedValue({
    project: 'p-0003',
    harness: 'h-0001',
    title: 'HX-0102 右风道线束'
  })
  mocks.loadHarness.mockResolvedValue({
    connectors: [{ id: 'c-0001', code: 'CN1', name: '主插头' }]
  })
})

describe('SchematicWindow 原理图独立窗口', () => {
  it('启动先设项目，按上下文挂视图（模式 / 线束 / standalone）', async () => {
    const wrapper = mount(SchematicWindow as never)
    wrappers.push(wrapper)
    await flushPromises()
    expect(mocks.setHarnessProject).toHaveBeenCalledWith('p-0003')
    expect(wrapper.find('.mock-schematic').text()).toBe('h-0001|lanes|true|0')
    expect(wrapper.findComponent({ name: 'SchematicView' }).props('initialMode')).toBe('lanes')
  })

  it('主窗口再次打开另一条线束 / 模式：换项目与视图，不重读上下文', async () => {
    const wrapper = mount(SchematicWindow as never)
    wrappers.push(wrapper)
    await flushPromises()
    expect(handlers['carre:schematic-open']).toBeDefined()

    handlers['carre:schematic-open']({
      payload: { project: 'p-0002', harness: 'h-0003', title: '1111', mode: 'wire' }
    })
    await flushPromises()
    expect(mocks.setHarnessProject).toHaveBeenLastCalledWith('p-0002')
    expect(wrapper.find('.mock-schematic').text()).toBe('h-0003|wire|true|0')
    expect(mocks.schematicContext).toHaveBeenCalledTimes(1)
  })

  it('窗口重新获得焦点时 reloadKey +1（不重建视图）', async () => {
    const wrapper = mount(SchematicWindow as never)
    wrappers.push(wrapper)
    await flushPromises()
    const before = wrapper.findComponent({ name: 'SchematicView' }).props('reloadKey') as number
    focusHandlers[0]({ payload: true })
    await flushPromises()
    const after = wrapper.findComponent({ name: 'SchematicView' }).props('reloadKey') as number
    expect(after).toBe(before + 1)
  })
})

describe('TreeWindow 走向独立窗口', () => {
  it('启动先设项目、读接插件，再以 standalone 挂 TreeEditor', async () => {
    const wrapper = mount(TreeWindow as never)
    wrappers.push(wrapper)
    await flushPromises()
    expect(mocks.setHarnessProject).toHaveBeenCalledWith('p-0003')
    expect(mocks.loadHarness).toHaveBeenCalledWith('h-0001')
    expect(wrapper.find('.mock-tree').text()).toBe('h-0001|1|HX-0102 右风道线束|true|0')
    expect(wrapper.findComponent({ name: 'TreeEditor' }).props('active')).toBe(true)
  })

  it('主窗口再次打开另一条线束：换项目、重读接插件与编辑器', async () => {
    const wrapper = mount(TreeWindow as never)
    wrappers.push(wrapper)
    await flushPromises()
    expect(handlers['carre:tree-open']).toBeDefined()

    handlers['carre:tree-open']({
      payload: { project: 'p-0002', harness: 'h-0003', title: '右门线束' }
    })
    await flushPromises()
    expect(mocks.setHarnessProject).toHaveBeenLastCalledWith('p-0002')
    expect(mocks.loadHarness).toHaveBeenLastCalledWith('h-0003')
    expect(wrapper.find('.mock-tree').text()).toBe('h-0003|1|右门线束|true|0')
  })

  it('窗口重新获得焦点：reloadKey +1 且重读接插件', async () => {
    const wrapper = mount(TreeWindow as never)
    wrappers.push(wrapper)
    await flushPromises()
    mocks.loadHarness.mockClear()
    focusHandlers[0]({ payload: true })
    await flushPromises()
    expect(mocks.loadHarness).toHaveBeenCalledWith('h-0001')
    expect(wrapper.findComponent({ name: 'TreeEditor' }).props('reloadKey')).toBe(1)
  })
})