import { describe, expect, it } from 'vitest'

import { trashMatch } from '../src/ui/trashSearch'

describe('trashMatch', () => {
  it('空查询和纯空白匹配全部行', () => {
    expect(trashMatch('', 'HX01')).toBe(true)
    expect(trashMatch('   ', 'HX01')).toBe(true)
  })

  it('大小写不敏感，跨字段拼接后命中', () => {
    expect(trashMatch('hx01', 'HX01', '主线束')).toBe(true)
    expect(trashMatch('主线束 hx01', 'HX01', '主线束')).toBe(true)
  })

  it('多个关键词必须同时命中，缺一个就不匹配', () => {
    expect(trashMatch('hx01 主线', 'HX01', '主线束')).toBe(true)
    expect(trashMatch('hx01 副线', 'HX01', '主线束')).toBe(false)
  })

  it('数字字段和空字段也能安全参与匹配', () => {
    expect(trashMatch('3', '历史', 3, null, undefined)).toBe(true)
    expect(trashMatch('undefined', null, undefined)).toBe(false)
  })
})