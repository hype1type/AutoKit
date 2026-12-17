/**
 * 侧栏分组的纯函数。
 *
 * 重点钉四件容易「静默出错」的事：新页必须自己出现在侧栏「未分组」里、删掉的页不许
 * 留空项、内置组不许被改名/删除、旧布局里的未归组页能迁到「未分组」。
 */
import { describe, expect, it } from 'vitest'

import {
  GROUP_DATA_ID,
  GROUP_ELEC_ID,
  GROUP_PARTS_ID,
  GROUP_UNGROUPED_ID,
  acceptsPages,
  addGroup,
  defaultLayout,
  groupIdOfPage,
  movePage,
  normalizeLayout,
  removeGroup,
  renameGroup,
  shiftGroup,
  toggleCollapse
} from '../src/ui/sidebarLayout'

const pages = ['page:座椅', 'page:线束']

function home(layout: ReturnType<typeof defaultLayout>) {
  return layout.groups.find((group) => group.id === GROUP_DATA_ID)!
}

function ungrouped(layout: ReturnType<typeof defaultLayout>) {
  return layout.groups.find((group) => group.id === GROUP_UNGROUPED_ID)!
}

describe('normalizeLayout', () => {
  it('没有存过布局时，所有数据页都在末尾的「未分组」里', () => {
    const layout = normalizeLayout(null, pages)
    expect(layout.groups.map((group) => group.id)).toEqual([
      GROUP_PARTS_ID,
      GROUP_ELEC_ID,
      GROUP_DATA_ID,
      GROUP_UNGROUPED_ID
    ])
    expect(home(layout).pages).toEqual([])
    expect(ungrouped(layout).pages).toEqual(pages)
    expect(ungrouped(layout).title).toBe('未分组')
  })

  it('结构坏掉就整份回默认，不抛错', () => {
    for (const bad of [42, 'x', [], { groups: 'nope' }, { groups: [{ id: 1 }] }]) {
      const layout = normalizeLayout(bad, pages)
      expect(layout.groups).toHaveLength(4)
      expect(ungrouped(layout).pages).toEqual(pages)
    }
  })

  it('旧布局挂在「数据工具」名下的未归组页会迁到「未分组」', () => {
    const raw = {
      groups: [
        { id: GROUP_PARTS_ID, title: '汽车标准件', collapsed: false, pages: [] },
        {
          id: GROUP_DATA_ID,
          title: '数据工具',
          collapsed: false,
          pages: ['page:座椅', 'page:已删除']
        },
        { id: 'g-1', title: '内饰', pages: ['page:门板'] }
      ]
    }
    const layout = normalizeLayout(raw, ['page:座椅', 'page:门板'])
    expect(home(layout).pages).toEqual([])
    expect(ungrouped(layout).pages).toEqual(['page:座椅'])
    expect(layout.groups.map((group) => group.id)).toEqual([
      GROUP_PARTS_ID,
      GROUP_ELEC_ID,
      GROUP_DATA_ID,
      'g-1',
      GROUP_UNGROUPED_ID
    ])
  })

  it('数据页还没扫出来时（空列表）不许把归组信息裁掉 —— 分组后重开程序会恢复原样', () => {
    const raw = {
      groups: [
        { id: GROUP_PARTS_ID, title: '汽车标准件', pages: [] },
        { id: GROUP_DATA_ID, title: '数据工具', pages: ['page:座椅'] },
        { id: 'custom:1', title: '内饰', pages: ['page:门板'] }
      ]
    }
    const layout = normalizeLayout(raw, [])
    expect(layout.groups.find((group) => group.id === 'custom:1')?.pages).toEqual(['page:门板'])
    expect(ungrouped(layout).pages).toEqual(['page:座椅'])

    // 页扫出来之后再裁：不存在的页才该剔掉
    const pruned = normalizeLayout(raw, ['page:座椅', 'page:门板'])
    expect(pruned.groups.find((group) => group.id === 'custom:1')?.pages).toEqual(['page:门板'])
    const gone = normalizeLayout(raw, ['page:座椅'])
    expect(gone.groups.find((group) => group.id === 'custom:1')?.pages).toEqual([])
  })

  it('新建的数据页补进「未分组」，不会因为布局里没有它就不显示', () => {
    const raw = { groups: [{ id: GROUP_PARTS_ID, title: '汽车标准件', pages: [] }] }
    const layout = normalizeLayout(raw, pages)
    expect(home(layout).pages).toEqual([])
    expect(ungrouped(layout).pages).toEqual(pages)
  })

  it('同一个页被写进两个组时只认第一处，不复制一份', () => {
    const raw = {
      groups: [
        { id: 'g-1', title: '电气', pages: ['page:座椅'] },
        { id: GROUP_DATA_ID, title: '数据工具', pages: ['page:座椅'] }
      ]
    }
    const layout = normalizeLayout(raw, ['page:座椅'])
    expect(layout.groups.find((group) => group.id === 'g-1')!.pages).toEqual(['page:座椅'])
    expect(ungrouped(layout).pages).toEqual([])
  })

  it('「未分组」的折叠状态能保存，且组名固定、永远排在最后', () => {
    const raw = {
      groups: [
        { id: 'g-1', title: '内饰', pages: [] },
        { id: GROUP_UNGROUPED_ID, title: '乱改的名字', collapsed: true, pages: ['page:座椅'] }
      ]
    }
    const layout = normalizeLayout(raw, pages)
    const last = layout.groups[layout.groups.length - 1]
    expect(last.id).toBe(GROUP_UNGROUPED_ID)
    expect(last.title).toBe('未分组')
    expect(last.collapsed).toBe(true)
    expect(last.pages).toEqual(pages)
    expect(layout.groups.map((group) => group.id).slice(0, 4)).toEqual([
      GROUP_PARTS_ID,
      GROUP_ELEC_ID,
      GROUP_DATA_ID,
      'g-1'
    ])
  })

  it('内置组即使存的时候没有，也会被补回来并排在最前', () => {
    const raw = {
      groups: [
        { id: 'g-1', title: '电气', pages: ['page:座椅'] },
        { id: GROUP_PARTS_ID, title: '汽车标准件', pages: [] }
      ]
    }
    const layout = normalizeLayout(raw, pages)
    expect(layout.groups.map((group) => group.id)).toEqual([
      GROUP_PARTS_ID,
      GROUP_ELEC_ID,
      GROUP_DATA_ID,
      'g-1',
      GROUP_UNGROUPED_ID
    ])
  })

  it('内置组的标题以程序为准，磁盘上被改成别的也没用', () => {
    const raw = { groups: [{ id: GROUP_DATA_ID, title: '我改的名字', pages: [] }] }
    const layout = normalizeLayout(raw, pages)
    expect(home(layout).title).toBe('数据工具')
  })
})

