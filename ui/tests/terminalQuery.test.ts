/**
 * 端子查询页的纯逻辑（`ui/terminalQuery.ts`）：分组 / 类型统计、筛选、分段与同组条目。
 *
 * 这几段都容易「看起来差不多」：分组顺序不对、空分组漏掉、类型没按常见顺序排、
 * 同组推荐把选中的自己也算进去 —— 不会报错，只会在界面上显得别扭。
 */
import { describe, expect, it } from 'vitest'

import {
  ALL,
  GROUP_TONES,
  filterHits,
  groupNameOf,
  groupStatsOf,
  groupToneOf,
  kindStatsOf,
  sectionHits,
  siblingEntries,
  UNGROUPED
} from '../src/ui/terminalQuery'
import { searchEntries } from '../src/ui/terminalBook'
import type { TerminalBook } from '../src/api/terminal'

function book(entries: TerminalBook['entries']): TerminalBook {
  return { id: 'sample', name: '样例', source: '内置', note: '', entries }
}

describe('分组与类型统计', () => {
  const sample = book([
    { code: '15', name: '点火', group: 'DIN 72552', kind: '电源' },
    { code: '30', name: '常电', group: 'DIN 72552', kind: '电源', aliases: ['KL30'] },
    { code: '31', name: '搭铁', group: '   ', kind: '接地' },
    { code: 'CAN_H', name: 'CAN 高', group: '通信总线', kind: '总线' },
    { code: 'SW', name: '开关', group: '通信总线', kind: '信号' },
    { code: 'X1', name: '自定义类型', group: '通信总线', kind: '自定义' }
  ])

  it('分组按第一次出现的顺序，空分组归到「未分组」', () => {
    expect(groupNameOf(sample.entries[2]!)).toBe(UNGROUPED)
    expect(groupStatistics(sample)).toEqual([
      { name: 'DIN 72552', count: 2 },
      { name: UNGROUPED, count: 1 },
      { name: '通信总线', count: 3 }
    ])
  })

  it('类型统计跳过空类型，常见四类按固定顺序排在前面', () => {
    expect(kindStatsOf(sample)).toEqual([
      { name: '电源', count: 2 },
      { name: '信号', count: 1 },
      { name: '接地', count: 1 },
      { name: '总线', count: 1 },
      { name: '自定义', count: 1 }
    ])
  })

  it('空册子统计为空数组', () => {
    expect(groupStatsOf(null)).toEqual([])
    expect(kindStatsOf(null)).toEqual([])
  })

  it('分组色点按出现顺序循环 5 档，找不到的退回第一档', () => {
    expect(GROUP_TONES).toBe(5)
    const stats = groupStatsOf(sample)
    expect(groupToneOf('DIN 72552', stats)).toBe(0)
    expect(groupToneOf('通信总线', stats)).toBe(2)
    expect(groupToneOf('不存在', stats)).toBe(0)
  })
})

/** 测试里直接断言分组统计结果。 */
function groupStatistics(b: TerminalBook) {
  return groupStatsOf(b)
}

describe('筛选与分段', () => {
  const sample = book([
    { code: '30', name: '常电', group: '电源', kind: '电源', aliases: ['KL30'] },
    { code: '15', name: '点火', group: '电源', kind: '信号' },
    { code: 'CAN_H', name: 'CAN 高', group: '总线', kind: '总线' },
    { code: 'CAN_L', name: 'CAN 低', group: '总线', kind: '总线' }
  ])
  const allHits = searchEntries(sample, '')

  it('两项都不限制时原样返回（不复制数组）', () => {
    expect(filterHits(allHits, { group: ALL, kind: ALL })).toBe(allHits)
  })

  it('按分组筛', () => {
    const hits = filterHits(allHits, { group: '总线', kind: ALL })
    expect(hits.map((hit) => hit.entry.code)).toEqual(['CAN_H', 'CAN_L'])
  })

  it('按类型筛', () => {
    const hits = filterHits(allHits, { group: ALL, kind: '电源' })
    expect(hits.map((hit) => hit.entry.code)).toEqual(['30'])
  })

  it('分组与类型同时生效', () => {
    expect(filterHits(allHits, { group: '电源', kind: '信号' }).map((hit) => hit.entry.code)).toEqual(['15'])
    expect(filterHits(allHits, { group: '总线', kind: '电源' })).toEqual([])
  })

  it('分段按分组出现顺序，空组不出现，组内保留传入顺序', () => {
    const groups = groupStatsOf(sample)
    const onlyBus = filterHits(allHits, { group: '总线', kind: ALL })
    expect(sectionHits(onlyBus, groups)).toEqual([{ name: '总线', hits: onlyBus }])
    const all = sectionHits(allHits, groups)
    expect(all.map((sec) => [sec.name, sec.hits.length])).toEqual([
      ['电源', 2],
      ['总线', 2]
    ])
    // 检索结果按别名命中的顺序传入时，组内不重排
    const aliasHit = searchEntries(sample, 'KL30')
    expect(sectionHits(aliasHit, groups)[0]?.hits[0]?.entry.code).toBe('30')
  })

  it('分组统计没覆盖到的分组也补在后面，不丢命中', () => {
    const partialGroups = groupStatsOf(sample).filter((group) => group.name === '电源')
    const sections = sectionHits(allHits, partialGroups)
    expect(sections.map((sec) => sec.name)).toEqual(['电源', '总线'])
  })
})

describe('同组其他代号', () => {
  const sample = book([
    { code: '30', name: '常电', group: '电源' },
    { code: '2', name: '第二', group: '电源' },
    { code: '15', name: '点火', group: '电源' },
    { code: '31', name: '搭铁', group: '接地' },
    { code: '30a', name: '副电', group: '电源' }
  ])

  it('只取同组、不含自己，按代号自然顺序，受 limit 限制', () => {
    const active = sample.entries.find((entry) => entry.code === '30')!
    expect(siblingEntries(sample, active, 4).map((entry) => entry.code)).toEqual(['2', '15', '30a'])
    expect(siblingEntries(sample, active, 2).map((entry) => entry.code)).toEqual(['2', '15'])
  })

  it('没有选中项或 limit 为 0 时给空', () => {
    expect(siblingEntries(sample, null)).toEqual([])
    expect(siblingEntries(null, sample.entries[0]!)).toEqual([])
    expect(siblingEntries(sample, sample.entries[0]!, 0)).toEqual([])
  })
})