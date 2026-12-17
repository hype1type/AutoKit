/**
 * 侧栏分组的单测（含嵌套）。
 *
 * 这里守的是几条**真出过事 / 一错就没人发现**的规则：
 *  1. 分配表里出现「组已经不存在」时，条目要落回未分组 —— 否则它进一个
 *     永远不被渲染的桶，从侧栏里凭空消失（数据还在，人看不见）；
 *  2. `pruneAssign` 只在条目已经加载出来时才裁 —— 页面加载中 `entries()` 是空的，
 *     那时候裁等于把整页分组全清掉；
 *  3. 「移出分组」是删除这个键，不是存空串；
 *  4. 组的引用一律是 **id**：改名以后父子关系和条目归属都不能断；
 *  5. 删父组只上提，不级联删；最多 5 层。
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
const { useEntrySort } = await import('../src/composables/useEntrySort')
function entry(id: string, 标题 = `条目${id}`): Entry {
  return { id, 标题, 块: {}, 更新时间: '' }
}

/** 造一个可写的分组环境；`saved` 是初始落在 ui_extra 里的内容。 */
function setup(initialEntries: Entry[], saved: unknown = null, nested = true) {
  mocks.uiExtraGet.mockResolvedValue(saved)
  mocks.uiExtraSet.mockImplementation(async (_key: string, value: unknown) => value)
  mocks.promptText.mockResolvedValue(null)
  mocks.confirmAction.mockResolvedValue(false)

  const pageName = ref('默认')
  const entries = ref(initialEntries)
  const groups = useEntryGroups(() => pageName.value, () => entries.value, { nested })
  return { ...groups, pageName, entries }
}

function lastSaved(): { v?: number; groups: { id: string; name: string; parent: string | null }[]; assign: Record<string, string> } {
  return mocks.uiExtraSet.mock.calls.at(-1)?.[1] as never
}

beforeEach(() => {
  vi.clearAllMocks()
  mocks.uiExtraGet.mockResolvedValue(null)
  mocks.uiExtraSet.mockResolvedValue(null)
})

describe('建组', () => {
  it('建根组：id 从 g1 起，落盘是新形状 v2', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    mocks.promptText.mockResolvedValue(' 第一批 ')

    await g.addGroup()

    expect(g.groupNodes.value).toEqual([{ id: 'g1', name: '第一批', parent: null }])
    expect(lastSaved().v).toBe(2)
    expect(lastSaved().groups).toHaveLength(1)
  })

  it('建子组：parent 指向父组，父组原来收着会自动展开', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    mocks.promptText.mockResolvedValueOnce('总成').mockResolvedValueOnce('支架')

    await g.addGroup()
    const parent = g.groupNodes.value[0].id
    g.collapsedGroups.value[parent] = true
    await g.addGroup(parent)

    expect(g.groupNodes.value[1].parent).toBe(parent)
    expect(g.collapsedGroups.value[parent]).toBe(false)
  })

  it('最多 5 层：第 6 层直接拒绝，并说清原因', async () => {
    const saved = {
      v: 2,
      groups: [
        { id: 'g1', name: '1', parent: null },
        { id: 'g2', name: '2', parent: 'g1' },
        { id: 'g3', name: '3', parent: 'g2' },
        { id: 'g4', name: '4', parent: 'g3' },
        { id: 'g5', name: '5', parent: 'g4' }
      ],
      assign: {}
    }
    const g = setup([entry('1')], saved)
    await g.loadGroups()
    await g.addGroup('g5')

    expect(g.groupNodes.value).toHaveLength(5)
    expect(mocks.setStatus).toHaveBeenCalledWith(expect.stringContaining('最多 5 层'), 'error')
    expect(mocks.promptText).not.toHaveBeenCalled()
  })

  it('空名字不建组、不落盘', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    mocks.promptText.mockResolvedValue('   ')

    await g.addGroup()

    expect(g.groupNodes.value).toEqual([])
    expect(mocks.uiExtraSet).not.toHaveBeenCalled()
  })

  it('重名自动加序号，不覆盖已有的那个', async () => {
    const g = setup([entry('1')])
    await g.loadGroups()
    mocks.promptText.mockResolvedValueOnce('第一批').mockResolvedValueOnce('第一批')

    await g.addGroup()
    await g.addGroup()

    expect(g.groupNodes.value.map((node) => node.name)).toEqual(['第一批', '第一批 2'])
  })

  it('模板侧栏（nested=false）不给建子组', async () => {
    const g = setup([entry('1')], { groups: [{ id: 'g1', name: 'A', parent: null }] }, false)
    await g.loadGroups()

    await g.addGroup('g1')

    expect(g.groupNodes.value).toHaveLength(1)
    expect(mocks.setStatus).toHaveBeenCalledWith('这一栏不支持子组', 'error')
  })
})

