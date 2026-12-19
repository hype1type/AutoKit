import { describe, expect, it } from 'vitest'

import {
  blankCodeOf,
  bookToJson,
  connectorCodeSample,
  minimalBookJson,
  newBookDraft,
  sortedEntries
} from '../src/ui/harnessCode'
import type { HarnessCodeBook } from '../src/api/harnessCode'

describe('线束代号书纯逻辑', () => {
  it('条目按代号字母序排，不改原数组', () => {
    const book: HarnessCodeBook = {
      id: 'geely',
      entries: [
        { code: 'SO', name: '底板线束' },
        { code: 'CA', name: '发动机舱线束' },
        { code: 'EN', name: '发动机线束' }
      ]
    }
    expect(sortedEntries(book).map((e) => e.code)).toEqual(['CA', 'EN', 'SO'])
    expect(book.entries.map((e) => e.code)).toEqual(['SO', 'CA', 'EN'])
  })

  it('新建草稿带一条空条目，保存前能查出来空代号', () => {
    const draft = newBookDraft()
    expect(draft.id).toBe('')
    expect(draft.entries).toHaveLength(1)
    expect(blankCodeOf(draft.entries)).toBe(0)
    draft.entries[0].code = 'EN'
    expect(blankCodeOf(draft.entries)).toBe(-1)
  })

  it('接插件编号 = 线束代号 + 两位序号', () => {
    expect(connectorCodeSample('EN', 3)).toBe('EN03')
    expect(connectorCodeSample('en', 35)).toBe('en35')
    expect(connectorCodeSample('', 1)).toBe('EN01')
  })

  it('导出的中文键 JSON 能被同格式读回', () => {
    const parsed = JSON.parse(
      bookToJson({
        id: 'geely',
        name: '吉利',
        source: '内置',
        note: '',
        entries: [{ code: 'EN', name: '发动机线束', note: '' }]
      })
    )
    expect(parsed.格式版本).toBe(1)
    expect(parsed.名称).toBe('吉利')
    expect(parsed.条目[0]).toEqual({ 代号: 'EN', 名称: '发动机线束', 备注: '' })
  })

  it('最小示例是可解析、可直接导入的 JSON', () => {
    const parsed = JSON.parse(minimalBookJson())
    expect(parsed.名称).toContain('线束代号')
    expect(parsed.条目[0]).toMatchObject({ 代号: 'EN', 名称: '发动机线束' })
  })
})