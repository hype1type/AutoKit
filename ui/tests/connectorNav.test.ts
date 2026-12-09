/**
 * 接插件目录（竖排、可收起）。
 *
 * 两条是这里独有的：**新加的那条点得动**（选中键是下标，不是 id —— 新接插件 id 是
 * 空串，按 id 选加完就点不动），和**这个目录不占 Ctrl+B**（同页的线束清单已经占了，
 * 两块都吃一条键，按一下收两块）。
 */
import { describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import ElementPlus from 'element-plus'

import ConnectorNav from '../src/components/harness/ConnectorNav.vue'
import { useAppStore } from '../src/stores/app'
import type { ConnectorRow } from '../src/api/harness'

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => null),
  uiExtraSet: vi.fn(async () => null)
}))

function row(patch: Partial<ConnectorRow>): ConnectorRow {
  return {
    id: 'c-0001',
    code: 'HX-0101.C01',
    deviceId: '',
    role: '插座',
    model: 'DJ7021-6.3-21',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: ['HX-0101-00/2'],
    remark: '',
    ...patch
  }
}

function mountNav(connectors: ConnectorRow[], active = 0) {
  const pinia = createPinia()
  setActivePinia(pinia)
  const wrapper = mount(ConnectorNav, {
    props: { connectors, active, housings: [] },
    global: { plugins: [pinia, ElementPlus] }
  })
  return { wrapper, store: useAppStore() }
}

describe('接插件目录', () => {
  it('一个接插件一行：序号、编号、角色孔数、型号都在', () => {
    const { wrapper } = mountNav([row({}), row({ id: 'c-0002', code: 'HX-0101.C02', cavities: 4 })])

    const rows = wrapper.findAll('.entry')
    expect(rows).toHaveLength(2)
    expect(rows[0].find('.idx').text()).toBe('1')
    expect(rows[0].text()).toContain('HX-0101.C01')
    expect(rows[0].text()).toContain('插座 · 2 孔')
    expect(rows[0].text()).toContain('DJ7021-6.3-21')
    expect(rows[1].text()).toContain('4 孔')
  })

  it('选中的那个有 active 标记', () => {
    const { wrapper } = mountNav([row({}), row({ id: 'c-0002' })], 1)
    const rows = wrapper.findAll('.entry')

    expect(rows[0].classes()).not.toContain('active')
    expect(rows[1].classes()).toContain('active')
  })

  it('点一行带出的是下标，不是 id', async () => {
    const { wrapper } = mountNav([row({}), row({ id: 'c-0002' })])
    await wrapper.findAll('.entry')[1].trigger('click')

    expect(wrapper.emitted('pick')?.[0]).toEqual([1])
  })

  it('刚加的接插件（id 与编号都空）也点得动', async () => {
    const { wrapper } = mountNav([row({ id: '', code: '', model: '' })], 0)

    const entry = wrapper.find('.entry')
    expect(entry.text()).toContain('新接插件')
    expect(entry.text()).toContain('未选型号')

    await entry.trigger('click')
    // 索引 0 是合法的选中值；以前这里是 pick('') 直接被父挡掉
    expect(wrapper.emitted('pick')?.[0]).toEqual([0])
  })

  it('铅笔开编辑、✕ 删除，两个都不顺带触发选中', async () => {
    const { wrapper } = mountNav([row({}), row({ id: 'c-0002' })], 1)

    await wrapper.find('.act').trigger('click')
    expect(wrapper.emitted('edit')?.[0]).toEqual([0])
    expect(wrapper.emitted('pick')).toBeUndefined()

    await wrapper.find('.act.del').trigger('click')
    expect(wrapper.emitted('remove')?.[0]).toEqual([0])
    expect(wrapper.emitted('pick')).toBeUndefined()
  })

  it('能收起：收成窄边，列表不再渲染，点窄边回来', async () => {
    const { wrapper, store } = mountNav([row({})])

    await wrapper.find('.fold').trigger('click')
    await flushPromises()
    expect(store.paneFolded['harness.connector']).toBe(true)
    expect(wrapper.find('.rail').exists()).toBe(true)
    expect(wrapper.find('.entry').exists()).toBe(false)

    await wrapper.find('.rail').trigger('click')
    await flushPromises()
    expect(store.paneFolded['harness.connector']).toBe(false)
    expect(wrapper.find('.entry').exists()).toBe(true)
  })

  it('不跟线束清单抢 Ctrl+B：按下去只收线束清单', async () => {
    const { wrapper, store } = mountNav([row({})])

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'b', ctrlKey: true }))
    await flushPromises()

    expect(store.paneFolded['harness.connector']).toBeUndefined()
    expect(wrapper.find('.entry').exists()).toBe(true)
  })
})
