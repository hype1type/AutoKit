/**
 * 工具页左侧目录栏的收起 / 展开。
 *
 * 三个页面（线束清单 / 接插件库 / 反查）用的是同一个组件，所以这里钉住了就等于三处都钉住：
 * 展开时有标题和条数、收起后只剩一条窄边、窄边点得回来、Ctrl+B 与按钮等价。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import ElementPlus from 'element-plus'

import ListPane from '../src/components/common/ListPane.vue'
import { useAppStore } from '../src/stores/app'

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => null),
  uiExtraSet: vi.fn(async () => null)
}))

function mountPane(tool = 'harness') {
  const pinia = createPinia()
  setActivePinia(pinia)
  const wrapper = mount(ListPane, {
    props: { toolId: tool, title: '线束', count: 3 },
    slots: { default: '<div class="rows">三行</div>' },
    global: { plugins: [pinia, ElementPlus] }
  })
  return { wrapper, store: useAppStore() }
}

describe('目录栏', () => {
  beforeEach(() => {
    document.documentElement.dataset.theme = ''
  })

  it('展开时：标题 + 条数 + 内容，没有窄边', () => {
    const { wrapper } = mountPane()
    expect(wrapper.find('.pane-head').text()).toContain('线束')
    expect(wrapper.find('.pane-head').text()).toContain('3')
    expect(wrapper.find('.rows').exists()).toBe(true)
    expect(wrapper.find('.rail').exists()).toBe(false)
  })

  it('点收起：只剩窄边，内容不再渲染（省的是真的宽度）', async () => {
    const { wrapper, store } = mountPane()
    await wrapper.find('.fold').trigger('click')
    await flushPromises()

    expect(store.paneFolded.harness).toBe(true)
    expect(wrapper.find('.rail').exists()).toBe(true)
    expect(wrapper.find('.rows').exists()).toBe(false)
    // 窄条上竖着写标题与条数，看得见才敢收
    expect(wrapper.find('.rail').text()).toContain('线束')
    expect(wrapper.find('.rail').text()).toContain('3')
  })

  it('点窄边收回来', async () => {
    const { wrapper, store } = mountPane()
    await wrapper.find('.fold').trigger('click')
    await flushPromises()
    await wrapper.find('.rail').trigger('click')
    await flushPromises()

    expect(store.paneFolded.harness).toBe(false)
    expect(wrapper.find('.rows').exists()).toBe(true)
  })

  it('Ctrl+B 与按钮等价（和数据页条目栏同一条键）', async () => {
    const { wrapper, store } = mountPane()
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'b', ctrlKey: true }))
    await flushPromises()
    expect(store.paneFolded.harness).toBe(true)

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'b', ctrlKey: true }))
    await flushPromises()
    expect(store.paneFolded.harness).toBe(false)
    expect(wrapper.find('.rows').exists()).toBe(true)
  })

  it('各页各记各的：收起线束不影响接插件物料', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    const store = useAppStore()
    const one = mount(ListPane, {
      props: { toolId: 'harness', title: '线束', count: 1 },
      global: { plugins: [pinia, ElementPlus] }
    })
    await one.find('.fold').trigger('click')
    await flushPromises()

    expect(store.paneFolded.harness).toBe(true)
    expect(store.paneFolded.connector_library).toBeUndefined()
  })
})