describe('读分组', () => {
  it('老数据（组名数组 + 名字引用）读进来就迁移成 id', async () => {
    const g = setup([entry('1'), entry('2')], {
      groups: ['第一批', '第二批'],
      assign: { '1': '第一批', '2': '第二批' }
    })
    await g.loadGroups()

    expect(g.groupNodes.value[0]).toMatchObject({ id: 'g1', name: '第一批', parent: null })
    expect(g.groupOf('1')).toBe('g1')
    expect(g.groupPath('2')).toEqual(['第二批'])
  })

  it('读不到（抛错）时按「没有分组」处理，不把界面卡住', async () => {
    const g = setup([entry('1')], { groups: ['本该被丢掉'] })
    mocks.uiExtraGet.mockRejectedValue('磁盘坏了')
    await g.loadGroups()

    expect(g.groupNodes.value).toEqual([])
    expect(g.entryAssign.value).toEqual({})
  })
})

describe('分桶', () => {
  it('按树的顺序输出根组，未分组永远排最后', async () => {
    const g = setup([entry('1'), entry('2'), entry('3')], {
      v: 2,
      groups: [
        { id: 'g1', name: 'B组', parent: null },
        { id: 'g2', name: 'A组', parent: null }
      ],
      assign: { '1': 'g2', '3': 'g1' }
    })
    await g.loadGroups()

    expect(g.groupedEntries.value.map((bucket) => bucket.name)).toEqual(['B组', 'A组', ''])
    expect(g.groupedEntries.value.map((bucket) => bucket.entries.map((item) => item.id))).toEqual([
      ['3'],
      ['1'],
      ['2']
    ])
  })

  it('父组计数含子组（子组里的条目也算这一支）', async () => {
    const g = setup([entry('1'), entry('2')], {
      v: 2,
      groups: [
        { id: 'g1', name: '总成', parent: null },
        { id: 'g2', name: '支架', parent: 'g1' }
      ],
      assign: { '1': 'g1', '2': 'g2' }
    })
    await g.loadGroups()

    const root = g.groupedTree.value[0]
    expect(root.entries.map((item) => item.id)).toEqual(['1'])
    expect(root.total).toBe(2)
    expect(root.children[0].entries.map((item) => item.id)).toEqual(['2'])
  })
})

describe('裁剪分配表', () => {
  it('条目还没加载出来时不许裁（否则整页分组会被清空）', async () => {
    const g = setup([])
    await g.loadGroups()
    mocks.promptText.mockResolvedValue('第一批')
    await g.addGroup()
    const groupId = g.groupNodes.value[0].id
    g.entryAssign.value = { 还没读到的条目: groupId }

    await g.assignEntry('另一个', groupId)

    expect(lastSaved().assign).toEqual({ 还没读到的条目: groupId, 另一个: groupId })
  })

  it('条目删掉 / 组删掉之后，残留记录在保存时被剔掉', async () => {
    const g = setup([entry('1')], {
      v: 2,
      groups: [{ id: 'g1', name: '第一批', parent: null }],
      assign: { '1': 'g1', 已删: 'g1' }
    })
    await g.loadGroups()
    g.entryAssign.value = { '1': 'g1', 已删: 'g1', '1-旧': '没了的组' }

    await g.assignEntry('1', 'g1')

    expect(lastSaved().assign).toEqual({ '1': 'g1' })
  })
})

