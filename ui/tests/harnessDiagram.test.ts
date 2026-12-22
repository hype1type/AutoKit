import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'

import type { ConnectorRow, PinSetRow, TreeDoc, TreeNodeRow, TreeSegmentRow, WireRow } from '../src/api/harness'
import { buildBoard } from '../src/ui/harnessBoard/boardModel'
import {
  diagramFocusCuts,
  diagramPinLineHidden,
  housePillPath,
  houseTitleLines
} from '../src/ui/harnessBoard/diagramSvg'
import { paletteFor } from '../src/ui/harnessBoard/boardPalette'
import { diagramFrameOf, renderHarnessDiagramSvg } from '../src/ui/harnessBoard/diagramDocument'
import HarnessDiagramLayer from '../src/components/harness/HarnessDiagramLayer.vue'
import { resolveDrawingMeta } from '../src/ui/drawingSheet'

function connector(id: string, code: string, cavities = 2): ConnectorRow {
  return {
    id,
    code,
    name: `接插件 ${code}`,
    deviceId: '',
    role: '插头',
    model: 'DJ7021',
    cavities,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function pinSet(connectorId: string, pins: { no: string; state?: string; color?: string; signal?: string }[]): PinSetRow {
  return {
    connector: connectorId,
    configs: {
      标准: pins.map((pin) => ({
        no: pin.no,
        state: pin.state ?? '已用',
        signal: pin.signal ?? '',
        code: '',
        desc: '',
        descSrc: '',
        kind: '',
        dir: '',
        currentMa: null,
        wire: 75,
        terminal: '',
        fuse: '',
        ground: '',
        remark: ''
      }))
    }
  }
}

function node(id: string, kind: string, connectorId = '', name = ''): TreeNodeRow {
  return { id, kind, connector: connectorId, name, remark: '', coord: '' }
}

function seg(id: string, from: string, to: string, lengthMm: number | null): TreeSegmentRow {
  return { id, from, to, lengthMm, lengthSrc: lengthMm === null ? '' : '实测', wrap: '' }
}

function wire(id: string, no: string, from: [string, string], to: [string, string], segments: string[] = []): WireRow {
  return {
    id,
    no,
    fromConnector: from[0],
    fromPin: from[1],
    fromNode: '',
    toConnector: to[0],
    toPin: to[1],
    toNode: '',
    wire: 75,
    color: '红',
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments,
    remark: ''
  }
}

function fixture() {
  const tree: TreeDoc = {
    nodes: [
      node('n-1', '接插件', 'c-1', '顶灯 1'),
      node('n-2', '分支点', '', '分支点 A'),
      node('n-3', '接插件', 'c-2', '尾灯 2')
    ],
    segments: [seg('s-1', 'n-1', 'n-2', 420), seg('s-2', 'n-2', 'n-3', 880)],
    problems: []
  }
  const connectors = [connector('c-1', 'HX01'), connector('c-2', 'HX02')]
  const pins = [
    pinSet('c-1', [
      { no: '1', color: '红', signal: '30' },
      { no: '2', state: '预留' }
    ]),
    pinSet('c-2', [
      { no: '1', color: '蓝', signal: '15' },
      { no: '2', state: '空置' }
    ])
  ]
  const wires = [wire('w-1', 'W0001', ['c-1', '1'], ['c-2', '1'], ['s-1', 's-2'])]
  const board = buildBoard({ connectors, pins, tree, wires, splices: [] }, { kind: 'all' })
  return { board, connectors, pins, tree, wires }
}

describe('现代线束图 · 新 SVG 画板图层', () => {
  it('护套正视图 / 孔位 / 端子线 / 主干分束由 SVG 图层绘制，不含 Canvas', () => {
    const { board } = fixture()
    expect(board.houses.length).toBe(2)
    expect(board.runs.length).toBeGreaterThan(0)

    const wrapper = mount(HarnessDiagramLayer, {
      props: {
        board,
        frame: diagramFrameOf(board.bounds),
        dark: false
      }
    })
    expect(wrapper.find('.hd-layer').exists()).toBe(true)
    expect(wrapper.findAll('[data-diagram-house]')).toHaveLength(2)
    expect(wrapper.findAll('.hd-run').length).toBeGreaterThan(0)
    // 已有孔才有彩色端子引线；空置 / 预留孔只保留孔位标记
    const firstHouse = board.houses[0]
    expect(wrapper.find(`[data-diagram-house="${firstHouse.id}"] .hd-pin`).exists()).toBe(true)
    // 公头舌 / 母头凹路径不是空；标题在护套外
    expect(housePillPath(firstHouse)).toContain('L')
    const title = houseTitleLines(firstHouse, paletteFor(false))
    expect(title.map((line) => line.text)).toContain(firstHouse.code)

    wrapper.find(`[data-diagram-house="${firstHouse.id}"]`).trigger('click')
    expect(wrapper.emitted('pick-house')?.[0]).toEqual([firstHouse.id])
  })

  it('孔位标注可关闭；结构编辑的拖动事件与落点高亮由图层透出', async () => {
    const { board } = fixture()
    const frame = diagramFrameOf(board.bounds)
    const firstHouse = board.houses[0]
    const wrapper = mount(HarnessDiagramLayer, {
      props: { board, frame, dark: false }
    })
    expect(wrapper.find(`[data-diagram-house="${firstHouse.id}"] .hd-pin text`).exists()).toBe(true)

    await wrapper.setProps({ showPinLabels: false })
    expect(wrapper.find(`[data-diagram-house="${firstHouse.id}"] .hd-pin text`).exists()).toBe(false)
    // 关闭标注后孔位圆环仍在
    expect(wrapper.find(`[data-diagram-house="${firstHouse.id}"] .hd-pin`).exists()).toBe(true)

    await wrapper.setProps({
      showPinLabels: true,
      editStructure: true,
      reparentTargetHouseId: firstHouse.id,
      dragGhost: { x: 120, y: 90 }
    })
    expect(wrapper.find(`[data-diagram-house="${firstHouse.id}"]`).classes()).toContain('drop-target')
    expect(wrapper.find('.hd-drag-ghost').exists()).toBe(true)
    expect(wrapper.find('.hd-layer').classes()).toContain('hd-editing')

    await wrapper.find(`[data-diagram-house="${firstHouse.id}"]`).trigger('pointerdown')
    expect(wrapper.emitted('house-pointerdown')?.[0]?.[0]).toMatchObject({ id: firstHouse.id })

    const branch = board.branches[0]
    expect(branch).toBeTruthy()
    await wrapper.find('.hd-branch').trigger('pointerdown')
    expect(wrapper.emitted('branch-pointerdown')?.[0]?.[0]).toMatchObject({ id: branch.id })
  })

  it('聚焦裁切 / 只看此回路隐藏非命中端子线 / 图框与独立导出共用新图层', async () => {
    const { board } = fixture()
    const firstHouse = board.houses[0]
    const focus = {
      pins: new Map([[firstHouse.id, new Set(['1'])]]),
      segments: new Set([board.runs[0].id])
    }
    const cuts = diagramFocusCuts(board, focus)
    expect(cuts.dimHouses.has(board.houses[1].id)).toBe(true)
    expect(cuts.others).toBe(false)
    expect(cuts.runs?.has(board.runs[0].id)).toBe(true)

    // 预留 / 空置孔不参与端子线；只看回路时命中数组 false 的孔直接不画
    const onlyHouse = { ...firstHouse, only: true, hit: [true, false] }
    expect(diagramPinLineHidden(onlyHouse, 1)).toBe(true)
    expect(diagramPinLineHidden(onlyHouse, 0)).toBe(false)

    const frame = diagramFrameOf(board.bounds)
    expect(frame.x2 - frame.x1).toBeGreaterThanOrEqual(900)
    expect(frame.y2 - frame.y1).toBeGreaterThanOrEqual(540)

    const meta = resolveDrawingMeta({}, '线束图')
    const svg = await renderHarnessDiagramSvg(board, meta, 'H01 · 主线束', '物理线束图')
    expect(svg).toContain('<svg')
    expect(svg).toContain('hd-layer')
    expect(svg).toContain('data-diagram-layer')
    expect(svg).not.toContain('<canvas')
  })
})