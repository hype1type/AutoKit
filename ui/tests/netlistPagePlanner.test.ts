import { describe, expect, it } from 'vitest'

import type { DeviceRow, HarnessDoc, PowerDoc, WireDoc } from '../src/api/harness'
import { buildElectricalModel } from '../src/ui/electricalModel'
import { pageOfNet, planFunctionalPages } from '../src/ui/schematicPagePlanner'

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
    name: '测试线束',
    remark: '',
    drawings: [],
    progress: { connectors: 2, missingPins: 0, pinsWithoutSignal: 0, blankPins: 0, reservedPins: 0 },
    connectors: [
      { id: 'c-1', code: 'X1', name: '电源插头', deviceId: 'd-1', role: '插头', model: 'M1', cavities: 4, mate: '', pinMap: '', sheets: [], remark: '' },
      { id: 'c-2', code: 'X2', name: '灯具插头', deviceId: 'd-2', role: '插座', model: 'M2', cavities: 4, mate: '', pinMap: '', sheets: [], remark: '' }
    ],
    pins: [
      {
        connector: 'c-1',
        configs: {
          标准: [
            pin('1', { signal: 'KL30', kind: '电源', fuse: 'f-1' }),
            pin('2', { signal: 'IG', kind: '电源' }),
            pin('3', { signal: 'GND', kind: '接地', ground: 'g-1' }),
            pin('4', { signal: 'LAMP', deviceId: 'd-1', devicePort: '86' })
          ]
        }
      },
      {
        connector: 'c-2',
        configs: {
          标准: [
            pin('1', { signal: 'LAMP_2' }),
            pin('2', { signal: 'GND', kind: '接地', ground: 'g-1' }),
            pin('3', { signal: 'KL30_LOAD', kind: '电源' }),
            pin('4', { signal: 'IG_LOAD', kind: '电源' })
          ]
        }
      }
    ]
  }
  const wires: WireDoc = {
    wires: [
      { id: 'w-1', no: 'W01', fromConnector: 'c-1', fromPin: '1', fromNode: '', toConnector: 'c-2', toPin: '3', toNode: '', wire: 75, color: '红', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' },
      { id: 'w-2', no: 'W02', fromConnector: 'c-1', fromPin: '4', fromNode: '', toConnector: '', toPin: '', toNode: 'n-1', wire: 75, color: '蓝', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' },
      { id: 'w-3', no: 'W03', fromConnector: '', fromPin: '', fromNode: 'n-1', toConnector: 'c-2', toPin: '1', toNode: '', wire: 75, color: '蓝', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' },
      { id: 'w-4', no: 'W04', fromConnector: 'c-1', fromPin: '3', fromNode: '', toConnector: 'c-2', toPin: '2', toNode: '', wire: 75, color: '黑', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' },
      { id: 'w-5', no: 'W05', fromConnector: 'c-1', fromPin: '2', fromNode: '', toConnector: 'c-2', toPin: '4', toNode: '', wire: 75, color: '绿', color2: '', lengthMm: null, lengthSrc: '', group: '', segments: [], remark: '' }
    ],
    splices: [{ id: 'n-1', name: 'S1' }],
    stats: { total: 5, noWire: 0, noLength: 0, noLengthSrc: 0, dangling: 0, duplicateNo: 0 },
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
      }
    ],
    grounds: [{ ground: { id: 'g-1', code: 'G1', place: '左塔', kind: '车身搭铁', mount: '螺栓', remark: '' }, members: [] }],
    boxes: [{ id: 'b-1', code: 'IP-1', name: '仪表板保险丝盒', supply: 'BAT', remark: '' }],
    barePower: [],
    bareGround: [],
    problems: [],
    notes: [],
    unreadable: []
  }
  const devices: DeviceRow[] = [
    {
      id: 'd-1',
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
          { id: '85', name: '线圈-', role: 'coil-' }
        ],
        links: [{ id: 'K1', coilA: '86', coilB: '85', common: '30', no: '87', nc: '' }],
        positions: []
      }
    },
    { id: 'd-2', tag: 'L1', name: '左灯', category: '灯具', systemTag: '灯光', location: '', coord: '', remark: '' }
  ]
  return { harness, wires, power, devices }
}

