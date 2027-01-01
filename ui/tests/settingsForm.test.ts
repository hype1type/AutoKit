/**
 * 设置页的展示规则（`ui/settingsForm.ts`）。
 *
 * 这几条以前散在模板里（`Math.round(x * 100) + '%'`、`exists ? '已就位' : '找不到'`），
 * 改一处就要在整页里找一遍。提出来之后顺手钉住两个易错点：缺值不能出 `NaN%`，
 * 还没读到状态不能显示成「找不到」。
 */
import { describe, expect, it } from 'vitest'

import { TABS, macroDirText, pct, placeTag, px, visibleTabs } from '../src/ui/settingsForm'
import type { PlatformCapabilities } from '../src/api/system'

describe('数值怎么念', () => {
  it('比例按百分数四舍五入', () => {
    expect(pct(0.34)).toBe('34%')
    expect(pct(0.3456)).toBe('35%')
    expect(pct(1)).toBe('100%')
  })

  it('缺值按 0 算，不出 NaN', () => {
    expect(pct(undefined)).toBe('0%')
    expect(pct(null)).toBe('0%')
    expect(pct(Number.NaN)).toBe('0%')
    expect(px(undefined)).toBe('0 px')
  })

  it('像素取整', () => {
    expect(px(420)).toBe('420 px')
    expect(px(419.6)).toBe('420 px')
  })
})

describe('路径状态标签', () => {
  it('就位与找不到是两种颜色两种说法', () => {
    expect(placeTag(true)).toEqual({ text: '已就位', type: 'success' })
    expect(placeTag(false)).toEqual({ text: '找不到', type: 'danger' })
  })

  it('还没读到状态时说「未检查」，不能吓唬成「找不到」', () => {
    expect(placeTag(undefined)).toEqual({ text: '未检查', type: 'info' })
    expect(placeTag(null).text).toBe('未检查')
  })

  it('带主语：标签贴在「脚本文件夹」旁边时要说清指的是那个脚本', () => {
    expect(placeTag(true, '脚本')).toEqual({ text: '脚本已就位', type: 'success' })
    expect(placeTag(false, '解释器').text).toBe('解释器找不到')
  })
})

describe('宏目录的回退', () => {
  it('自己配了就用自己的', () => {
    expect(macroDirText('D:\\macro', 'D:\\scripts')).toBe('D:\\macro')
  })

  it('留空时把回退值写出来，别让人以为要重填', () => {
    expect(macroDirText('', 'D:\\scripts')).toBe('D:\\scripts（跟脚本文件夹）')
    expect(macroDirText('   ', '  D:\\scripts ')).toBe('D:\\scripts（跟脚本文件夹）')
  })

  it('两个都没配时说清先配哪个', () => {
    expect(macroDirText('', '')).toBe('还没配，先设脚本文件夹')
  })
})

describe('标签页', () => {
  it('外观与布局放第一个（最常改的）', () => {
    expect(TABS[0]?.value).toBe('look')
  })

  it('外部程序单独占一页，不和外观挤在一起', () => {
    const values = TABS.map((tab) => tab.value)
    expect(values).toContain('paths')
    expect(new Set(values).size).toBe(values.length)
  })

  it('更新说明独立占一页，排在关于前面，Android 也能看到', () => {
    const values = TABS.map((tab) => tab.value)
    expect(values).toContain('updates')
    expect(values.indexOf('updates')).toBeLessThan(values.indexOf('about'))
    const android = { platform: 'android' } as PlatformCapabilities
    expect(visibleTabs(android).map((tab) => tab.value)).toContain('updates')
  })
})
