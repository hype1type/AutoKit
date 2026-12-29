/**
 * 器件页冒烟：首屏加载、关联接插件跳转、保存、删除前确认。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { DeviceDoc, DeviceRow, MateRow } from '../src/api/harness'

const mocks = vi.hoisted(() => ({
  harnessDeviceDoc: vi.fn(),
  saveDevice: vi.fn(),
  removeDevice: vi.fn(),
  harnessImpact: vi.fn(),
  confirmAction: vi.fn(),
  toastOk: vi.fn(),
  toastError: vi.fn(),
  requestNav: vi.fn(),
  consumeNav: vi.fn(),
  setTool: vi.fn(),
  setLeaveGuard: vi.fn(),
  clearLeaveGuard: vi.fn(),
  listCustomSymbols: vi.fn()
}))

vi.mock('../src/api/harness', () => ({
  harnessDeviceDoc: mocks.harnessDeviceDoc,
  saveDevice: mocks.saveDevice,
  removeDevice: mocks.removeDevice,
  harnessImpact: mocks.harnessImpact
}))
vi.mock('../src/api/symbols', () => ({
  listCustomSymbols: mocks.listCustomSymbols
}))
vi.mock('../src/ui/feedback', () => ({
  confirmAction: mocks.confirmAction,
  toastOk: mocks.toastOk,
  toastError: mocks.toastError
}))
vi.mock('../src/ui/leaveGuard', () => ({
  setLeaveGuard: mocks.setLeaveGuard,
  clearLeaveGuard: mocks.clearLeaveGuard
}))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({
    requestNav: mocks.requestNav,
    consumeNav: mocks.consumeNav,
    setTool: mocks.setTool,
    pendingNav: null,
    paneFolded: {},
    setPaneFolded: vi.fn(),
    setStatus: vi.fn()
  })
}))

import DeviceView from '../src/views/DeviceView.vue'

function connector(patch: Partial<MateRow> = {}): MateRow {
  return {
    id: 'c-0001',
    key: 'h-0001/c-0001',
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    code: 'HX-0101.C01',
    name: '左前门插头',
    role: '插座',
    model: 'DJ7021-6.3-21',
    cavities: 2,
    deviceId: 'd-0001',
    mate: '',
    pinMap: '',
    state: '未配对',
    mateCode: '',
    mateHarness: '',
    ...patch
  }
}

function doc(over: Partial<DeviceDoc> = {}): DeviceDoc {
  return {
    devices: [
      {
        id: 'd-0001',
        tag: 'A1',
        name: '左前门开关',
        category: '开关',
        systemTag: '电源',
        location: '左前门内饰板',
        coord: '10,20,30',
        remark: '',
        functional: {
          kind: 'switch',
          ports: [
            { id: 'p1', name: '进线', role: 'in' },
            { id: 'p2', name: '出线', role: 'out' }
          ],
          links: [],
          positions: []
        },
        bindings: [
          {
            port: 'p1',
            harnessId: 'h-0001',
            harnessCode: 'HX-0101',
            connectorId: 'c-0001',
            connectorCode: 'HX-0101.C01',
            connectorName: '左前门插头',
            pin: '2',
            signal: 'IG1',
            wireNo: 'W1',
            wireColor: '黑',
            wireColor2: '白',
            wireGauge: 150,
            peer: '并接点 J1'
          }
        ],
        connectors: [connector()]
      },
      {
        id: 'd-0002',
        tag: 'M12',
        name: '升降电机',
        category: '电机',
        systemTag: '底盘',
        location: '右前门',
        coord: '',
        remark: '',
        connectors: []
      }
    ],
    orphans: [
      connector({ id: 'c-0002', key: 'h-0001/c-0002', code: 'HX-0101.C02', deviceId: '' }),
      connector({
        id: 'c-0003',
        key: 'h-0002/c-0001',
        harnessId: 'h-0002',
        harnessCode: 'HX-0102',
        code: 'HX-0102.C01',
        deviceId: 'd-9999',
        name: ''
      })
    ],
    problems: ['有 1 个接插件挂着已删器件'],
    ...over
  }
}

function mountView() {
  return mount(DeviceView, { global: { plugins: [ElementPlus] } })
}

beforeEach(() => {
  vi.clearAllMocks()
  mocks.harnessDeviceDoc.mockResolvedValue(doc())
  mocks.saveDevice.mockImplementation(async (row: DeviceRow) => row)
  mocks.removeDevice.mockResolvedValue(true)
  mocks.harnessImpact.mockResolvedValue({
    target: 'A1 左前门开关',
    items: [],
    broken: 0,
    lost: 0
  })
  mocks.confirmAction.mockResolvedValue(true)
  mocks.consumeNav.mockReturnValue(null)
  mocks.listCustomSymbols.mockResolvedValue([])
  mocks.setTool.mockResolvedValue(true)
})

describe('器件页', () => {
  it('首屏读器件与跨线束关联，并显示没挂器件 / 失效引用', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(mocks.harnessDeviceDoc).toHaveBeenCalled()
    expect(wrapper.text()).toContain('2 个器件 · 1 个关联接插件')
    expect(wrapper.text()).toContain('左前门开关')
    expect(wrapper.text()).toContain('HX-0101.C01')
    expect(wrapper.text()).toContain('没挂器件')
    expect(wrapper.text()).toContain('失效引用')
    expect(wrapper.text()).toContain('有 1 个接插件挂着已删器件')
    expect(mocks.setLeaveGuard).toHaveBeenCalled()
    wrapper.unmount()
    expect(mocks.clearLeaveGuard).toHaveBeenCalled()
  })

  it('收起器件目录时在页面根节点切换 rail-folded，让网格同步收成窄轨', async () => {
    const wrapper = mountView()
    await flushPromises()
    const root = wrapper.find('.sa')
    const foldBtn = wrapper.find('.sa-rail-fold')
    expect(foldBtn.exists()).toBe(true)
    expect(root.classes()).not.toContain('rail-folded')

    await foldBtn.trigger('click')
    expect(root.classes()).toContain('rail-folded')
    expect(wrapper.find('.sa-rail-restore').exists()).toBe(true)

    await wrapper.find('.sa-rail-restore').trigger('click')
    expect(root.classes()).not.toContain('rail-folded')
    wrapper.unmount()
  })

  it('点关联接插件跳到对应线束并选中接插件', async () => {
    const wrapper = mountView()
    await flushPromises()
    const row = wrapper.findAll('button.conn')[0]
    expect(row).toBeTruthy()
    await row.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0001',
      connector: 'c-0001'
    })
    wrapper.unmount()
  })

  it('显式逻辑导线入口跳到导线模块并带当前器件过滤', async () => {
    const wrapper = mountView()
    await flushPromises()
    const btn = wrapper.find('button[data-act="logical-wires"]')
    expect(btn.exists()).toBe(true)
    await btn.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'wires',
      tab: 'logical',
      deviceId: 'd-0001'
    })
    wrapper.unmount()
  })

  it('改名称后保存，带上器件 id', async () => {
    const wrapper = mountView()
    await flushPromises()
    const nameInput = wrapper.find('input[placeholder="左前门升降器开关"]')
    await nameInput.setValue('左前门开关（新）')
    const saveBtn = wrapper.findAll('button').find((item) => item.text() === '保存')
    expect(saveBtn).toBeTruthy()
    await saveBtn!.trigger('click')
    await flushPromises()
    expect(mocks.saveDevice).toHaveBeenCalledWith(
      expect.objectContaining({ id: 'd-0001', tag: 'A1', name: '左前门开关（新）' })
    )
    wrapper.unmount()
  })

  it('删除前确认，取消不调用删除', async () => {
    mocks.confirmAction.mockResolvedValueOnce(false)
    const wrapper = mountView()
    await flushPromises()
    const delBtn = wrapper.findAll('button').find((item) => item.text() === '删除')
    expect(delBtn).toBeTruthy()
    await delBtn!.trigger('click')
    await flushPromises()
    expect(mocks.confirmAction).toHaveBeenCalled()
    expect(mocks.removeDevice).not.toHaveBeenCalled()

    await delBtn!.trigger('click')
    await flushPromises()
    expect(mocks.removeDevice).toHaveBeenCalledWith('d-0001')
    wrapper.unmount()
  })

  it('切到「引脚与连接」显示映射图和绑定明细，未绑定端口可跳到孔位表', async () => {
    const wrapper = mountView()
    await flushPromises()
    const pinsTab = wrapper
      .findAll('button[role="tab"]')
      .find((item) => item.text().includes('引脚与连接'))
    expect(pinsTab).toBeTruthy()
    expect(pinsTab!.text()).toContain('1/2')
    await pinsTab!.trigger('click')
    await flushPromises()

    expect(wrapper.find('svg.pin-map').exists()).toBe(true)
    expect(wrapper.text()).toContain('符号映射图')
    expect(wrapper.text()).toContain('HX-0101.C01 · 孔 2')
    expect(wrapper.text()).toContain('BK/W 黑/白')
    expect(wrapper.text()).toContain('1.5 mm²')
    expect(wrapper.text()).toContain('并接点 J1')

    const unboundRow = wrapper.find('tr.unbound')
    expect(unboundRow.exists()).toBe(true)
    await unboundRow.trigger('click')
    await flushPromises()
    const bindBtn = wrapper
      .findAll('button')
      .find((item) => item.text().includes('去孔位表绑定'))
    expect(bindBtn).toBeTruthy()
    await bindBtn!.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0001',
      connector: 'c-0001'
    })
    wrapper.unmount()
  })

  it('概览的就绪卡能跳到功能定义页签，「打开符号库」走 setTool', async () => {
    const wrapper = mountView()
    await flushPromises()
    const libBtn = wrapper
      .findAll('button')
      .find((item) => item.text().includes('打开符号库'))
    expect(libBtn).toBeTruthy()
    await libBtn!.trigger('click')
    expect(mocks.setTool).toHaveBeenCalledWith('symbols')

    const functionalTab = wrapper
      .findAll('button[role="tab"]')
      .find((item) => item.text().includes('功能定义'))
    expect(functionalTab).toBeTruthy()
    await functionalTab!.trigger('click')
    await flushPromises()
    expect(functionalTab!.classes()).toContain('active')
    wrapper.unmount()
  })
})