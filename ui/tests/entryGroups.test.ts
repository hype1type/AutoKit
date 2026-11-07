/**
 * 侧栏分组的单测。
 *
 * 这里守的是三条**真出过事**的规则（都写在 `AGENTS.md` §1.3 里）：
 *  1. 分配表里出现「组已经不存在」的名字时，条目要落回未分组 —— 否则它进一个
 *     永远不被渲染的桶，从侧栏里凭空消失（数据还在，人看不见）；
 *  2. `pruneAssign` 只在条目已经加载出来时才裁 —— 页面加载中 `entries()` 是空的，
 *     那时候裁等于把整页分组全清掉；
 *  3. 「移出分组」是删除这个键，不是存空串（存空串会在 `assign` 里留下垃圾，
 *     而且 `''` 本身是未分组这个真实组名，语义会混）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'

import type { Entry } from '../src/api/pages'

const mocks = vi.hoisted(() => ({
  uiExtraGet: vi.fn(),
  uiExtraSet: vi.fn(),
  setStatus: vi.fn(),
  promptText: vi.fn(),
  confirmAction: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: mocks.uiExtraGet,
  uiExtraSet: mocks.uiExtraSet
}))

vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({ setStatus: mocks.setStatus })
}))

vi.mock('../src/ui/feedback', () => ({
  promptText: mocks.promptText,
  confirmAction: mocks.confirmAction,
  toastError: mocks.toastError
}))

const { useEntryGroups } = await import('../src/composables/useEntryGroups')
function entry(id: string, 标题 = `条目${id}`): Entry {
  return { id, 标题, 块: {}, 更新时间: '' }
}

/** 造一个可写的分组环境；`saved` 是初始落在 ui_extra 里的内容。 */
function setup(initialEntries: Entry[], saved: unknown = null) {
  mocks.uiExtraGet.mockResolvedValue(saved)
  mocks.uiExtraSet.mockImplementation(async (_key: string, value: unknown) => value)
  mocks.promptText.mockResolvedValue(null)
  mocks.confirmAction.mockResolvedValue(false)

  const pageName = ref('默认')
  const entries = ref(initialEntries)
  const groups = useEntryGroups(() => pageName.value, () => entries.value)
  return { ...groups, pageName, entries }
}

beforeEach(() => {
  vi.clearAllMocks()
  mocks.uiExtraGet.mockResolvedValue(null)
  mocks.uiExtraSet.mockResolvedValue(null)
})

describe('分桶', () => {
  it('按登记顺序输出组，未分组永远排最后', async () => {
    const g = setup([entry('1'), entry('2'), entry('3')])
    await g.loadGroups()
    g.entryGroups.value = ['B组', 'A组']
    g.entryAssign.value = { '1': 'A组', '3': 'B组' }

    expect(g.groupedEntries.value.map((bucket) => bucket.name)).toEqual(['B组', 'A组', ''])
    expect(g.groupedEntries.value.map((bucket) => bucket.entries.map((e) => e.id))).toEqual([
      ['3'],
      ['1'],
      ['2']
    ])
  })

  it('组名在分配表里但组已被删掉时，落回未分组（不许凭空消失）', async () => {
    const g = setup([entry('1'), entry('2')])
    await g.loadGroups()
    g.entryGroups.value = ['在的组']
    g.entryAssign.value = { '1': '没了的组', '2': '在的组' }

    const all = g.groupedEntries.value.flatMap((bucket) => bucket.entries.map((e) => e.id))
    expect(all.sort()).toEqual(['1', '2'])
    expect(g.groupedEntries.value.at(-1)?.name).toBe('')
    expect(g.groupedEntries.value.at(-1)?.entries.map((e) => e.id)).toEqual(['1'])
  })

  it('没有任何组时只有未分组一桶', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    expect(g.groupedEntries.value).toHaveLength(1)
    expect(g.groupedEntries.value[0]).toMatchObject({ name: '' })
  })
})

