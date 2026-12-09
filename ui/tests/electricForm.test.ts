/**
 * 电器库表单的纯换算。
 *
 * 重点钉两件事：**空值不许变成 0**（0 mm² 的线不存在，默认 0 会让适配区间悄悄算错）、
 * **线径往返不失真**（`35` ↔ `0.35`，不能出现 `0.35000000000000003`）。
 */
import { describe, expect, it } from 'vitest'

import type { GuessRow } from '../src/api/electric'
import {
  emptyPart,
  fillGuess,
  mm2Text,
  parseFits,
  parseMm2,
  partSummary,
  validatePart,
  wireRangeText
} from '../src/ui/electricForm'

describe('线径换算', () => {
  it('内部存 mm²×100，显示去掉多余的零', () => {
    expect(mm2Text(35)).toBe('0.35')
    expect(mm2Text(150)).toBe('1.5')
    expect(mm2Text(100)).toBe('1')
    expect(mm2Text(250)).toBe('2.5')
  })

  it('空值显示空串，不是 0', () => {
    expect(mm2Text(null)).toBe('')
    expect(mm2Text(undefined)).toBe('')
  })

  it('录进来能转回整数，往返不失真', () => {
    for (const value of [35, 50, 75, 100, 150, 250]) {
      expect(parseMm2(mm2Text(value))).toBe(value)
    }
  })

  it('认不出的、负数、空串一律 null（绝不默认 0）', () => {
    expect(parseMm2('')).toBeNull()
    expect(parseMm2('   ')).toBeNull()
    expect(parseMm2('abc')).toBeNull()
    expect(parseMm2('-1')).toBeNull()
  })

  it('带单位的也认（人从图纸上抄常常带 mm²）', () => {
    expect(parseMm2('1.5mm²')).toBe(150)
    expect(parseMm2('0.35 mm2')).toBe(35)
  })
})

describe('区间显示', () => {
  it('两端都有、只有一端、都没有', () => {
    expect(wireRangeText(35, 75)).toBe('0.35~0.75 mm²')
    expect(wireRangeText(50, null)).toBe('≥0.5 mm²')
    expect(wireRangeText(null, 200)).toBe('≤2 mm²')
    expect(wireRangeText(null, null)).toBe('')
  })
})

describe('适配覆盖', () => {
  it('中英文逗号、顿号、空格都当分隔符，空项丢掉', () => {
    expect(parseFits('A1,B2')).toEqual(['A1', 'B2'])
    expect(parseFits('A1，B2、C3 D4')).toEqual(['A1', 'B2', 'C3', 'D4'])
    expect(parseFits('   ')).toEqual([])
  })
})

describe('保存前校验', () => {
  it('件号必填', () => {
    const part = { ...emptyPart('端子'), code: '  ' }
    expect(validatePart(part)).toContain('件号')
  })

  it('护套必须填孔数（孔位定义的行数靠它生成）', () => {
    const part = { ...emptyPart('护套'), code: 'DJ7021-6.3-21' }
    part.cavities = null
    expect(validatePart(part)).toContain('孔数')
  })

  it('线径下限不能大于上限', () => {
    const part = { ...emptyPart('端子'), code: 'DJ621-E6.3B', wireLo: 200, wireHi: 100 }
    expect(validatePart(part)).toContain('写反')
  })

  it('合格的一条不给错误', () => {
    const part = { ...emptyPart('护套'), code: 'DJ7021-6.3-21' }
    expect(validatePart(part)).toBe('')
  })
})

describe('列表摘要', () => {
  it('护套先显示孔数，其余看线径', () => {
    const housing = { ...emptyPart('护套'), code: 'DJ7021-6.3-21', cavities: 6, series: '6.3' }
    expect(partSummary(housing)).toBe('6 孔 · 6.3')

    const terminal = {
      ...emptyPart('端子'),
      code: 'DJ621-E6.3B',
      series: '6.3',
      wireLo: 100,
      wireHi: 150
    }
    expect(partSummary(terminal)).toBe('6.3 · 1~1.5 mm²')
  })
})

/** 一条「按件号猜出来」的结果，用例里只改关心的字段。 */
function guess(patch: Partial<GuessRow>): GuessRow {
  return {
    code: 'DJ7021-6.3-21',
    kind: '护套',
    name: '2 孔 6.3 扁平护套（插座）',
    series: '6.3',
    cavities: 2,
    gender: '插座',
    wireLo: null,
    wireHi: null,
    rule: 'dj',
    title: '扁平护套 · 2 孔 · 6.3 mm · 插座护套（母端）',
    confidence: 90,
    notes: [],
    ...patch
  }
}

describe('按件号填字段', () => {
  it('护套：类别 / 名称 / 系列 / 孔数 / 公母都填上', () => {
    const draft = emptyPart('护套')
    const filled = fillGuess(draft, guess({}))

    expect(filled).toEqual(['名称', '系列', '孔数', '公母'])
    expect(draft.kind).toBe('护套')
    expect(draft.cavities).toBe(2)
    expect(draft.series).toBe('6.3')
    expect(draft.gender).toBe('插座')
  })

  it('猜成端子时清掉孔数（端子上带孔数是脏数据）', () => {
    const draft = emptyPart('护套')
    const filled = fillGuess(
      draft,
      guess({ kind: '端子', cavities: null, name: '6.3 片形插座端子', wireLo: 100, wireHi: 150 })
    )

    expect(draft.kind).toBe('端子')
    expect(draft.cavities).toBeNull()
    expect(draft.wireLo).toBe(100)
    expect(draft.wireHi).toBe(150)
    expect(filled).toContain('类别')
    expect(filled).not.toContain('孔数')
  })

  it('改件号重解析：直读字段跟着重算，不留上一个件号的残值', () => {
    const draft = { ...emptyPart('护套'), series: '4.8', cavities: 6, gender: '插头' }
    const filled = fillGuess(draft, guess({}))

    expect(draft.series).toBe('6.3')
    expect(draft.cavities).toBe(2)
    expect(draft.gender).toBe('插座')
    expect(filled).toContain('系列')
    expect(filled).toContain('孔数')
  })

  it('件号这一段读不出值就清空，不留旧值', () => {
    const draft = { ...emptyPart('端子'), series: '6.3', wireLo: 100, wireHi: 150 }
    fillGuess(draft, guess({ kind: '端子', name: '端子', series: '', wireLo: null, wireHi: null }))

    expect(draft.series).toBe('')
    expect(draft.wireLo).toBeNull()
    expect(draft.wireHi).toBeNull()
  })

  it('防护 / 适配覆盖 / 备注是人的判断，一个字符都不碰', () => {
    const draft = { ...emptyPart('护套'), sealing: 'IP67', fits: ['X1'], remark: '手写备注' }
    fillGuess(draft, guess({}))

    expect(draft.sealing).toBe('IP67')
    expect(draft.fits).toEqual(['X1'])
    expect(draft.remark).toBe('手写备注')
  })

  it('认不出（kind 为 null）：一个字都不改', () => {
    const draft = emptyPart('护套')
    const before = JSON.stringify(draft)
    const filled = fillGuess(draft, guess({ kind: null, name: '', series: '', cavities: null }))

    expect(filled).toEqual([])
    expect(JSON.stringify(draft)).toBe(before)
  })
})
