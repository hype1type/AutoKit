/**
 * 接插件库表单的纯换算。
 *
 * 覆盖三件事：线径文本 ↔ 整数（`35` = 0.35 mm²）、按类别取摘要、保存前校验。
 */
import { describe, expect, it } from 'vitest'
import {
  DEFAULT_GROUP,
  emptyPart,
  extraSummary,
  hasFits,
  kindChipClass,
  mm2Text,
  normalizePartForKind,
  parseFits,
  parseMm2,
  partFootText,
  partSummary,
  validatePart,
  wireRangeText
} from '../src/ui/connectorLibraryForm'
import type { PartRow } from '../src/api/connectorLibrary'

const housing = (patch: Partial<PartRow> = {}): PartRow => ({
  ...emptyPart('护套'),
  code: 'DJ7021-6.3-21',
  name: '6.3 系列',
  series: '6.3',
  cavities: 6,
  gender: '插座',
  ...patch
})

const terminal = (patch: Partial<PartRow> = {}): PartRow => ({
  ...emptyPart('端子'),
  code: 'DJ621-6.3',
  name: '片形插座端子',
  series: '6.3',
  gender: '插座',
  wireLo: 100,
  wireHi: 150,
  ...patch
})

describe('mm2Text', () => {
  it('35 → 0.35，不出现 0.35000000000000003', () => {
    expect(mm2Text(35)).toBe('0.35')
  })
  it('100 → 1、350 → 3.5', () => {
    expect(mm2Text(100)).toBe('1')
    expect(mm2Text(350)).toBe('3.5')
  })
  it('null / undefined → 空串，不是 0', () => {
    expect(mm2Text(null)).toBe('')
    expect(mm2Text(undefined)).toBe('')
  })
})

describe('parseMm2', () => {
  it('0.35 → 35、1.5 → 150、3 → 300', () => {
    expect(parseMm2('0.35')).toBe(35)
    expect(parseMm2('1.5')).toBe(150)
    expect(parseMm2('3')).toBe(300)
  })
  it('空串 / 认不出的都当没填（null），不当 0', () => {
    expect(parseMm2('')).toBeNull()
    expect(parseMm2('   ')).toBeNull()
    expect(parseMm2('abc')).toBeNull()
    expect(parseMm2('-1')).toBeNull()
  })
  it('容忍用户带 mm² 单位', () => {
    expect(parseMm2('0.75 mm²')).toBe(75)
  })
  it('round-trip 不丢精度', () => {
    for (const text of ['0.35', '0.5', '0.75', '1.25', '2.5', '6']) {
      expect(mm2Text(parseMm2(text))).toBe(text)
    }
  })
})

describe('wireRangeText', () => {
  it('双端 / 单端 / 空', () => {
    expect(wireRangeText(35, 75)).toBe('0.35~0.75 mm²')
    expect(wireRangeText(50, null)).toBe('≥0.5 mm²')
    expect(wireRangeText(null, 200)).toBe('≤2 mm²')
    expect(wireRangeText(null, null)).toBe('')
  })
})

describe('parseFits', () => {
  it('中英文逗号、顿号、空格都当分隔符', () => {
    expect(parseFits('A,B、C；D E')).toEqual(['A', 'B', 'C', 'D', 'E'])
  })
  it('空串 → []', () => {
    expect(parseFits('')).toEqual([])
    expect(parseFits('  ， ')).toEqual([])
  })
})

describe('partSummary', () => {
  it('护套：孔数 / 系列 / 公母 / 防护', () => {
    expect(partSummary(housing())).toBe('6 孔 · 6.3 · 插座')
    expect(partSummary(housing({ sealing: '防水' }))).toBe('6 孔 · 6.3 · 插座 · 防水')
  })
  it('端子：系列 / 线径 / 公母，不混入孔数', () => {
    expect(partSummary(terminal())).toBe('6.3 · 1~1.5 mm² · 插座')
  })
  it('防水栓：系列 + 线径', () => {
    const seal: PartRow = { ...emptyPart('防水栓'), series: '6.3', wireLo: 50, wireHi: 75 }
    expect(partSummary(seal)).toBe('6.3 · 0.5~0.75 mm²')
  })
  it('盲堵 / 其它只显示系列', () => {
    const plug: PartRow = { ...emptyPart('盲堵'), series: '6.3', cavities: 6, gender: '插座' }
    expect(partSummary(plug)).toBe('6.3')
    const other: PartRow = { ...emptyPart('其它'), series: '扎带' }
    expect(partSummary(other)).toBe('扎带')
  })
})

describe('extraSummary', () => {
  it('名称已经写过的段不再重复', () => {
    const part = housing({ name: '2 孔 6.3 扁平护套（插座）', cavities: 2 })
    expect(extraSummary(part)).toBe('')
  })
  it('名称没说过的段仍然补上', () => {
    const part = housing({ name: '塑料护套', cavities: 2 })
    expect(extraSummary(part)).toBe('2 孔 · 6.3 · 插座')
  })
})

