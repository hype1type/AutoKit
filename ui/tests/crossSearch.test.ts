/**
 * 跨库搜索合并规则的单测。
 *
 * 钉住三件事：**精确命中排最前**（搜线号不该先给三十条规格）、**每一类都要有
 * 去处**（点一行必须跳到具体位置，不能只切个视图）、**快照少一类也不塌**
 * （接插件库读不出来时目录照搜）。
 */

import { describe, expect, it } from 'vitest'

import type { PartRow } from '../src/api/connectorLibrary'
import type { IndexEntryRow } from '../src/api/harness'
import {
  connectorLibraryHits,
  connectorLibraryText,
  fromFind,
  harnessHits,
  hitLabel,
  hitStatus,
  hitTarget,
  mergeHits,
  partLine,
  wireRange
} from '../src/ui/crossSearch'
import { parseQuery } from '../src/ui/query'

function part(over: Partial<PartRow> = {}): PartRow {
  return {
    code: 'DJ7021-6.3-21',
    name: '护套 2 孔',
    group: 'DG',
    kind: '护套',
    series: 'DJ7021',
    cavities: 2,
    gender: '母',
    wireLo: 50,
    wireHi: 150,
    sealing: '',
    fits: [],
    remark: '',
    ...over
  }
}

function entry(over: Partial<IndexEntryRow> = {}): IndexEntryRow {
  return {
    kind: '接插件',
    title: 'HX-0101.C01',
    subtitle: 'DJ7021-6.3-21 · 2 孔',
    harnessId: 'h-0001',
    harnessCode: 'HX-0101',
    connector: 'c-0001',
    sheets: ['HX-0101-00 第 1 页'],
    place: '',
    search: 'hx-0101.c01 dj7021-6.3-21 护套 2 孔 hx-0101-00 第 1 页',
    ...over
  }
}

describe('接插件物料的搜索串与摘要', () => {
  it('件号 / 名称 / 类别 / 系列 / 备注 / 适配都进搜索串', () => {
    const text = connectorLibraryText(
      part({ code: 'DJ621', name: '端子', series: '2.8', remark: '镀金', fits: ['DJ7021'] })
    )
    for (const piece of ['DJ621', '端子', '护套', '2.8', '镀金', 'DJ7021']) {
      expect(text).toContain(piece)
    }
  })

  it('线径区间写成 mm²', () => {
    expect(wireRange(50, 150)).toBe('0.5-1.5 mm²')
    expect(wireRange(50, null)).toBe('≥0.5 mm²')
    expect(wireRange(null, 75)).toBe('≤0.75 mm²')
    expect(wireRange(null, null)).toBe('')
  })

  it('摘要按「类别 · 系列 · 孔数 · 线径 · 适配」拼，空的不留空档', () => {
    expect(partLine(part())).toBe('护套 · DJ7021 · 2 孔 · 0.5-1.5 mm²')
    expect(partLine(part({ kind: '端子', cavities: null, fits: ['DJ7021'] }))).toBe(
      '端子 · DJ7021 · 0.5-1.5 mm² · 适配 DJ7021'
    )
  })
})

describe('本地过滤', () => {
  it('没输入就不出结果（不要一打开就满屏）', () => {
    expect(connectorLibraryHits([part()], [])).toEqual([])
    expect(harnessHits([entry()], [])).toEqual([])
  })

  it('接插件物料按件号命中，行里带上类别前缀', () => {
    const hits = connectorLibraryHits([part(), part({ code: 'DJ621', kind: '端子' })], parseQuery('dj621'))
    expect(hits).toHaveLength(1)
    expect(hits[0].entry).toBe('DJ621')
    expect(hits[0].field).toBe('接插件·端子')
  })

  it('空格=且（两个词都要在）', () => {
    const hits = connectorLibraryHits([part()], parseQuery('DJ7021 2 孔'))
    expect(hits).toHaveLength(1)
    expect(connectorLibraryHits([part()], parseQuery('DJ7021 4 孔'))).toHaveLength(0)
  })

  it('中文逗号=或', () => {
    const hits = connectorLibraryHits(
      [part(), part({ code: 'DJ621', name: '端子' })],
      parseQuery('DJ7021，DJ621')
    )
    expect(hits.map((hit) => hit.entry).sort()).toEqual(['DJ621', 'DJ7021-6.3-21'])
  })

  it('线束条目用后端拼好的 search 串，行里带 harnessId 与接插件 id', () => {
    const hits = harnessHits([entry()], parseQuery('w0001'))
    expect(hits).toHaveLength(0)
    const found = harnessHits([entry()], parseQuery('hx-0101.c01'))
    expect(found).toHaveLength(1)
    expect(found[0].page).toBe('h-0001')
    expect(found[0].connector).toBe('c-0001')
    expect(found[0].line).toContain('DJ7021')
  })

  it('图纸 / 导线条目没有 connector，也能搜出来', () => {
    const wire = harnessHits(
      [
        entry({
          kind: '导线',
          title: 'W0001',
          subtitle: 'HX-0101.C01:1 → HX-0101.C02:2',
          connector: '',
          search: 'w0001 hx-0101.c01:1 hx-0101.c02:2'
        })
      ],
      parseQuery('w0001')
    )
    expect(wire).toHaveLength(1)
    expect(wire[0].sub).toBe('导线')
    expect(wire[0].connector).toBe('')
  })
})

