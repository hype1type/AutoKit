/**
 * 线束图独立窗口的根组件（`BoardWindow.vue`）。
 *
 * 守两条：启动时先把「这次是哪个项目」设回 `api/harness.ts` 再挂画板
 * （独立窗口是新的 JS 上下文，漏了会读不到线束）；主窗口再点「独立窗口」时
 * 跟着 `carre:board-open` 换线束 / 换项目，不另开窗口。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

type Context = { project: string; harness: string; title: string }

const mocks = vi.hoisted(() => ({
  context: vi.fn(async (): Promise<Context> => ({
    project: 'p-0003',
    harness: 'h-0001',
    title: 'HX-0102 右风道'
  })),
  setHarnessProject: vi.fn(),
  listen: vi.fn(),
  onFocusChanged: vi.fn(),
  uiState: vi.fn(async () => ({ themeDark: false })),
  reportError: vi.fn()
}))

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ onFocusChanged: mocks.onFocusChanged })
}))
vi.mock('@tauri-apps/api/event', () => ({ listen: mocks.listen }))
vi.mock('../src/api/boardWindow', () => ({ boardWindowContext: mocks.context }))
vi.mock('../src/api/harness', () => ({ setHarnessProject: mocks.setHarnessProject }))
vi.mock('../src/api/settings', () => ({ uiState: mocks.uiState }))
vi.mock('../src/ui/errors', () => ({ reportError: mocks.reportError }))
vi.mock('../src/components/harness/BoardCanvas.vue', async () => {
  const { defineComponent, h } = await import('vue')
  return {
    default: defineComponent({
      name: 'BoardCanvas',
      props: {
        harnessId: { type: String, default: '' },
        title: { type: String, default: '' },
        reloadKey: { type: Number, default: 0 },
        standalone: { type: Boolean, default: false }
      },
      setup(props) {
        return () => h('div', { class: 'mock-board' }, `${props.harnessId}|${props.title}|${props.standalone}`)
      }
    })
  }
})

const { default: BoardWindow } = await import('../src/BoardWindow.vue')

let wrapper: ReturnType<typeof mount> | null = null
let boardHandler: ((event: { payload: Context }) => void) | null = null
let focusHandler: ((event: { payload: boolean }) => void) | null = null

async function open() {
  wrapper = mount(BoardWindow as never, { global: { plugins: [ElementPlus] } })
  await flushPromises()
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  boardHandler = null
  focusHandler = null
  mocks.context.mockClear()
  mocks.setHarnessProject.mockClear()
  mocks.listen.mockImplementation(async (name: string, handler: (event: { payload: Context }) => void) => {
    if (name === 'carre:board-open') boardHandler = handler
    return () => undefined
  })
  mocks.onFocusChanged.mockImplementation(async (handler: (event: { payload: boolean }) => void) => {
    focusHandler = handler
    return () => undefined
  })
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
})

describe('BoardWindow 独立窗口', () => {
  it('启动时先设项目，再按上下文挂画板（is standalone）', async () => {
    await open()
    expect(mocks.context).toHaveBeenCalledTimes(1)
    expect(mocks.setHarnessProject).toHaveBeenCalledWith('p-0003')
    expect(wrapper!.find('.mock-board').text()).toBe('h-0001|HX-0102 右风道|true')
  })

  it('主窗口再次打开另一条线束：换项目 + 换画板内容，不重开窗口', async () => {
    await open()
    expect(boardHandler).not.toBeNull()

    boardHandler!({ payload: { project: 'p-0002', harness: 'h-0003', title: '1111' } })
    await flushPromises()

    expect(mocks.setHarnessProject).toHaveBeenLastCalledWith('p-0002')
    expect(wrapper!.find('.mock-board').text()).toBe('h-0003|1111|true')
    expect(mocks.context).toHaveBeenCalledTimes(1)
  })

  it('窗口重新获得焦点时让画板重读数据', async () => {
    await open()
    const before = wrapper!.findComponent({ name: 'BoardCanvas' }).props('reloadKey')
    expect(focusHandler).not.toBeNull()

    focusHandler!({ payload: true })
    await flushPromises()

    const after = wrapper!.findComponent({ name: 'BoardCanvas' }).props('reloadKey')
    expect(after).toBe((before as number) + 1)
  })
})