describe('movePage', () => {
  it('挪进自定义组', () => {
    let layout = normalizeLayout(null, pages)
    layout = addGroup(layout, 'g-1', '电气')
    layout = movePage(layout, 'page:座椅', 'g-1')
    expect(groupIdOfPage(layout, 'page:座椅')).toBe('g-1')
    expect(ungrouped(layout).pages).toEqual(['page:线束'])
  })

  it('按 beforeId 插到指定项前面（拖到某一项上半截）', () => {
    let layout = normalizeLayout(null, pages)
    layout = movePage(layout, 'page:线束', GROUP_UNGROUPED_ID, 'page:座椅')
    expect(ungrouped(layout).pages).toEqual(['page:线束', 'page:座椅'])
  })

  it('从自定义组拖回「未分组」', () => {
    let layout = normalizeLayout(null, pages)
    layout = addGroup(layout, 'g-1', '电气')
    layout = movePage(layout, 'page:座椅', 'g-1')
    layout = movePage(layout, 'page:座椅', GROUP_UNGROUPED_ID)
    expect(groupIdOfPage(layout, 'page:座椅')).toBe(GROUP_UNGROUPED_ID)
    expect(ungrouped(layout).pages).toEqual(['page:线束', 'page:座椅'])
  })

  it('移到不接收数据页的组时原样返回（汽车标准件 / 数据工具都不收）', () => {
    const layout = normalizeLayout(null, pages)
    expect(movePage(layout, 'page:座椅', GROUP_PARTS_ID)).toBe(layout)
    expect(movePage(layout, 'page:座椅', GROUP_DATA_ID)).toBe(layout)
  })

  it('目标组不存在时原样返回', () => {
    const layout = normalizeLayout(null, pages)
    expect(movePage(layout, 'page:座椅', 'g-不存在')).toBe(layout)
  })
})