describe('裁剪分配表', () => {
  it('条目还没加载出来时不许裁（否则整页分组会被清空）', async () => {
    const g = setup([])
    await g.loadGroups()
    g.entryGroups.value = ['第一批']
    g.entryAssign.value = { 还没读到的条目: '第一批' }

    await g.assignEntry('另一个', '第一批')

    // 空 entries 下裁一次就等于丢掉全部分配
    expect(mocks.uiExtraSet).toHaveBeenCalled()
    const saved = mocks.uiExtraSet.mock.calls.at(-1)?.[1] as { assign: Record<string, string> }
    expect(saved.assign).toEqual({ 还没读到的条目: '第一批', 另一个: '第一批' })
  })

  it('条目删掉 / 组删掉之后，残留记录在保存时被剔掉', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    g.entryGroups.value = ['第一批']
    g.entryAssign.value = { '1': '第一批', 已删: '第一批', '1-旧': '已删的组' }

    await g.assignEntry('1', '第一批')

    const saved = mocks.uiExtraSet.mock.calls.at(-1)?.[1] as { assign: Record<string, string> }
    expect(saved.assign).toEqual({ '1': '第一批' })
  })
})

describe('写入口', () => {
  it('重名组不再新增，只提示', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    g.entryGroups.value = ['第一批']
    mocks.promptText.mockResolvedValue('  第一批  ')

    await g.addGroup()

    expect(g.entryGroups.value).toEqual(['第一批'])
    expect(mocks.setStatus).toHaveBeenCalledWith('已经有同名组了', 'error')
    expect(mocks.uiExtraSet).not.toHaveBeenCalled()
  })

  it('空名字不建组、不落盘', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    mocks.promptText.mockResolvedValue('   ')

    await g.addGroup()

    expect(g.entryGroups.value).toEqual([])
    expect(mocks.uiExtraSet).not.toHaveBeenCalled()
  })

  it('建组后按页名落盘（键是 entryGroups:<页名>）', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    mocks.promptText.mockResolvedValue(' 第一批 ')
    g.pageName.value = '车身标准件'

    await g.addGroup()

    expect(g.entryGroups.value).toEqual(['第一批'])
    expect(mocks.uiExtraSet.mock.calls.at(-1)?.[0]).toBe('entryGroups:车身标准件')
  })

  it('改组名时组里的条目跟着改，不会留在旧组名上', async () => {
    const g = setup([entry('1'), entry('2')])
    await g.loadGroups()
    g.entryGroups.value = ['旧组', '别动我']
    g.entryAssign.value = { '1': '旧组', '2': '别动我' }
    mocks.promptText.mockResolvedValue('新组')

    await g.renameGroup('旧组')

    expect(g.entryGroups.value).toEqual(['新组', '别动我'])
    expect(g.entryAssign.value).toEqual({ '1': '新组', '2': '别动我' })
  })

  it('删组要先确认；取消就什么都不改', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    g.entryGroups.value = ['第一批']
    g.entryAssign.value = { '1': '第一批' }
    mocks.confirmAction.mockResolvedValue(false)

    await g.removeGroup('第一批')

    expect(g.entryGroups.value).toEqual(['第一批'])
    expect(g.entryAssign.value).toEqual({ '1': '第一批' })
    expect(mocks.uiExtraSet).not.toHaveBeenCalled()
  })

  it('确认删组后，组里的条目回到未分组', async () => {
    const g = setup([entry('1'), entry('2')])
    await g.loadGroups()
    g.entryGroups.value = ['第一批', '第二批']
    g.entryAssign.value = { '1': '第一批', '2': '第二批' }
    mocks.confirmAction.mockResolvedValue(true)

    await g.removeGroup('第一批')

    expect(g.entryGroups.value).toEqual(['第二批'])
    expect(g.entryAssign.value).toEqual({ '2': '第二批' })
    expect(g.groupedEntries.value.at(-1)?.entries.map((e) => e.id)).toEqual(['1'])
  })

  it('移出分组是删键，不是存空串', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    g.entryGroups.value = ['第一批']
    g.entryAssign.value = { '1': '第一批' }

    await g.assignEntry('1', '')

    expect(g.entryAssign.value).toEqual({})
    expect('1' in g.entryAssign.value).toBe(false)
  })
})

describe('读分组', () => {
  it('读不到（抛错）时按「没有分组」处理，不把界面卡住', async () => {
    const g = setup([entry('1')], { groups: ['本该被丢掉'], assign: { '1': '本该被丢掉' } })
    mocks.uiExtraGet.mockRejectedValue('磁盘坏了')
    await g.loadGroups()

    expect(g.entryGroups.value).toEqual([])
    expect(g.entryAssign.value).toEqual({})
  })
})
