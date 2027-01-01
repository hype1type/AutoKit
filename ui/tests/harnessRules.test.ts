/**
 * 规则中心与物料使用关系的纯函数：规则编号稳定、ERC 条目可定位可筛选、
 * 保存预览文案把影响说清楚。
 */
import { describe, expect, it } from 'vitest'

import type { PartChangePreview, PartUsageDoc } from '../src/api/connectorLibrary'
import { CHECK_RULE_META, ruleIdOf, ruleMetaOf } from '../src/ui/harnessRules'
import {
  buildErcEntries,
  filterErcEntries,
  issueObjects,
  summarizeErc
} from '../src/ui/ruleCenter'
import type { CheckIssue } from '../src/ui/harnessCheck'
import { changePreviewMessage, usageSummary } from '../src/ui/partUsage'

function issue(patch: Partial<CheckIssue>): CheckIssue {
  return {
    rule: 'net-open',
    family: 'electrical',
    level: 'error',
    title: '网络断路',
    detail: '本束内没闭合',
    connectors: [],
    pins: [],
    ...patch
  }
}

describe('harnessRules', () => {
  it('每条规则编号唯一且非空', () => {
    const ids = Object.values(CHECK_RULE_META).map((meta) => meta.id)
    expect(ids.every((id) => id.startsWith('ERC-'))).toBe(true)
    expect(new Set(ids).size).toBe(ids.length)
    expect(ruleIdOf('pin-terminal-fit')).toBe('ERC-PIN-06')
    expect(ruleMetaOf('wire-orphan').label).toBe('导线端点悬空')
  })
})

describe('ruleCenter', () => {
  const connectors = [
    { id: 'cn-1', code: 'CN1' },
    { id: 'cn-2', code: '' }
  ]
  const entries = buildErcEntries([
    {
      id: 'h-1',
      code: 'HX-02',
      name: '前舱',
      connectors,
      issues: [
        issue({ rule: 'wire-orphan', connectors: ['cn-1'], pins: ['CN1-1'] }),
        issue({
          rule: 'branch-single',
          family: 'manufacturing',
          level: 'warn',
          segments: ['seg-a'],
          connectors: ['cn-missing']
        })
      ]
    },
    {
      id: 'h-2',
      code: 'HX-01',
      name: '仪表',
      connectors: [],
      issues: [issue({ rule: 'net-short', connectors: ['cn-2'] })]
    }
  ])

  it('按严重级别和线束编号排序，并保留规则编号与对象', () => {
    expect(entries.map((e) => `${e.issue.level}:${e.harnessCode}:${e.ruleId}`)).toEqual([
      'error:HX-01:ERC-NET-02',
      'error:HX-02:ERC-WIRE-01',
      'warn:HX-02:ERC-BRANCH-01'
    ])
    expect(entries[0].objects).toEqual(['接插件 cn-2'])
    expect(entries[1].objects).toEqual(['接插件 CN1', '孔位 CN1-1'])
    expect(entries[2].objects).toEqual(['接插件 cn-missing', '分支段 seg-a'])
  })

  it('没有具体对象时落到整条线束', () => {
    expect(issueObjects(issue({}), new Map())).toEqual([])
    const built = buildErcEntries([
      { id: 'h', code: 'HX', name: '束', connectors: [], issues: [issue({})] }
    ])
    expect(built[0].objects).toEqual(['整条线束'])
  })

  it('筛选按关键字 / 级别 / 类别 / 线束，摘要计数正确', () => {
    expect(filterErcEntries(entries, { keyword: 'ERC-WIRE-01', level: '', family: '', harnessId: '' })).toHaveLength(1)
    expect(filterErcEntries(entries, { keyword: '', level: 'warn', family: '', harnessId: '' })).toHaveLength(1)
    expect(
      filterErcEntries(entries, { keyword: '', level: '', family: 'manufacturing', harnessId: 'h-2' })
    ).toHaveLength(0)
    expect(filterErcEntries(entries, { keyword: '仪表', level: '', family: '', harnessId: '' })).toHaveLength(1)
    expect(summarizeErc(entries)).toEqual({
      total: 3,
      errors: 2,
      warnings: 1,
      electrical: 2,
      manufacturing: 1
    })
  })
})

describe('partUsage', () => {
  it('摘要区分直接引用与 BOM 推导', () => {
    const doc: PartUsageDoc = {
      code: 'DJ621-1',
      kind: '端子',
      name: '端子',
      direct: [
        { role: '护套', harness: 'h-1', harnessCode: 'HX-01', place: 'CN1', qty: 1, detail: '' }
      ],
      derived: [
        { role: 'BOM', harness: 'h-1', harnessCode: 'HX-01', place: 'CN1', qty: 6, detail: '' }
      ],
      harnessCount: 1,
      connectorCount: 1,
      totalQty: 6,
      notes: []
    }
    expect(usageSummary(null)).toBe('')
    expect(usageSummary(doc)).toBe('1 处直接引用 · 1 处 BOM 使用，共 6 件')
  })

  it('变更预览列出 BOM 变化并在过长时截断', () => {
    const preview: PartChangePreview = {
      code: 'DJ621-1',
      changeCount: 14,
      references: [
        { role: '护套', harness: 'h-1', harnessCode: 'HX-01', place: 'CN1', qty: 1, detail: '护套型号' }
      ],
      changes: [
        {
          harness: 'h-1',
          harnessCode: 'HX-01',
          lines: Array.from({ length: 14 }, (_, i) => `端子数量 ${i + 1} → ${i + 2}`)
        }
      ],
      notes: ['读取线束失败：权限']
    }
    const text = changePreviewMessage(preview, 'DJ621-1')
    expect(text).toContain('当前被 1 条线束的 1 处引用')
    expect(text).toContain('…还有 2 处未列出')
    expect(text).toContain('说明：读取线束失败：权限')
    expect(text).toContain('确认保存这条改动吗？')
  })
})
