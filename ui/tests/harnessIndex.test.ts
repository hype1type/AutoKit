/**
 * 反查页的显示规则。
 *
 * 钉住两件会骗人的事：
 * 1. `HX-0101-00/2` 与 `HX-0101-00` 是「图上第 2 页」和「整张图」，显示不能混；
 * 2. 没标图页的行必须显示「未标图页」—— 空白会被读成「这张图不存在」。
 */
import { describe, expect, it } from 'vitest'

import type { IndexEntryRow } from '../src/api/harness'
import {
  entryTone,
  filterEntries,
  joinSheet,
  kindCounts,
  parseSheet,
  sheetText,
  sheetsText
} from '../src/ui/harnessIndex'

function entry(patch: Partial<IndexEntryRow> = {}): IndexEntryRow {
  return {
    kind: '接插件',
    title: 'HX-0101.C01',
    subtitle: 'DJ7021-6.3-21',
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    connector: 'c-0001',
    sheets: ['HX-0101-00 第 1 页'],
    place: '',
    search: 'hx-0101.c01 dj7021-6.3-21 hx-0101 hx-0101-00 第 1 页',
    ...patch
  }
}

describe('parseSheet', () => {
  it('图号与页次分开', () => {
    expect(parseSheet('HX-0101-00/2')).toEqual({ code: 'HX-0101-00', page: '2' })
  })

  it('只有图号 = 整张图', () => {
    expect(parseSheet('HX-0101-00')).toEqual({ code: 'HX-0101-00', page: '' })
  })

  it('没有图号是写错了，不能当成空', () => {
    expect(parseSheet('/2')).toBeNull()
    expect(parseSheet('   ')).toBeNull()
  })
})

describe('joinSheet', () => {
  it('页次空就不留斜杠', () => {
    expect(joinSheet('HX-0101-00', '')).toBe('HX-0101-00')
    expect(joinSheet(' HX-0101-00 ', ' 2 ')).toBe('HX-0101-00/2')
  })
})

describe('sheetText', () => {
  it('带页次的读作「第 N 页」', () => {
    expect(sheetText('HX-0101-00/2')).toBe('HX-0101-00 第 2 页')
  })

  it('解析不了原样给，别吞掉', () => {
    expect(sheetText('/2')).toBe('/2')
  })
})

describe('sheetsText', () => {
  it('一张没标也要说出来', () => {
    expect(sheetsText([])).toBe('未标图页')
    expect(sheetsText(['A/1', 'B'])).toBe('A/1、B')
  })
})

describe('filterEntries', () => {
  const list = [
    entry(),
    entry({
      kind: '导线',
      title: 'W0001',
      connector: '',
      sheets: ['HX-0101-00 第 2 页'],
      search: 'w0001 hx-0101 hx-0101-00 第 2 页'
    })
  ]

  it('空关键词给全部', () => {
    expect(filterEntries(list, '')).toHaveLength(2)
  })

  it('大小写不敏感', () => {
    expect(filterEntries(list, 'W0001')).toHaveLength(1)
  })

  it('多关键词是逐个命中（缩小范围，不是并集）', () => {
    expect(filterEntries(list, 'hx-0101 w0001')).toHaveLength(1)
    expect(filterEntries(list, 'hx-0101 不存在')).toHaveLength(0)
  })

  it('按分类过滤', () => {
    expect(filterEntries(list, '', '导线')).toHaveLength(1)
    expect(kindCounts(list)['接插件']).toBe(1)
    expect(kindCounts(list)['器件']).toBe(0)
  })
})

describe('entryTone', () => {
  it('没标图页的行要淡出去', () => {
    expect(entryTone(entry())).toBe('ok')
    expect(entryTone(entry({ sheets: [] }))).toBe('muted')
  })
})
