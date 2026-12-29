import { describe, expect, it } from 'vitest'

import type {
  ConnectorRow,
  DeviceRow,
  HarnessDoc,
  LogicalWireRow,
  PinRow,
  PowerDoc,
  WireDoc,
  WireRow
} from '../src/api/harness'
import {
  buildPhysicalPathGraph,
  deriveLogicalWirePaths,
  type PhysicalPathHarness
} from '../src/ui/logicalWirePath'
import { buildSchematicProjection } from '../src/ui/schematicProjection'

function pin(no: string, over: Partial<PinRow> = {}): PinRow {
  return {
    no,
    state: '已用',
    signal: '',
    code: '',
    desc: '',
    descSrc: '',
    kind: '信号',
    dir: '',
    currentMa: null,
    wire: 75,
    terminal: '',
    fuse: '',
    fuseTerminal: '',
    ground: '',
    deviceId: '',
    devicePort: '',
    remark: '',
    ...over
  }
}

function connector(id: string, code: string, over: Partial<ConnectorRow> = {}): ConnectorRow {
  return {
    id,
    code,
    name: '',
    deviceId: '',
    role: '',
    model: '',
    cavities: 4,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: '',
    ...over
  }
}

function wire(
  id: string,
  no: string,
  from: { connector?: string; pin?: string; node?: string },
  to: { connector?: string; pin?: string; node?: string }
): WireRow {
  return {
    id,
    no,
    fromConnector: from.connector ?? '',
    fromPin: from.pin ?? '',
    fromNode: from.node ?? '',
    toConnector: to.connector ?? '',
    toPin: to.pin ?? '',
    toNode: to.node ?? '',
    wire: 75,
    color: '',
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments: [],
    remark: ''
  }
}

function harness(
  connectors: ConnectorRow[],
  pinSets: Array<{ connector: string; pins: PinRow[] }>
): HarnessDoc {
  return {
    id: 'h-1',
    code: 'HX-0101',
    name: '',
    remark: '',
    drawings: [],
    progress: {} as HarnessDoc['progress'],
    connectors,
    pins: pinSets.map((item) => ({ connector: item.connector, configs: { 标准: item.pins } }))
  }
}

function device(id: string, tag: string, ports: string[]): DeviceRow {
  return {
    id,
    tag,
    name: '',
    category: '',
    systemTag: '',
    location: '',
    coord: '',
    remark: '',
    functional: {
      kind: 'module',
      ports: ports.map((port) => ({ id: port, name: port, role: '' })),
      links: [],
      positions: []
    }
  }
}

function power(): PowerDoc {
  return {
    fuses: [
      {
        fuse: {
          id: 'f-1',
          code: 'F01',
          ratingMa: 15000,
          kind: '',
          upstream: 'BAT',
          place: '',
          remark: ''
        },
        members: [],
        loadMa: 0,
        chain: [],
        sourceText: '常电 BAT',
        overload: false
      }
    ],
    grounds: [
      {
        ground: { id: 'g-1', code: 'G1', place: '', kind: '', mount: '', remark: '' },
        members: []
      }
    ],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  }
}

function fixture(over: { logicalWires?: LogicalWireRow[] } = {}) {
  const h = harness(
    [connector('c-1', 'CN6A'), connector('c-2', 'CN1')],
    [
      {
        connector: 'c-1',
        pins: [
          pin('1', { signal: 'FOG', kind: '信号', deviceId: 'd-1', devicePort: 'A1' }),
          pin('2', { signal: 'KL30', kind: '电源', fuse: 'f-1', fuseTerminal: 'OUT' }),
          pin('3', { signal: 'GND', kind: '接地', ground: 'g-1' }),
          pin('4', { state: '备用' })
        ]
      },
      {
        connector: 'c-2',
        pins: [pin('1', { signal: 'FOG_IN', deviceId: 'd-2', devicePort: 'B1' })]
      }
    ]
  )
  const wires: WireDoc = {
    wires: [wire('w-1', 'W001', { connector: 'c-1', pin: '1' }, { connector: 'c-2', pin: '1' })],
    splices: [],
    stats: {} as WireDoc['stats'],
    history: []
  }
  const devices = [device('d-1', 'ECU', ['A1']), device('d-2', 'LAMP', ['B1'])]
  const logicalWires = over.logicalWires ?? [
    { id: 'lw-1', code: 'L01', fromDevice: 'd-1', fromPort: 'A1', toDevice: 'd-2', toPort: 'B1', remark: '' }
  ]
  const harnesses: PhysicalPathHarness[] = [{ harness: h, wires }]
  const graph = buildPhysicalPathGraph({ devices, harnesses, power: power() })
  const logicalPaths = deriveLogicalWirePaths(logicalWires, graph)
  return { harness: h, devices, logicalWires, logicalPaths, power: power() }
}

