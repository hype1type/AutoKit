import { describe, expect, it } from 'vitest'

import {
  SINGLE_PAGE_KEY,
  UNPAGED_KEY,
  buildBoardPages,
  pageMetaFor,
  parseSheetRef,
  refsForPage,
  sortPageKeys
} from '../src/ui/schematicPaging'

describe('原理图分区跨页（2.3）', () => {
  it('解析 图号/页次，页次保留字符串（B4 / 3-1 合法）', () => {
    expect(parseSheetRef('HX-0101-00/2')).toEqual({
      key: 'HX-0101-00/2',
      label: 'HX-0101-00 · 第 2 页',
      short: 'P2'
    })
    expect(parseSheetRef('HX-0101-00/B4')?.short).toBe('PB4')
    expect(parseSheetRef('HX-0101-00/3-1')?.label).toBe('HX-0101-00 · 第 3-1 页')
    expect(parseSheetRef('HX-0101-00')).toMatchObject({ key: 'HX-0101-00', short: 'HX-0101-00' })
    expect(parseSheetRef('/2')).toBeNull()
    expect(parseSheetRef('   ')).toBeNull()
  })

  it('整束没有图页声明时只有一页「整束」', () => {
    const index = buildBoardPages(
      [
        { key: 'conn:c-0001', kind: 'connector', sheets: [] },
        { key: 'conn:c-0002', kind: 'connector', sheets: [] }
      ],
      [{ id: 'w-1', no: 'W0001', from: { nodeKey: 'conn:c-0001', pin: '1' }, to: { nodeKey: 'conn:c-0002', pin: '1' } }]
    )
    expect(index.pages).toHaveLength(1)
    expect(index.pages[0]).toMatchObject({ key: SINGLE_PAGE_KEY, short: '整束', auto: true })
    expect(index.pages[0].nodes).toEqual(['conn:c-0001', 'conn:c-0002'])
    expect(index.refs).toEqual({})
    expect(pageMetaFor(index, '')).toEqual({ page: 1, pages: 1 })
  })

  it('按 sheets 分页，未声明的并接点跟随导线归属，跨页导线生成双向引用', () => {
    const index = buildBoardPages(
      [
        { key: 'conn:c-0001', kind: 'connector', sheets: ['HX-0101-00/2'] },
        { key: 'conn:c-0002', kind: 'connector', sheets: ['HX-0101-00/1'] },
        { key: 'node:n-0001', kind: 'splice' }
      ],
      [
        { id: 'w-1', no: 'W0001', from: { nodeKey: 'conn:c-0001', pin: '1' }, to: { nodeKey: 'node:n-0001' } },
        { id: 'w-2', no: 'W0002', from: { nodeKey: 'node:n-0001' }, to: { nodeKey: 'conn:c-0002', pin: '2' } }
      ]
    )
    const keys = index.pages.map((page) => page.key)
    // P1 在 P2 前，自动页在最后（这里所有节点都被传播到 P2，没有未分页页）
    expect(keys).toEqual(['HX-0101-00/1', 'HX-0101-00/2'])
    expect(index.nodePage['node:n-0001']).toBe('HX-0101-00/2')
    const p1 = refsForPage(index, 'HX-0101-00/1')
    expect(p1).toHaveLength(1)
    expect(p1[0]).toMatchObject({ wireId: 'w-2', no: 'W0002', nodeKey: 'conn:c-0002', pin: '2', targetShort: 'P2' })
    const p2 = refsForPage(index, 'HX-0101-00/2')
    // W0001 两端都在 P2（并接点随导线归属），不算跨页；只有 W0002 跨到 P1。
    expect(p2.map((item) => item.no)).toEqual(['W0002'])
    expect(p2[0]).toMatchObject({ targetShort: 'P1', targetPin: '2' })
    expect(pageMetaFor(index, 'HX-0101-00/2')).toEqual({ page: 2, pages: 2 })
    expect(pageMetaFor(index, '')).toEqual({ page: 1, pages: 2 })
  })

  it('一块都没声明的连通分量留在「未分页」，排在有图号的页之后', () => {
    const index = buildBoardPages(
      [
        { key: 'conn:c-0001', kind: 'connector', sheets: ['HX-0101-00/1'] },
        { key: 'conn:c-0002', kind: 'connector', sheets: [] },
        { key: 'node:n-0001', kind: 'splice' }
      ],
      [
        { id: 'w-1', no: 'W0001', from: { nodeKey: 'conn:c-0001', pin: '1' }, to: { nodeKey: 'conn:c-0001', pin: '2' } },
        { id: 'w-2', no: 'W0002', from: { nodeKey: 'conn:c-0002', pin: '1' }, to: { nodeKey: 'node:n-0001' } }
      ]
    )
    expect(index.pages.map((page) => page.key)).toEqual(['HX-0101-00/1', UNPAGED_KEY])
    expect(index.nodePage['conn:c-0002']).toBe(UNPAGED_KEY)
    expect(index.pages[1].label).toBe('未分页（没填所在图页）')
  })

  it('同一接插件声明多页时每页都包含它，主页取第一条', () => {
    const index = buildBoardPages(
      [{ key: 'conn:c-0001', kind: 'connector', sheets: ['HX-0101-00/2', 'HX-0101-00/1'] }],
      []
    )
    expect(index.nodePage['conn:c-0001']).toBe('HX-0101-00/2')
    expect(index.nodePages['conn:c-0001']).toEqual(['HX-0101-00/2', 'HX-0101-00/1'])
    expect(index.pages.map((page) => page.key)).toEqual(['HX-0101-00/1', 'HX-0101-00/2'])
  })

  it('自然排序：P2 在 P10 前，坏值 /2 当未分页而不是造图号', () => {
    expect(sortPageKeys(['D/10', 'D/2', 'D/1'])).toEqual(['D/1', 'D/2', 'D/10'])
    const index = buildBoardPages(
      [
        { key: 'conn:c-0001', kind: 'connector', sheets: ['/2'] },
        { key: 'conn:c-0002', kind: 'connector', sheets: ['D/1'] }
      ],
      []
    )
    expect(index.pages.map((page) => page.key)).toEqual(['D/1', UNPAGED_KEY])
  })
})