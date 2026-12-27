/**
 * 线束清单的目录行。
 *
 * 这里守的是排版口径：**编号和接插件数不再挤同一行**。原来是
 * `DX111 ……… 2 接插件` 一行、名称另起一行，编号和数字之间隔着一整条空白，
 * 读起来像两个不相干的字段。现在编号独占左侧，数量收进右侧小胶囊。
 */
import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createPinia, setActivePinia } from 'pinia'
import ElementPlus from 'element-plus'

import HarnessNav from '../src/components/harness/HarnessNav.vue'
import { useAppStore } from '../src/stores/app'
import type { HarnessRow } from '../src/api/harness'

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => null),
  uiExtraSet: vi.fn(async () => null)
}))

vi.mock('../src/api/harness', () => ({
  createHarness: vi.fn(async (code: string, name: string) => ({ id: 'h-new', code, name }))
}))

function row(patch: Partial<HarnessRow>): HarnessRow {
  return { id: 'h-1', code: 'DX111', name: '测试', connectorCount: 2, remark: '', ...patch }
}

function mountNav(rows: HarnessRow[], activeId = '') {
  const pinia = createPinia()
  setActivePinia(pinia)
  const wrapper = mount(HarnessNav, {
    props: { rows, activeId },
    global: { plugins: [pinia, ElementPlus] }
  })
  return { wrapper, store: useAppStore() }
}

describe('线束目录', () => {
  it('编号与接插件数分居两行：数量在胶囊里，名称在下面一行', () => {
    const { wrapper } = mountNav([row({})])
    const item = wrapper.find('.item')

    expect(item.find('.top .code').text()).toBe('DX111')
    expect(item.find('.top .pill').text()).toBe('2 接插件')
    expect(item.find('.name').text()).toBe('测试')
    // 名称不在第一行里：挤在一行正是要改掉的那个问题
    expect(item.find('.top').text()).not.toContain('测试')
  })

  it('行不叫 row：全局工具类 `.row{display:flex}` 会把两行并成一行', () => {
    const { wrapper } = mountNav([row({})])
    // scoped 样式压不掉全局的 display：类名撞上，两行就并排了
    expect(wrapper.find('.item').classes()).not.toContain('row')
  })

  it('没有接插件的那条，胶囊压成描边（空线束在列表里弱下去）', () => {
    const { wrapper } = mountNav([row({ connectorCount: 0 })])
    const item = wrapper.find('.item')

    expect(item.classes()).toContain('no-conn')
    expect(item.find('.pill').text()).toBe('0 接插件')
  })

  it('名称空着时写「未命名」并标成占位色', () => {
    const { wrapper } = mountNav([row({ name: '' })])
    const name = wrapper.find('.name')

    expect(name.text()).toBe('未命名')
    expect(name.classes()).toContain('empty')
  })

  it('选中的那条有 active 标记，其它没有', () => {
    const { wrapper } = mountNav([row({}), row({ id: 'h-2', code: 'HX-0101' })], 'h-2')
    const items = wrapper.findAll('.item')

    expect(items[0].classes()).not.toContain('active')
    expect(items[1].classes()).toContain('active')
  })

  it('点一行发出 open（带 id），不与选中混淆', async () => {
    const { wrapper } = mountNav([row({}), row({ id: 'h-2', code: 'HX-0101' })])
    await wrapper.findAll('.item')[1].trigger('click')

    expect(wrapper.emitted('open')?.[0]).toEqual(['h-2'])
  })

  it('备注挂在整行 title 上，不占版面', () => {
    const { wrapper } = mountNav([row({ remark: '前舱走线，待改' })])

    expect(wrapper.find('.item').attributes('title')).toBe('前舱走线，待改')
  })

  it('目录本身仍能收起（共用 ListPane）', async () => {
    const { wrapper, store } = mountNav([row({})])

    await wrapper.find('.fold').trigger('click')
    await flushPromises()

    expect(store.paneFolded['harness']).toBe(true)
    expect(wrapper.find('.item').exists()).toBe(false)
  })

  it('平板抽屉里的目录必须自己形成可滚动高度链，不能被浮层裁掉', () => {
    const nav = readFileSync(resolve(__dirname, '../src/components/harness/HarnessNav.vue'), 'utf8')
    const navCss = nav.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''
    const navRule = navCss.match(/\.nav\s*\{([^}]*)\}/)?.[1] ?? ''
    const listRule = navCss.match(/\.list\s*\{([^}]*)\}/)?.[1] ?? ''
    expect(navRule).toMatch(/display:\s*flex/)
    expect(navRule).toMatch(/flex-direction:\s*column/)
    expect(navRule).toMatch(/min-height:\s*0/)
    expect(listRule).toMatch(/flex:\s*1/)
    expect(listRule).toMatch(/min-height:\s*0/)
    expect(listRule).toMatch(/overflow-y:\s*auto/)

    const view = readFileSync(resolve(__dirname, '../src/views/HarnessView.vue'), 'utf8')
    const viewCss = view.match(/<style[^>]*>([\s\S]*?)<\/style>/)?.[1] ?? ''
    const panelRule = viewCss.match(/\.tabpanel\s*\{([^}]*)\}/)?.[1] ?? ''
    expect(panelRule).toMatch(/min-height:\s*0/)
    expect(panelRule).toMatch(/overflow:\s*hidden/)
  })
})
