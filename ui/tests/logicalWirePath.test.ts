/**
 * 显式逻辑导线的物理实现路径推导。
 *
 * 覆盖：孔位绑定 → 导线 → 并接点 → 单向配对反向 → 导线 → 孔位绑定；
 * 孔号映射优先 / 信号名兜底 / 不连通与仅逻辑连接；物理导线直接落器件端口；保险丝端子绑定。
 */
import { describe, expect, it } from 'vitest'

import type {
  ConnectorRow,
  DeviceRow,
  HarnessDoc,
  LogicalWireRow,
  PinRow,
  PowerDoc,
  SpliceRow,
  WireDoc,
  WireRow
} from '../src/api/harness'
import {
  buildPhysicalPathGraph,
  deriveLogicalWirePath,
  deriveLogicalWirePaths,
  logicalWirePathSummary,
  type PhysicalPathHarness
} from '../src/ui/logicalWirePath'

function pin(no: string, signal = '', over: Partial<PinRow> = {}): PinRow {
  return {
    no,
    state: '已用',
    signal,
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
    cavities: 2,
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

function wireDoc(wires: WireRow[], splices: SpliceRow[] = []): WireDoc {
  return {
    wires,
    splices,
    stats: {} as WireDoc['stats'],
    history: []
  }
}

function harnessDoc(
  id: string,
  code: string,
  connectors: ConnectorRow[],
  pins: Array<{ connector: string; pins: PinRow[] }>
): HarnessDoc {
  return {
    id,
    code,
    name: '',
    remark: '',
    drawings: [],
    progress: {} as HarnessDoc['progress'],
    connectors,
    pins: pins.map((item) => ({ connector: item.connector, configs: { 标准: item.pins } }))
  }
}

function device(
  id: string,
  tag: string,
  ports: Array<{ id: string; name?: string; role?: string }>,
  over: Partial<DeviceRow> = {}
): DeviceRow {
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
      ports: ports.map((port) => ({
        id: port.id,
        name: port.name ?? port.id,
        role: port.role ?? ''
      })),
      links: [],
      positions: []
    },
    ...over
  }
}

function emptyPower(): PowerDoc {
  return {
    fuses: [],
    grounds: [],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  }
}

function logical(over: Partial<LogicalWireRow> = {}): LogicalWireRow {
  return {
    id: 'lw-1',
    code: 'L01',
    fromDevice: 'd-k1',
    fromPort: '87a',
    toDevice: 'd-l1',
    toPort: 'L+',
    remark: '',
    ...over
  }
}

/**
 * h1: d-k1.87a → C01.1 → W001 → S1 → W002 → C02.2
 * h2: C04.1 → W003 → C05.2 → d-l1.L+
 * 配对只填在 h1/C02：mate=h-2/c4, pinMap=2-1（单向也能反向推）。
 */
function fixture(options: { pinMap?: string; h1Signal?: string; h2Signal?: string } = {}): {
  harnesses: PhysicalPathHarness[]
  devices: DeviceRow[]
  power: PowerDoc
} {
  const devices = [
    device('d-k1', 'K1', [{ id: '87a', name: '雾灯输出', role: 'out' }]),
    device('d-l1', 'L1', [
      { id: 'L+', name: '正极', role: 'in' },
      { id: 'B-', name: '负极', role: 'ground' }
    ])
  ]
  const h1 = harnessDoc(
    'h-1',
    'HX-0101',
    [
      connector('c-1', 'C01', { deviceId: 'd-k1' }),
      connector('c-2', 'C02', { mate: 'h-2/c-4', pinMap: options.pinMap ?? '2-1' })
    ],
    [
      { connector: 'c-1', pins: [pin('1', 'FOG', { deviceId: 'd-k1', devicePort: '87a' })] },
      {
        connector: 'c-2',
        pins: [pin('1', 'SPARE'), pin('2', options.h1Signal ?? 'DOWN')]
      }
    ]
  )
  const h1Wires = wireDoc(
    [
      wire('w-1', 'W001', { connector: 'c-1', pin: '1' }, { node: 's-1' }),
      wire('w-2', 'W002', { node: 's-1' }, { connector: 'c-2', pin: '2' })
    ],
    [{ id: 's-1', name: 'S1' }]
  )
  const h2 = harnessDoc(
    'h-2',
    'HX-0201',
    [
      connector('c-4', 'C04'),
      connector('c-5', 'C05', { deviceId: 'd-l1' })
    ],
    [
      { connector: 'c-4', pins: [pin('1', options.h2Signal ?? 'LAMP')] },
      {
        connector: 'c-5',
        pins: [pin('1', 'SPARE'), pin('2', 'LAMP-IN', { deviceId: 'd-l1', devicePort: 'L+' })]
      }
    ]
  )
  const h2Wires = wireDoc([
    wire('w-3', 'W003', { connector: 'c-4', pin: '1' }, { connector: 'c-5', pin: '2' })
  ])
  return {
    harnesses: [
      { harness: h1, wires: h1Wires },
      { harness: h2, wires: h2Wires }
    ],
    devices,
    power: emptyPower()
  }
}

