import { describe, expect, it } from 'vitest'

import type { DeviceRow, HarnessDoc, PowerDoc, WireDoc } from '../src/api/harness'
import { buildBoardModel } from '../src/ui/schematicBoard'
import { searchBoard } from '../src/ui/boardSearch'
import {
  minimapFrame,
  minimapToWorld,
  panToCenter,
  viewportWorldRect,
  worldToMinimap
} from '../src/ui/boardMinimap'
import {
  applyLayoutTemplate,
  createLayoutTemplate,
  layoutTemplatePayload,
  normalizeLayoutTemplates,
  parseLayoutTemplatesJson
} from '../src/ui/boardLayoutTemplates'
import { clampMenuPosition } from '../src/ui/boardMenu'
import { autoBoardLayout } from '../src/ui/schematicBoardAuto'

function pin(no: string, signal: string) {
  return {
    no,
    state: '已用',
    signal,
    code: '',
    desc: `${signal} 功能`,
    descSrc: '',
    kind: '信号',
    dir: '',
    currentMa: null,
    wire: 75,
    terminal: '',
    fuse: '',
    ground: '',
    remark: ''
  }
}

const harness: HarnessDoc = {
  id: 'h-0001',
  code: 'HX-0102',
  name: '右风道线束',
  remark: '',
  drawings: [],
  progress: {} as HarnessDoc['progress'],
  connectors: [
    { id: 'c-0001', code: 'CN1', name: '主插头', deviceId: 'd-0001', role: '插头', model: 'DJ7081', cavities: 1, mate: '', pinMap: '', sheets: [], remark: '' },
    { id: 'c-0002', code: 'CN6A', name: '鼓风机插头', deviceId: 'd-0002', role: '插座', model: 'DJ7041', cavities: 1, mate: '', pinMap: '', sheets: [], remark: '' }
  ],
  pins: [
    { connector: 'c-0001', configs: { 标准: [pin('1', 'KL30')] } },
    { connector: 'c-0002', configs: { 标准: [pin('1', 'BLW+')] } }
  ]
}

