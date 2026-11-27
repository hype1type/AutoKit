/**
 * 组里子字段的编辑规则（`ui/blockSubForm.ts`）。
 *
 * 这几条都是「看起来没事、改错了很久才发现」的：子键只在组内查重（和顶层块键
 * 两个命名空间）、改显示名只在键还是「字段N」时才动键、候选值一行顿号拆数组。
 */
import { describe, expect, it } from 'vitest'

import { addSubField, setOptionsText, settleSubKeys, subKey } from '../src/ui/blockSubForm'
import { blankBlockForm } from '../src/ui/templateForms'

describe('subKey', () => {
  it('从「字段」开始，被占就往后数', () => {
    expect(subKey([])).toBe('字段')
    expect(subKey([{ 键: '字段' }])).toBe('字段2')
    expect(subKey([{ 键: '字段' }, { 键: '字段2' }])).toBe('字段3')
    expect(subKey([{ 键: '件号' }])).toBe('字段')
  })
})

describe('addSubField', () => {
  it('加一个空子字段：键自动、类型文字、半栏', () => {
    const form = blankBlockForm([])
    addSubField(form)
    expect(form.子块?.map((sub) => sub.键)).toEqual(['字段'])
    expect(form.子块?.[0]?.类型).toBe('文字')
    expect(form.子块?.[0]?.占宽).toBe('半栏')
    addSubField(form)
    expect(form.子块?.map((sub) => sub.键)).toEqual(['字段', '字段2'])
  })
})

describe('setOptionsText', () => {
  it('顿号 / 中英文逗号都能拆，空串丢掉', () => {
    const target: { 选项?: string[] } = {}
    setOptionsText(target, 'AAA、BBB, CCC，')
    expect(target.选项).toEqual(['AAA', 'BBB', 'CCC'])
    setOptionsText(target, '')
    expect(target.选项).toEqual([])
  })
})

describe('settleSubKeys', () => {
  it('还叫「字段N」的键，用显示名重算', () => {
    const form = blankBlockForm([])
    form.子块 = [
      { 键: '字段', 显示名: '件号', 类型: '文字' },
      { 键: '字段2', 显示名: '品牌', 类型: '文字' }
    ] as never
    settleSubKeys(form)
    expect(form.子块?.map((sub) => sub.键)).toEqual(['件号', '品牌'])
  })

  it('用户自己起的键不动（改显示名不该搬数据落点）', () => {
    const form = blankBlockForm([])
    form.子块 = [{ 键: 'part_no', 显示名: '件号', 类型: '文字' }] as never
    settleSubKeys(form)
    expect(form.子块?.[0]?.键).toBe('part_no')
  })

  it('显示名去掉文件名非法字符后再当键；重名就放弃', () => {
    const form = blankBlockForm([])
    form.子块 = [
      { 键: '字段', 显示名: 'a/b', 类型: '文字' },
      { 键: '字段2', 显示名: '件号', 类型: '文字' },
      { 键: '字段3', 显示名: '件号', 类型: '文字' }
    ] as never
    settleSubKeys(form)
    expect(form.子块?.map((sub) => sub.键)).toEqual(['ab', '件号', '字段3'])
  })
})
