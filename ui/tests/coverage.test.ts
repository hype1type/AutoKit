import { describe, expect, it } from 'vitest'

import type { CheckOverview } from '../src/api/checks'
import type { CoverageBoard, GroupCoverage } from '../src/api/parser'
import {
  coverageCounts,
  coverageSummary,
  filterCheckOverview,
  filterCoverageGroups,
  findCheckRow,
  groupGap,
  hasSlot,
  matchCoverageFilter,
  summarizeChecks
} from '../src/ui/coverage'

function group(
  key: string,
  codes: string[],
  slotHave: number[],
  extra: Partial<GroupCoverage> = {}
): GroupCoverage {
  return {
    key,
    title: `零件${key}`,
    page: 1,
    codes,
    total: codes.length,
    slotHave,
    missing: slotHave.every((n) => n === 0) ? codes.length : 0,
    source: null,
    manual: false,
    ...extra
  }
}

function board(groups: GroupCoverage[]): CoverageBoard {
  return {
    total: 10,
    slotNames: ['标准件', '技术条件', '规格'],
    slotHave: [8, 6, 7],
    any: 9,
    missing: 1,
    ratio: 0.7,
    groups
  }
}

function check(variety: string, groupKey: string, hasFile: boolean): CheckOverview {
  return { variety, group: groupKey, name: `名称${variety}`, codes: 1, hasFile, file: hasFile ? `${groupKey}.json` : '' }
}

describe('资料进度：分组状态', () => {
  it('slotHave[i] > 0 才算有图（同组借用也算有）', () => {
    const g = group('P1', ['A', 'B'], [2, 0, 1])
    expect(hasSlot(g, 0)).toBe(true)
    expect(hasSlot(g, 1)).toBe(false)
    expect(hasSlot(g, 2)).toBe(true)
    expect(hasSlot(g, 9)).toBe(false)
  })

  it('groupGap 分三态并列出缺的栏位', () => {
    expect(groupGap(group('P1', ['A'], [1, 1, 1]))).toEqual({ kind: 'ok', missing: [] })
    expect(groupGap(group('P2', ['A'], [1, 0, 1]))).toEqual({ kind: 'partial', missing: [1] })
    expect(groupGap(group('P3', ['A'], [0, 0, 0]))).toEqual({ kind: 'empty', missing: [0, 1, 2] })
  })

  it('每个筛选键与旧版 mode 口径一致', () => {
    const ok = group('G1', ['A'], [1, 1, 1])
    const missTech = group('G2', ['B'], [1, 0, 1])
    const missSpec = group('G3', ['C'], [1, 1, 0])
    const missPart = group('G4', ['D'], [0, 1, 1])
    const empty = group('G5', ['E'], [0, 0, 0])

    expect(matchCoverageFilter(ok, 'all')).toBe(true)
    expect(matchCoverageFilter(missTech, 'all')).toBe(true)

    expect(matchCoverageFilter(ok, 'partial')).toBe(false)
    expect([missTech, missSpec, missPart, empty].every((g) => matchCoverageFilter(g, 'partial'))).toBe(true)

    expect(matchCoverageFilter(empty, 'empty')).toBe(true)
    expect(matchCoverageFilter(missPart, 'empty')).toBe(false)

    expect(matchCoverageFilter(missTech, 'tech')).toBe(true)
    expect(matchCoverageFilter(missSpec, 'tech')).toBe(false) // 技术条件有图
    expect(matchCoverageFilter(missSpec, 'spec')).toBe(true)
    expect(matchCoverageFilter(missTech, 'spec')).toBe(false)
    expect(matchCoverageFilter(missPart, 'part')).toBe(true)
    expect(matchCoverageFilter(missTech, 'part')).toBe(false)
  })

  it('筛选 + 搜索保持后端顺序，空格=且、中文逗号=或', () => {
    const list = [
      group('G1', ['A-01', 'A-02'], [1, 1, 1], { title: '点火线圈' }),
      group('G2', ['B-01'], [1, 0, 1], { title: '喷油器' }),
      group('G3', ['C-01'], [0, 0, 0], { title: '点火开关' })
    ]
    expect(filterCoverageGroups(list, 'all', '').map((g) => g.key)).toEqual(['G1', 'G2', 'G3'])
    expect(filterCoverageGroups(list, 'partial', '').map((g) => g.key)).toEqual(['G2', 'G3'])
    expect(filterCoverageGroups(list, 'all', '点火 开关').map((g) => g.key)).toEqual(['G3'])
    expect(filterCoverageGroups(list, 'all', '点火，喷油').map((g) => g.key)).toEqual(['G1', 'G2', 'G3'])
    expect(filterCoverageGroups(list, 'partial', 'A-02，C-01').map((g) => g.key)).toEqual(['G3'])
    expect(filterCoverageGroups(list, 'all', 'A-02 C-01')).toEqual([])
    expect(filterCoverageGroups(list, 'all', '不存在')).toEqual([])
  })

  it('计数与筛选清单同口径', () => {
    const counts = coverageCounts([
      group('G1', ['A'], [1, 1, 1]),
      group('G2', ['B'], [1, 0, 1]),
      group('G3', ['C'], [1, 1, 0]),
      group('G4', ['D'], [0, 1, 1]),
      group('G5', ['E'], [0, 0, 0])
    ])
    expect(counts).toEqual({ all: 5, partial: 4, empty: 1, tech: 2, spec: 2, part: 2 })
  })

  it('coverageSummary 用 board 数字并在空值时不炸', () => {
    const groups = [
      group('G1', ['A'], [1, 1, 1]),
      group('G2', ['B'], [1, 0, 1]),
      group('G3', ['C'], [0, 0, 0])
    ]
    const s = coverageSummary(board(groups), groups)
    expect(s.total).toBe(10)
    expect(s.any).toBe(9)
    expect(s.missing).toBe(1)
    expect(s.percent).toBe(70)
    expect(s.gapSlots).toBe(30 - (8 + 6 + 7))
    expect(s.completeGroups).toBe(1)
    expect(s.partialGroups).toBe(2)
    expect(s.emptyGroups).toBe(1)

    const empty = coverageSummary(null, [])
    expect(empty.total).toBe(0)
    expect(empty.percent).toBe(0)
    expect(empty.partialGroups).toBe(0)
  })
})

