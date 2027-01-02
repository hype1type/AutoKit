/**
 * 右侧数据工具台（方案 B）的接线：
 * - 固定入口（数据模板）与自建工具页都在工具台里，主侧栏只剩两个内置组；
 * - 搜索会过滤工具页，模板命中时保留；
 * - 折叠成 46px 竖条后还能再展开；
 * - 旧布局里挂在「电气」等旧内置组下的页不会因为搬家而消失。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import ElementPlus from 'element-plus'

import DataToolsBench from '../src/components/DataToolsBench.vue'
import Sidebar from '../src/components/Sidebar.vue'
import { useAppStore } from '../src/stores/app'
import { setPageTools } from '../src/views/registry'

const mocks = vi.hoisted(() => ({
  uiExtraGet: vi.fn(async (_key: string): Promise<unknown> => null),
  uiExtraSet: vi.fn(async () => null)
}))

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: mocks.uiExtraGet,
  uiExtraSet: mocks.uiExtraSet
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

function mountBench() {
  const pinia = createPinia()
  setActivePinia(pinia)
  const wrapper = mount(DataToolsBench, {
    global: { plugins: [pinia, ElementPlus], stubs: { teleport: true } }
  })
  return { wrapper, store: useAppStore() }
}

describe('右侧数据工具台（方案 B）', () => {
  beforeEach(() => {
    mocks.uiExtraGet.mockReset()
    mocks.uiExtraGet.mockResolvedValue(null)
    mocks.uiExtraSet.mockClear()
    setPageTools([
      { name: 'line-check', title: '线检记录', icon: '检' },
      { name: 'supplier', title: '供应商价格', icon: '供' }
    ])
  })

  it('固定入口与自建工具页都在工具台里', async () => {
    const { wrapper } = mountBench()
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('数据工具台')
    expect(text).toContain('固定入口')
    expect(text).toContain('数据模板')
    expect(text).toContain('未分组')
    expect(text).toContain('线检记录')
    expect(text).toContain('供应商价格')
    expect(text).toContain('3 个工具')
  })

  it('主侧栏不再出现数据模板 / 新建工具页 / 自建工具页', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    // 默认是图标窄轨；展开抽屉后才显示组标题，这里先展开再核对分组
    const store = useAppStore()
    store.sidebarMode = 'full'
    const wrapper = mount(Sidebar, { global: { plugins: [pinia, ElementPlus] } })
    await flushPromises()
    const text = wrapper.text()
    expect(text).not.toContain('数据模板')
    expect(text).not.toContain('新建工具页')
    expect(text).not.toContain('线检记录')
    expect(text).not.toContain('数据工具')
    const heads = wrapper.findAll('.sb-group-head .group-title').map((node) => node.text())
    expect(heads).toEqual(['汽车标准件', '电气'])
  })

  it('搜索过滤工具页；只命中模板时模板仍在', async () => {
    const { wrapper } = mountBench()
    await flushPromises()
    const input = wrapper.find('input[type="search"]')
    await input.setValue('线检')
    expect(wrapper.text()).toContain('线检记录')
    expect(wrapper.text()).not.toContain('供应商价格')
    expect(wrapper.text()).not.toContain('固定入口')

    await input.setValue('数据模板')
    expect(wrapper.text()).toContain('数据模板')
    expect(wrapper.text()).not.toContain('线检记录')
    expect(wrapper.text()).not.toContain('供应商价格')

    await input.setValue('完全搜不到')
    expect(wrapper.text()).toContain('没有匹配的工具页')
  })

  it('折叠后留竖条，点竖条能再展开', async () => {
    const { wrapper, store } = mountBench()
    await flushPromises()
    expect(store.dataBenchOpen).toBe(true)
    await wrapper.find('.bench-icon-btn[title="折叠工具台"]').trigger('click')
    await flushPromises()
    expect(store.dataBenchOpen).toBe(false)
    expect(wrapper.find('.dock-rail').exists()).toBe(true)
    expect(wrapper.find('.dock-rail').attributes('aria-label')).toBe('展开数据工具台')

    await wrapper.find('.dock-rail').trigger('click')
    await flushPromises()
    expect(store.dataBenchOpen).toBe(true)
    expect(wrapper.find('.bench').exists()).toBe(true)
  })

  it('旧布局里挂在「电气」组下的工具页并入未分组，不会消失', async () => {
    mocks.uiExtraGet.mockResolvedValue({
      groups: [
        { id: 'builtin:parts', title: '汽车标准件', collapsed: false, pages: [] },
        { id: 'builtin:elec', title: '电气', collapsed: false, pages: ['page:line-check'] },
        { id: 'builtin:ungrouped', title: '未分组', collapsed: false, pages: ['page:supplier'] }
      ]
    })
    const { wrapper } = mountBench()
    await flushPromises()
    expect(wrapper.text()).toContain('线检记录')
    expect(wrapper.text()).toContain('供应商价格')
  })
})