/**
 * 选型夹的状态（`ui/src/composables/useCatalogPick.ts`）。
 *
 * 拆分之后最怕的是「状态跟着组件走」：勾选变成两份、候选缓存丢在子组件里、
 * 复制清单复制到旧的那份。所以这里直接对 composable 下断言 ——
 * 判断规则本身在 `catalogPick.test.ts`，这里只验「它有没有把这些规则接上」。
 */
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { CatalogRow } from '../src/api/catalog'

const mocks = vi.hoisted(() => ({
  pickOptions: vi.fn(),
  copyText: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/catalog', () => ({ pickOptions: mocks.pickOptions }))
vi.mock('../src/api/clipboard', () => ({ copyText: mocks.copyText }))
vi.mock('../src/ui/feedback', () => ({
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))

const { useCatalogPick } = await import('../src/composables/useCatalogPick')

function row(code: string, name = `名称${code}`): CatalogRow {
  return {
    code,
    name,
    standard: '',
    remark: '',
    page: 0,
    group: '',
    category: code.charAt(1),
    slots: [true, true, true]
  }
}

describe('useCatalogPick', () => {
  const rows = [row('Q1001'), row('Q1002', '六角螺栓')]

  beforeEach(() => {
    setActivePinia(createPinia())
    mocks.pickOptions.mockReset()
    mocks.pickOptions.mockResolvedValue({
      sizes: [{ value: '1016', note: '' }],
      materials: [],
      surfaces: []
    })
    mocks.copyText.mockReset()
    mocks.copyText.mockResolvedValue(undefined)
    mocks.toastOk.mockReset()
    mocks.toastError.mockReset()
  })

  it('勾上时从目录里取名称，取消时删掉', async () => {
    const pick = useCatalogPick({ rows: () => rows })
    await pick.toggle('Q1002')
    expect(pick.picks.value).toEqual([
      { code: 'Q1002', name: '六角螺栓', size: '', material: '', surface: '' }
    ])
    await pick.toggle('Q1002')
    expect(pick.picks.value).toEqual([])
  })

  it('目录里没有这个编号也不能炸，名称留空', async () => {
    const pick = useCatalogPick({ rows: () => rows })
    await pick.toggle('NOPE')
    expect(pick.picks.value[0]?.name).toBe('')
  })

  it('候选只取一次（第二次勾同一个编号不再请求）', async () => {
    const pick = useCatalogPick({ rows: () => rows })
    await pick.toggle('Q1001')
    await vi.waitFor(() => expect(mocks.pickOptions).toHaveBeenCalledTimes(1))
    await pick.toggle('Q1001')
    await pick.toggle('Q1001')
    await vi.waitFor(() => expect(pick.optionsOf('Q1001').sizes).toHaveLength(1))
    expect(mocks.pickOptions).toHaveBeenCalledTimes(1)
  })

  it('候选取不到就降级成空表（输入框还能手打），不弹错', async () => {
    mocks.pickOptions.mockRejectedValue(new Error('没这张表'))
    const pick = useCatalogPick({ rows: () => rows })
    await pick.toggle('Q1001')
    await vi.waitFor(() => expect(pick.optionsOf('Q1001')).toEqual({ sizes: [], materials: [], surfaces: [] }))
    expect(mocks.toastError).not.toHaveBeenCalled()
  })

  it('prune 丢掉已经不在目录里的编号', async () => {
    const rowsRef = { value: rows }
    const pick = useCatalogPick({ rows: () => rowsRef.value })
    await pick.toggle('Q1001')
    await pick.toggle('Q1002')
    rowsRef.value = [row('Q1002')]
    pick.prune()
    expect(pick.codes.value).toEqual(['Q1002'])
  })

  it('复制清单发出去的是「型号 + Tab + 名称」的 CRLF 文本', async () => {
    const pick = useCatalogPick({ rows: () => rows })
    await pick.toggle('Q1001')
    pick.picks.value[0].size = '1016'
    await pick.toggle('Q1002')
    await pick.copy()
    expect(mocks.copyText).toHaveBeenCalledWith('Q10011016\t名称Q1001\r\nQ1002\t六角螺栓')
    expect(mocks.toastOk).toHaveBeenCalled()
  })

  it('选型夹空着时复制不发请求（不然会往剪贴板塞一个空串）', async () => {
    const pick = useCatalogPick({ rows: () => rows })
    await pick.copy()
    expect(mocks.copyText).not.toHaveBeenCalled()
  })

  it('pickSet 跟着 picks 变（右键菜单的「移出选型夹」靠它）', async () => {
    const pick = useCatalogPick({ rows: () => rows })
    await pick.toggle('Q1001')
    expect(pick.set.value.has('Q1001')).toBe(true)
    await pick.toggle('Q1001')
    expect(pick.set.value.has('Q1001')).toBe(false)
  })
})
