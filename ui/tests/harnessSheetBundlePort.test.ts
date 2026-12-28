import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'

const renderMock = vi.hoisted(() =>
  vi.fn(async (board: { bundlePorts: unknown[] }) => `<svg data-ports="${board.bundlePorts.length}"></svg>`)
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
vi.mock('../src/api/uiExtra', () => ({
  uiExtraGet: vi.fn(async () => ({
    bundlePorts: [
      { id: 'port-c-1', connector: 'c-1', name: '主出线', links: [] },
      { id: 'port-c-1-2', connector: 'c-1', name: '右侧出线', side: 'right', offset: 20, links: [] }
    ]
  })),
  uiExtraSet: vi.fn()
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
})
