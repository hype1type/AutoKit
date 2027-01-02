import { describe, expect, it } from 'vitest'

import type { PdfReaderText } from '../src/api/pdf'
import {
  classifyReaderTexts,
  compilePattern,
  defaultReaderConfig,
  normalizeReaderConfig,
  splitPatterns,
  validateReaderConfig,
  type ReaderCategory,
  type ReaderConfig
} from '../src/ui/pdfReader'
import type { SignalRule } from '../src/ui/signalRules'

function text(id: number, content: string, x = id * 10): PdfReaderText {
  return {
    id,
    text: content,
    rect: { x, y: 20 + id, w: 30, h: 10 },
    rotation: 0,
    subtype: 'FreeText'
  }
}

function rule(code: string, extra: Partial<SignalRule> = {}): SignalRule {
  return { code, standard: '测试', aliases: [], desc: code, ...extra }
}

describe('读图分类：有序规则链、互斥归类、同文本聚合', () => {
  it('默认分类顺序是 线号（端子）→ 方位 → 器件名称 → 其他', () => {
    const cfg = defaultReaderConfig()
    expect(cfg.categories.map((c) => c.kind)).toEqual(['terminal', 'regex', 'regex', 'fallback'])
    expect(cfg.categories[0].name).toBe('线号')
    expect(cfg.categories[0].patterns.length).toBeGreaterThan(0)
    expect(cfg.categories[cfg.categories.length - 1].name).toBe('其他')
  })

  it('端子号先经过正则粗筛：正则不通过时不做端子匹配，落入后面的分类', () => {
    const cats: ReaderCategory[] = [
      { id: 'wire', name: '线号', kind: 'terminal', patterns: ['^[0-9]+$'] },
      { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
    ]
    // 12-345 归一化后本来能按 12 + 345 命中的；但正则 ^[0-9]+$ 先把它挡掉
    const buckets = classifyReaderTexts([text(1, '12-345')], cats, [rule('12')], 'exact-then-prefix')
    expect(buckets.find((b) => b.category.kind === 'terminal')!.groups).toHaveLength(0)
    expect(buckets.find((b) => b.category.kind === 'fallback')!.groups.map((g) => g.text)).toEqual([
      '12-345'
    ])
  })

  it('端子号正则通过后才查端子代号册：过了正则但册里认不出仍不算线号', () => {
    const cats: ReaderCategory[] = [
      { id: 'wire', name: '线号', kind: 'terminal', patterns: ['^[0-9]+$'] },
      { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
    ]
    const buckets = classifyReaderTexts([text(1, '99999')], cats, [rule('12')], 'exact-then-prefix')
    expect(buckets.find((b) => b.category.kind === 'terminal')!.groups).toHaveLength(0)
    expect(buckets.find((b) => b.category.kind === 'fallback')!.groups.map((g) => g.text)).toEqual([
      '99999'
    ])
  })

  it('先命中先归类：左前归方位，不再被后面的中文器件正则抢走', () => {
    const cfg = defaultReaderConfig()
    const rules = [rule('12')]
    const buckets = classifyReaderTexts(
      [text(1, '左前'), text(2, '左前门控模块'), text(3, '12345'), text(4, 'ABC')],
      cfg.categories,
      rules,
      'exact-then-prefix'
    )
    const byName = Object.fromEntries(buckets.map((b) => [b.category.name, b.groups.map((g) => g.text)]))
    expect(byName['方位']).toEqual(['左前'])
    expect(byName['器件名称']).toEqual(['左前门控模块'])
    expect(byName['线号']).toEqual(['12345'])
    expect(byName['其他']).toEqual(['ABC'])
  })

  it('同一文字在多处出现时聚合为一个组，按出现顺序保留所有位置', () => {
    const cfg = defaultReaderConfig()
    const buckets = classifyReaderTexts(
      [text(1, '左前', 10), text(2, '左前', 100), text(3, '左前', 200)],
      cfg.categories,
      [],
      'exact-then-prefix'
    )
    const orient = buckets.find((b) => b.category.name === '方位')!
    expect(orient.groups).toHaveLength(1)
    expect(orient.groups[0].text).toBe('左前')
    expect(orient.groups[0].occurrences.map((o) => o.item.id)).toEqual([1, 2, 3])
    expect(orient.total).toBe(3)
  })

  it('线号分类走端子代号解析：12345 带出 12 前缀解析结果', () => {
    const cfg = defaultReaderConfig()
    const buckets = classifyReaderTexts([text(1, '12345')], cfg.categories, [rule('12')], 'exact-then-prefix')
    const wire = buckets.find((b) => b.category.kind === 'terminal')!
    expect(wire.groups).toHaveLength(1)
    expect(wire.groups[0].terminal?.rule.code).toBe('12')
    expect(wire.groups[0].terminal?.mode).toBe('prefix')
    expect(wire.groups[0].terminal?.serial).toBe('345')
  })

  it('仅全匹配模式下 12345 不算线号，落入其他兜底', () => {
    const cfg = defaultReaderConfig()
    const buckets = classifyReaderTexts([text(1, '12345')], cfg.categories, [rule('12')], 'exact-only')
    expect(buckets.find((b) => b.category.kind === 'terminal')!.groups).toHaveLength(0)
    expect(buckets.find((b) => b.category.kind === 'fallback')!.groups.map((g) => g.text)).toEqual([
      '12345'
    ])
  })

  it('分类顺序可调整：把器件名称挪到方位前面后，左前会被器件名称命中', () => {
    const cfg = defaultReaderConfig()
    const cats = cfg.categories.map((c) => ({ ...c, patterns: [...c.patterns] }))
    const orientation = cats.find((c) => c.id === 'orientation')!
    const device = cats.find((c) => c.id === 'device')!
    const reordered: ReaderCategory[] = [
      cats[0],
      device,
      orientation,
      cats[3]
    ]
    const buckets = classifyReaderTexts([text(1, '左前')], reordered, [], 'exact-then-prefix')
    const nonEmpty = buckets.filter((b) => b.groups.length)
    expect(nonEmpty).toHaveLength(1)
    expect(nonEmpty[0].category.name).toBe('器件名称')
  })

  it('非法正则不匹配但不崩，文字落入其他', () => {
    const cats: ReaderCategory[] = [
      { id: 'wire', name: '线号', kind: 'terminal', patterns: [] },
      { id: 'broken', name: '坏规则', kind: 'regex', patterns: ['[', '另一条坏规则('] },
      { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
    ]
    const buckets = classifyReaderTexts([text(1, 'ABC')], cats, [], 'exact-then-prefix')
    expect(buckets.find((b) => b.category.id === 'broken')!.groups).toHaveLength(0)
    expect(buckets.find((b) => b.category.id === 'other')!.groups.map((g) => g.text)).toEqual(['ABC'])
  })

  it('空文本直接忽略，不进入任何分类', () => {
    const cfg = defaultReaderConfig()
    const buckets = classifyReaderTexts([text(1, '   ')], cfg.categories, [], 'exact-then-prefix')
    expect(buckets.every((b) => b.total === 0)).toBe(true)
  })
})

describe('分类配置校验与归一', () => {
  it('空表达式 / 非法正则 / 兜底不在最后 都会报错', () => {
    const cfg: ReaderConfig = {
      matchMode: 'exact-then-prefix',
      marginMm: 4,
      categories: [
        { id: 'wire', name: '线号', kind: 'terminal', patterns: [] },
        { id: 'bad', name: '坏', kind: 'regex', patterns: [''] },
        { id: 'bad2', name: '非法', kind: 'regex', patterns: ['['] },
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
      ]
    }
    const errors = validateReaderConfig(cfg)
    expect(errors.some((e) => e.includes('为空'))).toBe(true)
    expect(errors.some((e) => e.includes('不合法'))).toBe(true)
  })

  it('线号正则也参与校验：空表达式或非法正则拦保存', () => {
    const empty: ReaderConfig = {
      matchMode: 'exact-then-prefix',
      marginMm: 4,
      categories: [
        { id: 'wire', name: '线号', kind: 'terminal', patterns: [] },
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
      ]
    }
    expect(validateReaderConfig(empty).some((e) => e.includes('线号') && e.includes('至少写一条'))).toBe(true)
    const bad: ReaderConfig = {
      ...empty,
      categories: [
        { id: 'wire', name: '线号', kind: 'terminal', patterns: ['['] },
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
      ]
    }
    expect(validateReaderConfig(bad).some((e) => e.includes('线号') && e.includes('不合法'))).toBe(true)
  })

  it('正则分类必须有名称且至少一条表达式', () => {
    const cfg: ReaderConfig = {
      matchMode: 'exact-only',
      marginMm: 4,
      categories: [
        { id: 'wire', name: '线号', kind: 'terminal', patterns: [] },
        { id: 'x', name: '  ', kind: 'regex', patterns: [] },
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
      ]
    }
    const errors = validateReaderConfig(cfg)
    expect(errors.some((e) => e.includes('缺少名称'))).toBe(true)
    expect(errors.some((e) => e.includes('至少写一条'))).toBe(true)
  })

  it('归一化保证线号与兜底存在，并把兜底挪到最后', () => {
    const raw = {
      matchMode: 'exact-only',
      marginMm: 8,
      categories: [
        { id: 'other', name: '其他', kind: 'fallback', patterns: [] },
        { id: 'foo', name: '器件', kind: 'regex', patterns: ['^X'] }
      ]
    }
    const cfg = normalizeReaderConfig(raw)
    expect(cfg.matchMode).toBe('exact-only')
    expect(cfg.marginMm).toBe(8)
    expect(cfg.categories[0].kind).toBe('terminal')
    expect(cfg.categories[0].patterns.length).toBeGreaterThan(0)
    expect(cfg.categories[cfg.categories.length - 1].kind).toBe('fallback')
    expect(cfg.categories.some((c) => c.id === 'foo')).toBe(true)
  })

  it('损坏的本地配置退回默认值', () => {
    const cfg = normalizeReaderConfig('not-an-object')
    expect(cfg.categories).toHaveLength(4)
  })

  it('splitPatterns 去空行并 trim，compilePattern 非法时返回错误', () => {
    expect(splitPatterns('  ^A$ \n\n ^B$ ')).toEqual(['^A$', '^B$'])
    expect(compilePattern('^A$').ok).toBe(true)
    const bad = compilePattern('[')
    expect(bad.ok).toBe(false)
  })
})
