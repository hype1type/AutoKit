/**
 * 回路图页的接线冒烟。
 *
 * 布局与文字全在 `ui/schematic.ts`，这里只钉编译期看不出来的四件事：
 * 首屏自己去读、线画出来了、备用孔画成虚线而不是当成一根线、点一行能看见详情
 * 并且「去改」跳到那条接插件。
 */
import ElementPlus from 'element-plus'
import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

import type { SchematicDoc } from '../src/api/harness'

const mocks = vi.hoisted(() => ({
  listHarness: vi.fn(),
  harnessSchematic: vi.fn(),
  toastError: vi.fn(),
  requestNav: vi.fn()
}))

vi.mock('../src/api/harness', () => ({
  listHarness: mocks.listHarness,
  harnessSchematic: mocks.harnessSchematic
}))
vi.mock('../src/ui/feedback', () => ({ toastError: mocks.toastError }))
vi.mock('../src/stores/app', () => ({
  useAppStore: () => ({ requestNav: mocks.requestNav, setStatus: vi.fn() })
}))

import SchematicView from '../src/views/SchematicView.vue'

function doc(over: Partial<SchematicDoc> = {}): SchematicDoc {
  return {
    connector: 'c-0001',
    code: 'CN6A',
    model: 'DJ7041-1.5-21',
    cavities: 4,
    rows: [
      {
        near: { no: '1', signal: 'SPD_OUT', desc: '车速信号输出(624*8)', kind: '信号' },
        far: { no: '3', signal: 'SPD', desc: '', kind: '信号' },
        farConnector: 'c-0002',
        farCode: 'CN1',
        wire: { id: 'w-0001', no: 'C1', size: 75, color: '蓝', color2: '', group: '' },
        outward: true,
        farNode: null
      },
      {
        near: { no: '4', signal: 'REV_PWR', desc: '倒车电源输出 12V', kind: '电源' },
        far: { no: '4', signal: 'REV', desc: '', kind: '信号' },
        farConnector: 'c-0002',
        farCode: 'CN1',
        wire: { id: 'w-0002', no: 'E', size: 75, color: '白', color2: '蓝', group: '' },
        outward: true,
        farNode: null
      }
    ],
    spare: [{ no: '3', signal: '', desc: '备用', kind: '信号' }],
    empty: [],
    dangling: [],
    notes: ['CN6A 有 1 个已用孔没接线：4 号孔 —— 图上画不出来，先补导线'],
    outline: [
      { id: 'c-0001', code: 'CN6A', model: 'DJ7041-1.5-21', cavities: 4, used: 3, wired: 2 },
      { id: 'c-0002', code: 'CN1', model: 'DJ7081-6.3-21', cavities: 8, used: 7, wired: 2 }
    ],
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

describe('回路图', () => {
  it('首屏自己读线束并画第一张图', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(mocks.listHarness).toHaveBeenCalled()
    expect(mocks.harnessSchematic).toHaveBeenCalledWith('h-0003', '')
    expect(wrapper.find('svg').exists()).toBe(true)
  })

  it('线号与线径连写，功能描述在线上方', async () => {
    const wrapper = mountView()
    await flushPromises()
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('C1-0.75')
    expect(texts).toContain('E-0.75')
    expect(texts).toContain('车速信号输出(624*8)')
    expect(texts).toContain('CN6A.1')
  })

  it('预留孔画成虚线并标「备用」，不混进已用的行', async () => {
    const wrapper = mountView()
    await flushPromises()
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('备用')
    expect(wrapper.findAll('line.spare-line')).toHaveLength(1)
  })

  it('点一根线能看见详情，并能跳到那条接插件', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.findAll('rect.hit')[0].trigger('click')

    expect(wrapper.find('.detail').text()).toContain('C1')
    expect(wrapper.find('.detail').text()).toContain('CN1.3')

    const go = wrapper.findAll('button').find((node) => node.text().includes('去改'))
    await go!.trigger('click')
    expect(mocks.requestNav).toHaveBeenCalledWith({
      tool: 'harness',
      harnessId: 'h-0003',
      connector: 'c-0001'
    })
  })

  it('后端的提示原样列出来（不折叠）', async () => {
    const wrapper = mountView()
    await flushPromises()
    expect(wrapper.find('.notes').text()).toContain('没接线')
  })

  it('搜索只剩命中的行，备用行一起收起来', async () => {
    const wrapper = mountView()
    await flushPromises()
    await wrapper.find('.search input').setValue('C1')
    await flushPromises()
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toContain('C1-0.75')
    expect(texts).not.toContain('E-0.75')
    expect(texts).not.toContain('备用')
  })
})

describe('并接点圆点（§23）', () => {
  it('对端是并接点时画圆点、标名字，不画接插件框', async () => {
    const base = doc()
    const withDot: SchematicDoc = {
      ...base,
      rows: [
        {
          near: { no: '1', signal: 'KL30', desc: '常电', kind: '电源' },
          far: { no: '', signal: '', desc: '', kind: '' },
          farConnector: '',
          farCode: '466',
          wire: { id: 'w-0001', no: '466A', size: 75, color: '红', color2: '', group: '' },
          outward: true,
          farNode: { id: 'n-0001', label: '466', wires: 3 }
        }
      ],
      spare: [],
      empty: [],
      dangling: []
    }
    mocks.harnessSchematic.mockResolvedValue(withDot)
    const wrapper = mountView()
    await flushPromises()

    expect(wrapper.findAll('circle.junction')).toHaveLength(1)
    const texts = wrapper.findAll('text').map((node) => node.text())
    // 圆点旁边标「466 · 3 路」，没有对端框的编号
    expect(texts.some((text) => text.includes('466 · 3 路'))).toBe(true)
    // 并接点不该被画成接插件框
    expect(wrapper.findAll('rect.far-box')).toHaveLength(0)
  })
})
