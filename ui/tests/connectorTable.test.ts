/**
 * 接插件结果行：一条 `ParsedConnector` → 一行字。
 *
 * 这里钉的是「结论怎么写」和「筛选怎么算」—— 认不出时后端没给 title，
 * 结论要靠「第一个没对上的段」拼出来，拼错了界面会显示一句假话。
 */
import { describe, expect, it } from 'vitest'

import type { ParsedConnector } from '../src/api/connector'
import {
  conclusionOf,
  connectorRowOf,
  connectorRowsOf,
  countsOf,
  matchesFilter,
  matchesQuery,
  ruleLabelOf,
  segSummaryOf,
  summaryOf
} from '../src/ui/connectorTable'

function item(patch: Partial<ParsedConnector> = {}): ParsedConnector {
  return {
    input: 'DJ621—E6.3B/BS2—H',
    normalized: 'DJ621-E6.3B/BS2-H',
    rule: 'dj',
    kind: 'term',
    title: '片形插座 · E 型 · 6.3 · 黄铜',
    segments: [
      { text: 'DJ', field: '产品代号', meaning: '插接件', ok: true },
      { text: '6', field: '分类号', meaning: '片形', ok: true }
    ],
    specKey: 'DJ-62-1-E6.3-B',
    confidence: 90,
    notes: [],
    ...patch
  }
}

describe('一句话结论', () => {
  it('认出来的用后端的 title', () => {
    expect(conclusionOf(item())).toBe('片形插座 · E 型 · 6.3 · 黄铜')
  })

  it('认不出的用第一个没对上的段拼短句，不搬整段长理由', () => {
    const bad = item({
      kind: 'unknown',
      title: '',
      segments: [
        { text: 'DJ', field: '产品代号', meaning: '', ok: true },
        { text: '9', field: '分类号', meaning: '', ok: false }
      ],
      notes: ['分类号 9 既不是端子的 2 …也不是护套的 7 …这一位就认不出，后面全不敢猜']
    })
    expect(conclusionOf(bad)).toBe('分类号 9 没对上')
  })

  it('整串都没认出来（一段「未识别」）时说「开头不是已知产品代号」', () => {
    const bad = item({
      kind: 'unknown',
      title: '',
      segments: [{ text: 'TE1-1734592-1', field: '未识别', meaning: '', ok: false }]
    })
    expect(conclusionOf(bad)).toBe('开头不是已知产品代号')
  })

  it('没有段也没结论时给占位，不返回空串', () => {
    expect(conclusionOf(item({ title: '', segments: [] }))).toBe('（没有结论）')
  })
})

describe('表格行', () => {
  it('型号取归一化写法，空串退回原文', () => {
    expect(connectorRowOf(item(), 0).model).toBe('DJ621-E6.3B/BS2-H')
    expect(connectorRowOf(item({ normalized: '', input: 'dj 621' }), 0).model).toBe('dj 621')
    expect(connectorRowOf(item({ normalized: '', input: '' }), 0).model).toBe('（空）')
  })

  it('类型：端子 / 护套 / 待确认', () => {
    expect(connectorRowOf(item(), 0).kindText).toBe('端子')
    expect(connectorRowOf(item({ kind: 'housing' }), 0).kindText).toBe('护套')
    expect(connectorRowOf(item({ kind: 'unknown' }), 0).kindText).toBe('待确认')
  })

  it('段命中数与置信度：低置信度另标一个开关', () => {
    const row = connectorRowOf(item(), 3)
    expect([row.okCount, row.totalCount]).toEqual([2, 2])
    expect(row.lowConfidence).toBe(false)
    expect(connectorRowOf(item({ confidence: 20 }), 0).lowConfidence).toBe(true)
  })

  it('index 从调用方给的下标来（界面显示时再 +1）', () => {
    expect(connectorRowsOf([item(), item(), item()]).map((row) => row.index)).toEqual([0, 1, 2])
  })

  it('分段原样带出去，展开区不再重排、不丢掉没对上的段', () => {
    const segments = [
      { text: 'DJ', field: '产品代号', meaning: '', ok: true },
      { text: '9', field: '分类号', meaning: '', ok: false }
    ]
    expect(connectorRowOf(item({ segments }), 0).segments).toBe(segments)
  })
})

describe('筛选与计数', () => {
  const rows = connectorRowsOf([
    item(),
    item({ kind: 'housing', normalized: 'DJ7021-1.5-11' }),
    item({ kind: 'unknown', normalized: 'DJ9999-XX' })
  ])

  it('计数按整批算，不跟着筛选变', () => {
    expect(countsOf(rows)).toEqual({ all: 3, term: 1, housing: 1, unknown: 1 })
  })

  it('每个筛选只留对应类型，all 全留', () => {
    expect(rows.filter((row) => matchesFilter(row, 'all'))).toHaveLength(3)
    expect(rows.filter((row) => matchesFilter(row, 'unknown'))).toHaveLength(1)
    expect(rows.filter((row) => matchesFilter(row, 'term'))).toHaveLength(1)
  })

  it('统计条说清「几条认得出」', () => {
    expect(summaryOf(countsOf(rows))).toBe('3 条 · 认得出 2 条')
  })
})

describe('检查器与搜索', () => {
  it('识别规则显示名：认不出给「待人工确认」，不认识的原样不编', () => {
    expect(ruleLabelOf('dj')).toBe('DJ')
    expect(ruleLabelOf('amp')).toBe('AMP')
    expect(ruleLabelOf('other')).toBe('其他')
    expect(ruleLabelOf('')).toBe('待人工确认')
    expect(connectorRowOf(item(), 0).ruleText).toBe('DJ')
  })

  it('段命中悬停说明：全对说每一段都在规则表里，有漏段说几段没对上', () => {
    expect(segSummaryOf(connectorRowOf(item(), 0))).toBe('每一段都在规则表里 · 置信度 90%')
    const partial = connectorRowOf(
      item({
        confidence: 60,
        segments: [
          { text: 'DJ', field: '产品代号', meaning: '', ok: true },
          { text: '6', field: '分类号', meaning: '', ok: false }
        ]
      }),
      0
    )
    expect(segSummaryOf(partial)).toBe('1 段没对上 · 置信度 60%')
  })

  it('搜索在型号和结论里找，不分大小写；空串全留', () => {
    const row = connectorRowOf(item(), 0)
    expect(matchesQuery(row, '')).toBe(true)
    expect(matchesQuery(row, '   ')).toBe(true)
    expect(matchesQuery(row, 'dj621')).toBe(true)
    expect(matchesQuery(row, 'bs2-h')).toBe(true)
    expect(matchesQuery(row, '片形')).toBe(true)
    expect(matchesQuery(row, '护套')).toBe(false)
  })
})
