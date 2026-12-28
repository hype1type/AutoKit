import { describe, expect, it } from 'vitest'

import type { DeviceElectricalInfo } from '../src/api/harness'
import { buildElectricalCells, formatAmp, formatGauge } from '../src/ui/deviceElectrical'

function emptyInfo(overrides: Partial<DeviceElectricalInfo> = {}): DeviceElectricalInfo {
  return {
    isSource: false,
    sourceOutputs: [],
    supplies: [],
    grounds: [],
    currentMa: null,
    currentBasis: '',
    currentRefs: [],
    wireGauge: null,
    protocols: [],
    hasSignalPins: false,
    drivenByPeer: false,
    notes: [],
    ...overrides
  }
}

function cell(
  cells: ReturnType<typeof buildElectricalCells>,
  key: string
) {
  const found = cells.find((item) => item.key === key)
  expect(found, `缺少 ${key} 格`).toBeTruthy()
  return found!
}

describe('deviceElectrical 逻辑连接补位', () => {
  it('逻辑供电路径不拼空孔位，接地逻辑连接不写成功能绑定', () => {
    const info = emptyInfo({
      supplies: [
        {
          port: 'PWR', portName: '供电', connectorCode: '', pin: '', fuseId: '', fuseCode: '',
          fuseRatingMa: null, terminal: '', mode: '逻辑连接', source: 'BAT1.B+',
          boxCode: '', boxName: '', slot: '', place: ''
        }
      ],
      grounds: [
        {
          port: 'GND', portName: '搭铁', connectorCode: '', pin: '',
          groundId: '', groundCode: 'G1.GND', place: '', kind: '逻辑连接'
        }
      ]
    })
    const cells = buildElectricalCells(info, '', true)
    const supply = cell(cells, 'supply')
    expect(supply.value).toBe('逻辑连接')
    expect(supply.lines[0]).toBe('逻辑连接 · PWR · 来自 BAT1.B+')
    expect(supply.lines[0]).not.toContain(' ·  · ')
    const ground = cell(cells, 'ground')
    expect(ground.lines[0]).toContain('逻辑连接 G1.GND')
    expect(ground.lines[0]).not.toContain('功能绑定')
  })
})

describe('deviceElectrical', () => {
  it('格式化电流与线径', () => {
    expect(formatAmp(12000)).toBe('12 A')
    expect(formatAmp(500)).toBe('0.5 A')
    expect(formatAmp(null)).toBe('—')
    expect(formatGauge(250)).toBe('2.5 mm²')
    expect(formatGauge(null)).toBe('')
  })

  it('未保存时除安装位置外显示保存后推导', () => {
    const cells = buildElectricalCells(null, '左前门内饰板', false)
    expect(cells.map((item) => item.label)).toEqual([
      '安装位置',
      '供电方式',
      '功率 / 电流',
      '接地位置',
      '通信协议'
    ])
    expect(cell(cells, 'location').value).toBe('左前门内饰板')
    for (const key of ['supply', 'current', 'ground', 'protocol']) {
      expect(cell(cells, key).value).toBe('保存后推导')
      expect(cell(cells, key).tone).toBe('muted')
    }
  })

  it('控制器：显示供电链路、供电孔电流、接地位置与识别协议', () => {
    const info = emptyInfo({
      supplies: [
        {
          port: 'B+',
          portName: '常电输入',
          connectorCode: 'X04',
          pin: '1',
          fuseId: 'f-0001',
          fuseCode: 'F01',
          fuseRatingMa: 30000,
          terminal: 'OUT',
          mode: '常电 KL30',
          source: 'BAT1.B+',
          boxCode: 'FB-1',
          boxName: '前舱配电盒',
          slot: '1',
          place: '前舱配电盒'
        }
      ],
      grounds: [
        {
          port: 'GND',
          portName: '搭铁',
          connectorCode: 'X04',
          pin: '2',
          groundId: 'gp-0002',
          groundCode: 'G2',
          place: '左前 A 柱下部',
          kind: '车身搭铁'
        }
      ],
      currentMa: 12000,
      currentBasis: 'supply',
      currentRefs: ['B+ · X04.1'],
      wireGauge: 400,
      protocols: ['CAN'],
      hasSignalPins: true
    })
    const cells = buildElectricalCells(info, '左前门内饰板内侧', true)
    const supply = cell(cells, 'supply')
    expect(supply.value).toBe('常电 KL30')
    expect(supply.lines[0]).toContain('F01 30 A')
    expect(supply.lines[0]).toContain('B+ → X04.1')
    expect(supply.lines[0]).toContain('来自 BAT1.B+')
    expect(supply.lines[0]).toContain('FB-1 槽 1')

    const current = cell(cells, 'current')
    expect(current.value).toBe('12 A')
    expect(current.hint).toContain('供电孔')
    expect(current.lines[0]).toContain('B+ · X04.1')
    expect(current.lines[0]).toContain('配线 4 mm²')

    const ground = cell(cells, 'ground')
    expect(ground.value).toBe('G2 · 左前 A 柱下部')
    expect(ground.lines[0]).toContain('GND → X04.2')

    expect(cell(cells, 'protocol').value).toBe('CAN')
  })

  it('电源端器件显示输出保险丝，不显示被供电链路', () => {
    const info = emptyInfo({
      isSource: true,
      sourceOutputs: ['F01 · 30 A', 'F02 · 10 A'],
      currentMa: 30000,
      currentBasis: 'supply',
      currentRefs: ['B+ · X01.1']
    })
    const cells = buildElectricalCells(info, '蓄电池托盘', true)
    const supply = cell(cells, 'supply')
    expect(supply.value).toBe('电源端')
    expect(supply.lines).toEqual(['输出至 F01 · 30 A', '输出至 F02 · 10 A'])
  })

  it('负载器件：由前级驱动、取绑定孔电流、无协议时显示硬线信号', () => {
    const info = emptyInfo({
      currentMa: 12000,
      currentBasis: 'pin',
      currentRefs: ['+ · X05.1', '- · X05.2'],
      wireGauge: 250,
      hasSignalPins: true,
      drivenByPeer: true
    })
    const cells = buildElectricalCells(info, '左前门升降器总成', true)
    expect(cell(cells, 'supply').value).toBe('由前级驱动')
    expect(cell(cells, 'current').value).toBe('12 A')
    expect(cell(cells, 'current').hint).toContain('绑定孔')
    expect(cell(cells, 'ground').value).toBe('未配置')
    expect(cell(cells, 'protocol').value).toBe('硬线信号')
  })

  it('缺少配置时把后端提示带出来', () => {
    const info = emptyInfo({
      notes: ['供电端口 B+ 已绑定 X04.1，但孔位未指定保险丝']
    })
    const cells = buildElectricalCells(info, '', true)
    expect(cell(cells, 'supply').value).toBe('未配置')
    expect(cell(cells, 'supply').hint).toContain('未指定保险丝')
    expect(cell(cells, 'protocol').value).toBe('—')
  })
})