/**
 * 看大图窗口里的翻页（`ImageWindow.vue`）。
 *
 * 守的是一条踩过的坑（1.19.0）：`上一张` / `下一张` 只改了序号、没重新取图 ——
 * 计数从 `1 / 3` 走到 `2 / 3`，画面还是原来那张，看着就像「翻页没反应」。
 * 所以这里凡是翻页都要断言**又去读了新路径的字节**，只看计数不算数。
 *
 * 为了让「现在是哪张」可断言，假字节取路径首字母的码点、假 blob URL 把它原样带回
 * （`a.png` → `blob:97`），`<img src>` 就成了能读的「当前是哪张」。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const mocks = vi.hoisted(() => ({
  close: vi.fn(),
  listen: vi.fn(async () => () => undefined),
  imageBytes: vi.fn(async (path: string) => new Uint8Array([path.charCodeAt(0)])),
  context: vi.fn(async () => ({
    paths: ['a.png', 'b.png', 'c.png'],
    start: 0,
    title: 'Q110'
  })),
  uiState: vi.fn(async () => ({ themeDark: false })),
  makeBlobUrl: vi.fn((bytes: Uint8Array) => `blob:${bytes[0]}`),
  releaseBlobUrl: vi.fn(),
  reportError: vi.fn()
}))

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => ({ close: mocks.close })
}))
vi.mock('@tauri-apps/api/event', () => ({ listen: mocks.listen }))
vi.mock('../src/api/image', () => ({ imageBytes: mocks.imageBytes }))
vi.mock('../src/api/imageWindow', () => ({ imageWindowContext: mocks.context }))
vi.mock('../src/api/settings', () => ({ uiState: mocks.uiState }))
vi.mock('../src/ui/blobUrl', () => ({
  makeBlobUrl: mocks.makeBlobUrl,
  releaseBlobUrl: mocks.releaseBlobUrl
}))
vi.mock('../src/ui/errors', () => ({ reportError: mocks.reportError }))

const { default: ImageWindow } = await import('../src/ImageWindow.vue')

let wrapper: ReturnType<typeof mount> | null = null

async function open(context?: { paths: string[]; start: number; title: string }) {
  if (context) mocks.context.mockResolvedValueOnce(context)
  wrapper = mount(ImageWindow as never, { global: { plugins: [ElementPlus] } })
  await flushPromises()
  await flushPromises()
  return wrapper
}

/** 底栏按钮：0 上一张、1 下一张（其余是缩放 / 1:1 / 十字）。 */
function buttons() {
  const all = wrapper!.findAll('.foot button')
  return { prev: all[0], next: all[1] }
}

/** 现在画面里的那张（`blob:97` = a.png）。 */
function shown() {
  return wrapper!.find('.pic').attributes('src')
}

beforeEach(() => {
  mocks.imageBytes.mockClear()
  mocks.imageBytes.mockImplementation(async (path: string) => new Uint8Array([path.charCodeAt(0)]))
  // jsdom 没有 ResizeObserver：给个空壳，尺寸走组件里的兜底
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      disconnect() {}
    }
  )
})

afterEach(() => {
  wrapper?.unmount()
  wrapper = null
  vi.unstubAllGlobals()
})

describe('ImageWindow 翻页', () => {
  it('打开时读第一张，计数是 1 / 3', async () => {
    await open()
    expect(mocks.imageBytes).toHaveBeenCalledWith('a.png')
    expect(wrapper!.text()).toContain('1 / 3')
    expect(shown()).toBe('blob:97')
  })

  it('点下一张要**重新取图**，不只是改序号', async () => {
    await open()

    await buttons().next.trigger('click')
    await flushPromises()

    expect(mocks.imageBytes).toHaveBeenLastCalledWith('b.png')
    expect(wrapper!.text()).toContain('2 / 3')
    expect(shown()).toBe('blob:98')
  })

  it('点上一张从第一张绕到最后一张', async () => {
    await open()
    await buttons().prev.trigger('click')
    await flushPromises()
    expect(mocks.imageBytes).toHaveBeenLastCalledWith('c.png')
    expect(wrapper!.text()).toContain('3 / 3')
    expect(shown()).toBe('blob:99')
  })

  it('只有一张时两颗按钮都禁用', async () => {
    await open({ paths: ['only.png'], start: 0, title: '' })
    const { prev, next } = buttons()
    expect(prev.attributes('disabled')).toBeDefined()
    expect(next.attributes('disabled')).toBeDefined()
    expect(mocks.imageBytes).toHaveBeenCalledTimes(1)
  })

  it('连点几次只认最后一张（先点的那张晚回来不覆盖）', async () => {
    const release: Record<string, (bytes: Uint8Array<ArrayBuffer>) => void> = {}
    mocks.imageBytes.mockImplementation(
      (path: string) =>
        new Promise<Uint8Array<ArrayBuffer>>((resolve) => (release[path] = resolve))
    )
    await open()
    const { next } = buttons()
    await next.trigger('click')
    await next.trigger('click')

    // 后点的那张先回来 → 画面是 c；先点的 b 再回来会被丢掉
    release['c.png'](new Uint8Array([99]))
    await flushPromises()
    expect(shown()).toBe('blob:99')
    release['b.png'](new Uint8Array([98]))
    await flushPromises()
    expect(shown()).toBe('blob:99')
  })
})
