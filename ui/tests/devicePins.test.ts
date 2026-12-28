/**
 * 器件「引脚与连接」纯逻辑：端口行、绑定文案、筛选与跳转目标。
 */
import { describe, expect, it } from 'vitest'

import type { DeviceBindingRow, DeviceFunctional, MateRow } from '../src/api/harness'
import {
  bindingLabel,
  connectionSummary,
  linkLabel,
  bindingTarget,
  buildPinRows,
  filterPinRows,
  gaugeText,
  pinCounts,
  roleLabel,
  wireColorText
} from '../src/ui/devicePins'

const functional = (): DeviceFunctional => ({
  kind: 'relay',
  ports: [
    { id: 'p86', name: '线圈 +', role: 'coil+' },
    { id: 'p85', name: '线圈 −', role: 'coil-' }
  ],
  links: [],
  positions: []
})

function binding(patch: Partial<DeviceBindingRow> = {}): DeviceBindingRow {
  return {
    port: 'p86',
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    connectorId: 'c-0001',
    connectorCode: 'HX-0101.C01',
    connectorName: '左前门插头',
    pin: '2',
    signal: 'IG1',
    wireNo: 'W1',
    wireColor: '黑',
    wireColor2: '白',
    wireGauge: 150,
    peer: '并接点 J1',
    ...patch
  }
}

function connector(patch: Partial<MateRow> = {}): MateRow {
  return {
    id: 'c-0001',
    key: 'h-0001/c-0001',
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    code: 'CA-01',
    name: '插头',
    role: '插座',
    model: '',
    cavities: 2,
    deviceId: 'd-0001',
    mate: '',
    pinMap: '',
    state: '未配对',
    mateCode: '',
    mateHarness: '',
    ...patch
  }
}

describe('器件引脚纯逻辑', () => {
  it('按功能端口生成行：主绑定、多绑定额外计数、未绑定', () => {
    const second = binding({ harnessId: 'h-0002', harnessCode: 'HX-0102', connectorId: 'c-0002', connectorCode: 'HX-0102.C01', pin: '3' })
    const rows = buildPinRows(functional(), [binding(), second])
    expect(rows).toHaveLength(2)
    expect(rows[0].bound).toBe(true)
    expect(rows[0].primary?.pin).toBe('2')
    expect(rows[0].extraCount).toBe(1)
    expect(rows[0].roleText).toBe('线圈 +')
    expect(rows[1].bound).toBe(false)
    expect(rows[1].primary).toBeNull()
    expect(bindingLabel(rows[0])).toBe('HX-0101.C01 · 孔 2 等 2 处')
    expect(bindingLabel(rows[1])).toBe('未绑定')
  })

  it('计数与筛选未绑定', () => {
    const rows = buildPinRows(functional(), [binding()])
    expect(pinCounts(rows)).toEqual({ total: 2, bound: 1, unbound: 1 })
    expect(filterPinRows(rows, 'unbound').map((row) => row.port.id)).toEqual(['p85'])
    expect(filterPinRows(rows, 'all')).toHaveLength(2)
  })

  it('显式逻辑导线 / 上游端口算端口连接，与物理孔位分开标注', () => {
    const rows = buildPinRows(functional(), [], [
      {
        port: 'p86',
        source: 'logical',
        direction: 'out',
        code: 'W01',
        target: 'FUSE1.IN',
        peerDevice: 'd-fuse',
        peerDeviceLabel: 'FUSE1',
        peerPort: 'IN'
      },
      {
        port: 'p85',
        source: 'upstream',
        direction: 'out',
        code: 'F01',
        target: '保险丝 F01',
        remark: '保险丝上游端口'
      }
    ])
    expect(rows[0].bound).toBe(true)
    expect(rows[0].primary).toBeNull()
    expect(rows[0].links).toHaveLength(1)
    expect(linkLabel(rows[0].links[0])).toBe('逻辑导线 W01 → FUSE1.IN')
    expect(linkLabel(rows[1].links[0])).toBe('上游 F01 → 保险丝 F01')
    expect(connectionSummary(rows[0])).toBe('逻辑导线 W01 → FUSE1.IN')
    expect(pinCounts(rows)).toEqual({ total: 2, bound: 2, unbound: 0 })
  })

  it('角色 / 线色 / 线径文案', () => {
    expect(roleLabel('coil+')).toBe('线圈 +')
    expect(roleLabel('custom')).toBe('custom')
    expect(roleLabel('')).toBe('未定角色')
    expect(wireColorText('黑', '白')).toBe('BK/W 黑/白')
    expect(wireColorText('黑')).toBe('BK 黑')
    expect(wireColorText('', '')).toBe('')
    expect(gaugeText(150)).toBe('1.5')
    expect(gaugeText(200)).toBe('2.0')
    expect(gaugeText(null)).toBe('')
  })

  it('跳转目标：已绑定按线束 + 接插件找；未绑定只在唯一接插件时给目标', () => {
    const rows = buildPinRows(functional(), [binding()])
    const c1 = connector()
    const c2 = connector({ id: 'c-0002', harnessId: 'h-0002', code: 'CA-02' })
    expect(bindingTarget([c1], rows[0])?.id).toBe('c-0001')
    expect(bindingTarget([c1], rows[1])?.id).toBe('c-0001')
    expect(bindingTarget([c1, c2], rows[1])).toBeNull()
    expect(bindingTarget([], rows[0])).toBeNull()
  })
})
describe('搭铁点端口连接', () => {
  it('绑定接地点后只把主搭铁端口算已连接', () => {
    const fn: DeviceFunctional = {
      kind: 'ground',
      groundId: 'gp-0001',
      ports: [
        { id: 'GND', name: '搭铁', role: 'ground' },
        { id: 'EXTRA', name: '备选', role: 'ground' }
      ],
      links: [],
      positions: []
    }
    const rows = buildPinRows(fn, [])
    expect(rows[0].bound).toBe(true)
    expect(rows[1].bound).toBe(false)
  })
})
