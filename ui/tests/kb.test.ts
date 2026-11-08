/**
 * 知识工程块的纯逻辑（`ui/kb.ts`）。
 *
 * 这些规则决定了「校对时顺不顺眼、错的数据会不会被看出来」，埋在模板里既测不到
 * 也说不清，所以单独拎出来测。
 */
import { describe, expect, it } from 'vitest'

import {
  ageLabel,
  modelOfLine,
  orderParams,
  parseReadTime,
  partsMissingInStandard,
  readTimeNote
} from '../src/ui/kb'

describe('orderParams', () => {
  it('零件编号永远第一，其余按校核表的列顺序', () => {
    const checked = {
      规格: { status: 'ok', expected: '', actual: '' },
      s: { status: 'ok', expected: '', actual: '' },
      k: { status: 'ok', expected: '', actual: '' }
    }
    const names = ['k', '零件编号', 's', '材料', '规格']
    expect(orderParams(names, checked)).toEqual(['零件编号', '规格', 's', 'k', '材料'])
  })

  it('没有校核结论时只把零件编号提到前面，其余保持原顺序', () => {
    expect(orderParams(['b', '零件编号', 'a'])).toEqual(['零件编号', 'b', 'a'])
  })

  it('校核表里没有的参数排最后（不会因为排序丢参数）', () => {
    const checked = { da: { status: 'ok', expected: '', actual: '' } }
    expect(orderParams(['材料', 'da', '备注'], checked)).toEqual(['da', '材料', '备注'])
  })
})

describe('读取时间', () => {
  const now = new Date(2026, 10, 8, 14, 30, 0)

  it('认 zh-CN 的 toLocaleString 和 ISO 两种写法', () => {
    expect(parseReadTime('2026/11/8 09:05:00')?.getHours()).toBe(9)
    expect(parseReadTime('2026-11-08 09:05')?.getMinutes()).toBe(5)
    expect(parseReadTime('')).toBeNull()
    expect(parseReadTime('随便写的')).toBeNull()
  })

  it('当天显示小时、隔天显示天数，样式带「读取于」', () => {
    expect(readTimeNote('2026/11/8 12:30:00', now)).toEqual({
      text: '读取于 11-08 12:30 · 2 小时前',
      stale: false
    })
    expect(readTimeNote('2026/11/6 12:30:00', now).text).toBe('读取于 11-06 12:30 · 2 天前')
  })

  it('超过一天标黄（stale）；解析不出来就不显示，不猜', () => {
    expect(readTimeNote('2026/11/6 12:30:00', now).stale).toBe(true)
    expect(readTimeNote('2026/11/8 12:30:00', now).stale).toBe(false)
    expect(readTimeNote(undefined, now)).toEqual({ text: '', stale: false })
  })

  it('相对时间的边界：刚刚 / 分钟 / 小时 / 天', () => {
    const at = (minutes: number) => ageLabel(new Date(now.getTime() - minutes * 60000), now)
    expect(at(0)).toBe('刚刚')
    expect(at(5)).toBe('5 分钟前')
    expect(at(90)).toBe('1 小时前')
    expect(at(60 * 26)).toBe('1 天前')
  })
})

describe('partsMissingInStandard', () => {
  /** 型号 → 品种（真实规则在 core，这里只演示 `Q32005` → `Q320`）。 */
  const variety = (model: string) => model.replace(/\d{2}$/, '')

  it('按**品种**比，不按完整编号（同品种不同规格不算冲突）', () => {
    expect(
      partsMissingInStandard(['Q32005', 'Q32105'], ['Q32010\t六角螺栓'], variety)
    ).toEqual(['Q32105'])
  })

  it('标准件块空着就不说话（没填就是没填，不是冲突）', () => {
    expect(partsMissingInStandard(['Q32005'], [], variety)).toEqual([])
  })

  it('返回的是零件编号，提示里对得上「是哪一块」', () => {
    expect(partsMissingInStandard(['Q99905'], ['Q32010\t六角螺栓'], variety)).toEqual(['Q99905'])
  })

  it('标准件块的一行只取型号那一段', () => {
    expect(modelOfLine('Q32010\t六角头螺栓')).toBe('Q32010')
    expect(modelOfLine('Q32010')).toBe('Q32010')
  })
})
