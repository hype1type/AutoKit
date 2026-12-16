/**
 * 回路图三栏工作台的接线冒烟。
 *
 * 布局、筛选、统计在 `ui/schematic.ts` 测；这里只钉编译期看不出来的几件事：
 * 首屏自己去读、目录显示名称、画布画出行/备用虚线/并接点、点对象进检查器、
 * 能跳去导线表 / 孔位表、下钻对端后能返回、搜索与「仅看问题」真的收行。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { SchematicDoc } from '../src/api/schematic'

const mocks = vi.hoisted(() => ({
  listHarness: vi.fn(),
  harnessSchematic: vi.fn(),
  toastError: vi.fn(),
  toastOk: vi.fn(),
  requestNav: vi.fn()
}))

vi.mock('../src/api/harness', () => ({
  listHarness: mocks.listHarness,
  exportBoardPng: vi.fn()
}))
vi.mock('../src/api/schematic', () => ({
  harnessSchematic: mocks.harnessSchematic
}))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError, toastOk: mocks.toastOk }))
vi.mock('../src/ui/schematicExport', () => ({
  exportSchematicSvg: vi.fn(),
  exportSchematicPng: vi.fn(),
  schematicSvgMarkup: vi.fn(() => '<svg/>')
}))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({ requestNav: mocks.requestNav, setStatus: vi.fn() })
}))

import SchematicView from '../src/views/SchematicView.vue'

const outline = [
  { id: 'c-0001', code: 'CN6A', name: '仪表插头', model: 'DJ7041-1.5-21', role: '插头', cavities: 4, used: 3, wired: 2, spare: 1, empty: 0, dangling: 0, issues: 1 },
  { id: 'c-0002', code: 'CN1', name: '车身插头', model: 'DJ7081-6.3-21', role: '插座', cavities: 8, used: 7, wired: 2, spare: 0, empty: 0, dangling: 0, issues: 0 }
]

function doc(over: Partial<SchematicDoc> = {}): SchematicDoc {
  return {
    connector: 'c-0001',
    code: 'CN6A',
    name: '仪表插头',
    model: 'DJ7041-1.5-21',
    role: '插头',
    device: 'A1 组合仪表',
    mate: 'CN1',
    cavities: 4,
    rows: [
      {
        near: { no: '1', signal: 'SPD_OUT', desc: '车速信号输出(624*8)', kind: '信号', wireReq: 75 },
        far: { no: '3', signal: 'SPD', desc: '', kind: '信号', wireReq: 75 },
        farConnector: 'c-0002',
        farCode: 'CN1',
        wire: {
          id: 'w-0001',
          no: 'C1',
          size: 75,
          color: '蓝',
          color2: '',
          group: 'P1',
          lengthMm: 420,
          lengthSrc: '实测',
          remark: '',
          groupName: 'CAN',
          groupKind: '双绞',
          groupPitchMm: 20,
          groupShield: ''
        },
        outward: true,
        farNode: null
      },
      {
        near: { no: '4', signal: 'REV_PWR', desc: '倒车电源输出 12V', kind: '电源', wireReq: 75 },
        far: { no: '4', signal: 'REV', desc: '', kind: '信号', wireReq: 75 },
        farConnector: 'c-0002',
        farCode: 'CN1',
        wire: {
          id: 'w-0002',
          no: 'E',
          size: 75,
          color: '白',
          color2: '蓝',
          group: '',
          lengthMm: null,
          lengthSrc: '',
          remark: '',
          groupName: '',
          groupKind: '',
          groupPitchMm: null,
          groupShield: ''
        },
        outward: true,
        farNode: null
      }
    ],
    spare: [{ no: '3', signal: '', desc: '备用', kind: '信号', wireReq: null }],
    empty: [],
    dangling: [],
    notes: [],
    issues: [
      {
        id: 'wire:w-0002:size',
        severity: 'error',
        targetKind: 'wire',
        target: 'w-0002',
        title: '线径与孔位要求不一致',
        detail: '4 号孔要求 0.75 的线，实际是 0.5（E）'
      }
    ],
    outline,
    ...over
  }
}

function mountView() {
  return mount(SchematicView, { global: { plugins: [ElementPlus] } })
}

beforeEach(() => {
  vi.clearAllMocks()
  mocks.listHarness.mockResolvedValue([
    { id: 'h-0003', code: 'HX-0101', name: '仪表线束（演示）', connectorCount: 4, remark: '' }
  ])
  mocks.harnessSchematic.mockResolvedValue(doc())
})

describe('回路图三栏', () => {
  it('首屏读线束并画出目录、画布与检查器', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(mocks.listHarness).toHaveBeenCalled()
    expect(mocks.harnessSchematic).toHaveBeenCalledWith('h-0003', '')
    expect(wrapper.find('svg').exists()).toBe(true)
    expect(wrapper.find('.directory').text()).toContain('CN6A')
    expect(wrapper.find('.directory').text()).toContain('仪表插头')
    expect(wrapper.find('.directory').text()).toContain('CN1')
    expect(wrapper.find('.child-nav').exists()).toBe(false)
  })

  it('线号、线径、功能描述、对端孔号都画在图上', async () => {
    const wrapper = mountView()
    await flushPromises()
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('C1-0.75 [P1]')
    expect(texts).toContain('E-0.75')
    expect(texts).toContain('车速信号输出(624*8)')
    expect(texts).toContain('CN1.3')
    expect(wrapper.find('.doc-head').text()).not.toBe('')
  })

  it('备用孔画成虚线并标「备用」，不混进导线行', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.findAll('line.spare-line')).toHaveLength(1)
    expect(wrapper.find('.extra-row').text()).toContain('备用孔')
    expect(wrapper.find('.extra-row').text()).toContain('备用 · 不接线')
  })

  it('点导线进检查器，能看到参数并能跳去导线表修改', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.findAll('rect.hit.near-hit')[0].trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('C1')
    expect(detail.text()).toContain('0.75')
    expect(detail.text()).toContain('CN1.3')
    expect(detail.text()).toContain('实测')
    expect(detail.text()).toContain('420 mm')

    const go = wrapper.findAll('button').find((node) => node.text().includes('去导线表修改'))
    await go!.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0003',
      connector: 'c-0001',
      tab: 'wires',
      wireId: 'w-0001'
    })
  })

  it('点备用孔进检查器，能跳去孔位表', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('rect.hit.extra-hit').trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('备用孔')
    expect(detail.text()).toContain('CN6A.3')
    const go = wrapper.findAll('button').find((node) => node.text().includes('去孔位表修改'))
    await go!.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0003',
      connector: 'c-0001',
      tab: 'pins',
      wireId: undefined
    })
  })

  it('右侧概览列出结构化校核问题，点开能定位到导线', async () => {
    const wrapper = mountView()
    await flushPromises()
    const overview = wrapper.find('.insp-overview')
    expect(overview.text()).toContain('线径与孔位要求不一致')
    expect(overview.text()).toContain('导线 E')
    await wrapper.find('.issue-item').trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('线径与孔位要求不一致')
    expect(detail.text()).toContain('4 号孔要求 0.75 的线')
  })

  it('搜索只剩命中的导线，备用行一起收起来', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('.search-input').setValue('C1')
    await flushPromises()
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('C1-0.75 [P1]')
    expect(texts).not.toContain('E-0.75')
    expect(wrapper.findAll('line.spare-line')).toHaveLength(0)
    expect(wrapper.findAll('.wire-row')).toHaveLength(1)
  })

  it('「仅看问题」只留出问题的导线，并给问题导线打错误标', async () => {
    const wrapper = mountView()
    await flushPromises()
    const toggle = wrapper.findAll('button').find((node) => node.text().includes('仅看问题'))
    await toggle!.trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.wire-row')).toHaveLength(1)
    expect(wrapper.find('.wire-row').text()).toContain('E-0.75')
    expect(wrapper.find('.wire-row').classes()).toContain('sev-error')
    expect(wrapper.findAll('line.spare-line')).toHaveLength(0)
  })

  it('目录点另一只接插件会重读它的回路图', async () => {
    const wrapper = mountView()
    await flushPromises()
    const other = wrapper.findAll('.dir-item').find((node) => node.text().includes('CN1'))
    await other!.trigger('click')
    expect(mocks.harnessSchematic).toHaveBeenCalledWith('h-0003', 'c-0002')
  })

  it('点对端卡片下钻，出现返回按钮，返回回到原接插件', async () => {
    mocks.harnessSchematic.mockImplementation(async (_harnessId: string, connector: string) => {
      if (connector === 'c-0002') return doc({ connector: 'c-0002', code: 'CN1', name: '车身插头', role: '插座' })
      return doc()
    })
    const wrapper = mountView()
    await flushPromises()
    await wrapper.findAll('rect.hit.far-hit')[0].trigger('click')
    await flushPromises()
    expect(mocks.harnessSchematic).toHaveBeenLastCalledWith('h-0003', 'c-0002')
    const back = wrapper.findAll('button').find((node) => node.text().includes('返回 CN6A'))
    expect(back).toBeTruthy()
    await back!.trigger('click')
    await flushPromises()
    expect(mocks.harnessSchematic).toHaveBeenLastCalledWith('h-0003', 'c-0001')
  })
})

describe('并接点圆点与分支（§23）', () => {
  it('对端是并接点时画圆点组、标「466 · 3 路」，不画对端框；点开能看全部分支', async () => {
    const base = doc()
    const withSplice: SchematicDoc = {
      ...base,
      rows: [
        {
          near: { no: '1', signal: 'KL30', desc: '常电', kind: '电源', wireReq: 75 },
          far: { no: '', signal: '', desc: '', kind: '', wireReq: null },
          farConnector: '',
          farCode: '466',
          wire: { id: 'w-0001', no: '466A', size: 75, color: '红', color2: '', group: '' },
          outward: true,
          farNode: {
            id: 'n-0001',
            label: '466',
            wires: 3,
            branches: [
              { connector: 'c-0001', code: 'CN6A', pin: '1', wire: '466A', wireId: 'w-0001' },
              { connector: 'c-0002', code: 'CN1', pin: '2', wire: '466B', wireId: 'w-0002' },
              { connector: '', code: '搭铁 gp-0001', pin: '', wire: '466C', wireId: 'w-0003' }
            ]
          }
        }
      ],
      spare: [],
      empty: [],
      dangling: []
    }
    mocks.harnessSchematic.mockResolvedValue(withSplice)
    const wrapper = mountView()
    await flushPromises()

    expect(wrapper.findAll('circle.junction')).toHaveLength(1)
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('466 · 3 路')
    expect(texts).toContain('点击查看 3 路分支')
    expect(wrapper.findAll('.far-card')).toHaveLength(0)

    await wrapper.find('.splice-group').trigger('click')
    const detail = wrapper.find('.insp-detail')
    expect(detail.text()).toContain('466')
    expect(detail.text()).toContain('全部分支')
    expect(detail.text()).toContain('CN1.2')
    expect(detail.text()).toContain('搭铁 gp-0001')
  })

  it('在并接点分支里点另一只接插件会下钻', async () => {
    const base = doc()
    const withSplice: SchematicDoc = {
      ...base,
      rows: [
        {
          near: { no: '1', signal: 'KL30', desc: '常电', kind: '电源', wireReq: null },
          far: { no: '', signal: '', desc: '', kind: '', wireReq: null },
          farConnector: '',
          farCode: '466',
          wire: { id: 'w-0001', no: '466A', size: 75, color: '红', color2: '', group: '' },
          outward: true,
          farNode: {
            id: 'n-0001',
            label: '466',
            wires: 2,
            branches: [
              { connector: 'c-0001', code: 'CN6A', pin: '1', wire: '466A', wireId: 'w-0001' },
              { connector: 'c-0002', code: 'CN1', pin: '2', wire: '466B', wireId: 'w-0002' }
            ]
          }
        }
      ],
      spare: [],
      empty: [],
      dangling: []
    }
    mocks.harnessSchematic.mockImplementation(async (_harnessId: string, connector: string) => {
      if (connector === 'c-0002') return doc({ connector: 'c-0002', code: 'CN1', name: '车身插头', role: '插座' })
      return withSplice
    })
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('.splice-group').trigger('click')
    const branch = wrapper.findAll('.branch-item').find((node) => node.text().includes('CN1.2'))
    await branch!.trigger('click')
    await flushPromises()
    expect(mocks.harnessSchematic).toHaveBeenLastCalledWith('h-0003', 'c-0002')
  })
})