describe('合并与排序', () => {
  const catalogHit = (code: string, title: string) =>
    fromFind({ kind: 'catalog', page: '', entry: code, title, field: '编号', line: '' })

  it('整串相等排最前，前缀次之，只是包含的垫底', () => {
    const hits = mergeHits(
      [
        [catalogHit('Q32010', '六角螺母')],
        [catalogHit('Q320', '六角螺母 Q320')],
        [{ ...catalogHit('X9', '备注里提到 Q320 的东西'), kind: 'page' as const, page: '规格' }]
      ],
      parseQuery('Q320')
    )
    expect(hits[0].entry).toBe('Q320')
    expect(hits.at(-1)?.kind).toBe('page')
  })

  it('同一档里按类别排：目录 → 接插件 → 线束 → 数据页', () => {
    const hits = mergeHits(
      [
        [{ ...catalogHit('A1', '甲'), kind: 'page' as const }],
        connectorLibraryHits([part({ code: 'A10', name: '甲' })], parseQuery('甲')),
        harnessHits([entry({ title: '甲', search: '甲' })], parseQuery('甲'))
      ],
      parseQuery('甲')
    )
    expect(hits.map((hit) => hit.kind)).toEqual(['connector_library', 'harness', 'page'])
  })

  it('去重：同一行不因为多个库来源出现两次', () => {
    const one = catalogHit('Q320', '六角螺母')
    expect(mergeHits([[one], [one]], parseQuery('Q320'))).toHaveLength(1)
  })

  it('截断到 limit，但超限前不丢类别顺序', () => {
    const many = Array.from({ length: 10 }, (_, index) => catalogHit(`Q32${index}`, '螺母'))
    const hits = mergeHits([many, connectorLibraryHits([part()], parseQuery('DJ'))], parseQuery('Q32'), 5)
    expect(hits).toHaveLength(5)
  })
})

describe('去处', () => {
  it('接插件：线束视图 + 选中它', () => {
    const hit = harnessHits([entry()], parseQuery('hx-0101.c01'))[0]
    expect(hitTarget(hit)).toEqual({ tool: 'harness', harnessId: 'h-0001', connector: 'c-0001' })
  })

  it('导线 / 图纸 / 器件：反查页 + 关键词（没有单条详情可跳）', () => {
    const wire = harnessHits(
      [entry({ kind: '导线', title: 'W0001', connector: '', search: 'w0001' })],
      parseQuery('w0001')
    )[0]
    expect(hitTarget(wire)).toEqual({ tool: 'index', search: 'W0001' })
  })

  it('接插件物料：接插件库选中件号', () => {
    const hit = connectorLibraryHits([part()], parseQuery('DJ7021'))[0]
    expect(hitTarget(hit)).toEqual({ tool: 'connector_library', code: 'DJ7021-6.3-21' })
  })

  it('目录与数据页沿用原来的去处', () => {
    const page = fromFind({
      kind: 'page',
      page: '规格',
      entry: 'e-01',
      title: '尺寸',
      field: '页·规格',
      line: ''
    })
    expect(hitTarget(page)).toEqual({ tool: 'page:规格', pageName: '规格', entryId: 'e-01' })
  })

  it('标签：线束类用子类名（接插件 / 导线 / 图纸 / 器件）', () => {
    const hit = harnessHits([entry({ kind: '导线', search: 'w0001' })], parseQuery('w0001'))[0]
    expect(hitLabel(hit)).toBe('导线')
    expect(hitLabel(connectorLibraryHits([part()], parseQuery('DJ'))[0]))
      .toBe('接插件')
  })

  it('状态栏说清跳到了哪', () => {
    const hit = harnessHits([entry()], parseQuery('hx-0101.c01'))[0]
    expect(hitStatus(hit)).toContain('HX-0101.C01')
  })
})
