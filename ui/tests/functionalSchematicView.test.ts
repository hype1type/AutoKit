import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'

import FunctionalSchematicView from '../src/components/schematic/FunctionalSchematicView.vue'
import type { DrawingMeta } from '../src/ui/drawingSheet'
import type { ElectricalConnectorPin, ElectricalModel, ElectricalNet } from '../src/ui/electricalModel'

const mocks = vi.hoisted(() => ({
  exportSchematicSvg: vi.fn(async (_markup: string, _filename: string) => 'C:/out/HX01.svg'),
  exportSchematicPng: vi.fn(async (_markup: string, _filename: string, _width: number, _height: number) => ({ path: 'C:/out/HX01.png' })),
  schematicSvgMarkup: vi.fn(() => '<svg/>'),
  withDrawingFrame: vi.fn((raw: string, width: number, height: number) => ({ markup: raw, width, height: height + 252 })),
  toastOk: vi.fn(),
  toastError: vi.fn()
}))

vi.mock('../src/ui/schematicExport', () => ({
  exportSchematicSvg: mocks.exportSchematicSvg,
  exportSchematicPng: mocks.exportSchematicPng,
  schematicSvgMarkup: mocks.schematicSvgMarkup,
  withDrawingFrame: mocks.withDrawingFrame
}))
vi.mock('../src/ui/feedback', () => ({ toastOk: mocks.toastOk, toastError: mocks.toastError }))

function pin(no: string, signal: string, netId: string): ElectricalConnectorPin {
  return { no, signal, desc: `${signal} 功能`, kind: '信号', netId, wireNos: [], fuseCode: '', groundCode: '', devicePort: '', deviceTag: '' }
}

function endpoint(key: string, kind: 'pin' | 'fuse' | 'ground', label: string, connectorId = '', signal = ''): ElectricalNet['endpoints'][number] {
  return { key, kind, label, detail: '', connectorId, pin: '', signal, netId: '' }
}

const pinsC1 = [pin('1', 'KL30', 'net-bat'), pin('2', 'GND', 'net-gnd'), pin('5', 'LAMP_R_H', 'net-lamp')]
const pinsC2 = [pin('1', 'LAMP_R_H', 'net-lamp')]

const model: ElectricalModel = {
  harnessId: 'h-1',
  harnessCode: 'HX01',
  harnessName: '测试线束',
  devices: [],
  boxes: [],
  fuses: [{ id: 'f1', code: 'F01', upstream: 'BAT', ratingMa: 15000, boxId: '', boxCode: 'FB', slot: '1', netIds: ['net-bat'], inNetIds: [] }],
  grounds: [{ id: 'g1', code: 'G1', place: '左前轮罩', kind: '车身搭铁', netIds: ['net-gnd'] }],
  connectors: [
    {
      id: 'c1',
      code: 'HX01',
      name: '主插头',
      role: '插头',
      model: 'DJ7081',
      sheets: [],
      deviceId: '',
      deviceTag: 'A1',
      deviceName: '控制器',
      category: '',
      systemTag: '灯光系统',
      pins: pinsC1
    },
    {
      id: 'c2',
      code: 'HX02',
      name: '尾灯插头',
      role: '插座',
      model: 'DJ7041',
      sheets: [],
      deviceId: '',
      deviceTag: 'M1',
      deviceName: '尾灯',
      category: '',
      systemTag: '灯光系统',
      pins: pinsC2
    }
  ],
  nets: [
    {
      id: 'net-bat',
      label: 'BAT',
      kind: 'power',
      endpoints: [
        endpoint('pin:c1:1', 'pin', 'HX01.1', 'c1', 'KL30'),
        endpoint('fuse:f1', 'fuse', 'F01')
      ],
      wires: [{ id: 'w1', no: 'W0014', color: '红', size: 75, from: '', to: '' }],
      connectorIds: ['c1'],
      deviceIds: [],
      spliceNames: []
    },
    {
      id: 'net-gnd',
      label: 'GND',
      kind: 'ground',
      endpoints: [
        endpoint('pin:c1:2', 'pin', 'HX01.2', 'c1', 'GND'),
        endpoint('ground:g1', 'ground', 'G1')
      ],
      wires: [{ id: 'w2', no: 'W0001', color: '黑', size: 75, from: '', to: '' }],
      connectorIds: ['c1'],
      deviceIds: [],
      spliceNames: []
    },
    {
      id: 'net-lamp',
      label: 'LAMP_R_H',
      kind: 'signal',
      endpoints: [
        endpoint('pin:c1:5', 'pin', 'HX01.5', 'c1', 'LAMP_R_H'),
        endpoint('pin:c2:1', 'pin', 'HX02.1', 'c2', 'LAMP_R_H')
      ],
      wires: [
        { id: 'w3', no: 'W0014', color: '蓝', size: 50, from: '', to: '' },
        { id: 'w4', no: 'W0015', color: '白', size: 50, from: '', to: '' }
      ],
      connectorIds: ['c1', 'c2'],
      deviceIds: [],
      spliceNames: []
    }
  ],
  bindings: [],
  internalLinks: []
}

