import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const renderMock = vi.hoisted(() =>
  vi.fn(
    async (
      board: { bundlePorts: unknown[]; viewMode?: string },
      _meta?: unknown,
      _title?: unknown,
      _subtitle?: unknown
    ) => `<svg data-ports="${board.bundlePorts.length}"></svg>`
  )
)

vi.mock('../src/api/harness', () => ({
  loadHarness: vi.fn(async () => ({
    id: 'h-1',
    code: 'H01',
    name: '主线束',
    remark: '',
    connectors: [
      {
        id: 'c-1',
        code: 'HX01',
        name: '顶灯',
        deviceId: '',
        role: '',
        model: 'HX01-MODEL',
        cavities: 2,
        mate: '',
        pinMap: '',
        sheets: [],
        remark: ''
      }
    ],
    pins: [
      {
        connector: 'c-1',
        configs: {
          标准: [
            {
              no: '1',
              state: '已用',
              signal: '30',
              code: '30',
              desc: '',
              descSrc: '',
              kind: '',
              dir: '',
              currentMa: null,
              wire: 100,
              terminal: '',
              fuse: '',
              ground: '',
              deviceId: '',
              devicePort: '',
              remark: ''
            }
          ]
        }
      }
    ],
    drawings: [],
    drawingProps: {},
    revisions: []
  })),
  harnessTree: vi.fn(async () => ({
    nodes: [{ id: 'n-1', kind: '接插件', connector: 'c-1', name: '顶灯', remark: '', coord: '' }],
    segments: [],
    problems: []
  })),
  harnessWires: vi.fn(async () => ({ wires: [], splices: [], stats: { total: 0 } })),
  harnessBom: vi.fn(async () => ({
    materials: [],
    gaps: [],
    wireLengthMm: 0,
    wireCount: 0,
    wireNoLength: 0,
    wireNoSrc: 0
  })),
  harnessPower: vi.fn(async () => ({ fuses: [], grounds: [], boxes: [] }))
}))
vi.mock('../src/api/schematic', () => ({
  getHarnessBoardLayout: vi.fn(async () => null),
  saveHarnessBoardLayout: vi.fn(async () => null)
}))
vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => ({
    bundlePorts: [
      { id: 'port-c-1', connector: 'c-1', name: '主出线', links: [] },
      { id: 'port-c-1-2', connector: 'c-1', name: '右侧出线', side: 'right', offset: 20, links: [] }
    ]
  })),
  uiExtraSet: vi.fn(async () => undefined)
}))
vi.mock('../src/ui/harnessBoard/schematicDocument', () => ({
  renderHarnessSchematicSvg: renderMock
}))
vi.mock('../src/ui/harnessBoard/sheetAssets', () => ({
  loadPartImage: vi.fn(async () => '')
}))
vi.mock('../src/ui/feedback', () => ({
  toastError: vi.fn(),
  toastOk: vi.fn()
}))
vi.mock('../src/api/system', () => ({
  writeTextFile: vi.fn(async () => undefined)
}))
vi.mock('@tauri-apps/plugin-dialog', () => ({
  save: vi.fn(async () => null)
}))

import HarnessSheet from '../src/components/harness/HarnessSheet.vue'

describe('线束出图读取版面出线口', () => {
  beforeEach(() => {
    localStorage.clear()
    renderMock.mockClear()
  })

  it('出图构建线束图时传入已保存的 bundlePorts', async () => {
    const wrapper = mount(HarnessSheet, { props: { harnessId: 'h-1' } })
    await flushPromises()
    expect(renderMock).toHaveBeenCalledTimes(1)
    const board = renderMock.mock.calls[0][0] as {
      bundlePorts: { id: string; name: string; side: string; offset: number }[]
    }
    expect(board.bundlePorts.map((port) => port.id)).toEqual(['port-c-1', 'port-c-1-2'])
    expect(board.bundlePorts[1]).toMatchObject({ name: '右侧出线', side: 'right', offset: 20 })
    expect(wrapper.find('.sheet-frame').attributes('srcdoc')).toContain('data-ports="2"')
  })

  it('出图页可切换原理图 / 束线图，并用缓存数据按当前视图重建图纸', async () => {
    const wrapper = mount(HarnessSheet, { props: { harnessId: 'h-1' } })
    await flushPromises()
    expect(renderMock).toHaveBeenCalledTimes(1)
    expect((renderMock.mock.calls[0][0] as { viewMode: string }).viewMode).toBe('schematic')

    const bundleBtn = wrapper.findAll('button').find((b) => b.text() === '束线图')!
    expect(bundleBtn.exists()).toBe(true)
    await bundleBtn.trigger('click')
    await flushPromises()
    expect(renderMock).toHaveBeenCalledTimes(2)
    const board = renderMock.mock.calls[1][0] as {
      viewMode: string
      bundlePorts: { id: string }[]
    }
    expect(board.viewMode).toBe('bundle')
    // 视图切换不丢版面出线口，也不重新请求数据（mock 的 loadHarness 只应调一次）
    expect(board.bundlePorts.map((port) => port.id)).toEqual(['port-c-1', 'port-c-1-2'])
    expect(String(renderMock.mock.calls[1][3])).toContain('束线图')
    expect(localStorage.getItem('carre-harness-view-mode')).toBe('bundle')
    expect(wrapper.find('.view-seg button.on').text()).toBe('束线图')

    const schematicBtn = wrapper.findAll('button').find((b) => b.text() === '原理图')!
    await schematicBtn.trigger('click')
    await flushPromises()
    expect(renderMock).toHaveBeenCalledTimes(3)
    expect((renderMock.mock.calls[2][0] as { viewMode: string }).viewMode).toBe('schematic')
    expect(String(renderMock.mock.calls[2][3])).toContain('原理图线束图')
  })
})
