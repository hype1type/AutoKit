import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'

import type { ConnectorRow, PinRow, PinSetRow, TreeDoc, WireRow } from '../src/api/harness'
import {
  addBundlePortRow,
  defaultBundlePortId,
  nextBundlePortId,
  normalizeBundlePortRows,
  removeBundlePortRow,
  suggestBundlePortPlacement,
  upsertBundlePortRow
} from '../src/ui/harnessBoard/bundlePorts'
import {
  buildHarnessSchematicBoard,
  normalizeHarnessBoardLayout
} from '../src/ui/harnessBoard/schematicModel'
import { diagramFrameOf } from '../src/ui/harnessBoard/diagramDocument'
import { pathTouchesBoxes } from '../src/ui/orthoRoute'
import HarnessSchematicLayer from '../src/components/harness/HarnessSchematicLayer.vue'

function connector(id: string, code: string, name: string): ConnectorRow {
  return {
    id,
    code,
    name,
    deviceId: '',
    role: '',
    model: `${code}-MODEL`,
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function pin(no: string): PinRow {
  return {
    no,
    state: '已用',
    signal: '',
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
    deviceId: '',
    devicePort: '',
    remark: ''
  }
}

function pinSet(connectorId: string): PinSetRow {
  return { connector: connectorId, configs: { 标准: [pin('1'), pin('2')] } }
}

function wireRow(id: string, no: string, extra: Partial<WireRow> = {}): WireRow {
  return {
    id,
    no,
    fromConnector: '',
    fromPin: '',
    fromNode: '',
    toConnector: '',
    toPin: '',
    toNode: '',
    wire: 75,
    color: '红',
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments: [],
    remark: '',
    ...extra
  }
}

function fixture() {
  const connectors = [connector('c1', 'C1', '主接插件'), connector('c2', 'C2', '末端')]
  const pins: PinSetRow[] = [pinSet('c1'), pinSet('c2')]
  const tree: TreeDoc = {
    nodes: [
      { id: 'n1', kind: '接插件', connector: 'c1', name: '主插件', remark: '', coord: '' },
      { id: 'nb', kind: '分支点', connector: '', name: '分支点 B', remark: '', coord: '' },
      { id: 'n2', kind: '接插件', connector: 'c2', name: '末端插件', remark: '', coord: '' }
    ],
    segments: [
      { id: 's1', from: 'n1', to: 'nb', lengthMm: 500, lengthSrc: '图纸', wrap: '胶带' },
      { id: 's2', from: 'nb', to: 'n2', lengthMm: 300, lengthSrc: '图纸', wrap: '胶带' }
    ],
    problems: []
  }
  const wires: WireRow[] = [
    wireRow('w1', 'W1', { fromConnector: 'c1', fromPin: '1', toConnector: 'c2', toPin: '1' }),
    wireRow('w2', 'W2', { fromConnector: 'c1', fromPin: '2', toNode: 'sp1' }),
    wireRow('w3', 'W3', { fromNode: 'sp1', toConnector: 'c2', toPin: '2' })
  ]
  return { connectors, pins, tree, wires, splices: [{ id: 'sp1', name: 'SP1' }] }
}

describe('出线口纯函数', () => {
  it('归一化只接受 port- 命名空间、合法边与图纸目标', () => {
    const rows = normalizeBundlePortRows([
      { id: 'port-c1', connector: 'c1', name: '  主出线  ', links: ['branch:nb', 'splice:sp1', 'ground:G1', 'branch:nb', 3] },
      { id: 'bad-1', connector: 'c1', name: '非法 id' },
      { id: 'port-c1-2', connector: 'c1', name: '', side: 'down', offset: 999, links: ['pin:1'] },
      { id: 'port-c1-2', connector: 'c1', name: '重复 id' },
      { id: 'port-c1-3', connector: '', name: '缺接插件' },
      { id: 'port-c1-4', connector: 'c1', name: '非法方向', side: 'sideways' },
      null,
      'x'
    ])
    expect(rows).toEqual([
      { id: 'port-c1', connector: 'c1', name: '主出线', links: ['branch:nb', 'splice:sp1'] },
      { id: 'port-c1-2', connector: 'c1', name: '出线口', side: 'down', offset: 400, links: [] },
      { id: 'port-c1-4', connector: 'c1', name: '非法方向', links: [] }
    ])
    expect(normalizeBundlePortRows('bad')).toEqual([])
    const layout = normalizeHarnessBoardLayout({
      exits: { 'house:c1': 'left' },
      bundlePorts: [{ id: 'port-c1', connector: 'c1', name: '主出线', links: ['branch:nb'] }]
    })
    expect(layout.exits).toEqual({ 'house:c1': 'left' })
    expect(layout.bundlePorts).toEqual([
      { id: 'port-c1', connector: 'c1', name: '主出线', links: ['branch:nb'] }
    ])
    expect(normalizeHarnessBoardLayout({ bundlePorts: [{ id: 'bad', connector: 'c1' }] })).toEqual({
      positions: {},
      spliceAnchors: {}
    })
  })

  it('新增、改名、连线和删除保持默认口不可删与独立 id', () => {
    expect(defaultBundlePortId('c1')).toBe('port-c1')
    expect(nextBundlePortId('c1', ['port-c1', 'port-c1-2'])).toBe('port-c1-3')
    const first = addBundlePortRow([], 'c1', 'down')
    expect(first.id).toBe('port-c1-2')
    expect(first.rows[0]).toEqual({
      id: 'port-c1-2',
      connector: 'c1',
      name: '出线口 2',
      side: 'down',
      offset: 0,
      links: []
    })
    const second = addBundlePortRow(first.rows, 'c1', 'left')
    expect(second.id).toBe('port-c1-3')
    expect(second.rows[1].name).toBe('出线口 3')

    // 默认口只接受改名与连线，方向 / 偏移被忽略；恢复默认后不落盘
    const defaultEdited = upsertBundlePortRow(second.rows, 'port-c1', 'c1', {
      name: '主出线',
      side: 'up',
      offset: 99,
      links: ['branch:nb', 'splice:sp1', 'bad']
    })
    const defaultRow = defaultEdited.find((row) => row.id === 'port-c1')!
    expect(defaultRow).toEqual({
      id: 'port-c1',
      connector: 'c1',
      name: '主出线',
      links: ['branch:nb', 'splice:sp1']
    })
    const restored = upsertBundlePortRow(defaultEdited, 'port-c1', 'c1', { name: '出线口', links: [] })
    expect(restored.some((row) => row.id === 'port-c1')).toBe(false)

    // 默认口不能删除；自定义口可删除
    expect(removeBundlePortRow(second.rows, 'port-c1', 'c1')).toEqual(second.rows)
    expect(removeBundlePortRow(second.rows, 'port-c1-2', 'c1').map((row) => row.id)).toEqual([
      'port-c1-3'
    ])
    // 偏移越界在新增时也限幅
    expect(addBundlePortRow([], 'c1', 'down', 999).rows[0].offset).toBe(400)
  })

  it('额外出线口自动换边错位，默认口定制后名称仍从 2 开始', () => {
    let rows = upsertBundlePortRow([], 'port-c1', 'c1', { name: '主出线' })
    expect(rows[0].name).toBe('主出线')
    const firstPlace = suggestBundlePortPlacement(rows, 'c1', 'right')
    expect(firstPlace).toEqual({ side: 'down', offset: 0 })
    const first = addBundlePortRow(rows, 'c1', firstPlace.side, firstPlace.offset)
    expect(first.rows.find((row) => row.id === 'port-c1-2')?.name).toBe('出线口 2')
    rows = first.rows
    const secondPlace = suggestBundlePortPlacement(rows, 'c1', 'right')
    expect(secondPlace).toEqual({ side: 'left', offset: 0 })
    rows = addBundlePortRow(rows, 'c1', secondPlace.side, secondPlace.offset).rows
    const thirdPlace = suggestBundlePortPlacement(rows, 'c1', 'right')
    expect(thirdPlace).toEqual({ side: 'up', offset: 0 })
    rows = addBundlePortRow(rows, 'c1', thirdPlace.side, thirdPlace.offset).rows
    // 非默认三边各占一个后，再新增必须错开偏移，不能叠在 offset 0
    const fourthPlace = suggestBundlePortPlacement(rows, 'c1', 'right')
    expect(fourthPlace.offset).not.toBe(0)
    rows = addBundlePortRow(rows, 'c1', fourthPlace.side, fourthPlace.offset).rows
    const extras = rows.filter((row) => row.connector === 'c1' && row.id !== 'port-c1')
    expect(new Set(extras.map((row) => `${row.side}:${row.offset}`)).size).toBe(extras.length)
    expect(rows.map((row) => row.name)).toEqual(expect.arrayContaining(['主出线', '出线口 2', '出线口 3', '出线口 4', '出线口 5']))
  })
})

describe('出线口图纸模型与图层', () => {
  it('每个接插件默认生成一个跟随出线方向的出线口，额外口按边与偏移定位', () => {
    const source = fixture()
    const plain = buildHarnessSchematicBoard(source)
    expect(plain.bundlePorts).toHaveLength(2)
    const defaultPort = plain.bundlePorts.find((port) => port.id === 'port-c1')!
    const house = plain.houses.find((item) => item.id === 'c1')!
    expect(defaultPort).toMatchObject({
      connectorId: 'c1',
      connectorKey: house.key,
      auto: true,
      name: '出线口',
      side: house.exitSide,
      offset: 0,
      x: house.portX,
      y: house.portY,
      links: []
    })
    expect(plain.bundlePortLinks).toEqual([])

    const board = buildHarnessSchematicBoard(source, {
      bundlePorts: [
        {
          id: 'port-c1',
          connector: 'c1',
          name: '主出线',
          links: ['branch:nb', 'ground:G1']
        },
        {
          id: 'port-c1-2',
          connector: 'c1',
          name: '底出线',
          side: 'down',
          offset: 20,
          links: ['branch:nb', 'splice:sp1', 'float:bad']
        }
      ]
    })
    const customDefault = board.bundlePorts.find((port) => port.id === 'port-c1')!
    expect(customDefault.auto).toBe(true)
    expect(customDefault.name).toBe('主出线')
    expect(customDefault.links).toEqual(['branch:nb'])
    const extra = board.bundlePorts.find((port) => port.id === 'port-c1-2')!
    expect(extra.auto).toBe(false)
    expect(extra.side).toBe('down')
    expect(extra.offset).toBe(20)
    expect(extra.y).toBeCloseTo(house.y + house.h, 1)
    expect(extra.x).toBeCloseTo(
      Math.max(house.x + 8, Math.min(house.x + house.w - 8, house.cx + 20)),
      1
    )
    expect(extra.links).toEqual(['branch:nb', 'splice:sp1'])

    expect(board.bundlePortLinks.map((link) => link.id).sort()).toEqual([
      'port-c1-2->branch:nb',
      'port-c1-2->splice:sp1',
      'port-c1->branch:nb'
    ])
    const branch = board.branches.find((item) => item.id === 'nb')!
    const splice = board.splices.find((item) => item.id === 'sp1')!
    for (const link of board.bundlePortLinks) {
      const port = board.bundlePorts.find((item) => item.id === link.portId)!
      const target = link.targetKey.startsWith('branch:') ? branch : splice
      const first = link.points[0]
      const last = link.points[link.points.length - 1]
      expect(first.x).toBeCloseTo(port.x, 1)
      expect(first.y).toBeCloseTo(port.y, 1)
      expect(last.x).toBeCloseTo(target.x, 1)
      expect(last.y).toBeCloseTo(target.y, 1)
      for (let i = 0; i < link.points.length - 1; i += 1) {
        const a = link.points[i]
        const b = link.points[i + 1]
        expect(Math.abs(a.x - b.x) < 0.01 || Math.abs(a.y - b.y) < 0.01).toBe(true)
      }
    }
  })

  it('目标不在当前视图 / 已删除时保留保存的连线，但不绘制无效连线', () => {
    const board = buildHarnessSchematicBoard(fixture(), {
      bundlePorts: [
        {
          id: 'port-c1',
          connector: 'c1',
          name: '出线口',
          links: ['branch:missing', 'ground:G1', 'branch:missing', 'splice:sp1']
        }
      ]
    })
    expect(board.bundlePorts.find((port) => port.id === 'port-c1')?.links).toEqual([
      'branch:missing',
      'splice:sp1'
    ])
    expect(board.bundlePortLinks.map((link) => link.targetKey)).toEqual(['splice:sp1'])
  })

  it('出线口图纸连线也会避开接插件符号，目标在背面时贴边拐一小段', () => {
    const source = fixture()
    const board = buildHarnessSchematicBoard(source, {
      exits: { 'house:c1': 'left' },
      positions: {
        'house:c1': { x: 200, y: 320 },
        'branch:nb': { x: 560, y: 320 },
        'house:c2': { x: 860, y: 320 }
      },
      bundlePorts: [
        { id: 'port-c1', connector: 'c1', name: '出线口', links: ['branch:nb'] }
      ]
    })
    const link = board.bundlePortLinks.find((item) => item.id === 'port-c1->branch:nb')!
    expect(link.points.length).toBeGreaterThan(2)
    for (let i = 0; i + 1 < link.points.length; i += 1) {
      const a = link.points[i]
      const b = link.points[i + 1]
      expect(Math.abs(a.x - b.x) < 0.01 || Math.abs(a.y - b.y) < 0.01).toBe(true)
      for (const t of [0.25, 0.5, 0.75]) {
        const px = a.x + (b.x - a.x) * t
        const py = a.y + (b.y - a.y) * t
        for (const house of board.houses) {
          const inside = px > house.x && px < house.x + house.w && py > house.y && py < house.y + house.h
          expect(inside).toBe(false)
        }
      }
    }
  })

  it('出线口和图纸连线不改变束边、导线路径、孔位与节点统计', () => {
    const source = fixture()
    const plain = buildHarnessSchematicBoard(source)
    const withPorts = buildHarnessSchematicBoard(source, {
      bundlePorts: [
        { id: 'port-c1', connector: 'c1', name: '主出线', links: ['branch:nb'] },
        { id: 'port-c1-2', connector: 'c1', name: '顶出线', side: 'up', offset: -10, links: ['splice:sp1'] }
      ]
    })
    expect(withPorts.edges).toEqual(plain.edges)
    expect(withPorts.wirePaths).toEqual(plain.wirePaths)
    expect(withPorts.nodes).toEqual(plain.nodes)
    expect(withPorts.houses.map((item) => item.pins)).toEqual(plain.houses.map((item) => item.pins))
    expect(withPorts.nodes.some((node) => node.id.startsWith('port-'))).toBe(false)
    expect(withPorts.bundlePorts).toHaveLength(plain.bundlePorts.length + 1)
  })

  it('图层绘出线口与图纸连线，单线追踪时隐藏', async () => {
    const board = buildHarnessSchematicBoard(fixture(), {
      bundlePorts: [
        { id: 'port-c1', connector: 'c1', name: '主出线', links: ['branch:nb', 'splice:sp1'] },
        { id: 'port-c1-2', connector: 'c1', name: '右出线', side: 'right', offset: 0, links: ['branch:nb'] }
      ]
    })
    const frame = diagramFrameOf(board.bounds)
    const wrapper = mount(HarnessSchematicLayer, { props: { board, frame } })
    expect(wrapper.find('.hsl-bundle-ports').exists()).toBe(true)
    expect(wrapper.findAll('.hsl-port')).toHaveLength(3)
    expect(wrapper.findAll('.hsl-bundle-link')).toHaveLength(3)
    expect(wrapper.html()).toContain('主出线')
    expect(wrapper.html()).toContain('右出线')

    await wrapper.setProps({ selectedNodeKey: 'house:c1' })
    expect(wrapper.findAll('.hsl-port.active')).toHaveLength(2)
    expect(wrapper.findAll('.hsl-bundle-link.active')).toHaveLength(3)

    await wrapper.setProps({ selectedWireId: 'w1' })
    expect(wrapper.find('.hsl-bundle-ports').exists()).toBe(false)
    expect(wrapper.find('.hsl-bundle-links').exists()).toBe(false)
  })

  it('束线图出线口连线在卡片背向目标时也只贴外缘拐行，不接触接插件简图', () => {
    const board = buildHarnessSchematicBoard(fixture(), {
      viewMode: 'bundle',
      positions: {
        'house:c1': { x: 100, y: 320 },
        'branch:nb': { x: 420, y: 320 },
        'house:c2': { x: 700, y: 320 },
        'splice:sp1': { x: 420, y: 620 }
      },
      exits: { 'house:c1': 'left' },
      bundlePorts: [
        { id: 'port-c1', connector: 'c1', name: '主出线', links: ['branch:nb', 'splice:sp1'] },
        { id: 'port-c1-2', connector: 'c1', name: '背面出线', side: 'right', offset: 10, links: ['branch:nb', 'splice:sp1'] }
      ]
    })
    const boxes = board.houses.map((house) => ({
      x1: house.x,
      y1: house.y,
      x2: house.x + house.w,
      y2: house.y + house.h
    }))
    expect(board.bundlePortLinks.length).toBeGreaterThanOrEqual(4)
    for (const link of board.bundlePortLinks) {
      expect(pathTouchesBoxes(link.points, boxes), `${link.id} 接触接插件`).toBe(false)
    }
  })
})