describe('electricalModel', () => {
  it('并接点串起的两根线合并为同一网络，导线两端都记上线号', () => {
    const model = buildElectricalModel(fixture())
    const lampNet = model.nets.find((net) => net.label === 'S1' || net.label === 'LAMP')
    expect(lampNet).toBeTruthy()
    expect(lampNet!.wires.map((wire) => wire.no)).toEqual(expect.arrayContaining(['W02', 'W03']))
    const x2 = model.connectors.find((item) => item.id === 'c-2')!
    expect(x2.pins[0].wireNos).toEqual(expect.arrayContaining(['W03']))
    expect(x2.pins[2].wireNos).toEqual(['W01'])
  })

  it('孔上的保险丝 / 接地归入对应网络并按类别分类', () => {
    const model = buildElectricalModel(fixture())
    const fuseNet = model.nets.find((net) => net.kind === 'power' && net.endpoints.some((e) => e.kind === 'fuse'))
    expect(fuseNet).toBeTruthy()
    expect(fuseNet!.label).toBe('F01')
    const groundNet = model.nets.find((net) => net.kind === 'ground')
    expect(groundNet).toBeTruthy()
    expect(groundNet!.endpoints.filter((e) => e.kind === 'pin').length).toBe(2)
  })
})

describe('schematicPagePlanner', () => {
  it('电源、搭铁、功能模块、针脚表分别成页，并有跨页引用', () => {
    const model = buildElectricalModel(fixture())
    const plan = planFunctionalPages(model)
    const kinds = plan.pages.map((page) => page.kind)
    expect(kinds).toContain('power')
    expect(kinds).toContain('ground')
    expect(kinds).toContain('module')
    expect(kinds).toContain('connector')
    expect(plan.pages.some((page) => page.title.includes('灯光'))).toBe(true)
    const modulePage = plan.pages.find((page) => page.kind === 'module')!
    const connectorSymbol = modulePage.symbols.find((symbol) => symbol.kind === 'connector' && symbol.title === 'X1')!
    expect(connectorSymbol.rows.some((row) => row.detail.includes('K1.86'))).toBe(true)
    expect(connectorSymbol.rows.some((row) => row.crossPages.length > 0 || row.netKind === 'signal')).toBe(true)
    // 跨页：电源 / 搭铁网络的模块行应指向电源页 / 搭铁页
    const planPage = plan.pages.find((page) => page.kind === 'power')!
    expect(pageOfNet(plan, model.nets.find((net) => net.kind === 'power')!.id)).toBe(planPage.pageNo)
    // 针脚表也参与跨页引用：功能页的线号后能看到 →Pn，针脚表行也能跳回功能页
    const connectorPages = plan.pages.filter((item) => item.kind === 'connector')
    expect(connectorPages.length).toBeGreaterThan(0)
    const pinoutRefs = connectorPages.flatMap((page) => page.symbols.flatMap((symbol) => symbol.rows))
    expect(pinoutRefs.some((row) => row.netId && row.crossPages.length > 0)).toBe(true)
    const functionalRefs = plan.pages
      .filter((item) => item.kind !== 'connector')
      .flatMap((page) => page.symbols.flatMap((symbol) => symbol.rows))
    expect(functionalRefs.some((row) => row.crossPages.some((ref) => connectorPages.some((page) => ref === `P${page.pageNo}`)))).toBe(true)
  })

  it('每页卡片不重叠，且都落在页宽内', () => {
    const plan = planFunctionalPages(buildElectricalModel(fixture()))
    for (const page of plan.pages) {
      for (const symbol of page.symbols) {
        expect(symbol.x).toBeGreaterThanOrEqual(0)
        expect(symbol.x + symbol.width).toBeLessThanOrEqual(page.width)
        expect(symbol.y + symbol.height).toBeLessThanOrEqual(page.height)
      }
      for (let i = 0; i < page.symbols.length; i++) {
        for (let j = i + 1; j < page.symbols.length; j++) {
          const a = page.symbols[i]
          const b = page.symbols[j]
          const overlap = a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y
          expect(overlap).toBe(false)
        }
      }
    }
  })
})

