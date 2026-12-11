/**
 * `SidebarGroup` 的接线：折叠、插入线位置、右键与拖动的事件名。
 *
 * 只验"画得对不对、事件传出去没有"——分组规则本身在 `sidebarLayout.test.ts`。
 */
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'

import SidebarGroup from '../src/components/sidebar/SidebarGroup.vue'
import type { SidebarGroupNode } from '../src/ui/sidebarLayout'
import type { ToolDef } from '../src/views/registry'

function node(over: Partial<SidebarGroupNode> = {}): SidebarGroupNode {
  return {
    id: 'builtin:data',
    title: '数据工具',
    collapsed: false,
    builtin: true,
    pages: [],
    ...over
  }
}

function tool(id: string, title: string): ToolDef {
  return { id, title, icon: '页', group: '数据工具', component: {} as never }
}

const PAGES = [tool('page:A', '座椅'), tool('page:B', '线束')]

function mountGroup(over: Record<string, unknown> = {}) {
  return mount(SidebarGroup, {
    props: {
      group: node(),
      tools: [tool('template', '数据模板')],
      pages: PAGES,
      mini: false,
      activeTool: 'parser',
      dragId: '',
      dropHere: false,
      dropBefore: null,
      dropBlocked: false,
      locked: false,
      ...over
    },
    global: { plugins: [ElementPlus] }
  })
}

describe('SidebarGroup', () => {
  it('内置工具在前、数据页在后', () => {
    const items = mountGroup().findAll('.sb-item')
    expect(items.map((item) => item.attributes('data-tool'))).toEqual([
      'template',
      'page:A',
      'page:B'
    ])
  })

  it('折叠之后组里没有项；mini 模式强制展开（都折起来就没法导航）', () => {
    expect(mountGroup({ group: node({ collapsed: true }) }).findAll('.sb-item')).toHaveLength(0)
    expect(
      mountGroup({ group: node({ collapsed: true }), mini: true }).findAll('.sb-item')
    ).toHaveLength(3)
  })

  it('插入线画在落点那一项之前', () => {
    const wrapper = mountGroup({
      group: node({ pages: ['page:A', 'page:B'] }),
      dropHere: true,
      dropBefore: 'page:B'
    })
    const html = wrapper.html()
    // 线在「线束」之前、在「座椅」之后
    expect(html.indexOf('page:A')).toBeLessThan(html.indexOf('drop-line'))
    expect(html.indexOf('drop-line')).toBeLessThan(html.indexOf('page:B'))
  })

  it('落点是组末尾时线画在最后', () => {
    const wrapper = mountGroup({ dropHere: true, dropBefore: null })
    const html = wrapper.html()
    expect(html.indexOf('page:B')).toBeLessThan(html.indexOf('drop-line'))
  })

  it('点组标题发 toggle，右键组标题发 groupContext', async () => {
    const wrapper = mountGroup()
    await wrapper.find('.sb-group-head').trigger('click')
    expect(wrapper.emitted('toggle')).toHaveLength(1)
    await wrapper.find('.sb-group-head').trigger('contextmenu')
    expect(wrapper.emitted('groupContext')).toHaveLength(1)
  })

  it('点一项发 open，右键发 context（带上工具本身）', async () => {
    const wrapper = mountGroup()
    const item = wrapper.findAll('.sb-item')[1]
    await item.trigger('click')
    expect(wrapper.emitted('open')?.[0]?.[0]).toMatchObject({ id: 'page:A' })
    await item.trigger('contextmenu')
    expect(wrapper.emitted('context')?.[0]?.[0]).toMatchObject({ id: 'page:A' })
  })

  it('在项上按下指针会通知父组件去启动拖动判定', async () => {
    const wrapper = mountGroup()
    await wrapper.findAll('.sb-item')[1].trigger('pointerdown')
    const emitted = wrapper.emitted('dragStart')
    expect(emitted).toHaveLength(1)
    expect(emitted?.[0]?.[0]).toMatchObject({ id: 'page:A' })
  })

  it('空组给一句提示，免得看着像渲染失败', () => {
    const wrapper = mountGroup({ tools: [], pages: [] })
    expect(wrapper.find('.group-empty').exists()).toBe(true)
    expect(wrapper.findAll('.sb-item')).toHaveLength(0)
  })
})
