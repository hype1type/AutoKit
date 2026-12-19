import { describe, expect, it } from 'vitest'

import { classifyDevice, symbolOfNode, SYMBOL_LEGEND, SYMBOL_SPECS } from '../src/ui/schematicSymbols'

describe('schematicSymbols (2.1)', () => {
  it('按 category / name / tag 归类设备，认不出归通用负载', () => {
    expect(classifyDevice({ name: '主继电器' })).toBe('relay')
    expect(classifyDevice({ name: '前照灯' })).toBe('lamp')
    expect(classifyDevice({ name: '雨刮电机' })).toBe('motor')
    expect(classifyDevice({ category: '控制器', name: 'BCM' })).toBe('controller')
    expect(classifyDevice({ name: '蓄电池' })).toBe('battery')
    expect(classifyDevice({ name: '未知装置' })).toBe('load')
    expect(classifyDevice(null)).toBe('')
  })

  it('没有挂设备的接插件仍按孔位框画，不硬套设备符号', () => {
    expect(symbolOfNode({ kind: 'connector' })).toBe('connector')
    expect(symbolOfNode({ kind: 'connector', device: { name: '门锁开关' } })).toBe('switch')
    expect(symbolOfNode({ kind: 'fuse' })).toBe('fuse')
    expect(symbolOfNode({ kind: 'ground' })).toBe('ground')
  })

  it('图例每种符号都有名称和标准出处，且不重复', () => {
    expect(new Set(SYMBOL_LEGEND).size).toBe(SYMBOL_LEGEND.length)
    for (const kind of SYMBOL_LEGEND) {
      expect(SYMBOL_SPECS[kind].label.length).toBeGreaterThan(0)
      expect(SYMBOL_SPECS[kind].standard).toContain('GB/T 4728')
    }
  })
})