describe('接线图逻辑投影', () => {
  it('每个孔位带绑定小标，完整路径的逻辑导线投到经过的孔位与底部列表', () => {
    const data = fixture()
    const projection = buildSchematicProjection({
      harnessId: 'h-1',
      connectorId: 'c-1',
      harness: data.harness,
      devices: data.devices,
      power: data.power,
      logicalWires: data.logicalWires,
      logicalPaths: data.logicalPaths
    })
    expect(projection).not.toBeNull()
    expect(projection!.pins['1'].marker).toBe('ECU.A1 · L01')
    expect(projection!.pins['1'].associations.map((item) => item.kind)).toEqual(['port', 'logical'])
    expect(projection!.pins['1'].markerDetail).toContain('孔位绑定器件端口')
    expect(projection!.pins['1'].markerDetail).toContain('逻辑导线 L01')
    expect(projection!.pins['2'].associations[0]).toMatchObject({ kind: 'fuse', label: 'F01 OUT' })
    expect(projection!.pins['2'].tone).toBe('fuse')
    expect(projection!.pins['3'].associations[0]).toMatchObject({ kind: 'ground', label: 'G1' })
    expect(projection!.pins['4']).toBeUndefined()

    expect(projection!.logicalWires).toHaveLength(1)
    const lw = projection!.logicalWires[0]
    expect(lw.code).toBe('L01')
    expect(lw.status).toBe('complete')
    expect(lw.hitPins).toEqual(['1'])
    expect(lw.summary).toContain('物理贯通')
    expect(lw.endpoints).toBe('ECU.A1 → LAMP.B1')
    expect(lw.steps.map((step) => step.kind)).toEqual(['port', 'pin', 'wire', 'pin', 'port'])
  })

  it('同一逻辑导线在终点接插件上也会投到对应孔位', () => {
    const data = fixture()
    const projection = buildSchematicProjection({
      harnessId: 'h-1',
      connectorId: 'c-2',
      harness: data.harness,
      devices: data.devices,
      power: data.power,
      logicalWires: data.logicalWires,
      logicalPaths: data.logicalPaths
    })
    expect(projection!.pins['1'].marker).toBe('LAMP.B1 · L01')
    expect(projection!.logicalWires[0].hitPins).toEqual(['1'])
  })

  it('未贯通的逻辑导线只要端点绑在本接插件孔位，也投影出来并保留原因', () => {
    const data = fixture({
      logicalWires: [
        {
          id: 'lw-2',
          code: 'L02',
          fromDevice: 'd-1',
          fromPort: 'A1',
          toDevice: 'd-2',
          toPort: 'Z9',
          remark: ''
        }
      ]
    })
    const projection = buildSchematicProjection({
      harnessId: 'h-1',
      connectorId: 'c-1',
      harness: data.harness,
      devices: data.devices,
      power: data.power,
      logicalWires: data.logicalWires,
      logicalPaths: data.logicalPaths
    })
    expect(projection!.logicalWires).toHaveLength(1)
    const lw = projection!.logicalWires[0]
    expect(lw.status).toBe('logical')
    expect(lw.hitPins).toEqual(['1'])
    expect(lw.notes.join(' ')).toContain('Z9')
    expect(projection!.pins['1'].marker).toContain('L02')
  })

  it('保险丝引用失效时孔位标记为悬空告警，不再当成正常绑定', () => {
    const h = harness(
      [connector('c-1', 'CN6A')],
      [
        {
          connector: 'c-1',
          pins: [pin('1', { kind: '电源', fuse: 'f-missing', fuseTerminal: 'OUT' })]
        }
      ]
    )
    const projection = buildSchematicProjection({
      harnessId: 'h-1',
      connectorId: 'c-1',
      harness: h,
      devices: [],
      power: power(),
      logicalWires: [],
      logicalPaths: []
    })
    expect(projection!.pins['1'].tone).toBe('dangling')
    expect(projection!.pins['1'].associations[0].dangling).toBe(true)
  })

  it('端口 id 带冒号时按 parseDevicePortKey 完整保留；多绑定与逻辑同存时带 +N', () => {
    const h = harness(
      [connector('c-1', 'CN6A')],
      [
        {
          connector: 'c-1',
          pins: [pin('1', { deviceId: 'd-1', devicePort: 'A:B', fuse: 'f-1', fuseTerminal: 'OUT' })]
        }
      ]
    )
    const devices = [device('d-1', 'ECU', ['A:B'])]
    const logicalWires: LogicalWireRow[] = [
      { id: 'lw-1', code: 'L01', fromDevice: 'd-1', fromPort: 'A:B', toDevice: 'd-2', toPort: 'Z9', remark: '' }
    ]
    const p = power()
    const graph = buildPhysicalPathGraph({ devices, harnesses: [{ harness: h, wires: { wires: [], splices: [], stats: {} as WireDoc['stats'], history: [] } }], power: p })
    const logicalPaths = deriveLogicalWirePaths(logicalWires, graph)
    const projection = buildSchematicProjection({
      harnessId: 'h-1',
      connectorId: 'c-1',
      harness: h,
      devices,
      power: p,
      logicalWires,
      logicalPaths
    })
    expect(projection!.pins['1'].associations[0]).toMatchObject({ kind: 'port', label: 'ECU.A:B' })
    expect(projection!.pins['1'].marker).toBe('ECU.A:B +1 · L01')
  })

  it('电源主数据没读出来时不把保险丝 / 搭铁误报成失效', () => {
    const data = fixture()
    const projection = buildSchematicProjection({
      harnessId: 'h-1',
      connectorId: 'c-1',
      harness: data.harness,
      devices: data.devices,
      power: null,
      logicalWires: [],
      logicalPaths: []
    })
    expect(projection!.pins['1'].marker).toBe('ECU.A1')
    expect(projection!.pins['2']).toBeUndefined()
    expect(projection!.pins['3']).toBeUndefined()
  })
})
