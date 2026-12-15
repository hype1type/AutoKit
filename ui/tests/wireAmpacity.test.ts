/**
 * 载流量表与降额。
 *
 * 这张表是**写死的口径**，所以测试的重点不是「算得准不准」，而是：
 * - 降额确实乘上了（成束 0.7）；
 * - 非标线径取「不大于它的最大档」（宁可少给，不能多给）；
 * - 没填线径返回 `null` 而不是 0（0 会让下游把「没填」当成「一点电流都带不动」）。
 */
import { describe, expect, it } from 'vitest'

import { ampacityOf, ampacityText, DUTY_FACTOR } from '../src/ui/wireAmpacity'

describe('载流量', () => {
  it('0.75 mm² 成束 9.8 A（14 × 0.7）', () => {
    expect(ampacityOf(75)).toBe(9.8)
  })

  it('同一线径单根就是表值（14 A）', () => {
    expect(ampacityOf(75, 'single')).toBe(14)
  })

  it('高温区比成束松一点（14 × 0.85 = 11.9）', () => {
    expect(ampacityOf(75, 'hot')).toBe(11.9)
  })

  it('非标线径取不大于它的最大档：1.2 mm² 按 1.0 算', () => {
    expect(ampacityOf(120, 'single')).toBe(ampacityOf(100, 'single'))
  })

  it('超过最大档按最大档算（8 mm² 也按 6.0）', () => {
    expect(ampacityOf(800, 'single')).toBe(45)
  })

  it('没填线径返回 null（不是 0）', () => {
    expect(ampacityOf(null)).toBeNull()
    expect(ampacityOf(0)).toBeNull()
  })

  it('系数表只有三档，默认口径是成束', () => {
    expect(DUTY_FACTOR).toEqual({ single: 1, loom: 0.7, hot: 0.85 })
    expect(ampacityOf(150)).toBe(ampacityOf(150, 'loom'))
  })

  it('提示语把线径、口径、安数写在一起', () => {
    expect(ampacityText(75)).toBe('0.75 mm² 成束 9.8 A')
    expect(ampacityText(150, 'hot')).toBe('1.5 mm² 高温区 17 A')
    expect(ampacityText(null)).toBe('线径没填')
  })
})