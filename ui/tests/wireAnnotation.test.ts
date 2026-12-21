import { describe, expect, it } from 'vitest'

import {
  annotationWidth,
  buildWireAnnotation,
  fitWireAnnotation,
  truncateSignal,
  wireColorCode,
  wireLabelLines,
  wireLabelSize,
  wireSizeText
} from '../src/ui/wireAnnotation'

describe('wireAnnotation (2.4 / AN-01～AN-05)', () => {
  const levels = buildWireAnnotation({ no: 'W0001', size: 75, color: '红', color2: '白', signal: 'KL30', tableRow: 3 })

  it('L0 完整型：线号 两位小数截面 双色代号 信号名', () => {
    expect(wireSizeText(75)).toBe('0.75')
    expect(wireSizeText(null)).toBe('?')
    expect(wireColorCode('红', '白')).toBe('R/W')
    expect(wireColorCode('绿')).toBe('G')
    expect(wireColorCode('未知色')).toBe('?')
    expect(levels.full).toBe('W0001 0.75 R/W KL30')
    expect(levels.short).toBe('W0001 0.75 R/W')
    expect(levels.wireOnly).toBe('W0001')
    expect(levels.tableRef).toBe('→WT-3')
  })

  it('按宽度逐级降 L0→L3，线号本身永不截断', () => {
    const wide = annotationWidth(levels.full, 10)
    expect(fitWireAnnotation(levels, wide, 10)).toBe(levels.full)
    expect(fitWireAnnotation(levels, annotationWidth(levels.short, 10), 10)).toBe(levels.short)
    expect(fitWireAnnotation(levels, annotationWidth(levels.wireOnly, 10), 10)).toBe(levels.wireOnly)
    expect(fitWireAnnotation(levels, 10, 10)).toBe('→WT-3')
  })

  it('缺线号明确标出，不编临时编号；无导线表行号时退回线号', () => {
    const missing = buildWireAnnotation({ no: '', size: null, color: '', signal: 'GND' })
    expect(missing.missingNo).toBe(true)
    expect(missing.full).toBe('（缺线号） ? ? GND')
    expect(missing.tableRef).toBe('（缺线号）')
  })

  it('信号名只允许尾部省略号', () => {
    expect(truncateSignal('前照灯远光控制', 40, 10)).toBe('前照灯…')
    expect(truncateSignal('KL30', 100, 10)).toBe('KL30')
  })

  it('线号标签拆成两行：线号一行，截面积/颜色/信号一行；只有线号时保持一行', () => {
    expect(wireLabelLines('W0001 0.75 R/W KL30')).toEqual(['W0001', '0.75 R/W KL30'])
    expect(wireLabelLines('W0001')).toEqual(['W0001'])
    expect(wireLabelSize('W0001 0.75 R/W KL30', 10).height).toBe(28)
    expect(wireLabelSize('W0001', 10).height).toBe(18)
  })
})