describe('partFootText', () => {
  it('各类别取各自最关键字段', () => {
    expect(partFootText(housing({ sealing: 'IP67' }))).toBe('IP67')
    expect(partFootText(housing({ sealing: '', cavities: 4 }))).toBe('4 孔')
    expect(partFootText(terminal({ gender: '插头' }))).toBe('插头')
    const seal: PartRow = { ...emptyPart('防水栓'), wireLo: 50, wireHi: 75 }
    expect(partFootText(seal)).toBe('0.5~0.75 mm²')
    const plug: PartRow = { ...emptyPart('盲堵'), series: '6.3' }
    expect(partFootText(plug)).toBe('6.3')
    const other: PartRow = { ...emptyPart('其它'), series: '' }
    expect(partFootText(other)).toBe('其它')
  })
})

describe('validatePart', () => {
  it('缺件号 / 缺分组 不过', () => {
    expect(validatePart(housing({ code: '' }))).toContain('件号')
    expect(validatePart(housing({ group: '' }))).toContain('分组')
  })
  it('非其它类别缺系列 不过', () => {
    expect(validatePart(housing({ series: '' }))).toContain('系列')
    expect(validatePart(terminal({ series: '' }))).toContain('系列')
    expect(validatePart({ ...emptyPart('其它'), code: 'X', group: DEFAULT_GROUP })).toBe('')
  })
  it('护套缺孔数 不过，其它类别不要求孔数', () => {
    expect(validatePart(housing({ cavities: null }))).toContain('孔数')
    expect(validatePart(terminal({ cavities: null }))).toBe('')
    expect(validatePart({ ...emptyPart('盲堵'), code: 'B', series: '6.3' })).toBe('')
  })
  it('端子 / 防水栓缺线径下限 不过，其它类别不要求线径', () => {
    expect(validatePart(terminal({ wireLo: null }))).toContain('线径下限')
    const seal: PartRow = { ...emptyPart('防水栓'), code: 'S', series: '6.3', wireLo: null }
    expect(validatePart(seal)).toContain('线径下限')
    expect(validatePart(housing({ wireLo: null }))).toBe('')
    const plug: PartRow = { ...emptyPart('盲堵'), code: 'P', series: '6.3', wireLo: null }
    expect(validatePart(plug)).toBe('')
  })
  it('线径下限比上限大 → 提示写反了', () => {
    expect(validatePart(terminal({ wireLo: 200, wireHi: 100 }))).toMatch(/写反/)
  })
  it('线径上限可以不填（只有下限也算有效区间）', () => {
    expect(validatePart(terminal({ wireLo: 50, wireHi: null }))).toBe('')
  })
})

describe('normalizePartForKind', () => {
  it('切成护套：清掉线径 / 电流 / 适配覆盖，补孔数默认 1', () => {
    const dirty = terminal({ currentMa: 20000, fits: ['X'], cavities: null, sealing: 'IP67' })
    const clean = normalizePartForKind({ ...dirty, kind: '护套' })
    expect(clean.cavities).toBe(1)
    expect(clean.gender).toBe('插座')
    expect(clean.sealing).toBe('IP67')
    expect(clean.wireLo).toBeNull()
    expect(clean.wireHi).toBeNull()
    expect(clean.currentMa).toBeNull()
    expect(clean.fits).toEqual([])
  })
  it('切成端子：清掉孔数 / 防护，保留适配覆盖', () => {
    const dirty = housing({ cavities: 6, sealing: 'IP67', fits: ['X'] })
    const clean = normalizePartForKind({ ...dirty, kind: '端子' })
    expect(clean.cavities).toBeNull()
    expect(clean.sealing).toBe('')
    expect(clean.fits).toEqual(['X'])
  })
  it('切成盲堵：只保留公共字段与适应配覆盖', () => {
    const dirty = terminal({ currentMa: 20000, fits: ['X'] })
    const clean = normalizePartForKind({ ...dirty, kind: '盲堵' })
    expect(clean.gender).toBe('')
    expect(clean.wireLo).toBeNull()
    expect(clean.currentMa).toBeNull()
    expect(clean.fits).toEqual(['X'])
  })
  it('切成其它：清掉所有专属字段', () => {
    const clean = normalizePartForKind({ ...housing({ sealing: 'IP67', fits: ['X'] }), kind: '其它' })
    expect(clean).toMatchObject({
      kind: '其它',
      cavities: null,
      gender: '',
      sealing: '',
      wireLo: null,
      wireHi: null,
      currentMa: null,
      fits: []
    })
  })
})

describe('类别辅助函数', () => {
  it('hasFits 只对端子 / 防水栓 / 盲堵为真', () => {
    expect(hasFits('护套')).toBe(false)
    expect(hasFits('其它')).toBe(false)
    expect(hasFits('端子')).toBe(true)
    expect(hasFits('防水栓')).toBe(true)
    expect(hasFits('盲堵')).toBe(true)
  })
  it('kindChipClass 给四类分发颜色', () => {
    expect(kindChipClass('护套')).toBe('k-shield')
    expect(kindChipClass('端子')).toBe('k-term')
    expect(kindChipClass('防水栓')).toBe('k-seal')
    expect(kindChipClass('盲堵')).toBe('k-plug')
    expect(kindChipClass('其它')).toBe('k-plug')
  })
})