describe('资料进度：校核文件匹配与过滤', () => {
  it('先按组键匹配，找不到再退到代表品种是否在本组编号里', () => {
    const g = group('P243', ['X-1', 'X-2'], [1, 1, 1], { title: '支架' })
    const rows = [check('X-2', 'P999', true), check('X-1', 'P243', false)]
    expect(findCheckRow(g, rows)?.group).toBe('P243')

    const onlyFallback = [check('X-2', 'P999', true)]
    expect(findCheckRow(g, onlyFallback)?.group).toBe('P999')

    expect(findCheckRow(g, [check('Z-9', 'P111', true)])).toBeNull()
    expect(findCheckRow(null, rows)).toBeNull()
  })

  it('summarizeChecks 统计总数 / 已有 / 缺 / 百分比', () => {
    const rows = [check('A', 'G1', true), check('B', 'G2', false), check('C', 'G3', true)]
    expect(summarizeChecks(rows)).toEqual({ total: 3, have: 2, missing: 1, percent: 67 })
    expect(summarizeChecks([])).toEqual({ total: 0, have: 0, missing: 0, percent: 0 })
  })

  it('抽屉过滤：缺的排前，再按组键排；只看缺的 + 搜索一起生效', () => {
    const rows = [
      check('A-01', 'G30', true),
      check('B-01', 'G20', false),
      check('C-01', 'G10', true),
      check('D-01', 'G05', false)
    ]
    expect(filterCheckOverview(rows, false, '').map((r) => r.group)).toEqual([
      'G05',
      'G20',
      'G10',
      'G30'
    ])
    expect(filterCheckOverview(rows, true, '').map((r) => r.group)).toEqual(['G05', 'G20'])
    expect(filterCheckOverview(rows, false, 'B-01').map((r) => r.group)).toEqual(['G20'])
    expect(filterCheckOverview(rows, false, '名称C-01 G99')).toEqual([])
    // 元数据用的是「品种 / 组 / 零件名」，搜索按空格取交集
    expect(filterCheckOverview(rows, false, 'C-01 名称').map((r) => r.group)).toEqual(['G10'])
  })
})