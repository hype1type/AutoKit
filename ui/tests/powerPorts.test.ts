import { describe, expect, it } from 'vitest'

import type { DeviceRow } from '../src/api/harness'
import {
  formatPortRef,
  parsePortRef,
  rawPortRefWarning,
  resolveSourcePort,
  sourcePortLabel,
  sourcePortOptions
} from '../src/ui/powerPorts'

const devices: DeviceRow[] = [
  {
    id: 'd-src', tag: 'BAT1', name: '蓄电池', category: '电源', systemTag: '', location: '', coord: '', remark: '',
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
    id: 'd-sw', tag: 'S1', name: '开关', category: '开关', systemTag: '', location: '', coord: '', remark: '',
    functional: {
      kind: 'switch',
      ports: [{ id: '1', name: '公共端', role: 'common' }],
      links: [],
      positions: []
    }
  }
]

describe('powerPorts 上游端口引用', () => {
  it('解析与格式化 器件id:端口id', () => {
    expect(parsePortRef(' d-src:B+ ')).toEqual({ deviceId: 'd-src', portId: 'B+' })
    expect(parsePortRef('d-src')).toBeNull()
    expect(parsePortRef(':B+')).toBeNull()
    expect(parsePortRef('')).toBeNull()
    expect(formatPortRef('d-src', 'B+')).toBe('d-src:B+')
  })

  it('解析成可读标签，角色不合适只提示不判无效', () => {
    const hit = resolveSourcePort('d-src:B+', devices)
    expect(hit?.roleOk).toBe(true)
    expect(hit?.deviceTag).toBe('BAT1')
    expect(hit?.portName).toBe('正极')
    expect(sourcePortLabel('d-src:B+', devices)).toContain('BAT1.B+')
    const common = resolveSourcePort('d-sw:1', devices)
    expect(common?.roleOk).toBe(false)
    expect(common?.warning).toContain('不是供电')
  })

  it('格式 / 存在性提示给到具体原因', () => {
    expect(rawPortRefWarning('', devices)).toBe('')
    expect(rawPortRefWarning('d-src', devices)).toContain('格式不对')
    expect(rawPortRefWarning('d-9:B+', devices)).toContain('不存在的器件')
    expect(rawPortRefWarning('d-src:X', devices)).toContain('不存在')
    expect(rawPortRefWarning('d-src:B+', devices)).toBe('')
  })

  it('候选端口默认只列供电/输出/双向，供电排在前面', () => {
    const onlySource = sourcePortOptions(devices)
    expect(onlySource.map((item) => item.value)).toEqual(['d-src:B+'])
    const all = sourcePortOptions(devices, { includeNonSource: true })
    expect(all.map((item) => item.value)).toEqual(['d-src:B+', 'd-src:B-', 'd-sw:1'])
    expect(all[1].roleOk).toBe(false)
  })
})
