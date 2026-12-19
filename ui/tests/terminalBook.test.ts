/**
 * 端子代号书的纯逻辑（`ui/terminalBook.ts`）。
 *
 * 这一段最容易错在「看起来差不多」：排序乱一格、筛选漏一条、别名没有归一 ——
 * 都不会报错，只会在真机上让人觉得「这个功能不太准」。所以钉四件事：
 * 规则表先本册后兜底、代号按数字段排、三种命中都认、空代号能被挡下来。
 */
import { describe, expect, it } from 'vitest'

import {
  blankEntry,
  blankCodeOf,
  bookToJson,
  compareCode,
  groupNamesOf,
  minimalBookJson,
  newBookDraft,
  rulesOf,
  searchEntries,
  sortedEntries
} from '../src/ui/terminalBook'
import type { TerminalBook } from '../src/api/terminal'
import { BUILTIN_RULES } from '../src/ui/signalRules'

function book(entries: TerminalBook['entries'], name = 'YX'): TerminalBook {
  return { id: 'yx', name, source: '内置', note: '', entries }
}

describe('条目 → 规则表', () => {
  it('本册的条目排在前面，内置 DIN 接在后面兜底', () => {
    // 用一个内置没有的代号，才看得出「多了一册」这件事
    const rules = rulesOf(book([{ code: 'YX01', name: '起动机开关', aliases: ['D15'] }]))
    expect(rules[0]?.code).toBe('YX01')
    expect(rules[0]?.desc).toBe('起动机开关')
    expect(rules[0]?.aliases).toEqual(['D15'])
    // 兜底那批还在（用户要的「不严格」）
    expect(rules.some((rule) => rule.code === '30')).toBe(true)
    expect(rules.length).toBe(BUILTIN_RULES.length + 1)
  })

  it('同代号的内置条目不重复出现（否则下拉里两行、含义还不一样）', () => {
    const rules = rulesOf(book([{ code: '30', name: '自家叫法' }]))
    expect(rules.filter((rule) => rule.code === '30')).toHaveLength(1)
    expect(rules[0]?.desc).toBe('自家叫法')
  })

  it('线径 mm² 换成孔位表用的 mm²×100', () => {
    const rules = rulesOf(book([{ code: '31', name: '搭铁', wire: 1.5 }]))
    expect(rules[0]?.wire).toBe(150)
    expect(rulesOf(book([{ code: '31', name: '搭铁', wire: null }]))[0]?.wire).toBeNull()
  })

  it('没有册子时就是内置那套（界面照常能用）', () => {
    expect(rulesOf(null)).toBe(BUILTIN_RULES)
  })

  it('分组名取条目自己的，缺了才用册名', () => {
    const rules = rulesOf(book([{ code: '1', name: 'A', group: '底盘' }, { code: '2', name: 'B' }]))
    expect(rules[0]?.standard).toBe('底盘')
    expect(rules[1]?.standard).toBe('YX')
  })
})

describe('排序与分组', () => {
  it('按数字段排：15 在 2 后面，15a 紧跟 15', () => {
    const sorted = ['30', '15a', '2', '15', '7'].sort(compareCode)
    expect(sorted).toEqual(['2', '7', '15', '15a', '30'])
  })

  it('排的是副本，不动缓存里那份', () => {
    const source = book([{ code: '30', name: 'A' }, { code: '2', name: 'B' }])
    sortedEntries(source)
    expect(source.entries.map((entry) => entry.code)).toEqual(['30', '2'])
  })

  it('分组按出现顺序去重', () => {
    const groups = groupNamesOf(
      book([
        { code: '1', name: 'A', group: 'YX' },
        { code: '2', name: 'B', group: '底盘' },
        { code: '3', name: 'C', group: 'YX' }
      ])
    )
    expect(groups).toEqual(['YX', '底盘'])
    expect(groupNamesOf(null)).toEqual([])
  })
})

describe('检索', () => {
  const sample = book([
    { code: '30', name: '蓄电池正极', aliases: ['KL30', 'B+'] },
    { code: '15', name: '点火开关ON档', aliases: [] },
    { code: '31', name: '搭铁', aliases: ['GND'] }
  ])

  it('空查询词给全部（按代号排好）', () => {
    expect(searchEntries(sample, '  ').map((hit) => hit.entry.code)).toEqual(['15', '30', '31'])
  })

  it('代号命中：大小写与分隔符都归一（kl30 认 30）', () => {
    const hits = searchEntries(sample, 'kl30')
    expect(hits).toHaveLength(1)
    expect(hits[0]?.entry.code).toBe('30')
    // 归一后和代号一致时算「正名命中」，不是别名
    expect(hits[0]?.how).toBe('code')
  })

  it('别名命中会说是哪个别名', () => {
    const hits = searchEntries(sample, 'gnd')
    expect(hits[0]?.how).toBe('alias')
    expect(hits[0]?.hit).toBe('GND')
  })

  it('功能名按包含查（拿一句「点火」也能找到）', () => {
    const hits = searchEntries(sample, '点火')
    expect(hits[0]?.entry.code).toBe('15')
    expect(hits[0]?.how).toBe('name')
  })

  it('查不到就是空，不硬凑一条', () => {
    expect(searchEntries(sample, 'nonexistent')).toEqual([])
  })
})

describe('保存前的挡', () => {
  it('空代号能被找出来（保存前要拦）', () => {
    expect(blankCodeOf([{ code: '30' }, blankEntry()])).toBe(1)
    expect(blankCodeOf([{ code: '30' }])).toBe(-1)
  })
})

describe('新建草稿与导出 JSON', () => {
  it('新建草稿是本地未落盘的一册，自带一条空条目', () => {
    const draft = newBookDraft()
    expect(draft.id).toBe('')
    expect(draft.entries).toHaveLength(1)
    expect(draft.entries[0].code).toBe('')
    expect(blankCodeOf(draft.entries)).toBe(0)
  })

  it('导出 JSON 用中文键，和导入 / 磁盘格式完全一致', () => {
    const parsed = JSON.parse(
      bookToJson({
        id: 'ext',
        name: '外部代号表',
        source: '自定义',
        note: '备注',
        entries: [
          {
            code: 'K1',
            name: '继电器控制',
            aliases: ['REL1'],
            group: '底盘',
            kind: '信号',
            dir: '出',
            wire: 0.75,
            note: '说明'
          }
        ]
      })
    )
    expect(parsed).toEqual({
      格式版本: 1,
      id: 'ext',
      名称: '外部代号表',
      来源: '自定义',
      备注: '备注',
      条目: [
        {
          代号: 'K1',
          名称: '继电器控制',
          别名: ['REL1'],
          分组: '底盘',
          类型: '信号',
          方向: '出',
          线径: 0.75,
          备注: '说明'
        }
      ]
    })
  })

  it('缺失的可选字段导出时补成空串 / null，保证能被后端读回', () => {
    const parsed = JSON.parse(bookToJson({ id: 'min', entries: [{ code: '30' }] }))
    expect(parsed.条目[0]).toEqual({
      代号: '30',
      名称: '',
      别名: [],
      分组: '',
      类型: '',
      方向: '',
      线径: null,
      备注: ''
    })
  })

  it('最小示例是可解析、可直接导入的 JSON', () => {
    const parsed = JSON.parse(minimalBookJson())
    expect(parsed.名称).toBe('XX 公司端子代号表')
    expect(parsed.条目).toHaveLength(1)
    expect(parsed.条目[0]).toMatchObject({ 代号: '30', 名称: '常电电源', 线径: 1.5 })
  })
})