describe('写入口', () => {
  it('改组名后条目仍指向同一个 id（引用不断）', async () => {
    const g = setup([entry('1')], {
      v: 2,
      groups: [
        { id: 'g1', name: '旧组', parent: null },
        { id: 'g2', name: '别动我', parent: null }
      ],
      assign: { '1': 'g1' }
    })
    await g.loadGroups()
    mocks.promptText.mockResolvedValue('新组')

    await g.renameGroup('g1')

    expect(g.groupNodes.value[0].name).toBe('新组')
    expect(g.entryAssign.value).toEqual({ '1': 'g1' })
  })

  it('删父组：子组上提一层，组里的条目回到父组', async () => {
    const g = setup([entry('1'), entry('2')], {
      v: 2,
      groups: [
        { id: 'g1', name: '总成', parent: null },
        { id: 'g2', name: '支架', parent: 'g1' },
        { id: 'g3', name: '螺栓', parent: 'g2' }
      ],
      assign: { '1': 'g2', '2': 'g3' }
    })
    await g.loadGroups()
    mocks.confirmAction.mockResolvedValue(true)

    await g.removeGroup('g2')

    expect(g.groupNodes.value.map((node) => node.id)).toEqual(['g1', 'g3'])
    expect(g.groupNodes.value[1].parent).toBe('g1')
    // g2 里的条目上提到 g1；g3 里的条目不动
    expect(g.entryAssign.value).toEqual({ '1': 'g1', '2': 'g3' })
  })

  it('删根组：组里的条目回未分组（删键，不存空串）', async () => {
    const g = setup([entry('1')], {
      v: 2,
      groups: [{ id: 'g1', name: '第一批', parent: null }],
      assign: { '1': 'g1' }
    })
    await g.loadGroups()
    mocks.confirmAction.mockResolvedValue(true)

    await g.removeGroup('g1')

    expect(g.groupNodes.value).toEqual([])
    expect(g.entryAssign.value).toEqual({})
  })

  it('删组要先确认；取消就什么都不改', async () => {
    const g = setup([entry('1')], {
      v: 2,
      groups: [{ id: 'g1', name: '第一批', parent: null }],
      assign: { '1': 'g1' }
    })
    await g.loadGroups()
    mocks.confirmAction.mockResolvedValue(false)

    await g.removeGroup('g1')

    expect(g.groupNodes.value).toHaveLength(1)
    expect(g.entryAssign.value).toEqual({ '1': 'g1' })
    expect(mocks.uiExtraSet).not.toHaveBeenCalled()
  })

  it('移出分组是删键，不是存空串', async () => {
    const g = setup([entry('1')], {
      v: 2,
      groups: [{ id: 'g1', name: '第一批', parent: null }],
      assign: { '1': 'g1' }
    })
    await g.loadGroups()

    await g.assignEntry('1', '')

    expect(g.entryAssign.value).toEqual({})
    expect('1' in g.entryAssign.value).toBe(false)
  })

  it('批量归组只落盘一次', async () => {
    const g = setup([entry('1'), entry('2'), entry('3')], {
      v: 2,
      groups: [{ id: 'g1', name: '第一批', parent: null }],
      assign: {}
    })
    await g.loadGroups()
    mocks.uiExtraSet.mockClear()

    await g.assignMany(['1', '2', '3'], 'g1')

    expect(mocks.uiExtraSet).toHaveBeenCalledTimes(1)
    expect(lastSaved().assign).toEqual({ '1': 'g1', '2': 'g1', '3': 'g1' })
  })

  it('归组后展开这个组和它的所有祖先', async () => {
    const g = setup([entry('1')], {
      v: 2,
      groups: [
        { id: 'g1', name: '总成', parent: null },
        { id: 'g2', name: '支架', parent: 'g1' }
      ],
      assign: {}
    })
    await g.loadGroups()
    g.collapsedGroups.value = { g1: true, g2: true }

    g.expandGroup('g2')

    expect(g.collapsedGroups.value).toEqual({ g1: false, g2: false })
  })

  it('未分组也能折叠隐藏，归回未分组时自动展开', async () => {
    const g = setup([entry('1')], {
      v: 2,
      groups: [{ id: 'g1', name: '总成', parent: null }],
      assign: {}
    })
    await g.loadGroups()

    g.toggleCollapse('')
    expect(g.collapsedGroups.value['']).toBe(true)
    g.toggleCollapse('')
    expect(g.collapsedGroups.value['']).toBe(false)

    g.collapsedGroups.value = { '': true, g1: true }
    g.expandGroup('')
    expect(g.collapsedGroups.value).toEqual({ g1: true })
  })

  it('全部展开清空折叠表，全部收起连根组和未分组一起收', async () => {
    const g = setup([entry('1'), entry('2')], {
      v: 2,
      groups: [
        { id: 'g1', name: '总成', parent: null },
        { id: 'g2', name: '支架', parent: 'g1' }
      ],
      assign: { '1': 'g2' }
    })
    await g.loadGroups()
    g.collapsedGroups.value = { g1: true }

    g.expandAll()
    expect(g.collapsedGroups.value).toEqual({})

    g.collapseAll()
    // 根组和未分组也收：组多的时候侧栏只剩组标题，一屏能扫完
    expect(g.collapsedGroups.value).toEqual({ g1: true, g2: true, '': true })
  })
})

