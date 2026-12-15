/**
 * 电源分配 / 接地页的接线冒烟。
 *
 * 判断全在 core（`harness/power.rs`）与 `ui/power.ts`，这里只钉三件编译期看不出来
 * 的事：首屏自己去读、点了「孔」能看见成员、保存时**带上改过的行**。
 *
 * 删除那条单独钉：有成员时**先问一句**再删 —— 后端也会挡，但让人白点一次
 * 才知道「删不掉」是很差的体验。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { PowerDoc } from '../src/api/harness'

const mocks = vi.hoisted(() => ({
  harnessPower: vi.fn(),
  saveHarnessPower: vi.fn(),
  confirmAction: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn(),
  requestNav: vi.fn()
}))

vi.mock('../src/api/harness', () => ({
  harnessPower: mocks.harnessPower,
  saveHarnessPower: mocks.saveHarnessPower
}))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({
    requestNav: mocks.requestNav,
    setStatus: vi.fn()
  })
}))

import PowerView from '../src/views/PowerView.vue'

function doc(over: Partial<PowerDoc> = {}): PowerDoc {
  return {
    fuses: [
      {
        fuse: {
          id: 'f-0001',
          code: 'F01',
          ratingMa: 10000,
          kind: '片式',
          upstream: 'BAT',
          place: 'IP-1',
          remark: ''
        },
        members: [
          {
            harnessId: 'h-0001',
            harnessCode: 'HX-0101',
            connectorId: 'c-0001',
            connectorCode: 'HX-0101.C01',
            pin: '1',
            signal: 'KL30',
            desc: '升降开关电源',
            kind: '电源',
            currentMa: 6000,
            title: 'HX-0101.C01 的 1 号孔 KL30'
          },
          {
            harnessId: 'h-0002',
            harnessCode: 'HX-0102',
            connectorId: 'c-0001',
            connectorCode: 'HX-0102.C01',
            pin: '3',
            signal: 'KL30',
            desc: '',
            kind: '电源',
            currentMa: 6000,
            title: 'HX-0102.C01 的 3 号孔 KL30'
          }
        ],
        loadMa: 12000,
        chain: ['F01', '常电 BAT'],
        sourceText: '常电 BAT',
        overload: true
      }
    ],
    grounds: [
      {
        ground: {
          id: 'gp-0001',
          code: 'G1',
          place: '左前轮罩螺柱',
          kind: '车身搭铁',
          mount: '螺栓搭铁',
          remark: ''
        },
        members: []
      }
    ],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: ['F01 上挂了 2 个孔、额定电流合计 12 A，已经超过保险丝的 10 A'],
    unreadable: [],
    ...over
  }
}

function mountView() {
  return mount(PowerView, { global: { plugins: [ElementPlus] } })
}

beforeEach(() => {
  mocks.harnessPower.mockResolvedValue(doc())
  // 返回真接口的形状（`FuseUseRow[]`），不是传进去的那个数组
  mocks.saveHarnessPower.mockResolvedValue(doc())
  mocks.confirmAction.mockResolvedValue(true)
})

describe('电源分配页', () => {
  it('首屏自己去读，并显示负载与提示', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(mocks.harnessPower).toHaveBeenCalled()
    // 负载 / 额定两列都写着（12 A 超了 10 A）
    expect(wrapper.text()).toContain('12 A / 10 A')
    // 提示不挡保存，但要看得见
    expect(wrapper.text()).toContain('超过保险丝的 10 A')
    wrapper.unmount()
  })

  it('点「孔」能看见成员，点成员跳到那条线束', async () => {
    const wrapper = mountView()
    await flushPromises()
    // 孔数列显示 2
    const pill = wrapper.findAll('button').find((item) => item.text() === '2')
    expect(pill, '孔那一列应显示成员数').toBeTruthy()
    await pill!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('HX-0101.C01 的 1 号孔 KL30')

    await wrapper.find('.member-table .el-table__body tr').trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0001',
      connector: 'c-0001'
    })
    wrapper.unmount()
  })

  it('加一条之后保存，带的是新编号', async () => {
    const wrapper = mountView()
    await flushPromises()
    const add = wrapper.findAll('button').find((item) => item.text().includes('加一条'))
    await add!.trigger('click')
    await flushPromises()

    const save = wrapper.findAll('button').find((item) => item.text() === '保存')
    await save!.trigger('click')
    await flushPromises()

    expect(mocks.saveHarnessPower).toHaveBeenCalled()
    const [fuses] = mocks.saveHarnessPower.mock.calls[0]
    expect(fuses).toHaveLength(2)
    // 新行的编号按最大值 +1，id 空着等后端分配
    expect(fuses[1].code).toBe('F02')
    expect(fuses[1].id).toBe('')
    expect(mocks.toastOk).toHaveBeenCalled()
    wrapper.unmount()
  })

  it('删有成员的保险丝先问一句', async () => {
    const wrapper = mountView()
    await flushPromises()
    const del = wrapper.findAll('button').find((item) => item.text() === '删')
    await del!.trigger('click')
    await flushPromises()
    // 问的时候要说清「删不掉」和为什么
    const message = mocks.confirmAction.mock.calls[0][0] as string
    expect(message).toContain('还挂着 2 个孔')
    wrapper.unmount()
  })
})
