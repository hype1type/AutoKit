/**
 * 模板清单（左栏）的接线冒烟：props / 事件 / 拖动落点的 DOM 约定。
 *
 * 这里只验接线，不验业务规则 —— 分组逻辑在 `useEntryGroups`（`entryGroups.test.ts` 覆盖）、
 * 多选的集合运算在 `ui/entrySelect`（`entrySelect.test.ts` 覆盖）。
 * 真正会悄悄坏掉的是 `useEntryDrag` 依赖的两个约定：`.entry[data-id]` 与
 * `.group-head[data-group]`；嵌套之后 `data-group` 必须是**组 id**，不是名字。
 */
import ElementPlus from 'element-plus'
import { mount } from '@vue/test-utils'
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'

import type { TemplateMeta } from '../src/api/pages'
import type { GroupTreeNode } from '../src/ui/groupTree'

const { default: TemplateList } = await import('../src/components/template/TemplateList.vue')

afterEach(() => {
  document.body.innerHTML = ''
})

function meta(name: string, patch: Partial<TemplateMeta> = {}): TemplateMeta {
  return {
    name,
    title: name,
    blocks: 3,
    hasTable: false,
    locked: false,
    note: '',
    error: '',
    ...patch
  } as TemplateMeta
}

const A = meta('甲模板')
const B = meta('乙模板', { hasTable: true })
const C = meta('丙模板')

function node(
  id: string,
  name: string,
  depth: number,
  entries: TemplateMeta[],
  children: GroupTreeNode<TemplateMeta>[] = []
): GroupTreeNode<TemplateMeta> {
  return {
    id,
    name,
    depth,
    entries,
    children,
    total: entries.length + children.reduce((sum, child) => sum + child.total, 0)
  }
}

function groups(): GroupTreeNode<TemplateMeta>[] {
  return [node('g1', '第一批', 1, [A], [node('g2', '支架', 2, [C])]), node('', '', 1, [B])]
}

function mountList(patch: Record<string, unknown> = {}) {
  return mount(TemplateList as never, {
    props: {
      metas: [A, B, C],
      groups: groups(),
      activeName: '甲模板',
      dirty: false,
      multiMode: false,
      selected: new Set<string>(),
      allPicked: false,
      collapsed: {},
      dragId: '',
      dragOverId: '',
      dragAfter: false,
      dragOverGroup: null,
      ...patch
    } as never,
    global: { plugins: [ElementPlus, createPinia()] }
  })
}

