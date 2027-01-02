/**
 * 侧栏底部的抽屉切换按钮：真的在、真的能在两态之间切换。
 *
 * 双端统一为「图标窄轨 + 覆盖式抽屉」：默认窄轨，点一下展开抽屉、再点收起；
 * 抽屉展开后选完工具要自动收起，不能继续盖着主内容。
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

/** 底部最后一项就是「展开 / 收起侧栏抽屉」（设置 / 回收站 / 主题 / 置顶 之后）。 */
function lastFooterItem(wrapper: ReturnType<typeof mountSidebar>['wrapper']) {
  const items = wrapper.findAll('.footer .item')
  return items[items.length - 1]
}

describe('侧栏底部的抽屉切换按钮', () => {
  beforeEach(() => {
    document.documentElement.dataset.theme = ''
  })

  it('默认是图标窄轨，按钮在底部且带「展开侧栏抽屉」说明', async () => {
    const { wrapper, store } = mountSidebar()
    await flushPromises()
    expect(store.sidebarMode).toBe('mini')
    expect(lastFooterItem(wrapper).attributes('aria-label')).toContain('展开侧栏抽屉')
  })

  it('点一下：图标窄轨 → 覆盖式抽屉 → 图标窄轨', async () => {
    const { wrapper, store } = mountSidebar()
    await flushPromises()

    await lastFooterItem(wrapper).trigger('click')
    await flushPromises()
    expect(store.sidebarMode).toBe('full')
    expect(wrapper.find('.sidebar').classes()).toContain('drawer')
    expect(lastFooterItem(wrapper).attributes('aria-label')).toContain('关闭侧栏抽屉')

    await lastFooterItem(wrapper).trigger('click')
    await flushPromises()
    expect(store.sidebarMode).toBe('mini')
    expect(wrapper.find('.sidebar').classes()).not.toContain('drawer')
  })

  it('抽屉展开时选完工具自动收起（与 Android 端一致）', async () => {
    const { wrapper, store } = mountSidebar()
    await flushPromises()
    store.sidebarMode = 'full'
    await flushPromises()

    await wrapper.findAll('.footer .item')[0].trigger('click')
    await flushPromises()
    expect(store.activeTool).toBe('settings')
    expect(store.sidebarMode).toBe('mini')
  })

  /** 底部收成图标行之后就别再往里塞文字了 —— 一塞回去就要多占一行高。 */
  it('Windows 底部是 5 个纯图标，没有文字把行撑高', async () => {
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
