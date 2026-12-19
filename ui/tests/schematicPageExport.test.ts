import { describe, expect, it } from 'vitest'

import type { DrawingMeta } from '../src/ui/drawingSheet'
import { buildBoardPages } from '../src/ui/schematicPaging'
import { pageExportItems, pageExportPath } from '../src/ui/schematicPageExport'

function meta(): DrawingMeta {
  return {
    code: 'HX-0101-00',
    name: '测试线束',
    kind: '线束电气原理图',
    title: '原理图',
    number: 'HX-0101-00',
    version: 'A',
    scale: '1:1',
    unit: 'mm',
    page: 1,
    pages: 1,
    sheetSize: 'A3',
    date: '2026-12-19',
    designer: '',
    checker: '',
    approver: '',
    status: '设计',
    latestRevision: '',
    revisions: []
  }
}

describe('分页出图（2.7）', () => {
  it('单页沿用原文件名、不追加后缀', () => {
    const index = buildBoardPages([{ key: 'conn:c-0001', kind: 'connector', sheets: [] }], [])
    const items = pageExportItems('HX-0101-原理图-图纸', index, meta())
    expect(items).toHaveLength(1)
    expect(items[0]).toMatchObject({ pageKey: '', stem: 'HX-0101-原理图-图纸' })
    expect(items[0].meta).toMatchObject({ page: 1, pages: 1 })
  })

  it('多页按自然页序生成带页码后缀的文件名与页码', () => {
    const index = buildBoardPages(
      [
        { key: 'conn:c-0001', kind: 'connector', sheets: ['HX-0101-00/2'] },
        { key: 'conn:c-0002', kind: 'connector', sheets: ['HX-0101-00/10'] },
        { key: 'conn:c-0003', kind: 'connector', sheets: ['HX-0101-00/1'] }
      ],
      []
    )
    const items = pageExportItems('HX-0101-原理图-图纸', index, meta())
    expect(items.map((item) => item.stem)).toEqual([
      'HX-0101-原理图-图纸-P1',
      'HX-0101-原理图-图纸-P2',
      'HX-0101-原理图-图纸-P10'
    ])
    expect(items.map((item) => item.meta.page)).toEqual([1, 2, 3])
    expect(items.every((item) => item.meta.pages === 3)).toBe(true)
  })

  it('文件名里的斜杠等非法字符被替换，路径分隔符跟随目录', () => {
    const index = buildBoardPages(
      [
        { key: 'conn:c-0001', kind: 'connector', sheets: ['A:B/C'] },
        { key: 'conn:c-0002', kind: 'connector', sheets: ['A/1'] }
      ],
      []
    )
    const items = pageExportItems('图', index, meta())
    expect(items.some((item) => item.stem.includes(':'))).toBe(false)
    expect(pageExportPath('D:\\out\\', '图-P1', 'svg')).toBe('D:\\out\\图-P1.svg')
    expect(pageExportPath('/tmp/out', '图-P1', 'png')).toBe('/tmp/out/图-P1.png')
  })
})