/**
 * 侧栏底部那个「收一档」按钮：真的在、真的能把档位推一格。
 *
 * 这条用例是补上「按钮在哪」这个疑问的 —— 纯函数测试证明不了按钮画出来了，
 * 而人找不到入口时，第一件要排除的就是「它根本没渲染」。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import ElementPlus from 'element-plus'

import Sidebar from '../src/components/Sidebar.vue'
import { useAppStore } from '../src/stores/app'

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => null),
  uiExtraSet: vi.fn(async () => null)
}))

vi.mock('../src/api/pages', () => ({
  listPages: vi.fn(async () => []),
  blockKinds: vi.fn(async () => []),
  createToolPage: vi.fn(async () => ''),
  deletePage: vi.fn(async () => ''),
  renamePage: vi.fn(async () => ''),
  exportPageJsonFile: vi.fn(async () => undefined),
  importPageFile: vi.fn(async () => '')
}))

vi.mock('@tauri-apps/plugin-dialog', () => ({
  save: vi.fn(async () => null),
  open: vi.fn(async () => null)
}))

function mountSidebar() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const wrapper = mount(Sidebar, { global: { plugins: [pinia, ElementPlus] } })
  return { wrapper, store: useAppStore() }
}

/** 底部最后一项就是「收起侧栏」（设置 / 回收站 / 主题 / 置顶 之后）。 */
function lastFooterItem(wrapper: ReturnType<typeof mountSidebar>['wrapper']) {
  const items = wrapper.findAll('.footer .item')
  return items[items.length - 1]
}

describe('侧栏底部的宽度按钮', () => {
  beforeEach(() => {
    document.documentElement.dataset.theme = ''
  })

  it('按钮在底部，文字写着「收起侧栏」', async () => {
    const { wrapper } = mountSidebar()
    await flushPromises()
    expect(lastFooterItem(wrapper).text()).toContain('收起侧栏')
  })

  it('点一下：展开 → 图标 → 隐藏 → 展开', async () => {
    const { wrapper, store } = mountSidebar()
    await flushPromises()
    expect(store.sidebarMode).toBe('full')

    for (const expected of ['mini', 'hidden', 'full']) {
      await lastFooterItem(wrapper).trigger('click')
      await flushPromises()
      expect(store.sidebarMode).toBe(expected)
    }
  })

  it('图标档下按钮还在（还能再收一档到全隐藏）', async () => {
    const { wrapper, store } = mountSidebar()
    await flushPromises()
    await lastFooterItem(wrapper).trigger('click')
    await flushPromises()

    expect(store.sidebarMode).toBe('mini')
    expect(lastFooterItem(wrapper).exists()).toBe(true)
    // mini 档不显示文字，但图标与点击都还在
    expect(lastFooterItem(wrapper).text()).not.toContain('收起侧栏')
  })
})
