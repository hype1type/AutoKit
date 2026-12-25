import { describe, expect, it } from 'vitest'

import type { DeviceRow, HarnessDoc, PowerDoc, WireDoc } from '../src/api/harness'
import { buildBoardModel } from '../src/ui/schematicBoard'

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
})
