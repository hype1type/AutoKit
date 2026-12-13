/**
 * 行窗口化的算术：导线表 195 行只画看得见那一段，靠的就是这几个数。
 * 算错的后果很难看 —— 滚到底滚不出来、行越滚越偏 —— 所以单独钉住。
 */
import { describe, expect, it } from 'vitest'

import { visibleRange } from '../src/ui/harnessWire'

const ROW = 30
const OVER = 8

describe('visibleRange', () => {
  it('没行就一行都不画', () => {
    expect(visibleRange(0, 0, 420, ROW, OVER)).toEqual({ first: 0, count: 0 })
  })

  it('在顶上：从第 0 行起，画满一屏加余量', () => {
    // 420/30 = 14 行一屏 + 上下余量 16 + 补齐 2
    expect(visibleRange(195, 0, 420, ROW, OVER)).toEqual({ first: 0, count: 32 })
  })

  it('滚到底：最后一行一定在画的那一段里，而且填满一屏', () => {
    const scrollTop = 195 * ROW - 420
    const { first, count } = visibleRange(195, scrollTop, 420, ROW, OVER)
    expect(first + count).toBe(195)
    expect(count).toBe(32)
  })

  it('滚过头 / 负的滚动位置都不越界', () => {
    expect(visibleRange(195, -50, 420, ROW, OVER).first).toBe(0)
    const tail = visibleRange(195, 999999, 420, ROW, OVER)
    expect(tail.first).toBe(163)
    expect(tail.first + tail.count).toBe(195)
  })

  it('总行数少于一屏：全部画出来，不多画', () => {
    expect(visibleRange(3, 0, 420, ROW, OVER)).toEqual({ first: 0, count: 3 })
  })

  it('行高给 0 也不炸（量不到布局时按 1 px 兜底）', () => {
    const { first, count } = visibleRange(10, 0, 420, 0, OVER)
    expect(first).toBe(0)
    expect(count).toBe(10)
  })
})
