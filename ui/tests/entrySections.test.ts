import { describe, expect, it } from 'vitest'
import type { BlockDef } from '../src/api/pages'
import { buildEntrySections } from '../src/ui/entrySections'

function block(partial: Partial<BlockDef> & { 键: string; 类型: string }): BlockDef {
  return {
    显示名: partial.键,
    分组: '',
    占宽: '半栏',
    必填: false,
    单位: '',
    选项: [],
    说明: '',
    对齐: '左',
    字号: '正常',
    ...partial
  } as BlockDef
}

describe('buildEntrySections', () => {
  it('未分组时按类型归到固定顺序的四节，并保留节内原顺序', () => {
    const sections = buildEntrySections([
      block({ 键: 'f1', 显示名: '编号', 类型: '文字' }),
      block({ 键: 'f2', 显示名: '检查日期', 类型: '日期' }),
      block({ 键: 'f3', 显示名: '检查记录', 类型: '长文本' }),
      block({ 键: 'f4', 显示名: '检查状态', 类型: '下拉' }),
      block({ 键: 'f5', 显示名: '现场照片', 类型: '图片' }),
      block({ 键: 'f6', 显示名: '标签', 类型: '标签' })
    ])
    expect(sections.map((s) => [s.key, s.title])).toEqual([
      ['basic', '基本信息'],
      ['body', '检查内容'],
      ['attach', '现场附件']
    ])
    expect(sections[0].blocks.map((b) => b.键)).toEqual(['f1', 'f2', 'f4', 'f6'])
    expect(sections[1].blocks.map((b) => b.键)).toEqual(['f3'])
    expect(sections[2].blocks.map((b) => b.键)).toEqual(['f5'])
  })

  it('不是检查类模板时用通用节名，空桶不出现', () => {
    const sections = buildEntrySections([
      block({ 键: 'a', 显示名: '名称', 类型: '文字' }),
      block({ 键: 'b', 显示名: '备注', 类型: '长文本' })
    ])
    expect(sections.map((s) => [s.key, s.title])).toEqual([
      ['basic', '基本信息'],
      ['body', '内容记录']
    ])
  })

  it('模板明确配了分组时严格按分组原序分节', () => {
    const sections = buildEntrySections([
      block({ 键: 'a', 显示名: '编号', 类型: '文字', 分组: '标识' }),
      block({ 键: 'b', 显示名: '照片', 类型: '图片', 分组: '证据' }),
      block({ 键: 'c', 显示名: '日期', 类型: '日期', 分组: '标识' })
    ])
    expect(sections.map((s) => [s.key, s.title])).toEqual([
      ['group:标识', '标识'],
      ['group:证据', '证据']
    ])
    expect(sections[0].blocks.map((b) => b.键)).toEqual(['a', 'c'])
  })

  it('表格 / BOM 进「表格与清单」，分隔线不进分节', () => {
    const sections = buildEntrySections([
      block({ 键: 'a', 显示名: '名称', 类型: '文字' }),
      block({ 键: 'sep', 显示名: '分割', 类型: '分隔线' }),
      block({ 键: 't', 显示名: '明细', 类型: '表格' }),
      block({ 键: 'bom', 显示名: 'BOM', 类型: 'BOM清单' })
    ])
    expect(sections.map((s) => [s.key, s.title])).toEqual([
      ['basic', '基本信息'],
      ['data', '表格与清单']
    ])
    expect(sections[1].blocks.map((b) => b.键)).toEqual(['t', 'bom'])
  })
})