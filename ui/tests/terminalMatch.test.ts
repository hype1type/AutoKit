import { describe, expect, it } from 'vitest'

import { matchSignalLoose, type SignalRule } from '../src/ui/signalRules'

function rule(code: string, extra: Partial<SignalRule> = {}): SignalRule {
  return {
    code,
    standard: '测试',
    aliases: [],
    desc: code,
    ...extra
  }
}

describe('matchSignalLoose：端子代号全匹配优先 + 前缀流水号兜底', () => {
  it('完整代号命中走 full，不带流水号', () => {
    const rules = [rule('30', { aliases: ['KL30'] })]
    const hit = matchSignalLoose('30', rules)
    expect(hit?.mode).toBe('full')
    expect(hit?.how).toBe('code')
    expect(hit?.serial).toBe('')
    expect(hit?.rule.code).toBe('30')
  })

  it('别名完整命中走 full / alias', () => {
    const rules = [rule('30', { aliases: ['B+'] })]
    const hit = matchSignalLoose('B+', rules)
    expect(hit?.mode).toBe('full')
    expect(hit?.how).toBe('alias')
  })

  it('KL30 按既有归一规则去掉 KL 后命中正名 30', () => {
    const rules = [rule('30', { aliases: ['KL30'] })]
    const hit = matchSignalLoose('KL30', rules)
    expect(hit?.mode).toBe('full')
    expect(hit?.how).toBe('code')
    expect(hit?.rule.code).toBe('30')
  })

  it('图里 12345、代号册只有 12：按前缀 12 + 流水号 345 认出', () => {
    const rules = [rule('12')]
    const hit = matchSignalLoose('12345', rules)
    expect(hit).not.toBeNull()
    expect(hit?.mode).toBe('prefix')
    expect(hit?.rule.code).toBe('12')
    expect(hit?.prefix).toBe('12')
    expect(hit?.serial).toBe('345')
  })

  it('全匹配优先：代号册同时有 12 和 123 时，123 走 full 而不是 12+3', () => {
    const rules = [rule('12'), rule('123')]
    const hit = matchSignalLoose('123', rules)
    expect(hit?.mode).toBe('full')
    expect(hit?.rule.code).toBe('123')
  })

  it('前缀取最长的那个：12345 在 12/123 里选 123 + 45', () => {
    const rules = [rule('12'), rule('123')]
    const hit = matchSignalLoose('12345', rules)
    expect(hit?.mode).toBe('prefix')
    expect(hit?.rule.code).toBe('123')
    expect(hit?.serial).toBe('45')
  })

  it('余下必须全是数字流水号：12A 不算前缀匹配', () => {
    const rules = [rule('12')]
    expect(matchSignalLoose('12A', rules)).toBeNull()
  })

  it('单字符代号不参与前缀兜底，避免 L 把 L123 抢走', () => {
    const rules = [rule('L')]
    expect(matchSignalLoose('L123', rules)).toBeNull()
  })

  it('仅全匹配模式不做前缀推断', () => {
    const rules = [rule('12')]
    expect(matchSignalLoose('12345', rules, 'exact-only')).toBeNull()
    expect(matchSignalLoose('12', rules, 'exact-only')?.mode).toBe('full')
  })

  it('空白 / 分隔符归一后也能前缀匹配（KL.12345 → 12 + 345）', () => {
    const rules = [rule('12')]
    const hit = matchSignalLoose('KL.12345', rules)
    expect(hit?.mode).toBe('prefix')
    expect(hit?.rule.code).toBe('12')
    expect(hit?.serial).toBe('345')
  })
})