describe('TemplateList', () => {
  it('按树画标题、条数（父组含子组），未分组排在后面', () => {
    const wrapper = mountList()
    const heads = wrapper.findAll('.group-head')
    expect(heads).toHaveLength(3)
    expect(heads[0].text()).toContain('第一批')
    expect(heads[0].find('.count').text()).toBe('2')
    expect(heads[1].text()).toContain('支架')
    expect(heads[2].classes()).toContain('none')
    expect(wrapper.findAll('.entry')).toHaveLength(3)
  })

  it('条目行带 data-id（模板名），组标题带组 id（拖动落点靠这个找）', () => {
    const wrapper = mountList()
    const rows = wrapper.findAll('.entry')
    expect(rows[0].attributes('data-id')).toBe('甲模板')
    expect(rows[0].classes()).toContain('grouped')
    expect(rows[2].classes()).not.toContain('grouped')
    expect(wrapper.findAll('.group-head')[0].attributes('data-group')).toBe('g1')
    expect(wrapper.findAll('.group-head')[1].attributes('data-group')).toBe('g2')
  })

  it('子组缩进靠 .g-children 容器（不是行内 padding）：层级看得出来，名字不被挤', () => {
    const wrapper = mountList()
    const rows = wrapper.findAll('.entry')
    expect(rows[0].attributes('style') ?? '').not.toContain('padding-left')
    expect(rows[1].attributes('style') ?? '').not.toContain('padding-left')
    expect(wrapper.findAll('.g-children')).toHaveLength(1)
    expect(wrapper.find('.g-children').findAll('.entry').map((row) => row.attributes('data-id')))
      .toEqual(['丙模板'])
    expect(wrapper.findAll('.group-head')[0].classes()).toContain('root')
    expect(wrapper.findAll('.group-head')[1].attributes('data-depth')).toBe('2')
  })

  it('名字与副标题同一行，且不能叫 .row（全局工具类会改排版）', () => {
    const wrapper = mountList()
    // `styles/base.css` 有全局 `.row { display:flex; align-items:center }`，
    // 接插件库目录就是因为叫 `.row` 被并成一行。这里以前叫 `.tpl-text` 但是竖排两行
    // （行高 48px，15 个模板要滚 1.4 屏），现在改成 `.entry-main` 横排一行。
    const main = wrapper.find('.entry .entry-main')
    expect(main.exists()).toBe(true)
    expect(main.find('.name').exists()).toBe(true)
    expect(main.find('.meta').exists()).toBe(true)
    // 副标题必须是 `.entry-main` 的直接子元素：套一层竖排容器就退回两行了
    expect(main.find('.tpl-text').exists()).toBe(false)
    expect(wrapper.find('.entry .row').exists()).toBe(false)
  })

  it('点一行抛 open（名字）', async () => {
    const wrapper = mountList()
    await wrapper.findAll('.entry')[2].trigger('click')
    expect(wrapper.emitted('open')![0]).toEqual(['乙模板'])
  })

  it('按下一行抛 drag-start，带名字和事件', () => {
    const wrapper = mountList()
    const rows = wrapper.findAll('.entry')
    rows[0].element.dispatchEvent(
      new MouseEvent('pointerdown', { bubbles: true, button: 0, clientX: 5, clientY: 5 })
    )
    const payload = wrapper.emitted('drag-start')?.[0] as [string, PointerEvent] | undefined
    expect(payload?.[0]).toBe('甲模板')
  })

  it('组操作与折叠各抛一次，带组 id', async () => {
    const wrapper = mountList()
    const head = wrapper.findAll('.group-head')[0]
    await head.findAll('.ghost')[0].trigger('click')
    await head.findAll('.ghost')[1].trigger('click')
    await head.findAll('.ghost')[2].trigger('click')
    await head.find('.caret').trigger('click')
    expect(wrapper.emitted('add-subgroup')![0]).toEqual(['g1'])
    expect(wrapper.emitted('rename-group')![0]).toEqual(['g1'])
    expect(wrapper.emitted('remove-group')![0]).toEqual(['g1'])
    expect(wrapper.emitted('toggle-collapse')![0]).toEqual(['g1'])
    // 折叠箭头与组操作不能冒泡成「打开模板」
    expect(wrapper.emitted('open')).toBeUndefined()
  })

  it('多选模式：出现勾选框与「已选 N」，勾一条抛 toggle-pick 而不是 open', async () => {
    const wrapper = mountList({ multiMode: true, selected: new Set(['甲模板']) })
    expect(wrapper.find('.multi-bar').text()).toContain('已选 1')
    const boxes = wrapper.findAll('.entry .pick')
    expect(boxes).toHaveLength(3)
    await boxes[2].trigger('click')
    expect(wrapper.emitted('open')).toBeUndefined()
  })

  it('收起的父组不画条目，连子组一起消失', () => {
    const wrapper = mountList({ collapsed: { g1: true } })
    expect(wrapper.findAll('.entry')).toHaveLength(1)
    expect(wrapper.findAll('.group-head')).toHaveLength(2)
    expect(wrapper.findAll('.group-head')[0].find('.caret').classes()).not.toContain('open')
  })

  it('未分组也能折叠隐藏，标题保留数量', () => {
    const wrapper = mountList({ collapsed: { '': true } })
    expect(wrapper.findAll('.entry')).toHaveLength(2)
    expect(wrapper.findAll('.entry')[1].attributes('data-id')).not.toBe('乙模板')
    const head = wrapper.findAll('.group-head')[2]
    expect(head.text()).toContain('未分组')
    expect(head.text()).toContain('1')
    expect(head.find('.caret').classes()).not.toContain('open')
  })

  it('拖动落点高亮：压在组上给 drop-target、压在行前后给 drop-before/after', () => {
    expect(
      mountList({ dragOverGroup: 'g1' }).findAll('.group-head')[0].classes()
    ).toContain('drop-target')
    expect(
      mountList({ dragOverId: '乙模板', dragAfter: true }).findAll('.entry')[2].classes()
    ).toContain('drop-after')
  })

  it('读不出来的模板标 broken（标题要能看出这条坏了）', () => {
    const bad = meta('坏的', { error: 'JSON 解析失败' })
    const wrapper = mountList({
      metas: [bad],
      groups: [node('', '', 1, [bad])]
    })
    expect(wrapper.find('.name').classes()).toContain('broken')
  })
})
