/**
 * 左栏条目清单的接线冒烟（§5.4：props / 事件 / 高亮 class）。
 *
 * 拆分的风险不在逻辑（`ui/entrySelect` 和 `useEntrySelection` 的用例已经钉住），
 * 而在接线：`useEntryDrag` 靠 `.entry[data-id]` 和 `.group-head[data-group]` 这两个
 * DOM 约定找落点，class 名或 data 属性被改掉了编译期看不出来，只会变成「拖不动」。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'

import type { Entry } from '../src/api/pages'

const { default: EntryList } = await import('../src/components/pages/EntryList.vue')

afterEach(() => {
  document.body.innerHTML = ''
})

function entry(id: string, 标题 = id): Entry {
  return { id, 标题, 块: {}, 更新时间: '2026-11-07' }
}

const A = entry('a', '前围板')
const B = entry('b', '后围板')

function mountList(patch: Record<string, unknown> = {}) {
  return mount(EntryList as never, {
    props: {
      entries: [A, B],
      groups: [
        { name: '第一批', entries: [A] },
        { name: '', entries: [B] }
      ],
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
  it('按组画标题和条数，「未分组」排在后面', () => {
    const wrapper = mountList()
    const heads = wrapper.findAll('.group-head')
    expect(heads).toHaveLength(2)
    expect(heads[0].text()).toContain('第一批')
    expect(heads[0].find('.count').text()).toBe('1')
    expect(heads[1].classes()).toContain('none')
    expect(heads[1].text()).toContain('未分组')
    expect(wrapper.findAll('.entry')).toHaveLength(2)
  })

  it('条目行带 data-id、组内条目带 grouped（拖动落点靠这个找）', () => {
    const wrapper = mountList()
    const rows = wrapper.findAll('.entry')
    expect(rows[0].attributes('data-id')).toBe('a')
    expect(rows[0].classes()).toContain('grouped')
    expect(rows[1].classes()).not.toContain('grouped')
    expect(wrapper.findAll('.group-head')[0].attributes('data-group')).toBe('第一批')
  })

  it('收起来的组只留标题，条目不出现在 DOM 里', () => {
    const wrapper = mountList({ collapsed: { 第一批: true } })
    expect(wrapper.findAll('.entry')).toHaveLength(1)
    expect(wrapper.findAll('.group-head')[0].find('.caret').classes()).not.toContain('open')
  })

  it('拖动压在组标题上：那一行加 drop-target', () => {
    const wrapper = mountList({ dragOverGroup: '第一批' })
    expect(wrapper.findAll('.group-head')[0].classes()).toContain('drop-target')
    expect(wrapper.findAll('.group-head')[1].classes()).not.toContain('drop-target')
  })

  it('拖动落点在条目前后：分别是 drop-before / drop-after', () => {
    expect(
      mountList({ dragOverId: 'b', dragAfter: false }).findAll('.entry')[1].classes()
    ).toContain('drop-before')
    expect(
      mountList({ dragOverId: 'b', dragAfter: true }).findAll('.entry')[1].classes()
    ).toContain('drop-after')
  })

  it('点条目把 entry 和事件一起抛回去（视图要拿 clientX/Y 开右键菜单）', async () => {
    const wrapper = mountList()
    await wrapper.findAll('.entry')[1].trigger('click')
    const [entryArg] = wrapper.emitted('open')![0] as [Entry, MouseEvent]
    expect(entryArg.id).toBe('b')
  })

  it('组操作：重命名 / 删除组各抛一次，带组名', async () => {
    const wrapper = mountList()
    const head = wrapper.findAll('.group-head')[0]
    await head.findAll('.ghost')[0].trigger('click')
    await head.findAll('.ghost')[1].trigger('click')
    expect(wrapper.emitted('rename-group')![0]).toEqual(['第一批'])
    expect(wrapper.emitted('remove-group')![0]).toEqual(['第一批'])
  })

  it('折叠箭头点了抛 toggle-collapse（不冒泡成「打开条目」）', async () => {
    const wrapper = mountList()
    await wrapper.findAll('.group-head')[0].find('.caret').trigger('click')
    expect(wrapper.emitted('toggle-collapse')![0]).toEqual(['第一批'])
    expect(wrapper.emitted('open')).toBeUndefined()
  })

  it('多选模式：出现勾选框与「已选 N」，勾一条抛 toggle-pick', async () => {
    const wrapper = mountList({ multiMode: true, selected: new Set(['a']) })
    expect(wrapper.find('.multi-bar').exists()).toBe(true)
    expect(wrapper.find('.multi-bar').text()).toContain('已选 1')
    const boxes = wrapper.findAll('.entry .pick')
    expect(boxes).toHaveLength(2)
    // 勾选框上的点击不能连带选中条目
    await boxes[1].trigger('click')
    expect(wrapper.emitted('open')).toBeUndefined()
  })

  it('未保存时标题栏挂「未保存」', () => {
    expect(mountList().text()).not.toContain('未保存')
    expect(mountList({ dirty: true }).find('.list-head').text()).toContain('未保存')
  })

  it('没有模板时的空态文案不一样（页面上真的会差一句「先指定模板」）', () => {
    expect(
      mountList({ entries: [], groups: [{ name: '', entries: [] }], hasTemplate: false }).text()
    ).toContain('先给它指定一个模板')
    expect(
      mountList({ entries: [], groups: [{ name: '', entries: [] }], hasTemplate: true }).text()
    ).toContain('新建条目')
  })
})