const wires: WireDoc = {
  wires: [
    { id: 'w-0001', no: 'W01', fromConnector: 'c-0001', fromPin: '1', fromNode: '', toConnector: '', toPin: '', toNode: 'n-0011', wire: 100, color: '红', color2: '', lengthMm: 350, lengthSrc: '实测', group: '', segments: [], remark: '' },
    { id: 'w-0002', no: 'W02', fromConnector: '', fromPin: '', fromNode: 'n-0011', toConnector: 'c-0002', toPin: '1', toNode: '', wire: 75, color: '红', color2: '白', lengthMm: 500, lengthSrc: '实测', group: '', segments: [], remark: '' }
  ],
  splices: [{ id: 'n-0011', name: 'J1' }],
  stats: { total: 2, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
  history: []
}

const power: PowerDoc = {
  fuses: [],
  grounds: [],
  barePower: [],
  bareGround: [],
  problems: [],
  notes: [],
  unreadable: []
}

const devices: DeviceRow[] = [
  { id: 'd-0001', tag: 'A1', name: '控制器', category: '', systemTag: '', location: '', coord: '', remark: '' },
  { id: 'd-0002', tag: 'M1', name: '鼓风机', category: '', systemTag: '', location: '', coord: '', remark: '' }
]

const model = buildBoardModel({ harness, wires, power, devices })

describe('boardSearch 搜索与定位', () => {
  it('按接插件编号、孔位信号、线号、网络都能搜到', () => {
    expect(searchBoard(model, 'CN1')[0]).toMatchObject({ kind: 'node', label: 'CN1' })
    expect(searchBoard(model, 'KL30').some((hit) => hit.kind === 'pin' && hit.label === 'CN1.1')).toBe(true)
    expect(searchBoard(model, 'W01')[0]).toMatchObject({ kind: 'wire', id: 'w-0001' })
    expect(searchBoard(model, 'J1').some((hit) => hit.kind === 'net')).toBe(true)
  })

  it('支持空格多关键词，空查询不返回结果', () => {
    expect(searchBoard(model, 'CN1 主插头').some((hit) => hit.id === 'conn:c-0001')).toBe(true)
    expect(searchBoard(model, '   ')).toEqual([])
    expect(searchBoard(model, '不存在的代号')).toEqual([])
  })
})

describe('boardMinimap 小地图换算', () => {
  it('世界点与小地图点可来回换算', () => {
    const frame = minimapFrame({ width: 1000, height: 500 }, { width: 176, height: 116 }, 6)
    const mini = worldToMinimap({ x: 250, y: 120 }, frame)
    const world = minimapToWorld(mini, frame)
    expect(world.x).toBeCloseTo(250, 5)
    expect(world.y).toBeCloseTo(120, 5)
  })

  it('视口矩形按 pan / zoom 换算，点击居中的 pan 让世界点落在舞台中心', () => {
    const world = viewportWorldRect({ x: 100, y: 50 }, 2, { w: 800, h: 600 })
    expect(world).toEqual({ x: -50, y: -25, width: 400, height: 300 })
    expect(panToCenter({ x: 100, y: 80 }, 2, { w: 800, h: 600 })).toEqual({ x: 200, y: 140 })
  })
})

describe('boardLayoutTemplates 版面模板', () => {
  it('保存当前坐标，套用时按 key 或类型+编号匹配，未匹配的保留原位', () => {
    const positions = Object.fromEntries(model.nodes.map((node, i) => [node.key, { x: i * 200, y: 100 }]))
    const template = createLayoutTemplate(model, 'sheet', positions, '标准版面', '2026-01-01T00:00:00.000Z', 'tpl-1')
    expect(template.entries).toHaveLength(model.nodes.length)
    expect(template.name).toBe('标准版面')

    // 另一个线束：所有 key 都变了，但 kind + code 仍能匹配
    const renamed = {
      ...model,
      nodes: model.nodes.map((node) => ({ ...node, key: `other:${node.key}` }))
    }
    const fallback = Object.fromEntries(renamed.nodes.map((node) => [node.key, { x: 1, y: 2 }]))
    const result = applyLayoutTemplate(renamed, template, fallback)
    expect(result.matched).toBe(model.nodes.length)
    expect(result.positions[renamed.nodes[0].key]).toEqual({ x: 0, y: 100 })
  })

  it('跨视图套用：未匹配的元件按目标视图（四区模块 / 泳道）自动兜底，而不是退回模板来源视图', () => {
    const positions = Object.fromEntries(model.nodes.map((node, i) => [node.key, { x: i * 200, y: 100 }]))
    const template = createLayoutTemplate(model, 'sheet', positions, '标准版面', '2026-01-01T00:00:00.000Z', 'tpl-cross')
    const partial = { ...template, entries: template.entries.slice(0, 1) }
    const fallback = { [model.nodes[0].key]: { x: 777, y: 888 } }
    const blocksAuto = autoBoardLayout(model, 'blocks')
    const result = applyLayoutTemplate(model, partial, fallback, 'blocks')
    expect(result.positions[model.nodes[0].key]).toEqual({ x: 0, y: 100 })
    expect(result.positions[model.nodes[1].key]).toEqual(blocksAuto[model.nodes[1].key])
  })

  it('导入导出与清洗：坏条目丢弃，空文件报错', () => {
    const positions = Object.fromEntries(model.nodes.map((node) => [node.key, { x: 10, y: 20 }]))
    const template = createLayoutTemplate(model, 'blocks', positions, ' 封面 ', '2026-01-01T00:00:00.000Z', 'tpl-a')
    const parsed = parseLayoutTemplatesJson(layoutTemplatePayload([template]))
    expect(parsed).toHaveLength(1)
    expect(parsed[0].name).toBe('封面')
    expect(parsed[0].view).toBe('blocks')
    expect(normalizeLayoutTemplates([{ name: '坏', view: 'sheet', entries: [{ key: 'x', x: 'NaN', y: 1 }] }])).toEqual([])
    expect(() => parseLayoutTemplatesJson('not json')).toThrow('不是有效的 JSON')
    expect(() => parseLayoutTemplatesJson('{"templates":[]}')).toThrow('没有可用的版面模板')
  })
})

describe('boardMenu 菜单摆位', () => {
  it('靠近窗口边缘时往回收，不超出视口', () => {
    expect(clampMenuPosition(990, 790, 172, 100, 1000, 800)).toEqual({ x: 824, y: 696 })
    expect(clampMenuPosition(20, 30, 172, 100, 1000, 800)).toEqual({ x: 20, y: 30 })
  })
})