describe('逻辑导线物理实现路径', () => {
  it('按绑定 + 物理图推导出导线 / 并接点 / 单向配对，反向也能推', () => {
    const input = fixture()
    const graph = buildPhysicalPathGraph(input)
    const path = deriveLogicalWirePath(logical(), graph)

    expect(path.status).toBe('complete')
    expect(path.wireCount).toBe(3)
    expect(path.spliceCount).toBe(1)
    expect(path.mateCount).toBe(1)
    expect(path.harnessIds).toEqual(['h-1', 'h-2'])
    expect(path.steps.map((step) => step.kind)).toEqual([
      'port',
      'pin',
      'wire',
      'splice',
      'wire',
      'pin',
      'mate',
      'pin',
      'wire',
      'pin',
      'port'
    ])
    const labels = path.steps.map((step) => step.label).join(' → ')
    expect(labels).toContain('K1.87a')
    expect(labels).toContain('HX-0101.C01.1')
    expect(labels).toContain('导线 W001')
    expect(labels).toContain('并接点 S1')
    expect(labels).toContain('导线 W002')
    expect(labels).toContain('HX-0101.C02.2')
    expect(labels).toContain('配对 HX-0101.C02.2 ↔ HX-0201.C04.1')
    expect(labels).toContain('导线 W003')
    expect(labels).toContain('HX-0201.C05.2')
    expect(labels.endsWith('L1.L+')).toBe(true)
    expect(path.steps.find((step) => step.kind === 'mate')?.detail).toContain('按孔号映射')
    expect(logicalWirePathSummary(path)).toBe(
      '物理贯通 · 3 根导线 · 1 个并接点 · 1 对配对 · 跨 2 条线束'
    )

    // 只有 h1/C02 填了配对，从终点往起点反推也必须贯通。
    const reverse = deriveLogicalWirePath(
      logical({ fromDevice: 'd-l1', fromPort: 'L+', toDevice: 'd-k1', toPort: '87a' }),
      graph
    )
    expect(reverse.status).toBe('complete')
    expect(reverse.steps[0].label).toBe('L1.L+')
    expect(reverse.steps[reverse.steps.length - 1].label).toBe('K1.87a')
    const mate = reverse.steps.find((step) => step.kind === 'mate')
    expect(mate?.label).toBe('配对 HX-0201.C04.1 ↔ HX-0101.C02.2')
  })

  it('没有孔号映射时按同信号名的已用孔配对', () => {
    const input = fixture({ pinMap: '', h1Signal: 'DOWN', h2Signal: 'DOWN' })
    const path = deriveLogicalWirePath(logical(), buildPhysicalPathGraph(input))
    expect(path.status).toBe('complete')
    expect(path.mateCount).toBe(1)
    expect(path.steps.find((step) => step.kind === 'mate')?.detail).toContain('按信号名匹配')
  })

  it('两端都有物理连接但信号 / 映射对不上：标为物理不连通并说明原因', () => {
    const input = fixture({ pinMap: '', h1Signal: 'DOWN', h2Signal: 'OTHER' })
    const path = deriveLogicalWirePath(logical(), buildPhysicalPathGraph(input))
    expect(path.status).toBe('partial')
    expect(path.steps).toEqual([])
    expect(path.notes.join('\n')).toContain('物理图里不连通')
    expect(logicalWirePathSummary(path)).toBe('物理图不连通')
  })

  it('端口没绑任何孔位 / 导线：标为仅逻辑连接并分别指出缺哪一端', () => {
    const input = fixture()
    const path = deriveLogicalWirePath(
      logical({ fromDevice: 'd-k1', fromPort: '87a', toDevice: 'd-l1', toPort: 'B-' }),
      buildPhysicalPathGraph(input)
    )
    expect(path.status).toBe('logical')
    expect(path.steps).toEqual([])
    expect(path.notes.join('\n')).toContain('终点 L1.B- 没有绑定物理孔位')
    expect(logicalWirePathSummary(path)).toBe('仅逻辑连接')
  })

  it('物理导线可以直接落在器件端口上，不要求经过接插件孔位', () => {
    const devices = [
      device('d-a', 'A', [{ id: 'B+', role: 'out' }]),
      device('d-b', 'B', [{ id: 'L+', role: 'in' }])
    ]
    const h = harnessDoc('h-1', 'HX-0101', [], [])
    const wires = wireDoc([wire('w-1', 'W001', { node: 'port:d-a:B+' }, { node: 'port:d-b:L+' })])
    const graph = buildPhysicalPathGraph({
      devices,
      harnesses: [{ harness: h, wires }],
      power: emptyPower()
    })
    const path = deriveLogicalWirePath(
      logical({ fromDevice: 'd-a', fromPort: 'B+', toDevice: 'd-b', toPort: 'L+' }),
      graph
    )
    expect(path.status).toBe('complete')
    expect(path.wireCount).toBe(1)
    expect(path.steps.map((step) => step.kind)).toEqual(['port', 'wire', 'port'])
    expect(path.steps[1].detail).toContain('A.B+ → B.L+')
  })

  it('保险丝器件端口经 fuse-device-port 绑定和孔位 fuse 绑定进入物理导线', () => {
    const devices = [
      device(
        'd-fuse',
        'F1',
        [
          { id: 'IN', role: 'in' },
          { id: 'OUT', role: 'out' }
        ],
        { functional: { kind: 'fuse', fuseId: 'f-1', ports: [
          { id: 'IN', name: 'IN', role: 'in' },
          { id: 'OUT', name: 'OUT', role: 'out' }
        ], links: [], positions: [] } }
      ),
      device('d-lamp', 'L1', [{ id: 'L+', role: 'in' }])
    ]
    const harness = harnessDoc(
      'h-1',
      'HX-0101',
      [connector('c-1', 'C01')],
      [
        {
          connector: 'c-1',
          pins: [
            pin('1', 'FUSE-OUT', { kind: '电源', fuse: 'f-1', fuseTerminal: 'OUT' }),
            pin('2', 'LAMP', { deviceId: 'd-lamp', devicePort: 'L+' })
          ]
        }
      ]
    )
    const power = emptyPower()
    power.fuses.push({
      fuse: {
        id: 'f-1',
        code: 'F01',
        ratingMa: 10000,
        kind: '片式',
        upstream: 'BAT',
        place: '',
        remark: ''
      },
      members: [],
      loadMa: 0,
      chain: [],
      sourceText: '',
      overload: false
    })
    const wires = wireDoc([
      wire('w-1', 'W010', { connector: 'c-1', pin: '1' }, { connector: 'c-1', pin: '2' })
    ])
    const path = deriveLogicalWirePath(
      logical({ fromDevice: 'd-fuse', fromPort: 'OUT', toDevice: 'd-lamp', toPort: 'L+' }),
      buildPhysicalPathGraph({
        devices,
        harnesses: [{ harness, wires }],
        power
      })
    )
    expect(path.status).toBe('complete')
    expect(path.wireCount).toBe(1)
    expect(path.steps.map((step) => step.kind)).toEqual([
      'port',
      'fuse',
      'pin',
      'wire',
      'pin',
      'port'
    ])
    expect(path.steps[1].label).toBe('保险丝 F01 OUT')
  })

  it('批量推导保持输入顺序，空行只返回仅逻辑连接不抛错', () => {
    const graph = buildPhysicalPathGraph(fixture())
    const paths = deriveLogicalWirePaths(
      [logical({ id: 'lw-1' }), logical({ id: '', code: '', fromDevice: '', fromPort: '' })],
      graph
    )
    expect(paths.map((item) => item.status)).toEqual(['complete', 'logical'])
    expect(paths[1].notes).toContain('起点或终点还没选完器件端口')
  })
})
