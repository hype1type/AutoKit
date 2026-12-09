/**
 * 接插件的横向标签条。
 *
 * 最重要的一条是「新加的那条点得动」：以前选中键是 id，而新加的接插件 id 是空串，
 * `pick('')` 第一句就 return —— 加完点不动、孔位区不出东西，看着像没加成功。
 * 现在按索引选，这条用例把「空 id 也能选中」钉住。
 */
import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'

import ConnectorTabs from '../src/components/harness/ConnectorTabs.vue'
import type { ConnectorRow } from '../src/api/harness'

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

function mountTabs(connectors: ConnectorRow[], active = 0) {
  return mount(ConnectorTabs, {
    props: { connectors, active, housings: [] },
    global: { plugins: [ElementPlus] }
  })
}

describe('接插件标签条', () => {
  it('一个接插件一个标签：编号、角色孔数、型号都在', () => {
    const wrapper = mountTabs([row({}), row({ id: 'c-0002', code: 'HX-0101.C02', cavities: 4 })])

    const tabs = wrapper.findAll('.tab')
    expect(tabs).toHaveLength(2)
    expect(tabs[0].text()).toContain('HX-0101.C01')
    expect(tabs[0].text()).toContain('插座 · 2 孔')
    expect(tabs[0].text()).toContain('DJ7021-6.3-21')
    expect(tabs[1].text()).toContain('4 孔')
  })

  it('选中的那个有 active 标记', () => {
    const wrapper = mountTabs([row({}), row({ id: 'c-0002' })], 1)
    const tabs = wrapper.findAll('.tab')

    expect(tabs[0].classes()).not.toContain('active')
    expect(tabs[1].classes()).toContain('active')
  })

  it('点标签带出的是下标，不是 id', async () => {
    const wrapper = mountTabs([row({}), row({ id: 'c-0002' })])
    await wrapper.findAll('.tab')[1].trigger('click')

    expect(wrapper.emitted('pick')?.[0]).toEqual([1])
  })

  it('刚加的接插件（id 与编号都空）也点得动', async () => {
    const wrapper = mountTabs([row({ id: '', code: '', model: '' })], 0)

    const tab = wrapper.find('.tab')
    expect(tab.text()).toContain('新接插件')
    expect(tab.text()).toContain('未选型号')

    await tab.trigger('click')
    // 索引 0 是合法的选中值；以前这里是 pick('') 直接被父挡掉
    expect(wrapper.emitted('pick')?.[0]).toEqual([0])
  })

  it('铅笔开编辑、✕ 删除，两个都不顺带触发选中', async () => {
    const wrapper = mountTabs([row({}), row({ id: 'c-0002' })], 1)

    await wrapper.find('.act').trigger('click')
    expect(wrapper.emitted('edit')?.[0]).toEqual([0])
    expect(wrapper.emitted('pick')).toBeUndefined()

    await wrapper.find('.act.del').trigger('click')
    expect(wrapper.emitted('remove')?.[0]).toEqual([0])
    expect(wrapper.emitted('pick')).toBeUndefined()
  })
})
