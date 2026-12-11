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

  it('按钮在底部，说明文字写着「收起侧栏」', async () => {
    const { wrapper } = mountSidebar()
    await flushPromises()
    // 底部改成纯图标行（B2）以后文字只在 tooltip 里，`aria-label` 是它在 DOM 上的落点
    expect(lastFooterItem(wrapper).attributes('aria-label')).toContain('收起侧栏')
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
    // mini 档下按钮的说明仍在（tooltip / aria-label 不随档位丢）
    expect(lastFooterItem(wrapper).attributes('aria-label')).toContain('侧栏')
  })

  /** 底部收成 B2（48px）之后就别再往里塞文字了 —— 一塞回去就要多占一行高。 */
  it('底部是 5 个纯图标，没有文字把行撑高', async () => {
    const { wrapper } = mountSidebar()
    await flushPromises()
    const items = wrapper.findAll('.footer .item')
    expect(items).toHaveLength(5)
    for (const item of items) {
      expect(item.text()).toBe('')
      expect(item.attributes('aria-label')).toBeTruthy()
    }
  })
})
