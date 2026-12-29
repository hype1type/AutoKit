import { describe, expect, it } from 'vitest'

import type { DeviceRow, HarnessDoc, PinRow, PowerDoc, WireDoc, WireRow } from '../src/api/harness'
import { buildElectricalModel } from '../src/ui/electricalModel'
import { buildDeviceCircuit } from '../src/ui/deviceCircuit'
import { buildDeviceInternalLinks, buildEndpointBindings } from '../src/ui/circuitBindings'

function pin(no: string, over: Record<string, unknown> = {}): PinRow {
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
    ground: '',
    remark: '',
    ...over
  } as PinRow
}

function fixture() {
  const harness: HarnessDoc = {
    id: 'h-1',
    code: 'HX-01',
    name: '端点绑定测试',
    remark: '',
    drawings: [],
    progress: { connectors: 1, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
    connectors: [
      {
        id: 'c1',
        code: 'X1',
        name: '测试插头',
        deviceId: '',
        role: '插头',
        model: '',
        cavities: 7,
        mate: '',
        pinMap: '',
        sheets: [],
        remark: ''
      }
    ],
    pins: [
      {
        connector: 'c1',
        configs: {
          标准: [
            pin('1', { signal: 'SW_IN', deviceId: 'd-sw', devicePort: '1' }),
            pin('2', { signal: 'MISSING_DEV', deviceId: 'd-missing', devicePort: '1' }),
            pin('3', { signal: 'MISSING_PORT', deviceId: 'd-sw', devicePort: '99' }),
            pin('4', { signal: 'FUSE_OUT', fuse: 'f1' }),
            pin('5', { signal: 'MISSING_FUSE', fuse: 'f-missing' }),
            pin('6', { signal: 'GND', ground: 'g1' }),
            pin('7', { signal: 'MISSING_GND', ground: 'g-missing' })
          ]
        }
      }
    ]
  }
  const power: PowerDoc = {
    fuses: [
      {
        fuse: { id: 'f1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: '', slot: '', remark: '' },
        members: [],
        loadMa: 0,
        chain: ['F01'],
        sourceText: 'BAT',
        overload: false
      }
    ],
    grounds: [
      { ground: { id: 'g1', code: 'G1', place: '左前', kind: '车身搭铁', mount: '螺栓', remark: '' }, members: [] }
    ],
    boxes: [],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  }
  const devices: DeviceRow[] = [
    {
      id: 'd-sw',
      tag: 'S1',
      name: '开关',
      category: '开关',
      systemTag: '',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'switch',
        ports: [
          { id: '1', name: '公共', role: 'common' },
          { id: '2', name: '近光', role: 'out' },
          { id: '3', name: '远光', role: 'out' }
        ],
        links: [],
        positions: [
          { id: 'p1', name: '近光档', closed: [['1', '2'], ['1', '99']] },
          { id: 'p2', name: '远光档', closed: [['1', '3']] }
        ]
      }
    },
    {
      id: 'd-fuse',
      tag: 'FU1',
      name: '保险丝',
      category: '保险丝',
      systemTag: '',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'fuse',
        fuseId: 'f1',
        ports: [
          { id: 'IN', name: '输入', role: 'in' },
          { id: 'OUT', name: '输出', role: 'out' }
        ],
        links: [],
        positions: []
      }
    },
    {
      id: 'd-ground',
      tag: 'G1D',
      name: '搭铁点',
      category: '搭铁',
      systemTag: '',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'ground',
        groundId: 'g1',
        ports: [{ id: 'GND', name: '搭铁', role: 'ground' }],
        links: [],
        positions: []
      }
    },
    {
      id: 'd-relay',
      tag: 'K1',
      name: '继电器',
      category: '继电器',
      systemTag: '',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'relay',
        ports: [
          { id: '86', name: '线圈+', role: 'coil+' },
          { id: '85', name: '线圈-', role: 'coil-' },
          { id: '30', name: '公共端', role: 'common' },
          { id: '87', name: '常开', role: 'no' },
          { id: '87a', name: '常闭', role: 'nc' }
        ],
        links: [{ id: 'K1', coilA: '86', coilB: '85', common: '30', no: '87', nc: '87a' }],
        positions: []
      }
    }
  ]
  return { harness, power, devices }
}

