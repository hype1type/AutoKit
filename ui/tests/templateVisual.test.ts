/**
 * 数据模板页「预览 + 检查器」布局的显示换算。
 *
 * 占宽短标签必须和 Demo 的 12 栏文案一致；分组 / 对齐缺省不能出现空串或 undefined。
 */
import { describe, expect, it } from 'vitest'

import { alignSummary, padIndex, widthLabel } from '../src/ui/templateVisual'

describe('widthLabel', () => {
  it('常用档位写短词：整 / 半 / 2/3', () => {
    expect(widthLabel(12)).toBe('整')
    expect(widthLabel(6)).toBe('半')
    expect(widthLabel(8)).toBe('2/3')
  })

  it('其余占宽写 n/12，越界也按整行兜底', () => {
    expect(widthLabel(4)).toBe('4/12')
    expect(widthLabel(7)).toBe('7/12')
    expect(widthLabel(13)).toBe('整')
  })
})

describe('alignSummary', () => {
  it('有分组就显示分组，对齐翻成中文', () => {
    expect(alignSummary({ 分组: '尺寸', 对齐: '中' } as never)).toBe('尺寸 · 居中')
  })

  it('缺省分组显示「不分组」，缺省对齐按左对齐', () => {
    expect(alignSummary({} as never)).toBe('不分组 · 居左')
  })
})

describe('padIndex', () => {
  it('两位序号', () => {
    expect(padIndex(0)).toBe('01')
    expect(padIndex(11)).toBe('12')
  })
})