describe('组的增删改', () => {
  it('「汽车标准件」「数据工具」不接收数据页，其余组可以（「未分组」也能收）', () => {
    expect(acceptsPages({ id: GROUP_PARTS_ID } as never)).toBe(false)
    expect(acceptsPages({ id: GROUP_DATA_ID } as never)).toBe(false)
    expect(acceptsPages({ id: GROUP_ELEC_ID } as never)).toBe(true)
    expect(acceptsPages({ id: GROUP_UNGROUPED_ID } as never)).toBe(true)
  })

  it('新建自定义组插在「未分组」之前', () => {
    let layout = normalizeLayout(null, pages)
    layout = addGroup(layout, 'g-1', '电气')
    expect(layout.groups.map((group) => group.id)).toEqual([
      GROUP_PARTS_ID,
      GROUP_ELEC_ID,
      GROUP_DATA_ID,
      'g-1',
      GROUP_UNGROUPED_ID
    ])
  })

  it('删组把组里的页送回「未分组」，页不跟着消失', () => {
    let layout = normalizeLayout(null, pages)
    layout = addGroup(layout, 'g-1', '电气')
    layout = movePage(layout, 'page:座椅', 'g-1')
    layout = removeGroup(layout, 'g-1')
    expect(layout.groups.map((group) => group.id)).toEqual([
      GROUP_PARTS_ID,
      GROUP_ELEC_ID,
      GROUP_DATA_ID,
      GROUP_UNGROUPED_ID
    ])
    // 追加在末尾：原位置的信息已经没了，按「回老家」处理就是排到最后
    expect(ungrouped(layout).pages).toEqual(['page:线束', 'page:座椅'])
  })

  it('内置组删不掉、改不了名（包括「未分组」）', () => {
    const layout = normalizeLayout(null, pages)
    expect(removeGroup(layout, GROUP_PARTS_ID)).toBe(layout)
    expect(renameGroup(layout, GROUP_DATA_ID, '换个名')).toBe(layout)
    expect(removeGroup(layout, GROUP_UNGROUPED_ID)).toBe(layout)
    expect(renameGroup(layout, GROUP_UNGROUPED_ID, '换个名')).toBe(layout)
  })

  it('自定义组能改名，空名字不接受', () => {
    let layout = addGroup(normalizeLayout(null, pages), 'g-1', '电气')
    // 自定义组排在三个内置组之后，所以从第 4 个开始
    expect(renameGroup(layout, 'g-1', '  线束  ').groups[3].title).toBe('线束')
    layout = renameGroup(layout, 'g-1', '   ')
    expect(layout.groups[3].title).toBe('电气')
  })

  it('组不在内置组之前排队：上移只在内置组之后、「未分组」之前那一段里换', () => {
    let layout = normalizeLayout(null, pages)
    layout = addGroup(layout, 'g-1', '电气')
    layout = addGroup(layout, 'g-2', '线束')
    layout = shiftGroup(layout, 'g-2', -1)
    expect(layout.groups.map((group) => group.id)).toEqual([
      GROUP_PARTS_ID,
      GROUP_ELEC_ID,
      GROUP_DATA_ID,
      'g-2',
      'g-1',
      GROUP_UNGROUPED_ID
    ])
    // 已经在第一位的自定义组再上移，撞不出内置组前面
    layout = shiftGroup(layout, 'g-2', -1)
    expect(layout.groups.map((group) => group.id)).toEqual([
      GROUP_PARTS_ID,
      GROUP_ELEC_ID,
      GROUP_DATA_ID,
      'g-2',
      'g-1',
      GROUP_UNGROUPED_ID
    ])
    // 「未分组」固定最后，不参与上下移
    expect(shiftGroup(layout, GROUP_UNGROUPED_ID, -1)).toBe(layout)
  })

  it('折叠是可反复翻转的', () => {
    const layout = normalizeLayout(null, pages)
    const folded = toggleCollapse(layout, GROUP_DATA_ID)
    const dataAt = folded.groups.findIndex((group) => group.id === GROUP_DATA_ID)
    expect(folded.groups[dataAt].collapsed).toBe(true)
    expect(toggleCollapse(folded, GROUP_DATA_ID).groups[dataAt].collapsed).toBe(false)
    const foldedUngrouped = toggleCollapse(layout, GROUP_UNGROUPED_ID)
    expect(ungrouped(foldedUngrouped).collapsed).toBe(true)
  })
})