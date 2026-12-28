import { describe, expect, it } from 'vitest'

import type { LogicalWireRow } from '../src/api/harness'
import {
  filterLogicalWires,
  logicalDeviceOptions,
  logicalEndpointText,
  logicalPortOptions,
  logicalWireIssues,
  logicalWireProblems
} from '../src/ui/logicalWires'

const devices = [
  {
    id: 'd-1',
    tag: 'A1',
    name: '电源',
    functional: {
      ports: [
        { id: 'p1', name: 'B+', role: 'out' },
        { id: 'p2', name: 'B-', role: 'out' }
      ]
    }
  },
  {
    id: 'd-2',
    tag: 'F1',
    name: '保险丝',
    functional: {
      ports: [
        { id: 'in', name: 'IN', role: 'in' },
        { id: 'out', name: 'OUT', role: 'out' }
      ]
    }
  }
]

function wire(over: Partial<LogicalWireRow> = {}): LogicalWireRow {
  return {
    id: '',
    code: '',
    fromDevice: 'd-1',
    fromPort: 'p1',
    toDevice: 'd-2',
    toPort: 'in',
    remark: '',
    ...over
  }
}

describe('显式逻辑导线纯规则', () => {
  it('空行不报错（后端保存时会丢掉），合法连接通过', () => {
    const blank = wire({ fromDevice: '', fromPort: '', toDevice: '', toPort: '' })
    expect(logicalWireIssues([blank], devices)).toEqual([[]])
    expect(logicalWireProblems([wire()], devices)).toEqual([])
  })

  it('器件 / 端口不存在、自连和重复连接都给出与后端同口径的提示', () => {
    const missing = wire({ code: 'W1', toDevice: 'd-x' })
    expect(logicalWireProblems([missing], devices).join('\n')).toContain('终点器件不存在：d-x')

    const badPort = wire({ code: 'W2', fromPort: '' })
    expect(logicalWireProblems([badPort], devices).join('\n')).toContain('起点端口 （空）')

    const self = wire({ code: 'W3', toDevice: 'd-1', toPort: 'p1' })
    expect(logicalWireProblems([self], devices).join('\n')).toContain('两端是同一个器件端口')

    const a = wire({ code: 'W4' })
    const b = wire({
      code: 'W5',
      fromDevice: 'd-2',
      fromPort: 'in',
      toDevice: 'd-1',
      toPort: 'p1'
    })
    const issues = logicalWireIssues([a, b], devices)
    expect(issues[0]).toEqual([])
    expect(issues[1].join('\n')).toContain('重复连接了同一对端口')
    expect(issues[1].join('\n')).toContain('d-2.in ↔ d-1.p1')
  })

  it('筛选支持关键字、按器件、只看异常，并保留原下标', () => {
    const rows = [
      wire({ id: 'lw-0001', code: 'W01', remark: '常电' }),
      wire({ id: 'lw-0002', code: 'W02', fromPort: 'p2', toPort: 'out', remark: '搭铁' }),
      wire({ id: 'lw-0003', code: 'W03', toDevice: 'd-x', remark: '失效' })
    ]
    const issues = logicalWireIssues(rows, devices)
    expect(
      filterLogicalWires(rows, devices, issues, { deviceId: 'd-2' }).map((item) => item.index)
    ).toEqual([0, 1])
    expect(
      filterLogicalWires(rows, devices, issues, { query: '搭铁' }).map((item) => item.index)
    ).toEqual([1])
    expect(
      filterLogicalWires(rows, devices, issues, { onlyIssues: true }).map((item) => item.index)
    ).toEqual([2])
  })

  it('端点文案如实标出失效引用，下拉候选保留当前失效值', () => {
    const text = logicalEndpointText('d-x', 'p1', devices)
    expect(text).toContain('器件已不存在')
    expect(logicalDeviceOptions(devices, 'd-x')[0]).toEqual({
      value: 'd-x',
      label: 'd-x（器件已不存在）'
    })
    expect(logicalPortOptions(devices, 'd-2', 'missing')[0]).toEqual({
      value: 'missing',
      label: 'missing（端口不存在）'
    })
  })
})