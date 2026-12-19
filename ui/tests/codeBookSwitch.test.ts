import { describe, expect, it, vi } from 'vitest'

/** 一个可由测试手动放行的异步闸门。 */
function gate(): { promise: Promise<void>; open: () => void } {
  let open!: () => void
  const promise = new Promise<void>((resolve) => {
    open = resolve
  })
  return { promise, open }
}

/**
 * 「设为当前」时旧的那次加载晚回来，不能把新当前册写回去。
 *
 * 场景：应用启动 / 刚打开设置页时 `ensure` 已经发起了一次读盘（旧册，慢）；
 * 用户随即点「设为当前」切到新册。旧写法里 `reload` 直接另起一次加载、丢弃
 * 进行中的那次，旧结果晚到就会覆盖新结果，界面看起来「设为当前了还是老数据」。
 */
describe('代号册切换与并发加载', () => {
  it('接插件代号：慢的旧加载不会覆盖刚切好的当前册', async () => {
    vi.resetModules()
    const slow = gate()
    let started!: () => void
    const oldStarted = new Promise<void>((resolve) => {
      started = resolve
    })
    let current = 'old'
    vi.doMock('../src/api/connectorCode', () => ({
      books: async () => [
        { id: 'old', name: '旧册', source: '', count: 1, current: current === 'old' },
        { id: 'new', name: '新册', source: '', count: 1, current: current === 'new' }
      ],
      currentBook: async () => current,
      book: async (id: string) => {
        if (id === 'old') {
          started()
          await slow.promise
        }
        return { id, name: id, entries: [{ code: id === 'old' ? 'EN01' : 'CA-01' }] }
      },
      setCurrentBook: async (id: string) => {
        current = id
        return id
      }
    }))

    const mod = await import('../src/composables/useConnectorCodes')
    const state = mod.useConnectorCodes()
    const first = mod.ensureConnectorCodes()
    await oldStarted
    const switching = mod.switchConnectorCodeBook('new')
    await new Promise((resolve) => setTimeout(resolve, 0))
    slow.open()
    await Promise.all([first, switching])

    expect(state.currentId.value).toBe('new')
    expect(state.currentBook.value?.id).toBe('new')
    expect(state.entries.value.map((e) => e.code)).toEqual(['CA-01'])
    expect(state.summaries.value.find((s) => s.current)?.id).toBe('new')
  })

  it('线束代号：慢的旧加载不会覆盖刚切好的当前册', async () => {
    vi.resetModules()
    const slow = gate()
    let started!: () => void
    const oldStarted = new Promise<void>((resolve) => {
      started = resolve
    })
    let current = 'old'
    vi.doMock('../src/api/harnessCode', () => ({
      books: async () => [
        { id: 'old', name: '旧册', source: '', count: 1, current: current === 'old' },
        { id: 'new', name: '新册', source: '', count: 1, current: current === 'new' }
      ],
      currentBook: async () => current,
      book: async (id: string) => {
        if (id === 'old') {
          started()
          await slow.promise
        }
        return { id, name: id, entries: [{ code: id === 'old' ? 'EN' : 'CA' }] }
      },
      setCurrentBook: async (id: string) => {
        current = id
        return id
      }
    }))

    const mod = await import('../src/composables/useHarnessCodes')
    const state = mod.useHarnessCodes()
    const first = mod.ensureHarnessCodes()
    await oldStarted
    const switching = mod.switchHarnessCodeBook('new')
    await new Promise((resolve) => setTimeout(resolve, 0))
    slow.open()
    await Promise.all([first, switching])

    expect(state.currentId.value).toBe('new')
    expect(state.currentBook.value?.id).toBe('new')
    expect(state.entries.value.map((e) => e.code)).toEqual(['CA'])
  })

  it('端子代号：慢的旧加载不会覆盖刚切好的当前册', async () => {
    vi.resetModules()
    const slow = gate()
    let started!: () => void
    const oldStarted = new Promise<void>((resolve) => {
      started = resolve
    })
    let current = 'old'
    vi.doMock('../src/api/terminal', () => ({
      books: async () => [
        { id: 'old', name: '旧册', source: '', count: 1, current: current === 'old' },
        { id: 'new', name: '新册', source: '', count: 1, current: current === 'new' }
      ],
      currentBook: async () => current,
      book: async (id: string) => {
        if (id === 'old') {
          started()
          await slow.promise
        }
        return {
          id,
          name: id,
          entries: [{ code: id === 'old' ? '30' : '15', name: id === 'old' ? '常电' : '点火' }]
        }
      },
      setCurrentBook: async (id: string) => {
        current = id
        return id
      }
    }))

    const mod = await import('../src/composables/useTerminalBooks')
    const state = mod.useTerminalBooks()
    const first = mod.ensureTerminalBooks()
    await oldStarted
    const switching = mod.switchTerminalBook('new')
    await new Promise((resolve) => setTimeout(resolve, 0))
    slow.open()
    await Promise.all([first, switching])

    expect(state.currentId.value).toBe('new')
    expect(state.currentBook.value?.id).toBe('new')
    expect(state.rules.value[0]?.code).toBe('15')
    expect(state.rules.value[0]?.desc).toBe('点火')
  })
})