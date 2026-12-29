import { describe, expect, it } from 'vitest'

import type { DeviceRow, HarnessDoc, PowerDoc, WireDoc } from '../src/api/harness'
import { buildBoardModel } from '../src/ui/schematicBoard'
import { autoBoardLayout, buildBoardGeometry } from '../src/ui/schematicBoardLayout'

const pin = (no: string, over: Record<string, unknown> = {}) => ({
  no, state: '已用', signal: '', code: '', desc: '', descSrc: '', kind: '信号', dir: '',
  currentMa: null, wire: 75, terminal: '', fuse: '', ground: '', remark: '', ...over
})

describe('A3 原理图显式电源边', () => {
  it('保险丝 upstreamPort 绑了孔位时，从孔位接插件画 supply 边到保险丝', () => {
    const harness: HarnessDoc = {
      id: 'h-1', code: 'HX-1', name: '电源边', remark: '', drawings: [],
      progress: { connectors: 2, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [
        { id: 'c-1', code: 'X1', name: '电池插头', deviceId: 'd-src', role: '插头', model: 'M1', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' },
        { id: 'c-2', code: 'X2', name: '下游插头', deviceId: '', role: '插头', model: 'M2', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' }
      ],
      pins: [
        { connector: 'c-1', configs: { 标准: [pin('1', { signal: 'KL30', kind: '电源', fuse: 'f-1', fuseTerminal: 'IN', deviceId: 'd-src', devicePort: 'B+' })] } },
        { connector: 'c-2', configs: { 标准: [pin('1', { signal: 'LOAD' })] } }
      ]
    }
    const wires: WireDoc = {
      wires: [
        { id: 'w-1', no: 'W01', fromConnector: 'c-1', fromPin: '1', fromNode: '', toConnector: 'c-2', toPin: '1', toNode: '', wire: 75, color: '红', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' }
      ],
      splices: [], stats: { total: 1, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 }, history: []
    }
    const power: PowerDoc = {
      fuses: [{ fuse: { id: 'f-1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: '', upstreamPort: 'd-src:B+', place: '', remark: '' }, members: [], loadMa: 0, chain: [], sourceText: '未填', overload: false }],
      grounds: [], boxes: [], barePower: [], bareGround: [], problems: [], notes: [], unreadable: []
    }
    const devices: DeviceRow[] = [{
      id: 'd-src', tag: 'BAT1', name: '蓄电池', category: '电源', systemTag: '', location: '', coord: '', remark: '',
      functional: { kind: 'source', ports: [{ id: 'B+', name: '正极', role: 'supply' }], links: [], positions: [] }
    }]
    const board = buildBoardModel({ harness, wires, power, devices })
    const edge = board.links.find((link) => link.id === 'supply-src:f-1')
    expect(edge?.kind).toBe('supply')
    expect(edge?.from.nodeKey).toBe('conn:c-1')
    expect(edge?.from.pin).toBe('1')
    expect(edge?.to.nodeKey).toBe('fuse:f-1')
    expect(edge?.label).toContain('BAT1.B+')
    const fuseNode = board.nodes.find((node) => node.key === 'fuse:f-1')
    expect(fuseNode?.name).toContain('BAT1.B+')
  })

  it('保险丝器件按 fuseId 落到电源页保险丝节点，不再按位号字符串匹配', () => {
    const harness: HarnessDoc = {
      id: 'h-2', code: 'HX-2', name: '保险丝绑定', remark: '', drawings: [],
      progress: { connectors: 2, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [
        { id: 'c-1', code: 'X1', name: '电源插头', deviceId: 'd-src', role: '插头', model: 'M1', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' },
        { id: 'c-2', code: 'X2', name: '负载插头', deviceId: 'd-load', role: '插头', model: 'M2', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' }
      ],
      pins: [
        { connector: 'c-1', configs: { 标准: [pin('1', { signal: 'KL30', kind: '电源', deviceId: 'd-src', devicePort: 'B+' })] } },
        { connector: 'c-2', configs: { 标准: [pin('1', { signal: 'LOAD', deviceId: 'd-load', devicePort: 'PWR' })] } }
      ]
    }
    const wires: WireDoc = {
      wires: [],
      splices: [], stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 }, history: []
    }
    const power: PowerDoc = {
      fuses: [{ fuse: { id: 'f-1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', remark: '' }, members: [], loadMa: 0, chain: ['F01'], sourceText: '常电 BAT', overload: false }],
      grounds: [], boxes: [], barePower: [], bareGround: [], problems: [], notes: [], unreadable: []
    }
    const baseDevices: DeviceRow[] = [
      {
        id: 'd-src', tag: 'BAT1', name: '蓄电池', category: '电源', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'source', ports: [{ id: 'B+', name: '正极', role: 'supply' }], links: [], positions: [] }
      },
      {
        id: 'd-fuse', tag: 'FU1', name: '片式保险丝', category: '保险丝', systemTag: '', location: '', coord: '', remark: '',
        functional: {
          kind: 'fuse',
          fuseId: 'f-1',
          ports: [
            { id: 'IN', name: '输入', role: 'in' },
            { id: 'OUT', name: '输出', role: 'out' }
          ],
          links: [],
          positions: []
        }
      },
      {
        id: 'd-load', tag: 'L1', name: '负载', category: '负载', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'load', ports: [{ id: 'PWR', name: '供电输入', role: 'supply' }], links: [], positions: [] }
      }
    ]
    const logicalWires = [
      { id: 'lw-1', code: 'LW1', fromDevice: 'd-src', fromPort: 'B+', toDevice: 'd-fuse', toPort: 'IN', remark: '' },
      { id: 'lw-2', code: 'LW2', fromDevice: 'd-fuse', fromPort: 'OUT', toDevice: 'd-load', toPort: 'PWR', remark: '' }
    ]
    const board = buildBoardModel({ harness, wires, power, devices: baseDevices, logicalWires })
    expect(board.nodes.some((node) => node.key === 'fuse:f-1')).toBe(true)
    const edge1 = board.links.find((link) => link.id === 'logical:lw-1')
    expect(edge1?.from.nodeKey).toBe('conn:c-1')
    expect(edge1?.to.nodeKey).toBe('fuse:f-1')
    const edge2 = board.links.find((link) => link.id === 'logical:lw-2')
    expect(edge2?.from.nodeKey).toBe('fuse:f-1')
    expect(edge2?.to.nodeKey).toBe('conn:c-2')
    expect(board.issues.some((issue) => issue.id === 'logical:lw-1:endpoint')).toBe(false)

    // 同理：位号碰巧等于保险丝编号但未绑定，不应偷偷按字符串匹配
    const wrongTag: DeviceRow[] = baseDevices.map((device) => {
      if (device.id !== 'd-fuse') return device
      const fn = device.functional ?? { kind: '', ports: [], links: [], positions: [] }
      return {
        ...device,
        tag: 'F01',
        functional: {
          kind: 'fuse',
          fuseId: '',
          ports: fn.ports ?? [],
          links: fn.links ?? [],
          positions: fn.positions ?? []
        }
      }
    })
    const unbound = buildBoardModel({ harness, wires, power, devices: wrongTag, logicalWires })
    expect(unbound.links.some((link) => link.id === 'logical:lw-1')).toBe(false)
    const endpointIssue = unbound.issues.find((issue) => issue.id === 'logical:lw-1:endpoint')
    expect(endpointIssue?.detail).toContain('还没绑定电源页保险丝')
  })
})

describe('A3 原理图搭铁点器件绑定', () => {
  it('搭铁点器件按 groundId 落到电源页接地点节点，逻辑导线端点可解析', () => {
    const harness: HarnessDoc = {
      id: 'h-g', code: 'HX-G', name: '搭铁绑定', remark: '', drawings: [],
      progress: { connectors: 1, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [
        { id: 'c-1', code: 'X1', name: '负载插头', deviceId: 'd-load', role: '插头', model: 'M1', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' }
      ],
      pins: [
        { connector: 'c-1', configs: { 标准: [pin('1', { signal: 'GND', kind: '接地', deviceId: 'd-load', devicePort: 'GND' })] } }
      ]
    }
    const wires: WireDoc = {
      wires: [], splices: [], stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 }, history: []
    }
    const power: PowerDoc = {
      fuses: [],
      grounds: [{ ground: { id: 'gp-1', code: 'G1', place: '左塔', kind: '车身搭铁', mount: '螺栓', remark: '' }, members: [] }],
      boxes: [], barePower: [], bareGround: [], problems: [], notes: [], unreadable: []
    }
    const devices: DeviceRow[] = [
      {
        id: 'd-load', tag: 'L1', name: '负载', category: '负载', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'load', ports: [{ id: 'GND', name: '搭铁', role: 'ground' }], links: [], positions: [] }
      },
      {
        id: 'd-g', tag: 'G1', name: '搭铁点', category: '电源', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'ground', groundId: 'gp-1', ports: [{ id: 'GND', name: '搭铁', role: 'ground' }], links: [], positions: [] }
      }
    ]
    const logicalWires = [
      { id: 'lw-g', code: 'LWG', fromDevice: 'd-load', fromPort: 'GND', toDevice: 'd-g', toPort: 'GND', remark: '' }
    ]
    const board = buildBoardModel({ harness, wires, power, devices, logicalWires })
    expect(board.nodes.some((node) => node.key === 'ground:gp-1')).toBe(true)
    const edge = board.links.find((link) => link.id === 'logical:lw-g')
    expect(edge?.from.nodeKey).toBe('conn:c-1')
    expect(edge?.to.nodeKey).toBe('ground:gp-1')
    expect(board.issues.some((issue) => issue.id === 'logical:lw-g:endpoint')).toBe(false)
    expect(board.issues.some((issue) => issue.id === 'func:d-g:port:GND')).toBe(false)
  })
})

describe('A3 无接插件独立器件', () => {
  it('没有接插件时，绑定功能的器件直接上板，显式逻辑导线可画且不报端点悬空', () => {
    const harness: HarnessDoc = {
      id: 'h-dev', code: 'HX-DEV', name: '无插头逻辑', remark: '', drawings: [],
      progress: { connectors: 0, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [], pins: []
    }
    const wires: WireDoc = {
      wires: [], splices: [], stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 }, history: []
    }
    const power: PowerDoc = {
      fuses: [], grounds: [], boxes: [], barePower: [], bareGround: [], problems: [], notes: [], unreadable: []
    }
    const devices: DeviceRow[] = [
      {
        id: 'd-src', tag: 'BAT1', name: '蓄电池', category: '电源', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'source', ports: [{ id: 'B+', name: '正极', role: 'supply' }], links: [], positions: [] }
      },
      {
        id: 'd-load', tag: 'M1', name: '起动机', category: '电机', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'load', ports: [{ id: 'PWR', name: '供电', role: 'supply' }], links: [], positions: [] }
      }
    ]
    const logicalWires = [
      { id: 'lw-dev', code: 'LW1', fromDevice: 'd-src', fromPort: 'B+', toDevice: 'd-load', toPort: 'PWR', remark: '' }
    ]
    const board = buildBoardModel({ harness, wires, power, devices, logicalWires })
    expect(board.nodes.some((node) => node.key === 'device:d-src' && node.kind === 'device')).toBe(true)
    expect(board.nodes.some((node) => node.key === 'device:d-load' && node.kind === 'device')).toBe(true)
    const edge = board.links.find((link) => link.id === 'logical:lw-dev')
    expect(edge?.from).toEqual({ nodeKey: 'device:d-src', pin: 'B+' })
    expect(edge?.to).toEqual({ nodeKey: 'device:d-load', pin: 'PWR' })
    expect(board.issues.some((issue) => issue.id === 'logical:lw-dev:endpoint')).toBe(false)
    for (const view of ['sheet', 'blocks', 'lanes'] as const) {
      const positions = autoBoardLayout(board, view)
      const geometry = buildBoardGeometry(board, positions, view)
      const edge = geometry.wires.find((item) => item.key === 'link:logical:lw-dev')
      expect(edge, `${view} 应画出逻辑导线`).toBeTruthy()
      expect(edge!.points.every((pt) => Number.isFinite(pt.x) && Number.isFinite(pt.y))).toBe(true)
    }
  })

  it('另一端口器件缺失时，端点提示可定位到已上板的独立器件', () => {
    const harness: HarnessDoc = {
      id: 'h-host', code: 'HX-HOST', name: '挂接插件器件', remark: '', drawings: [],
      progress: { connectors: 0, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [],
      pins: []
    }
    const wires: WireDoc = {
      wires: [], splices: [], stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 }, history: []
    }
    const power: PowerDoc = {
      fuses: [], grounds: [], boxes: [], barePower: [], bareGround: [], problems: [], notes: [], unreadable: []
    }
    const devices: DeviceRow[] = [
      {
        id: 'd-src', tag: 'BAT1', name: '蓄电池', category: '电源', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'source', ports: [{ id: 'B+', name: '正极', role: 'supply' }], links: [], positions: [] }
      }
    ]
    const logicalWires = [
      { id: 'lw-orphan', code: 'LW9', fromDevice: 'd-src', fromPort: 'B+', toDevice: 'd-gone', toPort: 'X', remark: '' }
    ]
    const board = buildBoardModel({ harness, wires, power, devices, logicalWires })
    expect(board.nodes.some((node) => node.key === 'device:d-src')).toBe(true)
    const issue = board.issues.find((item) => item.id === 'logical:lw-orphan:endpoint')
    expect(issue?.target).toBe('device:d-src')
  })
})
