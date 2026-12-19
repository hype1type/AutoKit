import { describe, expect, it } from 'vitest'

import {
  blankCodeOf,
  bookToJson,
  codeGroupLabel,
  codeGroups,
  codePrefix,
  entryGroup,
  filterEntries,
  findCodeEntry,
  minimalBookJson,
  newBookDraft,
  prefixOptions,
  sortedEntries
} from '../src/ui/connectorCode'
import type { ConnectorCodeBook } from '../src/api/connectorCode'

const sampleBook: ConnectorCodeBook = {
  id: 'geely',
  entries: [
    { code: 'SO01', name: '接仪表线束连接器', note: '' },
    { code: 'CA03', name: '接仪表线束 3 线束连接器', note: '' },
    { code: 'CA01', name: '接仪表线束 1 线束连接器', note: '' },
    { code: 'EN03', name: '后氧传感器线束连接器', note: '' },
    { code: 'SO33', name: '高位制动灯线束连接器', note: '三厢' }
  ]
}

describe('接插件代号书纯逻辑', () => {
  it('代号前缀取开头的字母并转大写（中间有连接符也认）', () => {
    expect(codePrefix('CA01')).toBe('CA')
    expect(codePrefix('en35')).toBe('EN')
    expect(codePrefix('CA-01')).toBe('CA')
    expect(codePrefix('ca_01')).toBe('CA')
    expect(codePrefix('')).toBe('')
  })

  it('分组优先取显式「分组」字段，留空才按代号前缀识别', () => {
    expect(entryGroup({ code: 'CA-01' })).toBe('CA')
    expect(entryGroup({ code: 'CA-01', group: '' })).toBe('CA')
    expect(entryGroup({ code: 'CA-01', group: '动力' })).toBe('动力')
    expect(entryGroup({ code: 'XH-01', group: ' ca ' })).toBe('CA')
  })

  it('排序按习惯线束分组，再按代号数字，不改原数组', () => {
    const sorted = sortedEntries(sampleBook)
    expect(sorted.map((e) => e.code)).toEqual(['CA01', 'CA03', 'EN03', 'SO01', 'SO33'])
    expect(sampleBook.entries.map((e) => e.code)).toEqual(['SO01', 'CA03', 'CA01', 'EN03', 'SO33'])
  })

  it('前缀选项按 CA / EN / EO / IP / RF / SO / DR 顺序给出', () => {
    expect(prefixOptions(sampleBook.entries)).toEqual(['CA', 'EN', 'SO'])
    expect(
      prefixOptions([
        { code: 'DR01' },
        { code: 'SO01' },
        { code: 'RF01' },
        { code: 'CA01' },
        { code: 'EN01' },
        { code: 'EO01' },
        { code: 'IP01' }
      ])
    ).toEqual(['CA', 'EN', 'EO', 'IP', 'RF', 'SO', 'DR'])
  })

  it('筛选同时支持分组与关键词（代号 / 分组 / 名称 / 备注）', () => {
    const entries = sortedEntries(sampleBook)
    expect(filterEntries(entries, 'CA', '').map((e) => e.code)).toEqual(['CA01', 'CA03'])
    expect(filterEntries(entries, '', '三厢').map((e) => e.code)).toEqual(['SO33'])
    expect(filterEntries(entries, 'SO', '高位').map((e) => e.code)).toEqual(['SO33'])
    expect(filterEntries(entries, 'EN', '高位')).toEqual([])
    const grouped = [
      { code: 'XH-01', group: '动力', name: '发动机接插件' },
      { code: 'CA-01', name: '仪表接插件' }
    ]
    expect(filterEntries(grouped, '动力', '').map((e) => e.code)).toEqual(['XH-01'])
    expect(filterEntries(grouped, 'CA', '').map((e) => e.code)).toEqual(['CA-01'])
    expect(filterEntries(grouped, '', '动力').map((e) => e.code)).toEqual(['XH-01'])
  })

  it('新建草稿带一条空条目，保存前能查出来空代号', () => {
    const draft = newBookDraft()
    expect(draft.id).toBe('')
    expect(draft.entries).toHaveLength(1)
    expect(blankCodeOf(draft.entries)).toBe(0)
    draft.entries[0].code = 'CA01'
    expect(blankCodeOf(draft.entries)).toBe(-1)
  })

  it('按线束前缀分组：顺序固定、带线束名称、缺名称退回 XX 线束', () => {
    const groups = codeGroups(sampleBook.entries, [
      { code: 'CA', name: '发动机舱线束' },
      { code: 'EN', name: '发动机线束' }
    ])
    expect(groups.map((g) => g.prefix)).toEqual(['CA', 'EN', 'SO'])
    expect(groups[0]).toMatchObject({ name: '发动机舱线束', label: 'CA 发动机舱线束' })
    expect(groups[0]?.entries.map((e) => e.code)).toEqual(['CA01', 'CA03'])
    // 线束代号册里没有 SO：退回「SO 线束」，仍然保留分组
    expect(groups[2]).toMatchObject({ name: '线束', label: 'SO 线束' })
    expect(groups[2]?.entries.map((e) => e.code)).toEqual(['SO01', 'SO33'])
  })

  it('按分组归类：支持 CA-01 连接符与显式自定义分组', () => {
    const groups = codeGroups(
      [
        { code: 'CA-01', name: '仪表连接器' },
        { code: 'CA-02', group: 'CA', name: '仪表连接器 2' },
        { code: 'XH-01', group: '动力', name: '发动机连接器' },
        { code: 'EN03', name: '后氧传感器线束连接器' }
      ],
      [{ code: 'CA', name: '发动机舱线束' }]
    )
    expect(groups.map((g) => g.prefix)).toEqual(['CA', 'EN', '动力'])
    expect(groups[0]?.entries.map((e) => e.code)).toEqual(['CA-01', 'CA-02'])
    expect(groups[0]).toMatchObject({ name: '发动机舱线束', label: 'CA 发动机舱线束' })
    expect(groups[1]).toMatchObject({ name: '线束', label: 'EN 线束' })
    expect(groups[2]).toMatchObject({ name: '', label: '动力', custom: true })
    expect(groups[2]?.entries.map((e) => e.code)).toEqual(['XH-01'])
  })

  it('认不出前缀的代号归到「其他 / 未分组」并排在最后', () => {
    const groups = codeGroups([
      { code: 'ZZ01', name: '未知前缀' },
      { code: '123', name: '纯数字' },
      { code: 'CA01', name: '已知前缀' }
    ])
    expect(groups.map((g) => g.prefix)).toEqual(['CA', 'ZZ', '其他'])
    expect(groups[2]).toMatchObject({ name: '未分组', label: '未分组' })
    expect(groups[2]?.entries.map((e) => e.code)).toEqual(['123'])
    expect(codeGroupLabel('其他')).toBe('未分组')
    expect(codeGroupLabel('DR')).toBe('DR 线束')
  })

  it('按代号查条目不区分大小写（弹窗回填名称用）', () => {
    expect(findCodeEntry(sampleBook.entries, 'ca03')?.name).toBe('接仪表线束 3 线束连接器')
    expect(findCodeEntry(sampleBook.entries, '')).toBeUndefined()
    expect(findCodeEntry(sampleBook.entries, 'ZZ99')).toBeUndefined()
  })

  it('导出的中文键 JSON 能被同格式读回', () => {
    const parsed = JSON.parse(
      bookToJson({
        id: 'geely',
        name: '吉利',
        source: '内置',
        note: '',
        entries: [
          { code: 'CA-01', group: 'CA', name: '接仪表线束 1 线束连接器', note: '' }
        ]
      })
    )
    expect(parsed.格式版本).toBe(1)
    expect(parsed.名称).toBe('吉利')
    expect(parsed.条目[0]).toEqual({
      代号: 'CA-01',
      分组: 'CA',
      名称: '接仪表线束 1 线束连接器',
      备注: ''
    })
  })

  it('最小示例是可解析、可直接导入的 JSON（含连接符与分组）', () => {
    const parsed = JSON.parse(minimalBookJson())
    expect(parsed.名称).toContain('接插件代号')
    expect(parsed.条目[0]).toMatchObject({ 代号: 'CA-01', 分组: 'CA' })
  })
})