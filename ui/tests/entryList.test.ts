/**
 * 左栏条目清单的接线冒烟（§5.4：props / 事件 / 高亮 class）。
 *
 * 拆分的风险不在逻辑（`ui/groupTree` 与 `useEntryGroups` 的用例已经钉住），
 * 而在接线：`useEntryDrag` 靠 `.entry[data-id]` 和 `.group-head[data-group]`
 * 这两个 DOM 约定找落点，class 名或 data 属性被改掉了编译期看不出来，
 * 只会变成「拖不动」。另外嵌套之后**折叠必须是「不渲染子节点」**，
 * 靠隐藏样式会让条目还在 DOM 里、键盘和拖拽都能碰到。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'

import type { Entry } from '../src/api/pages'
import type { GroupTreeNode } from '../src/ui/groupTree'

const { default: EntryList } = await import('../src/components/pages/EntryList.vue')

afterEach(() => {
  document.body.innerHTML = ''
})

function entry(id: string, 标题 = id): Entry {
  return { id, 标题, 块: {}, 更新时间: '2026-11-07' }
}

const A = entry('a', '前围板')
const B = entry('b', '后围板')
const C = entry('c', '螺栓')

function node(
  id: string,
  name: string,
  depth: number,
  entries: Entry[],
  children: GroupTreeNode<Entry>[] = []
): GroupTreeNode<Entry> {
  return {
    id,
    name,
    depth,
    entries,
    children,
    total: entries.length + children.reduce((sum, child) => sum + child.total, 0)
  }
}

const GROUPS: GroupTreeNode<Entry>[] = [
  node('g1', '第一批', 1, [A], [node('g2', '支架', 2, [C])]),
  node('', '', 1, [B])
]

function mountList(patch: Record<string, unknown> = {}) {
  return mount(EntryList as never, {
    props: {
      entries: [A, B, C],
      groups: GROUPS,
      activeId: 'a',
      dirty: false,
      multiMode: false,
      selected: new Set<string>(),
      allPicked: false,
      collapsed: {},
      dragId: '',
      dragOverId: '',
      dragAfter: false,
      dragOverGroup: null,
      hasTemplate: true,
      ...patch
    } as never,
    global: { plugins: [ElementPlus, createPinia()] }
  })
}

describe('EntryList', () => {
  it('按树画标题和条数（父组含子组），未分组排在后面', () => {
    const wrapper = mountList()
    const heads = wrapper.findAll('.group-head')
    expect(heads).toHaveLength(3)
    expect(heads[0].text()).toContain('第一批')
    expect(heads[0].find('.count').text()).toBe('2')
    expect(heads[1].text()).toContain('支架')
    expect(heads[2].classes()).toContain('none')
    expect(heads[2].text()).toContain('未分组')
    expect(wrapper.findAll('.entry')).toHaveLength(3)
  })

  it('组标题的 data-group 是组 id（拖拽落点靠它，不是名字）', () => {
    const wrapper = mountList()
    const heads = wrapper.findAll('.group-head')
    expect(heads[0].attributes('data-group')).toBe('g1')
    expect(heads[1].attributes('data-group')).toBe('g2')
    expect(heads[2].attributes('data-group')).toBe('')
  })

  it('条目行带 data-id，层级由 .g-children 容器缩进（行上不再写死 padding）', () => {
    const wrapper = mountList()
    const rows = wrapper.findAll('.entry')
    expect(rows[0].attributes('data-id')).toBe('a')
    expect(rows[1].attributes('data-id')).toBe('c')
    // 缩进不给行内联样式：以前 `padding-left: 6 + (depth-1)*12` 会吃掉侧栏宽度，
    // 五层之后名字被挤没；现在每层由 `.g-children` 的 margin + 引导线承担
    expect(rows[0].attributes('style') ?? '').not.toContain('padding-left')
    expect(rows[1].attributes('style') ?? '').not.toContain('padding-left')
    expect(wrapper.findAll('.g-children')).toHaveLength(1)
    expect(wrapper.find('.g-children').findAll('.entry').map((row) => row.attributes('data-id')))
      .toEqual(['c'])
  })

  it('根组带 root 标记，组名带悬停全名（深层截断时还能认出来）', () => {
    const wrapper = mountList()
    const heads = wrapper.findAll('.group-head')
    expect(heads[0].classes()).toContain('root')
    expect(heads[0].find('.group-name').attributes('title')).toBe('第一批（2 条）')
    // 深一层的子组不是根组：分隔线只给根组，深层靠引导线
    expect(heads[1].classes()).not.toContain('root')
    expect(heads[1].attributes('data-depth')).toBe('2')
  })

  it('折叠父组：子组和里面的条目都不出现在 DOM 里', () => {
    const wrapper = mountList({ collapsed: { g1: true } })
    expect(wrapper.findAll('.group-head')).toHaveLength(2)
    expect(wrapper.findAll('.entry').map((row) => row.attributes('data-id'))).toEqual(['b'])
    expect(wrapper.find('.group-head').find('.caret').classes()).not.toContain('open')
  })

  it('折叠子组不影响父组的其它条目', () => {
    const wrapper = mountList({ collapsed: { g2: true } })
    expect(wrapper.findAll('.entry').map((row) => row.attributes('data-id'))).toEqual(['a', 'b'])
  })

  it('拖动压在组标题上：那一行加 drop-target', () => {
    const wrapper = mountList({ dragOverGroup: 'g2' })
    expect(wrapper.findAll('.group-head')[1].classes()).toContain('drop-target')
    expect(wrapper.findAll('.group-head')[0].classes()).not.toContain('drop-target')
  })

  it('拖动落点在条目前后：分别是 drop-before / drop-after', () => {
    expect(
      mountList({ dragOverId: 'b', dragAfter: false }).findAll('.entry')[2].classes()
    ).toContain('drop-before')
    expect(
      mountList({ dragOverId: 'b', dragAfter: true }).findAll('.entry')[2].classes()
    ).toContain('drop-after')
  })

  it('点条目把 entry 和事件一起抛回去（视图要拿 clientX/Y 开右键菜单）', async () => {
    const wrapper = mountList()
    await wrapper.findAll('.entry')[2].trigger('click')
    const [entryArg] = wrapper.emitted('open')![0] as [Entry, MouseEvent]
    expect(entryArg.id).toBe('b')
  })

  it('组操作：加子组 / 重命名 / 删除各抛一次，带组 id', async () => {
    const wrapper = mountList()
    const head = wrapper.findAll('.group-head')[0]
    const buttons = head.findAll('.ghost')
    await buttons[0].trigger('click')
    await buttons[1].trigger('click')
    await buttons[2].trigger('click')
    expect(wrapper.emitted('add-subgroup')![0]).toEqual(['g1'])
    expect(wrapper.emitted('rename-group')![0]).toEqual(['g1'])
    expect(wrapper.emitted('remove-group')![0]).toEqual(['g1'])
  })

  it('折叠箭头点了抛 toggle-collapse（不冒泡成「打开条目」）', async () => {
    const wrapper = mountList()
    await wrapper.findAll('.group-head')[0].find('.caret').trigger('click')
    expect(wrapper.emitted('toggle-collapse')![0]).toEqual(['g1'])
    expect(wrapper.emitted('open')).toBeUndefined()
  })

  it('多选模式：出现勾选框与「已选 N」，勾一条抛 toggle-pick', async () => {
    const wrapper = mountList({ multiMode: true, selected: new Set(['a']) })
    expect(wrapper.find('.multi-bar').exists()).toBe(true)
    expect(wrapper.find('.multi-bar').text()).toContain('已选 1')
    const boxes = wrapper.findAll('.entry .pick')
    expect(boxes).toHaveLength(3)
    await boxes[1].trigger('click')
    expect(wrapper.emitted('open')).toBeUndefined()
  })

  it('未保存时标题栏挂「未保存」', () => {
    expect(mountList().text()).not.toContain('未保存')
    expect(mountList({ dirty: true }).find('.list-head').text()).toContain('未保存')
  })

  it('没有模板时的空态文案不一样（页面上真的会差一句「先指定模板」）', () => {
    expect(
      mountList({ entries: [], groups: [node('', '', 1, [])], hasTemplate: false }).text()
    ).toContain('先给它指定一个模板')
    expect(
      mountList({ entries: [], groups: [node('', '', 1, [])], hasTemplate: true }).text()
    ).toContain('新建条目')
  })
})

describe('侧栏搜索', () => {
  it('只留命中的条目，祖先组跟着留下，组头数字按筛完的重算', async () => {
    const wrapper = mountList()
    await wrapper.find('.filter-bar input').setValue('螺栓')
    const heads = wrapper.findAll('.group-head')
    expect(heads.map((head) => head.attributes('data-group'))).toEqual(['g1', 'g2'])
    expect(wrapper.findAll('.entry')).toHaveLength(1)
    expect(wrapper.find('.entry').attributes('data-id')).toBe('c')
    // g1 本来是 2（A + 子组的 C），筛完只剩 C
    expect(heads[0].find('.count').text()).toBe('1')
  })

  it('搜索时强制展开：收起的组里命中的条目也要露出来', async () => {
    const collapsed = mountList({ collapsed: { g1: true } })
    // g1 收着，A 和子组 g2 里的 C 都不渲染，只剩未分组的 B
    expect(collapsed.findAll('.entry')).toHaveLength(1)
    await collapsed.find('.filter-bar input').setValue('螺栓')
    expect(collapsed.find('.entry').attributes('data-id')).toBe('c')
  })

  it('搜不到给空态，不是一片空白', async () => {
    const wrapper = mountList()
    await wrapper.find('.filter-bar input').setValue('没有这个词')
    expect(wrapper.findAll('.group-head')).toHaveLength(0)
    expect(wrapper.text()).toContain('没有匹配的条目')
  })

  it('「全部展开 / 全部收起」只是 emit（展开状态归 useEntryGroups）', async () => {
    const wrapper = mountList()
    const tools = wrapper.findAll('.filter-bar .tool')
    expect(tools).toHaveLength(2)
    await tools[0].trigger('click')
    await tools[1].trigger('click')
    expect(wrapper.emitted('expand-all')).toHaveLength(1)
    expect(wrapper.emitted('collapse-all')).toHaveLength(1)
  })
})