describe('电路端点绑定', () => {
  it('把孔位绑定到器件端口 / 保险丝 / 搭铁，并标出悬空引用', () => {
    const { harness, power, devices } = fixture()
    const bindings = buildEndpointBindings({ harness, power, devices })

    const pinToPort = bindings.filter((item) => item.kind === 'pin-device-port')
    expect(pinToPort).toHaveLength(3)
    expect(pinToPort.find((item) => item.fromKey === 'pin:c1:1')).toMatchObject({
      toKey: 'port:d-sw:1',
      status: 'bound'
    })
    expect(pinToPort.find((item) => item.fromKey === 'pin:c1:2')).toMatchObject({
      status: 'dangling',
      reason: 'missing-device'
    })
    expect(pinToPort.find((item) => item.fromKey === 'pin:c1:3')).toMatchObject({
      status: 'dangling',
      reason: 'missing-port'
    })

    const pinToFuse = bindings.filter((item) => item.kind === 'pin-fuse')
    expect(pinToFuse.find((item) => item.fromKey === 'pin:c1:4')).toMatchObject({
      toKey: 'fuse:f1:OUT',
      status: 'bound'
    })
    expect(pinToFuse.find((item) => item.fromKey === 'pin:c1:5')).toMatchObject({
      status: 'dangling',
      reason: 'missing-fuse'
    })

    const pinToGround = bindings.filter((item) => item.kind === 'pin-ground')
    expect(pinToGround.find((item) => item.fromKey === 'pin:c1:7')).toMatchObject({
      status: 'dangling',
      reason: 'missing-ground'
    })
    expect(pinToGround.find((item) => item.fromKey === 'pin:c1:6')).toMatchObject({
      toKey: 'ground:g1',
      status: 'bound'
    })

    const fuseDevice = bindings.filter((item) => item.kind === 'fuse-device-port')
    expect(fuseDevice).toHaveLength(2)
    expect(fuseDevice.map((item) => item.toKey)).toEqual(['fuse:f1:IN', 'fuse:f1:OUT'])
    expect(fuseDevice.every((item) => item.status === 'bound')).toBe(true)

    const groundDevice = bindings.filter((item) => item.kind === 'ground-device-port')
    expect(groundDevice).toEqual([
      expect.objectContaining({
        fromKey: 'port:d-ground:GND',
        toKey: 'ground:g1',
        status: 'bound'
      })
    ])
  })

  it('器件内部导通统一带规范化端口 key，并跳过不存在端口的规则', () => {
    const { devices } = fixture()
    const byId = new Map(devices.map((device) => [device.id, buildDeviceInternalLinks(device)]))

    expect(byId.get('d-sw')).toHaveLength(2)
    expect(byId.get('d-sw')![0]).toMatchObject({
      from: '1',
      to: '2',
      fromKey: 'port:d-sw:1',
      toKey: 'port:d-sw:2',
      kind: 'contact'
    })
    expect(byId.get('d-sw')!.some((edge) => edge.to === '99')).toBe(false)

    expect(byId.get('d-fuse')).toMatchObject([
      { from: 'IN', to: 'OUT', fromKey: 'port:d-fuse:IN', toKey: 'port:d-fuse:OUT', kind: 'path' }
    ])
    expect(byId.get('d-relay')).toHaveLength(3)
    expect(byId.get('d-relay')!.map((edge) => edge.kind).sort()).toEqual(['coil', 'contact', 'contact'])
  })

  it('电气模型直接消费同一组绑定与内部边', () => {
    const { harness, power, devices } = fixture()
    const wires: WireDoc = {
      wires: [],
      splices: [],
      stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
      history: []
    }
    const model = buildElectricalModel({ harness, wires, power, devices })

    expect(model.bindings).toEqual(buildEndpointBindings({ harness, power, devices }))
    expect(model.internalLinks).toEqual(devices.flatMap((device) => buildDeviceInternalLinks(device)))

    const netOf = (key: string) => model.nets.find((net) => net.endpoints.some((ep) => ep.key === key))
    expect(netOf('pin:c1:1')?.id).toBe(netOf('port:d-sw:1')?.id)
    expect(netOf('pin:c1:4')?.id).toBe(netOf('fuse:f1:OUT')?.id)
    expect(netOf('port:d-fuse:IN')?.id).toBe(netOf('fuse:f1:IN')?.id)
    expect(netOf('port:d-fuse:OUT')?.id).toBe(netOf('fuse:f1:OUT')?.id)
    expect(netOf('port:d-ground:GND')?.id).toBe(netOf('ground:g1')?.id)

    const titles = buildDeviceCircuit(model).issues.map((issue) => issue.title)
    expect(titles).toContain('孔位绑定指向不存在的器件端口')
    expect(titles).toContain('孔位绑定指向不存在的保险丝')
    expect(titles).toContain('孔位绑定指向不存在的接地点')
    expect(titles).toContain('孔位指向不存在的器件')
  })

  it('物理导线直接落器件端口 / 保险丝端子 / 搭铁点时并到同一套端点网络', () => {
    const { harness, power, devices } = fixture()
    const wireRow = (over: Partial<WireRow>): WireRow => ({
      id: '',
      no: '',
      fromConnector: '',
      fromPin: '',
      fromNode: '',
      toConnector: '',
      toPin: '',
      toNode: '',
      wire: 75,
      color: '',
      color2: '',
      lengthMm: null,
      lengthSrc: '',
      group: '',
      segments: [],
      remark: '',
      ...over
    })
    const wires: WireDoc = {
      wires: [
        wireRow({ id: 'w1', no: 'W1', fromNode: 'port:d-sw:2', toNode: 'fuse:f1:OUT' }),
        wireRow({ id: 'w2', no: 'W2', fromNode: 'port:d-sw:3', toNode: 'gnd:g1' })
      ],
      splices: [],
      stats: { total: 2, noWire: 0, noLength: 2, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
      history: []
    }
    const model = buildElectricalModel({ harness, wires, power, devices })
    const netOf = (key: string) => model.nets.find((net) => net.endpoints.some((ep) => ep.key === key))

    expect(netOf('port:d-sw:2')?.id).toBe(netOf('fuse:f1:OUT')?.id)
    expect(netOf('port:d-sw:3')?.id).toBe(netOf('ground:g1')?.id)
    const fuseNet = netOf('fuse:f1:OUT')
    expect(fuseNet?.wires.map((item) => item.no)).toContain('W1')
    expect(fuseNet?.wires.find((item) => item.no === 'W1')?.to).toBe('F01')
  })
})