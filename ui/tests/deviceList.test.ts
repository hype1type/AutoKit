import { describe, expect, it } from 'vitest'

import type { DeviceConnRow, MateRow } from '../src/api/harness'
import {
  deviceStatusCounts,
  deviceStatusOf,
  filterDevices,
  groupConnectors,
  groupDevices,
  splitOrphans
} from '../src/ui/deviceList'

function mate(patch: Partial<MateRow> = {}): MateRow {
  return {
    id: 'c-0001',
    key: 'h-0001/c-0001',
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    code: 'HX-0101.C01',
    name: '左前门插头',
    role: '插座',
    model: 'DJ7021',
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

function device(patch: Partial<DeviceConnRow> = {}): DeviceConnRow {
  return {
    id: 'd-0001',
    tag: 'A1',
    name: '左前门开关',
    category: '开关',
    systemTag: '电源',
    location: '左前门',
    coord: '',
    remark: '',
    connectors: [mate()],
    ...patch
  }
}

describe('器件目录纯逻辑', () => {
  it('筛选能命中位号 / 名称 / 挂接接插件', () => {
    const rows = [
      device(),
      device({ id: 'd-0002', tag: 'M12', name: '升降电机', category: '电机', systemTag: '底盘', connectors: [] })
    ]
    expect(filterDevices(rows, 'a1').map((item) => item.id)).toEqual(['d-0001'])
    expect(filterDevices(rows, '电机').map((item) => item.id)).toEqual(['d-0002'])
    expect(filterDevices(rows, 'HX-0101').map((item) => item.id)).toEqual(['d-0001'])
    expect(filterDevices(rows, '', '开关')).toHaveLength(1)
    expect(filterDevices(rows, '', '', '底盘').map((item) => item.id)).toEqual(['d-0002'])
  })

  it('按类别分组时已知类别在前，未分类兜底在最后', () => {
    const rows = [
      device({ id: 'd-1', category: '' }),
      device({ id: 'd-2', category: '其他' }),
      device({ id: 'd-3', category: '开关' })
    ]
    const groups = groupDevices(rows, 'category')
    expect(groups.map((item) => item.label)).toEqual(['开关', '其他', '未分类'])
    expect(groupDevices(rows, '')[0].rows).toHaveLength(3)
  })

  it('没挂器件和失效引用要分开', () => {
    const broken = mate({ key: 'h-0001/c-0002', id: 'c-0002', deviceId: 'd-9999' })
    const empty = mate({ key: 'h-0001/c-0003', id: 'c-0003', deviceId: '' })
    const result = splitOrphans([broken, empty], [device()])
    expect(result.broken.map((item) => item.id)).toEqual(['c-0002'])
    expect(result.unassigned.map((item) => item.id)).toEqual(['c-0003'])
  })

  it('目录状态分三档：未建立连接 / 需补全 / 已就绪（接插件可选）', () => {
    const functional = {
      kind: 'switch',
      ports: [
        { id: 'p1', name: '进线', role: 'in' },
        { id: 'p2', name: '出线', role: 'out' }
      ],
      links: [],
      positions: []
    }
    const binding = {
      port: 'p1',
      harnessId: 'h-0001',
      harnessCode: 'HX-0101',
      connectorId: 'c-0001',
      connectorCode: 'HX-0101.C01',
      connectorName: '左前门插头',
      pin: '1',
      signal: 'IG1',
      wireNo: 'W1',
      wireColor: '红',
      wireColor2: '',
      wireGauge: 100,
      peer: ''
    }
    const noConn = device({ id: 'd-1', connectors: [], functional })
    const noPorts = device({ id: 'd-2', functional: undefined })
    const partial = device({
      id: 'd-3',
      functional,
      bindings: [binding]
    })
    const ready = device({
      id: 'd-4',
      functional: { ...functional, ports: [functional.ports[0]] },
      bindings: [binding]
    })
    const linked = device({
      id: 'd-5',
      connectors: [],
      functional: { ...functional, ports: [functional.ports[0]] },
      links: [
        {
          port: 'p1',
          source: 'logical',
          direction: 'out',
          code: 'W01',
          target: 'FUSE1.IN',
          peerDevice: 'd-fuse',
          peerDeviceLabel: 'FUSE1',
          peerPort: 'IN'
        }
      ]
    })
    const groundBound = device({
      id: 'd-6',
      connectors: [],
      functional: { kind: 'ground', groundId: 'gp-0001', ports: [{ id: 'GND', name: '搭铁', role: 'ground' }], links: [], positions: [] }
    })
    expect(deviceStatusOf(noConn)).toEqual({ status: 'issue', text: '未建立连接' })
    expect(deviceStatusOf(noPorts).status).toBe('warn')
    expect(deviceStatusOf(partial)).toEqual({ status: 'warn', text: '1 个端口未连接' })
    expect(deviceStatusOf(ready)).toEqual({ status: 'ok', text: '已就绪' })
    expect(deviceStatusOf(linked)).toEqual({ status: 'ok', text: '已就绪' })
    expect(deviceStatusOf(groundBound)).toEqual({ status: 'ok', text: '已就绪' })

    const rows = [noConn, noPorts, partial, ready, linked, groundBound]
    expect(deviceStatusCounts(rows)).toEqual({ all: 6, ok: 3, warn: 2, issue: 1 })
    expect(filterDevices(rows, '', '', '', 'issue').map((item) => item.id)).toEqual(['d-1'])
    expect(filterDevices(rows, '', '', '', 'ok').map((item) => item.id)).toEqual(['d-4', 'd-5', 'd-6'])
  })

  it('关联接插件按线束分组', () => {
    const groups = groupConnectors([
      mate({ harnessId: 'h-0002', harnessCode: 'HX-0102', key: 'h-0002/c-0001' }),
      mate({ harnessId: 'h-0001', harnessCode: 'HX-0101' }),
      mate({ key: 'h-0001/c-0002', id: 'c-0002' })
    ])
    expect(groups.map((item) => item.harnessCode)).toEqual(['HX-0101', 'HX-0102'])
    expect(groups[0].rows).toHaveLength(2)
  })
})