/**
 * 排序偏好（`composables/useEntrySort`）。
 *
 * 它只管「读回来 / 切 / 存住」，怎么排是 `ui/groupTree.sortByTitle` 的事。
 * 这里守两条：**值不认识要退回默认顺序**（否则一份脏数据会让侧栏永远按错的方式排），
 * 以及**存的是字符串**（将来想加第三种排序，读的人不用再猜对象结构）。
 */
describe('排序偏好', () => {
  function setupSort(saved: unknown) {
    mocks.uiExtraGet.mockResolvedValue(saved)
    mocks.uiExtraSet.mockImplementation(async (_key: string, value: unknown) => value)
    const sort = useEntrySort(() => 'entryGroupsSort:默认')
    return sort
  }

  it('存的是 name 就按名称', async () => {
    const sort = setupSort('name')
    await sort.load()
    expect(sort.mode.value).toBe('name')
  })

  it('没有这个键 / 值不认识 → 默认顺序', async () => {
    const missing = setupSort(null)
    await missing.load()
    expect(missing.mode.value).toBe('default')

    const weird = setupSort({ 别人写的: 1 })
    await weird.load()
    expect(weird.mode.value).toBe('default')
  })

  it('toggle 在两种之间来回，并把选择写进 ui_extra', async () => {
    const sort = setupSort(null)
    await sort.load()

    await sort.toggle()
    expect(sort.mode.value).toBe('name')
    expect(mocks.uiExtraSet).toHaveBeenLastCalledWith('entryGroupsSort:默认', 'name')

    await sort.toggle()
    expect(sort.mode.value).toBe('default')
    expect(mocks.uiExtraSet).toHaveBeenLastCalledWith('entryGroupsSort:默认', 'default')
  })

  it('读失败不抛异常（这个键不存在是正常情况）', async () => {
    mocks.uiExtraGet.mockRejectedValue(new Error('文件坏了'))
    const sort = useEntrySort(() => 'entryGroupsSort:默认')
    await expect(sort.load()).resolves.toBeUndefined()
    expect(sort.mode.value).toBe('default')
  })
})
