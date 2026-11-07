/**
 * 「条目标题取自某个块」的读法（纯函数）。
 *
 * 块的值有三种形态（字符串 / 数组 / 对象），三种都要能读成一行字。
 * 之前这段嵌在视图里，形状一变只能打开页面肉眼确认。
 */
import { describe, expect, it } from 'vitest'

import type { Entry } from '../src/api/pages'
import { titleFromBlock } from '../src/ui/entryTitle'

function entry(块: Record<string, unknown>): Entry {
  return { id: 'e1', 标题: '旧标题', 块, 更新时间: '' }
}

describe('titleFromBlock', () => {
  it('普通字段就是那一格的字', () => {
    expect(titleFromBlock(entry({ 名称: ' 前围板 ' }), '名称')).toBe('前围板')
  })

  it('多值用空格拼起来', () => {
    expect(titleFromBlock(entry({ 标准件: ['Q1001', 'Q1002'] }), '标准件')).toBe('Q1001 Q1002')
  })

  it('对象优先零件编号，其次文件名', () => {
    expect(titleFromBlock(entry({ 知识: { 零件编号: 'P-1', 文件名: 'a.dwg' } }), '知识')).toBe('P-1')
    expect(titleFromBlock(entry({ 知识: { 文件名: 'a.dwg' } }), '知识')).toBe('a.dwg')
  })

  it('对象里两个都没有 → 空串（不乱取别的字段）', () => {
    expect(titleFromBlock(entry({ 知识: { 其它: 'x' } }), '知识')).toBe('')
  })

  it('块不存在 / 为 null / 没配来源 → 空串', () => {
    expect(titleFromBlock(entry({}), '名称')).toBe('')
    expect(titleFromBlock(entry({ 名称: null }), '名称')).toBe('')
    expect(titleFromBlock(entry({ 名称: 'x' }), '')).toBe('')
  })

  it('数字也读得成字', () => {
    expect(titleFromBlock(entry({ 数量: 12 }), '数量')).toBe('12')
  })
})
