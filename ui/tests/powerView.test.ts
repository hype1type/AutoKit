/**
 * 电源分配 / 接地页的接线冒烟（方案 A 三栏工作台）。
 *
 * 判断全在 core（`harness/power.rs`）与 `ui/power.ts` + `ui/powerWorkbench.ts`，
 * 这里只钉几件编译期看不出来、改版时最容易断的事：
 * 首屏自己去读并显示负载与提示；选中一行在检查器里看见成员、点成员跳线束；
 * 左边切 tab / 配电盒能筛；保存时带上改过的行；有成员时删除先问一句。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { DeviceRow, PowerDoc } from '../src/api/harness'

const mocks = vi.hoisted(() => ({
  harnessPower: vi.fn(),
  saveHarnessPower: vi.fn(),
  listDevices: vi.fn(async (): Promise<DeviceRow[]> => []),
  confirmAction: vi.fn(),
  askSaveChanges: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn(),
  requestNav: vi.fn(),
  consumeNav: vi.fn(
    (_tool: string): { tool: string; boxId?: string } | null => null
  )
}))

vi.mock('../src/api/harness', () => ({
  harnessPower: mocks.harnessPower,
  saveHarnessPower: mocks.saveHarnessPower,
  listDevices: mocks.listDevices
}))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  askSaveChanges: mocks.askSaveChanges,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({
    requestNav: mocks.requestNav,
    consumeNav: mocks.consumeNav,
    setStatus: vi.fn()
  })
}))

import PowerView from '../src/views/PowerView.vue'
import { askLeave } from '../src/ui/leaveGuard'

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
          boxId: 'box-0001',
          slot: '1',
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
    boxes: [
      { id: 'box-0001', code: 'IP-1', name: '仪表板保险丝盒', supply: 'BAT', remark: '' }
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
  mocks.listDevices.mockResolvedValue([])
  mocks.confirmAction.mockResolvedValue(true)
  mocks.askSaveChanges.mockResolvedValue('cancel')
})

describe('电源分配页（方案 A）', () => {
  it('首屏自己去读，并显示负载与提示', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(mocks.harnessPower).toHaveBeenCalled()
    // 负载 / 额定都写着（12 A 超了 10 A）
    expect(wrapper.text()).toContain('12 A / 10 A')
    // 提示不挡保存，但要看得见（本地重算的简洁提示）
    expect(wrapper.text()).toContain('超过额定 10 A')
    expect(wrapper.find('.pw-issues').exists()).toBe(true)
    wrapper.unmount()
  })

  it('跨页导航带盒体 id 时，首屏过滤到对应配电盒', async () => {
    mocks.consumeNav.mockReturnValueOnce({ tool: 'power', boxId: 'box-0001' })
    const wrapper = mountView()
    await flushPromises()
    expect(mocks.consumeNav).toHaveBeenCalledWith('power')
    const active = wrapper.find('.box-btn.on')
    expect(active.exists()).toBe(true)
    expect(active.text()).toContain('IP-1')
    expect(wrapper.find('.pw-list').text()).toContain('F01')
    wrapper.unmount()
  })

  it('选中行能看见成员，点成员跳到那条线束', async () => {
    const wrapper = mountView()
    await flushPromises()
    // 默认选中第一条保险丝，右栏检查器里应显示挂着的两个孔
    await wrapper.find('.pw-list .pw-row').trigger('click')
    await flushPromises()
    expect(wrapper.find('.pw-inspector').text()).toContain('HX-0101.C01 的 1 号孔 KL30')

    await wrapper.find('.member-row').trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0001',
      connector: 'c-0001'
    })
    wrapper.unmount()
  })

  it('左栏能切到接地点并显示容量 / 未接孔，也能按配电盒筛', async () => {
    const wrapper = mountView()
    await flushPromises()

    const boxBtn = wrapper.findAll('.box-btn').find((item) => item.text().includes('IP-1'))
    expect(boxBtn, '左栏应列出配电盒').toBeTruthy()
    await boxBtn!.trigger('click')
    expect(wrapper.find('.pw-list').text()).toContain('F01')

    const groundBtn = wrapper.findAll('.nav-item').find((item) => item.text().includes('接地点'))
    await groundBtn!.trigger('click')
    await flushPromises()
    expect(wrapper.find('.pw-list').text()).toContain('G1')
    expect(wrapper.find('.pw-inspector').text()).toContain('0 / 6')
    wrapper.unmount()
  })

  it('配电盒槽位 tab 展示槽位网格，点保险丝切回保险丝并定位到所属盒', async () => {
    mocks.harnessPower.mockResolvedValue(
      doc({
        boxes: [
          {
            id: 'box-0001',
            code: 'IP-1',
            name: '仪表板保险丝盒',
            supply: 'BAT',
            feeds: [{ code: 'BAT', upstream: 'BAT' }],
            slotCount: 3,
            remark: ''
          }
        ]
      })
    )
    const wrapper = mountView()
    await flushPromises()

    const slotBtn = wrapper.findAll('.nav-item').find((item) => item.text().includes('配电盒槽位'))
    expect(slotBtn, '左栏应有配电盒槽位入口').toBeTruthy()
    await slotBtn!.trigger('click')
    await flushPromises()
    expect(wrapper.find('.slot-board').exists()).toBe(true)
    expect(wrapper.findAll('.sb-cell').length).toBe(3)
    expect(wrapper.find('.sb-cell.used').text()).toContain('F01')

    await wrapper.find('.sb-fuse').trigger('click')
    await flushPromises()
    expect(wrapper.find('.pw-list').exists()).toBe(true)
    expect(wrapper.find('.box-btn.on').text()).toContain('IP-1')
    expect(wrapper.find('.pw-inspector').text()).toContain('F01')
    wrapper.unmount()
  })

  it('槽位网格空槽可直接新建保险丝，拖动保险丝可调整槽位，保存带的是新槽位', async () => {
    mocks.saveHarnessPower.mockClear()
    mocks.harnessPower.mockResolvedValue(
      doc({
        boxes: [
          {
            id: 'box-0001',
            code: 'IP-1',
            name: '仪表板保险丝盒',
            supply: 'BAT',
            feeds: [{ code: 'BAT', upstream: 'BAT' }],
            slotCount: 3,
            remark: ''
          }
        ]
      })
    )
    const wrapper = mountView()
    await flushPromises()

    const openSlots = async () => {
      const slotBtn = wrapper.findAll('.nav-item').find((item) => item.text().includes('配电盒槽位'))
      await slotBtn!.trigger('click')
      await flushPromises()
    }
    await openSlots()
    const emptyCells = () => wrapper.findAll('.sb-cell.empty')
    expect(emptyCells().length).toBe(2)

    // 点空槽「新建」：在槽位 2 落一条新保险丝，并跳到保险丝详情
    await emptyCells()[0].find('.sb-empty').trigger('click')
    await flushPromises()
    expect(wrapper.find('.pw-inspector').text()).toContain('F02')
    expect(wrapper.text()).toContain('有未保存的改动')
    const created = wrapper.find('.pw-inspector')
    expect(created.text()).toContain('槽位')
    expect((created.find('input[placeholder="12"]').element as HTMLInputElement).value).toBe('2')

    // 回槽位视图：把槽位 2 的 F02 拖到槽位 3
    await openSlots()
    const slotCell = (slot: number) => wrapper.find(`.sb-cell[data-slot="${slot}"]`)
    expect(slotCell(2).text()).toContain('F02')
    const dragging = slotCell(2).find('.sb-fuse')
    await dragging.trigger('dragstart')
    await slotCell(3).trigger('dragenter')
    expect(slotCell(3).classes()).toContain('drop-over')
    await slotCell(3).trigger('drop')
    await flushPromises()
    expect(slotCell(2).classes()).toContain('empty')
    expect(slotCell(3).text()).toContain('F02')

    // 拖动到当前同一个槽位不产生改动；保存时带的是槽位 3
    const save = wrapper.findAll('button').find((item) => item.text() === '保存')
    await save!.trigger('click')
    await flushPromises()
    expect(mocks.saveHarnessPower).toHaveBeenCalled()
    const savedFuses = mocks.saveHarnessPower.mock.calls.at(-1)![0] as Array<{ code: string; slot?: string; boxId?: string; feed?: string }>
    expect(savedFuses.find((item) => item.code === 'F02')).toMatchObject({
      boxId: 'box-0001',
      slot: '3',
      feed: 'BAT'
    })
    wrapper.unmount()
  })

  it('改额定值后本地负载提示即时更新，不必先保存', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.text()).toContain('超过额定 10 A')

    const ratingInput = wrapper.find('.pw-form input[placeholder="空 = 没填"]')
    // 只输入、不触发 change：输入框不能被算出来的旧值顶回去
    await ratingInput.setValue('15')
    await flushPromises()
    expect(wrapper.text()).not.toContain('超过额定 10 A')
    expect(wrapper.text()).toContain('12 A / 15 A')
    expect(wrapper.text()).toContain('有未保存的改动')
    wrapper.unmount()
  })

  it('放弃修改恢复上次保存的内容；放弃前先确认，取消则保留草稿', async () => {
    const wrapper = mountView()
    await flushPromises()
    const ratingInput = () => wrapper.find('.pw-form input[placeholder="空 = 没填"]')
    const discard = () => wrapper.findAll('button').find((item) => item.text() === '放弃修改')!

    expect((discard().element as HTMLButtonElement).disabled).toBe(true)
    await ratingInput().setValue('15')
    await flushPromises()
    expect(wrapper.text()).toContain('有未保存的改动')
    expect((discard().element as HTMLButtonElement).disabled).toBe(false)

    mocks.confirmAction.mockResolvedValueOnce(false)
    await discard().trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('有未保存的改动')
    expect((ratingInput().element as HTMLInputElement).value).toBe('15')

    mocks.confirmAction.mockResolvedValueOnce(true)
    await discard().trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('有未保存的改动')
    expect((ratingInput().element as HTMLInputElement).value).toBe('10')
    wrapper.unmount()
  })

  it('有未保存改动时离开 / 刷新都先问：取消不走、不保存放行、保存后放行', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('.pw-form input[placeholder="空 = 没填"]').setValue('15')
    await flushPromises()

    mocks.askSaveChanges.mockResolvedValueOnce('cancel')
    expect(await askLeave()).toBe(false)

    mocks.askSaveChanges.mockResolvedValueOnce('discard')
    expect(await askLeave()).toBe(true)

    mocks.askSaveChanges.mockResolvedValueOnce('cancel')
    const before = mocks.harnessPower.mock.calls.length
    const refresh = wrapper.findAll('button').find((item) => item.text().includes('刷新'))!
    await refresh.trigger('click')
    await flushPromises()
    expect(mocks.harnessPower.mock.calls.length).toBe(before)

    mocks.saveHarnessPower.mockClear()
    mocks.askSaveChanges.mockResolvedValueOnce('save')
    expect(await askLeave()).toBe(true)
    expect(mocks.saveHarnessPower).toHaveBeenCalledTimes(1)
    expect(wrapper.text()).not.toContain('有未保存的改动')
    wrapper.unmount()
  })

  it('加一条之后保存，带的是新编号', async () => {
    const wrapper = mountView()
    await flushPromises()
    const add = wrapper.findAll('button').find((item) => item.text().includes('新增保险丝'))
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

  it('首屏加载器件清单并传给检查器，用于选择上游端口', async () => {
    mocks.listDevices.mockResolvedValue([
      {
        id: 'd-src',
        tag: 'BAT1',
        name: '蓄电池',
        category: '电源',
        systemTag: '',
        location: '',
        coord: '',
        remark: '',
        functional: {
          kind: 'source',
          ports: [{ id: 'B+', name: '正极', role: 'supply' }],
          links: [],
          positions: []
        }
      }
    ])
    const wrapper = mountView()
    await flushPromises()
    expect(mocks.listDevices).toHaveBeenCalled()
    const inspector = wrapper.findComponent({ name: 'PowerInspector' })
    expect(inspector.exists()).toBe(true)
    expect((inspector.props('devices') as unknown[]).length).toBe(1)
    expect(wrapper.text()).toContain('上游端口')
    wrapper.unmount()
  })

  it('删有成员的保险丝先问一句', async () => {
    const wrapper = mountView()
    await flushPromises()
    const del = wrapper.find('button[title="删除保险丝"]')
    await del.trigger('click')
    await flushPromises()
    // 问的时候要说清「删不掉」和为什么
    const message = mocks.confirmAction.mock.calls[0][0] as string
    expect(message).toContain('还挂着 2 个孔')
    wrapper.unmount()
  })

  it('显式逻辑导线入口跳到导线模块的逻辑页签', async () => {
    const wrapper = mountView()
    await flushPromises()
    const btn = wrapper.findAll('button').find((node) => node.text() === '显式逻辑导线')
    expect(btn).toBeTruthy()
    await btn!.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({ tool: 'wires', tab: 'logical' })
    wrapper.unmount()
  })
})