const meta: DrawingMeta = {
  code: 'HX01',
  name: '测试线束',
  kind: '线束',
  number: 'HX01-00',
  title: '功能原理图',
  sheetSize: 'A3',
  scale: '1:1',
  unit: 'mm',
  version: 'A',
  date: '2026-12-22',
  designer: '',
  checker: '',
  approver: '',
  status: '',
  page: 1,
  pages: 1,
  latestRevision: '',
  revisions: []
}

function mountView() {
  return mount(FunctionalSchematicView, { props: { model, meta }, attachTo: document.body })
}

describe('功能原理图 · 沉浸画布（B 方案）', () => {
  it('左侧分页窄轨、顶部工具条、右侧网络面板、底部缩略图与图例都在，且纸面仍是可导出的 .func-svg', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.find('.func-view').exists()).toBe(true)
    expect(wrapper.find('.func-svg').exists()).toBe(true)
    expect(wrapper.findAll('.fn-rail-page')).toHaveLength(4)
    expect(wrapper.findAll('.fn-film-item')).toHaveLength(4)
    expect(wrapper.find('.fn-top').exists()).toBe(true)
    expect(wrapper.find('.fn-panel').exists()).toBe(true)
    expect(wrapper.find('.fn-legend').exists()).toBe(true)
    // 默认第一页是电源分配：HX01.1 的行和 BAT 网络标号可见
    expect(wrapper.find('.func-svg [data-fn-row="HX01.1"]').text()).toContain('HX01.1')
    // 线号后面保留跨页跳转：BAT 也出现在 P4 针脚表
    expect(wrapper.find('.func-svg [data-fn-row="HX01.1"] .cross-ref').text()).toContain('P4')
    expect(wrapper.find('.fn-net-item.active').exists()).toBe(false)
    expect(wrapper.find('.fn-net-list').text()).toContain('BAT')
    wrapper.unmount()
  })

  it('点网络标号高亮同网络，再点取消；右侧面板可收起再展开', async () => {
    const wrapper = mountView()
    await flushPromises()
    // 从左轨点第 3 页（灯光系统），再点 HX02.1 的 LAMP_R_H 网络（第 3 页）
    await wrapper.findAll('.fn-rail-page')[2].trigger('click')
    await flushPromises()
    const chip = wrapper.find('.func-svg .net-chip')
    expect(chip.exists()).toBe(true)
    await chip.trigger('click')
    await flushPromises()
    expect(wrapper.find('.fn-net-item.active').exists()).toBe(true)
    expect(wrapper.find('.fn-hero-top').text()).toContain('LAMP_R_H')
    expect(wrapper.find('.fn-wires').text()).toContain('W0014')

    await chip.trigger('click')
    await flushPromises()
    expect(wrapper.find('.fn-net-item.active').exists()).toBe(false)
    expect(wrapper.find('.fn-empty-detail').exists()).toBe(true)

    await wrapper.find('.fn-toggle').trigger('click')
    expect(wrapper.find('.fn-panel').exists()).toBe(false)
    expect(wrapper.find('.fn-scroll').classes()).not.toContain('with-panel')
    // 收起后面板清空入口仍在，不会丢功能
    expect(wrapper.find('.fn-active-badge').exists()).toBe(false)
    await wrapper.find('.fn-toggle').trigger('click')
    expect(wrapper.find('.fn-panel').exists()).toBe(true)
    wrapper.unmount()
  })

  it('网络面板点连接点跳到对应页并保留高亮；面板收起时保留高亮提示；底部胶片与上下页按钮也能切页', async () => {
    const wrapper = mountView()
    await flushPromises()
    // 在针脚表页点 LAMP_R_H 所在行的网络标号，面板里的连接点应指向灯光系统页（P3）
    await wrapper.findAll('.fn-rail-page')[3].trigger('click')
    await flushPromises()
    const lampChip = wrapper.find('.func-svg [data-net-id="net-lamp"] .net-chip')
    expect(lampChip.exists()).toBe(true)
    await lampChip.trigger('click')
    await flushPromises()
    expect(wrapper.find('.fn-hero-top').text()).toContain('LAMP_R_H')
    const p3Endpoint = wrapper.findAll('.fn-ep').find((b) => b.text().includes('P3'))!
    expect(p3Endpoint).toBeTruthy()
    await p3Endpoint.trigger('click')
    await flushPromises()
    expect(wrapper.find('.fn-pageno').text()).toContain('P3 / 4')
    expect(wrapper.find('.func-svg').attributes('data-functional-page')).toBe('module')
    expect(wrapper.find('.fn-hero-top').text()).toContain('LAMP_R_H')
    expect(wrapper.find('.fn-net-item.active').exists()).toBe(true)

    // 收起面板后仍有「高亮 xxx 清除」
    await wrapper.find('.fn-toggle').trigger('click')
    expect(wrapper.find('.fn-active-badge').exists()).toBe(true)
    expect(wrapper.find('.fn-active-badge').text()).toContain('LAMP_R_H')
    await wrapper.find('.fn-active-badge button').trigger('click')
    expect(wrapper.find('.fn-active-badge').exists()).toBe(false)
    await wrapper.find('.fn-toggle').trigger('click')

    // 胶片点回第 2 页（搭铁网络）；切页清空高亮
    await wrapper.findAll('.fn-film-item')[1].trigger('click')
    await flushPromises()
    expect(wrapper.find('.fn-pageno').text()).toContain('P2 / 4')
    expect(wrapper.find('.func-svg').attributes('data-functional-page')).toBe('ground')
    expect(wrapper.find('.fn-net-item.active').exists()).toBe(false)
    expect(wrapper.find('.fn-net-list').text()).toContain('GND')

    // 顶部下一页按钮
    await wrapper.find('.fn-icon-btn[title="下一页"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('.fn-pageno').text()).toContain('P3 / 4')
    wrapper.unmount()
  })

  it('缩放可在适应窗口与手动档位间切换；导出 SVG / PNG 仍带图框并使用当前页文件名', async () => {
    mocks.exportSchematicSvg.mockClear()
    mocks.exportSchematicPng.mockClear()
    const wrapper = mountView()
    await flushPromises()
    const zoomLabel = wrapper.find('.fn-zoom-label')
    expect(zoomLabel.text()).toContain('适应')
    const beforeWidth = wrapper.find('.fn-paper').attributes('style')
    await wrapper.find('.fn-icon-btn[title="放大"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('.fn-zoom-label').text()).not.toContain('适应')
    expect(wrapper.find('.fn-paper').attributes('style')).not.toBe(beforeWidth)
    await zoomLabel.trigger('click')
    await flushPromises()
    expect(wrapper.find('.fn-zoom-label').text()).toContain('适应')

    const buttons = wrapper.findAll('.fn-btn')
    await buttons[0].trigger('click')
    await flushPromises()
    expect(mocks.exportSchematicSvg).toHaveBeenCalledTimes(1)
    expect(mocks.exportSchematicSvg.mock.calls[0][1]).toBe('HX01-P1-电源分配.svg')

    await buttons[1].trigger('click')
    await flushPromises()
    expect(mocks.exportSchematicPng).toHaveBeenCalledTimes(1)
    expect(mocks.exportSchematicPng.mock.calls[0][1]).toBe('HX01-P1-电源分配.png')
    wrapper.unmount()
  })
})

