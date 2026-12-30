/**
 * 方案 A 的两块平板组件：接插件横向胶囊条 + 线束清单 / 接插件管理浮层。
 *
 * 守的是「平板上目录不常驻占宽」：胶囊条只发 pick / manage；浮层由父的开关控制，
 * 关闭按钮只发 close，不自己记状态；接插件管理里的新增带两个参数转发给父。
 */
import { describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import ElementPlus from 'element-plus'

import HarnessConnectorStrip from '../src/components/harness/HarnessConnectorStrip.vue'
import HarnessTabletSheets from '../src/components/harness/HarnessTabletSheets.vue'
import type { ConnectorRow, HarnessRow } from '../src/api/harness'
import type { PartRow } from '../src/api/connectorLibrary'

vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => null),
  uiExtraSet: vi.fn(async () => null)
}))

vi.mock('../src/api/harnessCode', () => ({
  books: vi.fn(async () => []),
  currentBook: vi.fn(async () => ''),
  book: vi.fn(async () => null)
}))

vi.mock('../src/api/harness', () => ({
  createHarness: vi.fn(async (code: string, name: string) => ({ id: 'h-new', code, name }))
}))

function connector(patch: Partial<ConnectorRow> = {}): ConnectorRow {
  return {
    id: 'c-0001',
    code: 'X01',
    name: '蓄电池插头',
    deviceId: '',
    role: '插座',
    model: 'DJ7021-6.3-21',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: '',
    ...patch
  }
}

function harnessRow(patch: Partial<HarnessRow> = {}): HarnessRow {
  return { id: 'h-1', code: 'HX-0201', name: '左前门车窗线束', connectorCount: 6, remark: '', ...patch }
}

function housing(): PartRow {
  return {
    code: 'DJ7021-6.3-21',
    name: '护套',
    group: 'DG',
    kind: '护套',
    series: '6.3',
    cavities: 2,
    gender: '插座',
    wireLo: null,
    wireHi: null,
    sealing: '',
    fits: [],
    remark: ''
  }
}

describe('平板接插件胶囊条', () => {
  it('每条显示编号、孔数与名称，选中项带 active', () => {
    const wrapper = mount(HarnessConnectorStrip, {
      props: { connectors: [connector(), connector({ code: 'X02', name: '', model: 'DJ7041' })], active: 1 },
      global: { plugins: [ElementPlus] }
    })
    const chips = wrapper.findAll('button.cchip:not(.manage)')
    expect(chips).toHaveLength(2)
    expect(chips[0].text()).toContain('X01')
    expect(chips[0].text()).toContain('2 孔')
    expect(chips[0].text()).toContain('蓄电池插头')
    expect(chips[0].classes()).not.toContain('active')
    expect(chips[1].classes()).toContain('active')
    expect(chips[1].text()).toContain('DJ7041')
  })

  it('点胶囊发 pick（下标），点管理发 manage', async () => {
    const wrapper = mount(HarnessConnectorStrip, {
      props: { connectors: [connector()], active: 0 },
      global: { plugins: [ElementPlus] }
    })
    await wrapper.find('button.cchip:not(.manage)').trigger('click')
    await wrapper.find('button.cchip.manage').trigger('click')
    expect(wrapper.emitted('pick')?.[0]).toEqual([0])
    expect(wrapper.emitted('manage')).toHaveLength(1)
  })
})

describe('平板线束清单 / 接插件管理浮层', () => {
  function mountSheets(navOpen: boolean, connOpen: boolean) {
    const pinia = createPinia()
    setActivePinia(pinia)
    return mount(HarnessTabletSheets, {
      props: {
        rows: [harnessRow()],
        activeId: 'h-1',
        connectors: [connector()],
        active: 0,
        housings: [housing()],
        pinSets: [],
        navOpen,
        connOpen
      },
      global: { plugins: [pinia, ElementPlus] }
    })
  }

  it('两张浮层都关着时不渲染任何面板', () => {
    const wrapper = mountSheets(false, false)
    expect(wrapper.find('.float-sheet').exists()).toBe(false)
  })

  it('清单抽屉：打开时显示线束清单，关闭按钮发 close，刷新发 refresh', async () => {
    const wrapper = mountSheets(true, false)
    expect(wrapper.find('.nav-drawer').exists()).toBe(true)
    expect(wrapper.find('.conn-sheet').exists()).toBe(false)
    await wrapper.find('.nav-drawer .sheet-x').trigger('click')
    await wrapper.find('.nav-drawer .sheet-icon').trigger('click')
    expect(wrapper.emitted('close')).toHaveLength(1)
    expect(wrapper.emitted('refresh')).toHaveLength(1)
  })

  it('接插件管理：打开时显示「加接插件」并转发 pick / add', async () => {
    const wrapper = mountSheets(false, true)
    expect(wrapper.find('.conn-sheet').exists()).toBe(true)
    expect(wrapper.find('.nav-drawer').exists()).toBe(false)
    await wrapper.find('.conn-sheet .entry').trigger('click')
    expect(wrapper.emitted('pick')?.[0]).toEqual([0])

    await wrapper.find('.conn-sheet .add').trigger('click')
    const input = wrapper.find('.conn-sheet input')
    await input.setValue('4')
    await wrapper.findAll('.conn-sheet .add-ops button')[0].trigger('click')
    expect(wrapper.emitted('add')?.[0]).toEqual(['', 4])
  })
})