/**
 * 校核文件预览的纯换算（`ui/checkDoc.ts`）。
 *
 * 校核文件的四种单元格形态最容易在这里走样：主键是字符串、range 只有一边、
 * text、以及 `null`。预览表里必须都变成一行能读的字。
 */
import { describe, expect, it } from 'vitest'

import type { CheckDoc } from '../src/api/checks'
import { cellText, docColumns, docRow, docTitle } from '../src/ui/checkDoc'

const doc: CheckDoc = {
  meta: {
    standard: 'GB/T 5782-2016',
    part_name: '六角头螺栓',
    table_title: '尺寸表',
    default_unit: 'mm',
    notes: '原表为横向排列，已转置'
  },
  columns: [
    { key: 'd', label: '螺纹规格', kind: 'key', unit: 'mm' },
    { key: 'da', label: 'da', kind: 'range', unit: 'mm' },
    { key: 'a', label: 'a', kind: 'value', unit: '' },
    { key: 'slot_no', label: '槽号 No.', kind: 'text', unit: '' }
  ],
  rows: [
    { d: 'ST2.9', da: { min: 5, max: 5.75 }, a: { value: 1.1 }, slot_no: { text: '10' } },
    { d: 'ST3.5', da: { max: 4.1 }, a: { value: 1.3 }, slot_no: null }
  ],
  file: 'Q320.json'
}

describe('cellText', () => {
  it('主键原样显示（字符串 / 数字都认）', () => {
    expect(cellText('ST2.9', 'key')).toBe('ST2.9')
    expect(cellText(6, 'key')).toBe('6')
  })

  it('范围：两边都有写 min~max，只有一边写 ≥ / ≤', () => {
    expect(cellText({ min: 5, max: 5.75 }, 'range')).toBe('5~5.75')
    expect(cellText({ max: 4.1 }, 'range')).toBe('≤4.1')
    expect(cellText({ min: 0.1 }, 'range')).toBe('≥0.1')
  })

  it('单值 / 文本 / 空', () => {
    expect(cellText({ value: 5.3 }, 'value')).toBe('5.3')
    expect(cellText({ text: '10' }, 'text')).toBe('10')
    expect(cellText(null, 'range')).toBe('—')
    expect(cellText(undefined, 'value')).toBe('—')
    expect(cellText({}, 'range')).toBe('—')
  })

  it('浮点尾巴收掉（5.300000000000001 不该出现）', () => {
    expect(cellText({ min: 5.300000000000001 }, 'range')).toBe('≥5.3')
  })
})

describe('docColumns', () => {
  it('表头用 label，单位接在括号里；没有 label 退回 key', () => {
    expect(docColumns(doc).map((column) => column.title)).toEqual([
      '螺纹规格（mm）',
      'da（mm）',
      'a',
      '槽号 No.'
    ])
  })

  it('没有文档时是空列（弹窗空态不会画表头）', () => {
    expect(docColumns(null)).toEqual([])
  })
})

describe('docRow', () => {
  it('按列顺序摊平，缺的格子写 —', () => {
    expect(docRow(doc.rows[1], docColumns(doc))).toEqual(['ST3.5', '≤4.1', '1.3', '—'])
  })
})

describe('docTitle', () => {
  it('标准 + 零件名；缺一段就少一段', () => {
    expect(docTitle(doc)).toBe('GB/T 5782-2016 · 六角头螺栓')
    expect(docTitle({ ...doc, meta: { ...doc.meta, standard: '' } })).toBe('六角头螺栓')
    expect(docTitle(null)).toBe('校核文件')
  })
})
