import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'

import type { DeviceRow, HarnessDoc, PowerDoc, WireDoc } from '../src/api/harness'
import { buildElectricalModel } from '../src/ui/electricalModel'
import { buildDeviceCircuit } from '../src/ui/deviceCircuit'
import DeviceCircuitView from '../src/components/schematic/DeviceCircuitView.vue'

function pin(no: string, over: Record<string, unknown> = {}) {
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
  }
}

function fixture() {
  const harness: HarnessDoc = {
    id: 'h-1',
    code: 'HX-01',
    name: '器件原理图测试线束',
    remark: '',
    drawings: [],
    progress: { connectors: 5, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
    connectors: [
      { id: 'c-src', code: 'X1', name: '电源插头', deviceId: 'd-src', role: '插头', model: 'M1', cavities: 4, mate: '', pinMap: '', sheets: [], remark: '' },
      { id: 'c-sw', code: 'X2', name: '开关插头', deviceId: 'd-sw', role: '插头', model: 'M2', cavities: 4, mate: '', pinMap: '', sheets: [], remark: '' },
      { id: 'c-load', code: 'X3', name: '灯插头', deviceId: 'd-load', role: '插头', model: 'M3', cavities: 4, mate: '', pinMap: '', sheets: [], remark: '' },
      { id: 'c-relay', code: 'X4', name: '继电器插头', deviceId: 'd-relay', role: '插头', model: 'M4', cavities: 4, mate: '', pinMap: '', sheets: [], remark: '' },
      { id: 'c-diode', code: 'X5', name: '二极管插头', deviceId: 'd-diode', role: '插头', model: 'M5', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' }
    ],
    pins: [
      {
        connector: 'c-src',
        configs: {
          标准: [
            pin('1', { signal: 'KL30', kind: '电源', fuse: 'f-1', deviceId: 'd-src', devicePort: 'B+' }),
            pin('2', { signal: 'GND', kind: '接地', ground: 'g-2', deviceId: 'd-src', devicePort: 'B-' }),
            pin('3', { signal: 'SPARE' })
          ]
        }
      },
      {
        connector: 'c-sw',
        configs: {
          标准: [
            pin('1', { signal: 'SW_IN', deviceId: 'd-sw', devicePort: '1' }),
            pin('2', { signal: 'SW_OUT', deviceId: 'd-sw', devicePort: '2' })
          ]
        }
      },
      {
        connector: 'c-load',
        configs: {
          标准: [
            pin('1', { signal: 'LAMP_P', deviceId: 'd-load', devicePort: '+' }),
            pin('2', { signal: 'LAMP_N', kind: '接地', ground: 'g-1', deviceId: 'd-load', devicePort: '-' })
          ]
        }
      }
    ]
  }
  const wires: WireDoc = {
    wires: [
      { id: 'w-1', no: 'W01', fromConnector: 'c-src', fromPin: '1', fromNode: '', toConnector: 'c-sw', toPin: '1', toNode: '', wire: 75, color: '红', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' },
      { id: 'w-2', no: 'W02', fromConnector: 'c-sw', fromPin: '2', fromNode: '', toConnector: 'c-load', toPin: '1', toNode: '', wire: 75, color: '蓝', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' }
    ],
    splices: [],
    stats: { total: 2, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
    history: []
  }
  const power: PowerDoc = {
    fuses: [
      {
        fuse: { id: 'f-1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: 'b-1', slot: '3', remark: '' },
        members: [],
        loadMa: 0,
        chain: ['F01', '常电 BAT'],
        sourceText: '常电 BAT',
        overload: false
      }
    ],
    grounds: [
      { ground: { id: 'g-1', code: 'G1', place: '左塔', kind: '车身搭铁', mount: '螺栓', remark: '' }, members: [] },
      { ground: { id: 'g-2', code: 'G2', place: '右塔', kind: '车身搭铁', mount: '螺栓', remark: '' }, members: [] }
    ],
    boxes: [{ id: 'b-1', code: 'IP-1', name: '仪表板保险丝盒', supply: 'BAT', remark: '' }],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  }
  const devices: DeviceRow[] = [
    {
      id: 'd-src',
      tag: 'BAT1',
      name: '蓄电池',
      category: '电源',
      systemTag: '电源',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'source',
        ports: [
          { id: 'B+', name: '正极', role: 'supply' },
          { id: 'B-', name: '负极', role: 'ground' }
        ],
        links: [],
        positions: []
      }
    },
    {
      id: 'd-sw',
      tag: 'S1',
      name: '灯光开关',
      category: '开关',
      systemTag: '灯光',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'switch',
        ports: [
          { id: '1', name: '公共端', role: 'common' },
          { id: '2', name: '近光', role: 'out' },
          { id: '3', name: '远光', role: 'out' }
        ],
        links: [],
        positions: [
          { id: 'p1', name: '近光档', closed: [['1', '2']] },
          { id: 'p2', name: '远光档', closed: [['1', '3']] }
        ]
      }
    },
    {
      id: 'd-load',
      tag: 'L1',
      name: '左前灯',
      category: '灯具',
      systemTag: '灯光',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'lamp',
        ports: [
          { id: '+', name: '正极', role: 'supply' },
          { id: '-', name: '负极', role: 'ground' }
        ],
        links: [],
        positions: []
      }
    },
    {
      id: 'd-relay',
      tag: 'K1',
      name: '主继电器',
      category: '继电器',
      systemTag: '灯光',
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
    },
    {
      id: 'd-diode',
      tag: 'D1',
      name: '续流二极管',
      category: '二极管',
      systemTag: '灯光',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'diode',
        ports: [
          { id: 'A', name: '阳极', role: 'anode' },
          { id: 'K', name: '阴极', role: 'cathode' }
        ],
        links: [],
        positions: []
      }
    },
    { id: 'd-ignored', tag: 'X9', name: '未参与器件', category: '', systemTag: '', location: '', coord: '', remark: '' }
  ]
  const electrical = buildElectricalModel({ harness, wires, power, devices })
  return { electrical, devices, harness, wires, power }
}

describe('器件原理图模型', () => {
  it('器件端口成为正式网络节点，孔位绑定把端口并进同一物理网络', () => {
    const { electrical } = fixture()
    const powerNet = electrical.nets.find((net) => net.endpoints.some((ep) => ep.kind === 'devicePort' && ep.devicePort === 'B+'))
    expect(powerNet).toBeTruthy()
    expect(powerNet!.kind).toBe('power')
    const portKeys = powerNet!.endpoints.filter((ep) => ep.kind === 'devicePort').map((ep) => ep.key).sort()
    // 电源 B+ 和开关 1 号端口在同一张网里（W01 + F01 都挂在这张网上）
    expect(portKeys).toEqual(['port:d-src:B+', 'port:d-sw:1'])
    expect(powerNet!.deviceIds).toEqual(expect.arrayContaining(['d-src', 'd-sw']))
    expect(powerNet!.endpoints.some((ep) => ep.kind === 'fuse' && ep.label === 'F01')).toBe(true)

    const groundNet = electrical.nets.find((net) => net.endpoints.some((ep) => ep.kind === 'devicePort' && ep.devicePort === '-'))
    expect(groundNet).toBeTruthy()
    expect(groundNet!.kind).toBe('ground')
    expect(groundNet!.endpoints.some((ep) => ep.kind === 'ground' && ep.label === 'G1')).toBe(true)
  })

  it('电源 → 保险丝 → 开关 → 负载 → 搭铁形成器件端口级连接关系', () => {
    const { electrical } = fixture()
    const circuit = buildDeviceCircuit(electrical)

    expect(circuit.devices.map((d) => d.id)).not.toContain('d-ignored')
    expect(circuit.stats.devices).toBe(5)

    const wireLinks = circuit.links.filter((link) => link.kind === 'wire')
    // 电源 B+ ↔ 开关 1 号（同一物理网络，经过 W01 与 F01）
    expect(
      wireLinks.some(
        (link) =>
          [link.from.key, link.to.key].includes('port:d-src:B+') &&
          [link.from.key, link.to.key].includes('port:d-sw:1')
      )
    ).toBe(true)
    expect(wireLinks.find((link) => link.netLabel === 'F01')!.wires).toContain('W01')

    // 开关 2 号 ↔ 负载正极（W02）
    const switchToLoad = wireLinks.find(
      (link) =>
        [link.from.key, link.to.key].includes('port:d-sw:2') &&
        [link.from.key, link.to.key].includes('port:d-load:+')
    )
    expect(switchToLoad).toBeTruthy()
    expect(switchToLoad!.wires).toContain('W02')

    // 上游电源轨 → 保险丝 IN
    const railLink = circuit.links.find((link) => link.kind === 'supply' && link.to.key === 'fuse:f-1:in')
    expect(railLink).toBeTruthy()
    expect(railLink!.from.label).toBe('常电 BAT')
    expect(railLink!.detail).toContain('10A')
    expect(railLink!.detail).toContain('IP-1 / 3')

    // 保险丝 OUT → 下游端口（开关 1 号、电源 B+）
    const downstreamKeys = circuit.links
      .filter((link) => link.kind === 'supply' && link.from.key === 'fuse:f-1:out')
      .map((link) => link.to.key)
    expect(downstreamKeys).toEqual(expect.arrayContaining(['port:d-sw:1', 'port:d-src:B+']))

    // 负载负极 → 搭铁 G1，电源负极 → 搭铁 G2
    const groundLinks = circuit.links.filter((link) => link.kind === 'ground')
    expect(groundLinks.some((link) => link.from.key === 'port:d-load:-' && link.to.key === 'ground:g-1')).toBe(true)
    expect(groundLinks.some((link) => link.from.key === 'port:d-src:B-' && link.to.key === 'ground:g-2')).toBe(true)

    // 电源轨与搭铁汇总
    expect(circuit.rails).toHaveLength(1)
    expect(circuit.rails[0].label).toBe('常电 BAT')
    expect(circuit.rails[0].fuseIds).toEqual(['f-1'])
    const g1 = circuit.grounds.find((ground) => ground.code === 'G1')
    expect(g1!.uses[0].ports.map((port) => port.label)).toContain('L1.-')
  })

  it('开关档位、继电器线圈/触点、二极管方向作为内部导通规则输出', () => {
    const { electrical } = fixture()
    const circuit = buildDeviceCircuit(electrical)
    const sw = circuit.devices.find((d) => d.id === 'd-sw')!
    expect(sw.internalEdges.map((edge) => `${edge.from}>${edge.to}:${edge.label}`)).toEqual([
      '1>2:近光档：1 ↔ 2',
      '1>3:远光档：1 ↔ 3'
    ])
    const relay = circuit.devices.find((d) => d.id === 'd-relay')!
    const labels = relay.internalEdges.map((edge) => edge.label)
    expect(labels).toContain('线圈 86 ↔ 85')
    expect(labels).toContain('常开 30 ↔ 87')
    expect(labels).toContain('常闭 30 ↔ 87a')
    const diode = circuit.devices.find((d) => d.id === 'd-diode')!
    expect(diode.internalEdges).toHaveLength(1)
    expect(diode.internalEdges[0].label).toContain('A → K')
    const internalLinks = circuit.links.filter((link) => link.kind === 'internal')
    expect(internalLinks.length).toBe(sw.internalEdges.length + relay.internalEdges.length + diode.internalEdges.length)
  })

  it('端口未绑定 / 悬空会给出问题提示，不会静默漏掉', () => {
    const { electrical } = fixture()
    const circuit = buildDeviceCircuit(electrical)
    const sw = circuit.devices.find((d) => d.id === 'd-sw')!
    const port3 = sw.ports.find((port) => port.id === '3')!
    expect(port3.bound).toBe(false)
    expect(port3.connected).toBe(false)
    const unbound = circuit.issues.filter((issue) => issue.title === '端口未绑定孔位')
    expect(unbound.some((issue) => issue.detail.includes('S1.3'))).toBe(true)
    // 未绑定孔的继电器/二极管端口也各有一条提示
    expect(unbound.some((issue) => issue.detail.includes('K1.86'))).toBe(true)
    expect(unbound.some((issue) => issue.detail.includes('D1.A'))).toBe(true)
    // 电源 B- 与负载负极都有搭铁，不应报悬空
    const dangling = circuit.issues.filter((issue) => issue.title === '端口悬空')
    expect(dangling.some((issue) => issue.detail.includes('BAT1.B-'))).toBe(false)
    expect(dangling.some((issue) => issue.detail.includes('L1.-'))).toBe(false)
    // 统计
    expect(circuit.stats.ports).toBe(sw.ports.length + 2 + 2 + 5 + 2)
    expect(circuit.stats.boundPorts).toBe(6) // B+/B-、开关1/2、负载+/-
  })

  it('保险丝 IN / OUT 虚拟端子分成两张网，老数据空端子仍按 OUT', () => {
    const harness: HarnessDoc = {
      id: 'h-fuse',
      code: 'HX-FUSE',
      name: '保险丝端子测试',
      remark: '',
      drawings: [],
      progress: { connectors: 2, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [
        { id: 'c-in', code: 'X1', name: '进线插头', deviceId: '', role: '', model: '', cavities: 1, mate: '', pinMap: '', sheets: [], remark: '' },
        { id: 'c-out', code: 'X2', name: '出线插头', deviceId: '', role: '', model: '', cavities: 1, mate: '', pinMap: '', sheets: [], remark: '' }
      ],
      pins: [
        { connector: 'c-in', configs: { 标准: [pin('1', { signal: 'KL30', kind: '电源', fuse: 'f-1', fuseTerminal: 'IN' })] } },
        { connector: 'c-out', configs: { 标准: [pin('1', { signal: 'KL30_LOAD', kind: '电源', fuse: 'f-1' })] } }
      ]
    }
    const wires: WireDoc = {
      wires: [],
      splices: [],
      stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
      history: []
    }
    const power: PowerDoc = {
      fuses: [
        {
          fuse: { id: 'f-1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: '', slot: '', remark: '' },
          members: [],
          loadMa: 0,
          chain: ['F01', '常电 BAT'],
          sourceText: '常电 BAT',
          overload: false
        }
      ],
      grounds: [],
      boxes: [],
      barePower: [],
      bareGround: [],
      problems: [],
      notes: [],
      unreadable: []
    }
    const electrical = buildElectricalModel({ harness, wires, power, devices: [] })
    const fuse = electrical.fuses[0]
    expect(fuse.inNetIds).toHaveLength(1)
    expect(fuse.netIds).toHaveLength(1)
    expect(fuse.inNetIds[0]).not.toBe(fuse.netIds[0])
    const inNet = electrical.nets.find((net) => net.id === fuse.inNetIds[0])!
    const outNet = electrical.nets.find((net) => net.id === fuse.netIds[0])!
    expect(inNet.endpoints.some((ep) => ep.kind === 'fuse' && ep.terminal === 'IN' && ep.label === 'F01 IN')).toBe(true)
    expect(inNet.endpoints.some((ep) => ep.kind === 'pin' && ep.pin === '1' && ep.connectorId === 'c-in')).toBe(true)
    expect(outNet.endpoints.some((ep) => ep.kind === 'fuse' && ep.terminal === 'OUT' && ep.label === 'F01')).toBe(true)
    expect(outNet.endpoints.some((ep) => ep.kind === 'pin' && ep.connectorId === 'c-out')).toBe(true)
    expect(inNet.endpoints.some((ep) => ep.connectorId === 'c-out')).toBe(false)
    expect(outNet.endpoints.some((ep) => ep.connectorId === 'c-in')).toBe(false)

    const circuit = buildDeviceCircuit(electrical)
    expect(circuit.fuses[0].inPins).toEqual(['X1.1'])
    expect(circuit.fuses[0].downstream[0].pins).toEqual(['X2.1'])
  })

  it('器件级保险丝也有 IN→OUT 内部熔断通路', () => {
    const circuit = buildDeviceCircuit({
      harnessId: 'h-x',
      harnessCode: 'HX-X',
      harnessName: '保险丝测试',
      nets: [],
      connectors: [],
      devices: [
        {
          id: 'd-fuse',
          tag: 'FU1',
          name: '片式保险丝',
          category: '保险丝',
          systemTag: '',
          functional: {
            kind: 'fuse',
            ports: [
              { id: 'IN', name: '输入', role: 'in' },
              { id: 'OUT', name: '输出', role: 'out' }
            ],
            links: [],
            positions: []
          }
        }
      ],
      fuses: [],
      grounds: [],
      boxes: [],
      bindings: [],
      internalLinks: [
        {
          id: 'd-fuse:path:path',
          deviceId: 'd-fuse',
          from: 'IN',
          to: 'OUT',
          fromKey: 'port:d-fuse:IN',
          toKey: 'port:d-fuse:OUT',
          kind: 'path',
          label: 'IN ↔ OUT 熔断通路',
          condition: '正常时导通，过流熔断'
        }
      ]
    })
    const fuse = circuit.devices.find((device) => device.id === 'd-fuse')!
    expect(fuse.functionalLabel).toBe('保险丝 / 熔断器')
    expect(fuse.internalEdges).toHaveLength(1)
    expect(fuse.internalEdges[0]).toMatchObject({ from: 'IN', to: 'OUT', kind: 'path' })
    expect(fuse.internalEdges[0].label).toContain('IN ↔ OUT')
    expect(circuit.links.some((link) => link.kind === 'internal' && link.from.key === 'port:d-fuse:IN')).toBe(true)
  })

  it('配电盒多路馈电把 BAT / IG / ACC 分开，未匹配的不静默并网', () => {
    const harness: HarnessDoc = {
      id: 'h-feed',
      code: 'HX-FEED',
      name: '多路馈电测试',
      remark: '',
      drawings: [],
      progress: { connectors: 0, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [],
      pins: []
    }
    const wires: WireDoc = {
      wires: [],
      splices: [],
      stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
      history: []
    }
    const use = (id: string, code: string, upstream: string, feed?: string) => ({
      fuse: {
        id,
        code,
        ratingMa: 10000,
        kind: '片式',
        upstream,
        place: '',
        boxId: 'b-1',
        feed,
        slot: code.slice(1),
        remark: ''
      },
      members: [],
      loadMa: 0,
      chain: [code],
      sourceText: upstream,
      overload: false
    })
    const power: PowerDoc = {
      fuses: [
        use('f-bat', 'F01', 'BAT'),
        use('f-ig', 'F02', 'IG'),
        use('f-acc', 'F03', 'ACC'),
        use('f-miss', 'F04', 'KL15')
      ],
      grounds: [],
      boxes: [
        {
          id: 'b-1',
          code: 'FB-1',
          name: '前舱配电盒',
          supply: 'BAT',
          feeds: [
            { code: 'BAT', upstream: 'BAT' },
            { code: 'IG', upstream: 'IG' },
            { code: 'ACC', upstream: 'ACC' }
          ],
          remark: ''
        }
      ],
      barePower: [],
      bareGround: [],
      problems: [],
      notes: [],
      unreadable: []
    }
    const electrical = buildElectricalModel({ harness, wires, power, devices: [] })
    expect(electrical.boxes[0].feeds?.map((feed) => feed.code)).toEqual(['BAT', 'IG', 'ACC'])
    expect(electrical.fuses.map((fuse) => fuse.feedCode)).toEqual(['BAT', 'IG', 'ACC', ''])

    const circuit = buildDeviceCircuit(electrical)
    expect(circuit.boxes).toHaveLength(1)
    const box = circuit.boxes[0]
    expect(box.feeds.map((feed) => feed.code)).toEqual(['BAT', 'IG', 'ACC'])
    expect(box.feeds.map((feed) => feed.fuseIds)).toEqual([['f-bat'], ['f-ig'], ['f-acc']])
    expect(box.unmatchedFuseIds).toEqual(['f-miss'])
    // 三路各自在对应电源轨下，F04 没有馈电所以按自己的上游 KL15 单独成轨
    expect(circuit.rails.map((rail) => rail.label).sort()).toEqual(['KL15', '常电 BAT', '点火 IG', '附件 ACC'])
    expect(circuit.rails.find((rail) => rail.label === '点火 IG')!.fuseIds).toEqual(['f-ig'])
    expect(circuit.issues.some((issue) => issue.title === '保险丝对不上盒内馈电')).toBe(true)
  })

  it('跨盒馈电能识别上游保险丝与盒体，不把内部 id 当显示名', () => {
    const harness: HarnessDoc = {
      id: 'h-cross',
      code: 'HX-CROSS',
      name: '跨盒馈电测试',
      remark: '',
      drawings: [],
      progress: { connectors: 0, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [],
      pins: []
    }
    const wires: WireDoc = {
      wires: [],
      splices: [],
      stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
      history: []
    }
    const power: PowerDoc = {
      fuses: [
        {
          fuse: { id: 'f-1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: 'b-1', slot: '1', remark: '' },
          members: [],
          loadMa: 0,
          chain: ['F01', '常电 BAT'],
          sourceText: '常电 BAT',
          overload: false
        },
        {
          fuse: { id: 'f-2', code: 'F02', ratingMa: 10000, kind: '片式', upstream: 'f-1', place: '', boxId: 'b-2', slot: '1', remark: '' },
          members: [],
          loadMa: 0,
          chain: ['F02', 'F01'],
          sourceText: '上游 F01',
          overload: false
        }
      ],
      grounds: [],
      boxes: [
        { id: 'b-1', code: 'FB-1', name: '主配电盒', supply: 'BAT', feeds: [{ code: 'BAT', upstream: 'BAT' }], remark: '' },
        {
          id: 'b-2',
          code: 'FB-2',
          name: '副配电盒',
          supply: 'f-1',
          feeds: [
            { code: 'BAT', upstream: 'f-1' },
            { code: 'IG', upstream: 'b-1' },
            { code: 'ACC', upstream: 'IG' }
          ],
          remark: ''
        }
      ],
      barePower: [],
      bareGround: [],
      problems: [],
      notes: [],
      unreadable: []
    }
    const electrical = buildElectricalModel({ harness, wires, power, devices: [] })
    const circuit = buildDeviceCircuit(electrical)
    const second = circuit.boxes.find((box) => box.id === 'b-2')!
    expect(second.feeds.map((feed) => feed.upstreamLabel)).toEqual([
      '上游保险丝 F01（FB-1）',
      '上游盒体 FB-1',
      '点火 IG'
    ])
    expect(second.feeds[0]).toMatchObject({ upstreamKind: 'fuse', upstreamBoxId: 'b-1', upstreamBoxCode: 'FB-1', upstreamFuseId: 'f-1', upstreamFuseCode: 'F01' })
    expect(second.feeds[1]).toMatchObject({ upstreamKind: 'box', upstreamBoxId: 'b-1', upstreamBoxCode: 'FB-1' })
    expect(second.feeds[0].fuseIds).toEqual(['f-2'])
    const crossRail = circuit.rails.find((rail) => rail.label === '上游保险丝 F01（FB-1）')
    expect(crossRail?.fuseIds).toEqual(['f-2'])
    // 电源链路走的是盒内馈电的实际上一级，而不是保险丝上随手写的上游
    const supplyLink = circuit.links.find(
      (link) => link.kind === 'supply' && link.to.key === 'fuse:f-2:in'
    )
    expect(supplyLink?.from).toMatchObject({ key: 'rail:f-1', label: '上游保险丝 F01（FB-1）' })
    expect(supplyLink?.detail).toContain('FB-2 / 1')
    expect(supplyLink?.detail).toContain('馈电 BAT')
  })

  it('配电盒器件绑定盒体后双向挂上，缺盒/重复绑定给出检查提示', () => {
    const harness: HarnessDoc = {
      id: 'h-bind',
      code: 'HX-BIND',
      name: '绑定测试',
      remark: '',
      drawings: [],
      progress: { connectors: 0, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [],
      pins: []
    }
    const wires: WireDoc = {
      wires: [],
      splices: [],
      stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
      history: []
    }
    const power: PowerDoc = {
      fuses: [],
      grounds: [],
      boxes: [
        { id: 'b-1', code: 'FB-1', name: '主配电盒', supply: 'BAT', feeds: [{ code: 'BAT', upstream: 'BAT' }], remark: '' }
      ],
      barePower: [],
      bareGround: [],
      problems: [],
      notes: [],
      unreadable: []
    }
    const fuseBox = (id: string, tag: string, boxId: string): DeviceRow => ({
      id,
      tag,
      name: '配电盒器件',
      category: '电源',
      systemTag: '',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'fuseBox',
        boxId,
        ports: [{ id: 'IN', name: '进线', role: 'supply' }],
        links: [],
        positions: []
      }
    })

    const bound = buildDeviceCircuit(
      buildElectricalModel({ harness, wires, power, devices: [fuseBox('d-fb', 'KF1', 'b-1')] })
    )
    expect(bound.devices.find((d) => d.id === 'd-fb')?.boundBoxId).toBe('b-1')
    expect(bound.boxes[0]).toMatchObject({ deviceId: 'd-fb', deviceTag: 'KF1' })
    expect(bound.issues.some((issue) => issue.title === '器件绑定的配电盒不存在')).toBe(false)

    const missing = buildDeviceCircuit(
      buildElectricalModel({ harness, wires, power, devices: [fuseBox('d-fb2', 'KF2', 'b-404')] })
    )
    expect(missing.boxes[0].deviceId).toBeUndefined()
    expect(missing.issues.some((issue) => issue.title === '器件绑定的配电盒不存在')).toBe(true)

    const dup = buildDeviceCircuit(
      buildElectricalModel({
        harness,
        wires,
        power,
        devices: [fuseBox('d-a', 'KF1', 'b-1'), fuseBox('d-b', 'KF2', 'b-1')]
      })
    )
    expect(dup.boxes[0].deviceId).toBe('d-a')
    expect(dup.devices.find((d) => d.id === 'd-b')?.boundBoxId).toBeUndefined()
    expect(dup.issues.some((issue) => issue.title === '配电盒被多个器件绑定')).toBe(true)
  })

  it('配电盒器件端口绑定槽位后解析到盒内保险丝，空槽/越界给出检查提示', () => {
    const harness: HarnessDoc = {
      id: 'h-slot',
      code: 'HX-SLOT',
      name: '槽位绑定测试',
      remark: '',
      drawings: [],
      progress: { connectors: 0, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [],
      pins: []
    }
    const wires: WireDoc = {
      wires: [],
      splices: [],
      stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
      history: []
    }
    const power: PowerDoc = {
      fuses: [
        {
          fuse: { id: 'f-1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: 'b-1', slot: '3', feed: 'BAT', remark: '' },
          members: [],
          loadMa: 0,
          chain: [],
          sourceText: '',
          overload: false
        },
        {
          fuse: { id: 'f-2', code: 'F02', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: 'b-1', slot: '5', feed: 'BAT', remark: '' },
          members: [],
          loadMa: 0,
          chain: [],
          sourceText: '',
          overload: false
        }
      ],
      grounds: [],
      boxes: [
        { id: 'b-1', code: 'FB-1', name: '主配电盒', supply: 'BAT', feeds: [{ code: 'BAT', upstream: 'BAT' }], slotCount: 10, remark: '' }
      ],
      barePower: [],
      bareGround: [],
      problems: [],
      notes: [],
      unreadable: []
    }
    const device: DeviceRow = {
      id: 'd-fb',
      tag: 'KF1',
      name: '配电盒器件',
      category: '电源',
      systemTag: '',
      location: '',
      coord: '',
      remark: '',
      functional: {
        kind: 'fuseBox',
        boxId: 'b-1',
        ports: [
          { id: 'P1', name: '进线1', role: 'supply', slot: '3' },
          { id: 'P2', name: '进线2', role: 'supply', slot: '5' },
          { id: 'P3', name: '空槽', role: 'supply', slot: '9' },
          { id: 'P4', name: '越界', role: 'supply', slot: '11' }
        ],
        links: [],
        positions: []
      }
    }
    const circuit = buildDeviceCircuit(buildElectricalModel({ harness, wires, power, devices: [device] }))
    const fb = circuit.devices.find((item) => item.id === 'd-fb')!
    const port = (id: string) => fb.ports.find((item) => item.id === id)!
    expect(port('P1')).toMatchObject({ slot: '3', slotFuseId: 'f-1', slotFuseCode: 'F01', connected: true, bound: false })
    expect(port('P2')).toMatchObject({ slot: '5', slotFuseId: 'f-2', slotFuseCode: 'F02', connected: true })
    expect(port('P3').slotFuseId).toBeUndefined()
    expect(port('P3').connected).toBe(false)
    expect(circuit.boxes[0]).toMatchObject({ deviceId: 'd-fb', deviceTag: 'KF1' })
    const issueText = circuit.issues.map((item) => `${item.title}|${item.detail}`).join('\n')
    expect(issueText).toContain('槽位里没有保险丝')
    expect(issueText).toContain('槽位 9')
    expect(issueText).toContain('槽位超出配电盒范围')
    expect(issueText).toContain('槽位 11')
    // 已绑定槽位的端口不再按「未绑定孔位」重复告警
    const unboundIssues = circuit.issues.filter((item) => item.title === '端口未绑定孔位')
    expect(unboundIssues.every((item) => !item.detail.includes('KF1.P1'))).toBe(true)
    expect(fb.connectedCount).toBe(2)
  })
})

describe('按当前线束筛选器件原理图范围', () => {
  const sourceDevice = (id: string, tag: string): DeviceRow => ({
    id,
    tag,
    name: `设备${tag}`,
    category: '电源',
    systemTag: '',
    location: '',
    coord: '',
    remark: '',
    functional: {
      kind: 'source',
      ports: [
        { id: 'B+', name: '正极', role: 'supply' },
        { id: 'B-', name: '负极', role: 'ground' }
      ],
      links: [],
      positions: []
    }
  })

  const harnessOf = (id: string, code: string, connectorId: string, deviceId: string, fuseId: string, groundId: string): HarnessDoc => ({
    id,
    code,
    name: `线束 ${code}`,
    remark: '',
    drawings: [],
    progress: { connectors: 1, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
    connectors: [
      { id: connectorId, code: 'X1', name: '插头', deviceId, role: '插头', model: 'M1', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' }
    ],
    pins: [
      {
        connector: connectorId,
        configs: {
          标准: [
            pin('1', { signal: 'KL30', kind: '电源', fuse: fuseId, deviceId, devicePort: 'B+' }),
            pin('2', { signal: 'GND', kind: '接地', ground: groundId, deviceId, devicePort: 'B-' })
          ]
        }
      }
    ]
  })

  const emptyWires: WireDoc = {
    wires: [],
    splices: [],
    stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
    history: []
  }

  const fullPower: PowerDoc = {
    fuses: [
      {
        fuse: { id: 'f-a', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: 'b-a', slot: '1', remark: '' },
        members: [],
        loadMa: 0,
        chain: ['F01', '常电 BAT'],
        sourceText: '常电 BAT',
        overload: false
      },
      {
        fuse: { id: 'f-b', code: 'F02', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: 'b-b', slot: '1', remark: '' },
        members: [],
        loadMa: 0,
        chain: ['F02', '常电 BAT'],
        sourceText: '常电 BAT',
        overload: false
      }
    ],
    grounds: [
      { ground: { id: 'g-a', code: 'G1', place: '左塔', kind: '车身搭铁', mount: '螺栓', remark: '' }, members: [] },
      { ground: { id: 'g-b', code: 'G2', place: '右塔', kind: '车身搭铁', mount: '螺栓', remark: '' }, members: [] }
    ],
    boxes: [
      { id: 'b-a', code: 'FB-A', name: 'A 盒', supply: 'BAT', feeds: [{ code: 'BAT', upstream: 'BAT' }], remark: '' },
      { id: 'b-b', code: 'FB-B', name: 'B 盒', supply: 'BAT', feeds: [{ code: 'BAT', upstream: 'BAT' }], remark: '' }
    ],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  }

  it('选中线束 A 时，不显示线束 B 的器件、保险丝、配电盒、搭铁与统计', () => {
    const devices = [sourceDevice('d-a', 'BAT-A'), sourceDevice('d-b', 'BAT-B')]
    const electrical = buildElectricalModel({
      harness: harnessOf('h-a', 'HX-A', 'c-a', 'd-a', 'f-a', 'g-a'),
      wires: emptyWires,
      power: fullPower,
      devices
    })
    expect(electrical.harnessDeviceIds).toEqual(['d-a'])

    const circuit = buildDeviceCircuit(electrical, { harnessScoped: true })
    expect(circuit.devices.map((device) => device.id)).toEqual(['d-a'])
    expect(circuit.fuses.map((fuse) => fuse.id)).toEqual(['f-a'])
    expect(circuit.boxes.map((box) => box.id)).toEqual(['b-a'])
    expect(circuit.grounds.map((ground) => ground.id)).toEqual(['g-a'])
    expect(circuit.stats).toMatchObject({ devices: 1, fuses: 1, grounds: 1 })
    expect(circuit.links.some((link) => link.from.deviceId === 'd-b' || link.to.deviceId === 'd-b')).toBe(false)
    expect(circuit.issues.some((issue) => issue.detail.includes('d-b'))).toBe(false)
  })

  it('跨线束显式逻辑导线不进入当前线束的器件原理图', () => {
    const devices = [sourceDevice('d-a', 'BAT-A'), sourceDevice('d-b', 'BAT-B')]
    const logicalWires = [
      { id: 'lw-1', code: 'W-CROSS', fromDevice: 'd-a', fromPort: 'B+', toDevice: 'd-b', toPort: 'B+', remark: '跨线束' }
    ]
    const electrical = buildElectricalModel({
      harness: harnessOf('h-a', 'HX-A', 'c-a', 'd-a', 'f-a', 'g-a'),
      wires: emptyWires,
      power: fullPower,
      devices,
      logicalWires
    })
    const circuit = buildDeviceCircuit(electrical, { harnessScoped: true })
    expect(circuit.devices.map((device) => device.id)).toEqual(['d-a'])
    expect(circuit.links.some((link) => link.kind === 'logical' || link.label.includes('W-CROSS'))).toBe(false)
    expect(circuit.nets.some((net) => net.ports.some((port) => port.deviceId === 'd-b'))).toBe(false)
    expect(circuit.issues.some((issue) => issue.title === '孔位指向不存在的器件')).toBe(false)
  })
})

describe('器件原理图视图', () => {
  it('渲染电源链路、器件内部导通与连接关系，并可筛选 / 高亮网络', async () => {
    const { electrical } = fixture()
    const wrapper = mount(DeviceCircuitView, { props: { model: electrical } })

    expect(wrapper.find('.dc-head h2').text()).toBe('器件原理图')
    expect(wrapper.findAll('.device-card')).toHaveLength(5)
    const railText = wrapper.find('.rail-row').text()
    expect(railText).toContain('BAT')
    expect(railText).toContain('F01')
    expect(railText).toContain('10A')
    expect(railText).toContain('BAT1.B+')

    // 开关档位与继电器内部导通展示在器件卡片内
    const swCard = wrapper.findAll('.device-card').find((card) => card.text().includes('灯光开关'))!
    expect(swCard.text()).toContain('近光档：1 ↔ 2')
    expect(swCard.text()).toContain('远光档：1 ↔ 3')
    const relayCard = wrapper.findAll('.device-card').find((card) => card.text().includes('主继电器'))!
    expect(relayCard.text()).toContain('常开 30 ↔ 87')
    expect(relayCard.text()).toContain('常闭 30 ↔ 87a')

    // 连接关系：全部 → 物理连线 / 电源链路 / 搭铁 / 内部导通
    const allCount = wrapper.findAll('.link-row').length
    expect(allCount).toBeGreaterThan(5)
    const internalFilter = wrapper.findAll('.filter-chip').find((btn) => btn.text().startsWith('内部导通'))!
    await internalFilter.trigger('click')
    const internalRows = wrapper.findAll('.link-row')
    expect(internalRows.length).toBe(6) // 开关 2 + 继电器 3 + 二极管 1
    expect(internalRows.every((row) => row.classes('link-internal'))).toBe(true)
    const allFilter = wrapper.findAll('.filter-chip').find((btn) => btn.text().startsWith('全部'))!
    await allFilter.trigger('click')
    expect(wrapper.findAll('.link-row')).toHaveLength(allCount)

    // 点端口网络标号：该网络相关的连接行与端口行高亮
    const swPortNet = swCard.findAll('.port-row')[0].find('.net-chip')
    await swPortNet.trigger('click')
    expect(wrapper.findAll('.link-row.active').length).toBeGreaterThan(0)
    expect(wrapper.findAll('.device-card').find((card) => card.text().includes('蓄电池'))!.classes('dim')).toBe(false)
    expect(relayCard.classes('dim')).toBe(true)
    await swPortNet.trigger('click')
    expect(wrapper.findAll('.link-row.active')).toHaveLength(0)

    // 检查提示里有未绑定端口，点击不报错
    expect(wrapper.findAll('.side-card').at(-1)!.text()).toContain('检查提示')
    const issue = wrapper.find('.issue')
    expect(issue.exists()).toBe(true)
    expect(issue.text()).toContain('端口未绑定孔位')
    await issue.trigger('click')
  })

  it('没有器件功能数据时给出空态说明', () => {
    const { electrical } = fixture()
    // 把功能全部去掉，只保留一个无线束数据的空模型
    const empty = { ...electrical, devices: [], nets: [], fuses: [], grounds: [] }
    const wrapper = mount(DeviceCircuitView, { props: { model: empty } })
    expect(wrapper.find('.dc-empty').text()).toContain('还没有带功能定义的器件')
    expect(wrapper.find('.dc-layout').exists()).toBe(false)
  })

  it('绑定配电盒的器件卡片展示盒内馈电 / 保险丝，双向定位并支持跳电源页', async () => {
    const harness: HarnessDoc = {
      id: 'h-bind-view',
      code: 'HX-BIND',
      name: '绑定视图',
      remark: '',
      drawings: [],
      progress: { connectors: 1, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
      connectors: [
        { id: 'c-fb', code: 'X1', name: '配电盒插头', deviceId: 'd-fb', role: '插头', model: 'M1', cavities: 1, mate: '', pinMap: '', sheets: [], remark: '' }
      ],
      pins: []
    }
    const wires: WireDoc = {
      wires: [],
      splices: [],
      stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
      history: []
    }
    const power: PowerDoc = {
      fuses: [
        {
          fuse: { id: 'f-1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', boxId: 'b-1', slot: '3', remark: '' },
          members: [],
          loadMa: 0,
          chain: ['F01', '常电 BAT'],
          sourceText: '常电 BAT',
          overload: false
        }
      ],
      grounds: [],
      boxes: [
        { id: 'b-1', code: 'FB-1', name: '主配电盒', supply: 'BAT', feeds: [{ code: 'BAT', upstream: 'BAT' }], remark: '' }
      ],
      barePower: [],
      bareGround: [],
      problems: [],
      notes: [],
      unreadable: []
    }
    const devices: DeviceRow[] = [
      {
        id: 'd-fb',
        tag: 'KF1',
        name: '前舱配电盒器件',
        category: '电源',
        systemTag: '',
        location: '',
        coord: '',
        remark: '',
        functional: {
          kind: 'fuseBox',
          boxId: 'b-1',
          ports: [{ id: 'IN', name: '进线', role: 'supply' }],
          links: [],
          positions: []
        }
      }
    ]
    const electrical = buildElectricalModel({ harness, wires, power, devices })
    const wrapper = mount(DeviceCircuitView, { props: { model: electrical } })

    const deviceCard = wrapper.find('.device-card')
    expect(deviceCard.find('.device-box').text()).toContain('FB-1')
    expect(deviceCard.find('.device-box').text()).toContain('BAT')
    expect(deviceCard.find('.device-box').text()).toContain('F01')
    const boxCard = wrapper.find('.box-card')
    expect(boxCard.find('.box-bind').text()).toContain('KF1')

    const openBtn = deviceCard.findAll('.link-btn').find((btn) => btn.text().includes('在电源页打开'))!
    await openBtn.trigger('click')
    expect(wrapper.emitted('open-box')?.[0]).toEqual(['b-1'])
  })

  it('显式逻辑导线把两个器件端口并网，并在器件原理图里标成「显式导线」', () => {
    const { harness, wires, power, devices } = fixture()
    const logicalWires = [
      {
        id: 'lw-0001',
        code: 'W-LOG1',
        fromDevice: 'd-src',
        fromPort: 'B-',
        toDevice: 'd-sw',
        toPort: '3',
        remark: '负极跨接到开关备用脚'
      }
    ]
    const electrical = buildElectricalModel({ harness, wires, power, devices, logicalWires })
    expect(electrical.logicalWires).toHaveLength(1)
    const circuit = buildDeviceCircuit(electrical)
    const logical = circuit.links.filter((link) => link.kind === 'logical')
    expect(logical).toHaveLength(1)
    expect(logical[0].label).toContain('W-LOG1')
    expect(logical[0].detail).toContain('负极跨接到开关备用脚')
    expect(logical[0].from.portId === 'B-' || logical[0].to.portId === 'B-').toBe(true)
    // 同一对端口不再重复生成普通物理连线
    const wireBetweenPair = circuit.links.filter(
      (link) =>
        link.kind === 'wire' &&
        [link.from.portId, link.to.portId].includes('B-') &&
        [link.from.portId, link.to.portId].includes('3')
    )
    expect(wireBetweenPair).toHaveLength(0)
    // 两端端口都能看到对端（并网 + connected）
    const sw = circuit.devices.find((device) => device.id === 'd-sw')!
    const port3 = sw.ports.find((port) => port.id === '3')!
    expect(port3.bound).toBe(true)
    expect(port3.connected).toBe(true)
    expect(port3.peers.some((peer) => peer.deviceId === 'd-src' && peer.portId === 'B-')).toBe(true)

    const wrapper = mount(DeviceCircuitView, { props: { model: electrical } })
    const filter = wrapper.findAll('.link-filters button, .link-filters .link-btn, .link-filters span')
    expect(wrapper.text()).toContain('显式导线')
    expect(wrapper.find('.link-logical').text()).toContain('W-LOG1')
    expect(filter.length).toBeGreaterThan(0)
  })
})
function miniDevice(id: string, tag: string, functional: NonNullable<DeviceRow['functional']>): DeviceRow {
  return {
    id,
    tag,
    name: tag,
    category: '',
    systemTag: '',
    location: '',
    coord: '',
    remark: '',
    functional
  }
}

function miniHarness(): HarnessDoc {
  return {
    id: 'h-u',
    code: 'HX-U',
    name: '上游端口测试',
    remark: '',
    drawings: [],
    progress: { connectors: 1, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
    connectors: [
      { id: 'c-1', code: 'X1', name: '电源插头', deviceId: 'd-src', role: '插头', model: 'M1', cavities: 2, mate: '', pinMap: '', sheets: [], remark: '' }
    ],
    pins: [
      {
        connector: 'c-1',
        configs: {
          标准: [
            { no: '1', state: '已用', signal: 'KL30', code: '', desc: '', descSrc: '', kind: '电源', dir: '', currentMa: null, wire: 75, terminal: '', fuse: '', ground: '', remark: '' },
            { no: '2', state: '已用', signal: 'KL30', code: '', desc: '', descSrc: '', kind: '信号', dir: '', currentMa: null, wire: 75, terminal: '', fuse: '', ground: '', remark: '' }
          ]
        }
      }
    ]
  }
}

const emptyWireDoc: WireDoc = {
  wires: [],
  splices: [],
  stats: { total: 0, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
  history: []
}

function miniPower(over: Partial<PowerDoc> = {}): PowerDoc {
  return {
    fuses: [
      {
        fuse: { id: 'f-1', code: 'F01', ratingMa: 10000, kind: '片式', upstream: 'BAT', place: '', remark: '' },
        members: [],
        loadMa: 0,
        chain: ['F01', '常电 BAT'],
        sourceText: '常电 BAT',
        overload: false
      }
    ],
    grounds: [],
    boxes: [],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: [],
    ...over
  }
}

const sourceDevice = miniDevice('d-src', 'BAT1', {
  kind: 'source',
  ports: [
    { id: 'B+', name: '正极', role: 'supply' },
    { id: 'B-', name: '负极', role: 'ground' }
  ],
  links: [],
  positions: []
})

describe('电源链路结构化上游端口', () => {
  it('显式 upstreamPort 优先于标签，并画成从端口到保险丝 IN 的电源边', () => {
    const power = miniPower()
    power.fuses[0].fuse.upstreamPort = 'd-src:B+'
    const electrical = buildElectricalModel({
      harness: miniHarness(),
      wires: emptyWireDoc,
      power,
      devices: [sourceDevice]
    })
    const circuit = buildDeviceCircuit(electrical)
    const fuse = circuit.fuses[0]
    expect(fuse.upstreamSourceKind).toBe('port')
    expect(fuse.upstreamSourceKey).toBe('port:d-src:B+')
    expect(fuse.upstreamLabel).toBe('BAT1.B+')
    expect(circuit.rails[0].label).toBe('BAT1.B+')
    expect(circuit.rails[0].sourceDevices[0].deviceTag).toBe('BAT1')
    const edge = circuit.links.find((link) => link.kind === 'supply' && link.to.key === 'fuse:f-1:in')
    expect(edge?.from.kind).toBe('port')
    expect(edge?.from.key).toBe('port:d-src:B+')
    expect(edge?.from.deviceId).toBe('d-src')
    expect(edge?.from.portId).toBe('B+')
  })

  it('同网 supply 源端口兜底：保险丝 IN 孔绑了电源端口时自动认出上游', () => {
    const harness = miniHarness()
    const pin1 = harness.pins[0].configs['标准'][0] as unknown as Record<string, unknown>
    pin1.fuse = 'f-1'
    pin1.fuseTerminal = 'IN'
    pin1.deviceId = 'd-src'
    pin1.devicePort = 'B+'
    const electrical = buildElectricalModel({
      harness,
      wires: emptyWireDoc,
      power: miniPower(),
      devices: [sourceDevice]
    })
    const circuit = buildDeviceCircuit(electrical)
    const fuse = circuit.fuses[0]
    expect(fuse.upstreamSourceKind).toBe('net')
    expect(fuse.upstreamSourceKey).toBe('port:d-src:B+')
    expect(fuse.upstreamLabel).toBe('BAT1.B+')
  })

  it('fuseBox 槽位端口优先于盒内馈电上游，并提示来源不同', () => {
    const fb = miniDevice('d-fb', 'FB1', {
      kind: 'fuseBox',
      boxId: 'b-1',
      ports: [{ id: 'P1', name: '槽3进线', role: 'supply', slot: '3' }],
      links: [],
      positions: []
    })
    const power = miniPower({
      boxes: [{ id: 'b-1', code: 'IP-1', name: '前舱盒', supply: 'BAT', feeds: [{ code: 'BAT', upstream: 'BAT' }], remark: '' }]
    })
    power.fuses[0].fuse.boxId = 'b-1'
    power.fuses[0].fuse.slot = '3'
    power.fuses[0].fuse.feed = 'BAT'
    const electrical = buildElectricalModel({
      harness: miniHarness(),
      wires: emptyWireDoc,
      power,
      devices: [sourceDevice, fb]
    })
    const circuit = buildDeviceCircuit(electrical)
    const fuse = circuit.fuses[0]
    expect(fuse.upstreamSourceKind).toBe('slot')
    expect(fuse.upstreamSourceKey).toBe('port:d-fb:P1')
    expect(fuse.upstreamLabel).toBe('FB1.P1')
    expect(fuse.upstreamNote).toContain('来源不同')
    const edge = circuit.links.find((link) => link.kind === 'supply' && link.to.key === 'fuse:f-1:in')
    expect(edge?.from.kind).toBe('port')
    expect(edge?.from.deviceId).toBe('d-fb')
  })

  it('盒内馈电显式上游端口解析到器件端口', () => {
    const power = miniPower({
      boxes: [
        {
          id: 'b-1',
          code: 'IP-1',
          name: '前舱盒',
          supply: 'BAT',
          feeds: [{ code: 'BAT', upstream: 'BAT', upstreamPort: 'd-src:B+' }],
          remark: ''
        }
      ]
    })
    power.fuses[0].fuse.boxId = 'b-1'
    power.fuses[0].fuse.slot = '3'
    power.fuses[0].fuse.feed = 'BAT'
    const electrical = buildElectricalModel({
      harness: miniHarness(),
      wires: emptyWireDoc,
      power,
      devices: [sourceDevice]
    })
    const circuit = buildDeviceCircuit(electrical)
    const feed = circuit.boxes[0].feeds[0]
    expect(feed.sourceKind).toBe('port')
    expect(feed.upstreamKind).toBeUndefined()
    expect(feed.sourcePortLabel).toBe('BAT1.B+')
    expect(feed.upstreamLabel).toBe('BAT1.B+')
    expect(circuit.fuses[0].upstreamSourceKind).toBe('feed-port')
    expect(circuit.fuses[0].upstreamLabel).toBe('BAT1.B+')
  })
})

describe('保险丝器件与电源页保险丝绑定', () => {
  const fuseDevice = (fuseId?: string) =>
    miniDevice('d-fuse', 'FU1', {
      kind: 'fuse',
      fuseId,
      ports: [
        { id: 'IN', name: '输入', role: 'in' },
        { id: 'OUT', name: '输出', role: 'out' }
      ],
      links: [],
      positions: []
    })

  it('绑定后 IN / OUT 与真实保险丝虚拟端子并网，并展示电源页字段', () => {
    const power = miniPower()
    power.fuses[0].fuse.boxId = 'b-1'
    power.fuses[0].fuse.slot = '3'
    power.boxes = [{ id: 'b-1', code: 'IP-1', name: '仪表板保险丝盒', supply: 'BAT', remark: '' }]
    const electrical = buildElectricalModel({
      harness: miniHarness(),
      wires: emptyWireDoc,
      power,
      devices: [fuseDevice('f-1')]
    })
    const inNet = electrical.nets.find((net) =>
      net.endpoints.some((ep) => ep.key === 'fuse:f-1:IN')
    )
    const outNet = electrical.nets.find((net) =>
      net.endpoints.some((ep) => ep.key === 'fuse:f-1:OUT')
    )
    expect(inNet?.endpoints.some((ep) => ep.key === 'port:d-fuse:IN')).toBe(true)
    expect(outNet?.endpoints.some((ep) => ep.key === 'port:d-fuse:OUT')).toBe(true)

    const circuit = buildDeviceCircuit(electrical)
    const device = circuit.devices.find((item) => item.id === 'd-fuse')!
    expect(device.boundFuseId).toBe('f-1')
    expect(device.boundFuseCode).toBe('F01')
    expect(device.boundFuseRating).toBe('10A')
    expect(device.boundFuseBoxCode).toBe('IP-1')
    expect(device.boundFuseSlot).toBe('3')
    expect(circuit.issues.some((issue) => issue.title === '保险丝器件未绑定电源页保险丝')).toBe(false)
  })

  it('未绑定只算原理图示意，绑定悬空明确报错', () => {
    const unbound = buildDeviceCircuit(
      buildElectricalModel({
        harness: miniHarness(),
        wires: emptyWireDoc,
        power: miniPower(),
        devices: [fuseDevice('')]
      })
    )
    expect(unbound.issues.some((issue) => issue.title === '保险丝器件未绑定电源页保险丝')).toBe(true)
    expect(unbound.devices.find((item) => item.id === 'd-fuse')?.boundFuseId).toBeUndefined()

    const missing = buildDeviceCircuit(
      buildElectricalModel({
        harness: miniHarness(),
        wires: emptyWireDoc,
        power: miniPower(),
        devices: [fuseDevice('f-999')]
      })
    )
    expect(missing.issues.some((issue) => issue.title === '器件绑定的保险丝不存在')).toBe(true)
  })
})


describe('搭铁点器件与保险丝同口径绑定', () => {
  const miniPower = (): PowerDoc => ({
    fuses: [],
    grounds: [
      { ground: { id: 'gp-0001', code: 'G1', place: '左塔', kind: '车身搭铁', mount: '螺栓', remark: '' }, members: [] }
    ],
    boxes: [],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  })
  const groundDevice = (groundId: string): DeviceRow => ({
    id: 'd-ground',
    tag: 'G1',
    name: '搭铁点',
    category: '电源',
    systemTag: '电源',
    location: '',
    coord: '',
    remark: '',
    functional: {
      kind: 'ground',
      groundId,
      ports: [{ id: 'GND', name: '搭铁', role: 'ground' }],
      links: [],
      positions: []
    }
  })

  it('绑定接地点后端口算已连接，并带出位置与编号', () => {
    const circuit = buildDeviceCircuit(
      buildElectricalModel({
        harness: miniHarness(),
        wires: emptyWireDoc,
        power: miniPower(),
        devices: [groundDevice('gp-0001')]
      })
    )
    const device = circuit.devices.find((item) => item.id === 'd-ground')!
    expect(device.functionalLabel).toBe('搭铁点')
    expect(device.boundGroundId).toBe('gp-0001')
    expect(device.boundGroundCode).toBe('G1')
    expect(device.boundGroundPlace).toBe('左塔')
    expect(device.ports[0].bound).toBe(true)
    expect(device.ports[0].connected).toBe(true)
    expect(device.ports[0].groundCodes).toContain('G1')
    expect(circuit.issues.some((issue) => issue.title === '搭铁点器件未绑定电源页接地点')).toBe(false)
    expect(circuit.issues.some((issue) => issue.title === '端口未绑定孔位')).toBe(false)
    expect(device.boundCount).toBe(1)
    expect(device.connectedCount).toBe(1)
  })

  it('未绑定仅提示，悬空绑定报错', () => {
    const unbound = buildDeviceCircuit(
      buildElectricalModel({ harness: miniHarness(), wires: emptyWireDoc, power: miniPower(), devices: [groundDevice('')] })
    )
    expect(unbound.issues.some((issue) => issue.title === '搭铁点器件未绑定电源页接地点')).toBe(true)
    expect(unbound.issues.some((issue) => issue.title === '端口未绑定孔位')).toBe(true)
    const missing = buildDeviceCircuit(
      buildElectricalModel({ harness: miniHarness(), wires: emptyWireDoc, power: miniPower(), devices: [groundDevice('gp-999')] })
    )
    expect(missing.issues.some((issue) => issue.title === '器件绑定的接地点不存在')).toBe(true)
  })
})

describe('电气连通模型：搭铁点器件绑定并网', () => {
  it('搭铁点端口与电源页接地点并成同一个网络', async () => {
    const { buildElectricalModel } = await import('../src/ui/electricalModel')
    const harness = miniHarness()
    const power = miniPower()
    power.grounds = [
      { ground: { id: 'gp-0001', code: 'G1', place: '左塔', kind: '车身搭铁', mount: '', remark: '' }, members: [] }
    ]
    const devices: DeviceRow[] = [
      {
        id: 'd-g', tag: 'G1', name: '搭铁点', category: '电源', systemTag: '', location: '', coord: '', remark: '',
        functional: { kind: 'ground', groundId: 'gp-0001', ports: [{ id: 'GND', name: '搭铁', role: 'ground' }], links: [], positions: [] }
      }
    ]
    const model = buildElectricalModel({ harness, wires: emptyWireDoc, power, devices })
    const net = model.nets.find((item) => item.endpoints.some((ep) => ep.kind === 'ground' && ep.key === 'ground:gp-0001'))
    expect(net, '接地点应形成一个网络').toBeTruthy()
    expect(net!.endpoints.some((ep) => ep.kind === 'devicePort' && ep.key === 'port:d-g:GND')).toBe(true)
  })
})
