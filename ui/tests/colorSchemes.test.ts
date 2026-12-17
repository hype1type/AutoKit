import { describe, expect, it } from 'vitest'

import {
  COLOR_SCHEMES,
  DEFAULT_COLOR_SCHEME,
  normalizeColorScheme,
  schemeById,
  schemeCardStyle
} from '../src/ui/colorSchemes'

describe('配色方案元数据', () => {
  it('六套方案 id 唯一，默认是 blue', () => {
    const ids = COLOR_SCHEMES.map((item) => item.id)
    expect(new Set(ids).size).toBe(ids.length)
    expect(ids).toContain(DEFAULT_COLOR_SCHEME)
    expect(COLOR_SCHEMES).toHaveLength(6)
  })

  it('未知 / 空 / 非字符串一律回退默认蓝', () => {
    expect(normalizeColorScheme(undefined)).toBe('blue')
    expect(normalizeColorScheme(null)).toBe('blue')
    expect(normalizeColorScheme('neon')).toBe('blue')
    expect(normalizeColorScheme(123)).toBe('blue')
  })

  it('大小写和首尾空格能认出来', () => {
    expect(normalizeColorScheme(' Teal ')).toBe('teal')
    expect(schemeById('AMBER').name).toBe('暖琥珀')
  })

  it('卡片样式变量从配色元数据派生', () => {
    const teal = COLOR_SCHEMES.find((item) => item.id === 'teal')!
    const style = schemeCardStyle(teal)
    expect(style['--sc-accent']).toBe(teal.swatches[0])
    expect(style['--sc-bg']).toBe(teal.thumb.bg)
  })
})