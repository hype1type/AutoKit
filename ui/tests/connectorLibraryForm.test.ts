/**
 * 接插件库表单的纯换算。
 *
 * 重点钉两件事：**空值不许变成 0**（0 mm² 的线不存在，默认 0 会让适配区间悄悄算错）、
 * **线径往返不失真**（`35` ↔ `0.35`，不能出现 `0.35000000000000003`）。
 */
import { describe, expect, it } from 'vitest'

import {
  emptyPart,
  extraSummary,
  mm2Text,
  parseFits,
  parseMm2,
  partSummary,
  validatePart,
  wireRangeText
} from '../src/ui/connectorLibraryForm'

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

  it('分组必填（区分 DG / 安普等接插件体系）', () => {
    const part = { ...emptyPart('端子'), code: 'DJ621-E6.3B', group: '  ' }
    expect(validatePart(part)).toContain('分组')
  })

  it('新建默认归 DG，也可以填其他分组', () => {
    expect(emptyPart('护套').group).toBe('DG')
    expect(emptyPart('护套', '安普').group).toBe('安普')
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

describe('摘要去重（列表行右边只留名称没说过的）', () => {
  const housing = {
    ...emptyPart('护套'),
    code: 'DJ7021-6.3-21',
    name: '2 孔 6.3 扁平护套（插座）',
    cavities: 2,
    series: '6.3',
    gender: '插座'
  }

  it('名称自带孔数/系列/公母时，右边一个字都不留', () => {
    expect(partSummary(housing)).toBe('2 孔 · 6.3 · 插座')
    expect(extraSummary(housing)).toBe('')
  })

  it('端子的线径名称里没有，照常留下', () => {
    const terminal = {
      ...emptyPart('端子'),
      code: 'DJ621-E6.3B',
      name: '6.3 片形插座端子',
      series: '6.3',
      gender: '插座',
      wireLo: 100,
      wireHi: 150
    }
    // 6.3 与 插座 都在名称里，只剩线径
    expect(extraSummary(terminal)).toBe('1~1.5 mm²')
  })

  it('名称被改成「护套 A」之后，孔数/系列/公母会自己补回右边', () => {
    const renamed = { ...housing, name: '护套 A' }
    expect(extraSummary(renamed)).toBe('2 孔 · 6.3 · 插座')
  })

  it('名称里的数字和字段不一致时，字段照常露出来', () => {
    // 名称写 4 孔、孔数字段是 6：不能因为名称里有个「4」就把 6 孔藏了
    const stale = { ...housing, name: '4 孔 6.3 扁平护套（插座）' }
    expect(extraSummary(stale)).toBe('2 孔')
  })
})
