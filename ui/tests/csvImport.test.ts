import { describe, expect, it } from 'vitest'

import { columnTitleMap, planCsvImport, toCsv } from '../src/ui/csvImport'
import type { ColumnDef } from '../src/api/pages'

function column(key: string, header?: string[]): ColumnDef {
  return { 键: key, 表头: header ?? [key], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }
}

const COLS = [column('规格'), column('材料'), column('长度', ['长度', 'mm'])]

describe('columnTitleMap', () => {
  it('表头多段用空格连（与 core 的 header_text 一致）', () => {
    const map = columnTitleMap(COLS)
    expect(map.get('长度 mm')).toBe('长度')
  })

  it('列键本身也能对上（表头空着时只有键可认）', () => {
    const map = columnTitleMap([column('规格', [''])])
    expect(map.get('规格')).toBe('规格')
    expect(map.get('')).toBeUndefined()
  })
})

describe('planCsvImport', () => {
  it('有表头：按表头文字对齐，列顺序随便换', () => {
    const grid = [
      ['材料', '规格'],
      ['45#', 'Q120']
    ]
    const plan = planCsvImport(grid, COLS, { allowNewColumns: false })
    expect(plan.looksLikeHeader).toBe(true)
    expect(plan.rows).toEqual([{ 规格: 'Q120', 材料: '45#', 长度: '' }])
    expect(plan.addColumns).toEqual([])
  })

  it('没表头（一个都对不上）：按列顺序灌', () => {
    const grid = [
      ['Q120', '45#'],
      ['Q210', '40Cr']
    ]
    const plan = planCsvImport(grid, COLS, { allowNewColumns: false })
    expect(plan.looksLikeHeader).toBe(false)
    expect(plan.rows).toEqual([
      { 规格: 'Q120', 材料: '45#', 长度: '' },
      { 规格: 'Q210', 材料: '40Cr', 长度: '' }
    ])
  })

  it('对不上的表头留空，不硬塞进别的列', () => {
    const grid = [
      ['规格', '图上没这一列'],
      ['Q120', 'x']
    ]
    const plan = planCsvImport(grid, COLS, { allowNewColumns: false })
    expect(plan.unmatched).toBe(1)
    expect(plan.rows).toEqual([{ 规格: 'Q120', 材料: '', 长度: '' }])
  })

  it('比表宽且允许改列：按 CSV 表头加列', () => {
    const grid = [
      ['规格', '材料', '长度', '表面处理'],
      ['Q120', '45#', '30', '镀锌']
    ]
    const plan = planCsvImport(grid, COLS, { allowNewColumns: true })
    expect(plan.addColumns.map((item) => item.键)).toEqual(['表面处理'])
    expect(plan.addColumns[0].表头).toEqual(['表面处理'])
    expect(plan.rows[0].表面处理).toBe('镀锌')
  })

  it('不允许改列时，多出来的数据直接丢掉（不凭空造列）', () => {
    const grid = [['规格', '表面处理'], ['Q120', '镀锌']]
    const plan = planCsvImport(grid, COLS, { allowNewColumns: false })
    expect(plan.addColumns).toEqual([])
    expect(plan.rows).toEqual([{ 规格: 'Q120', 材料: '', 长度: '' }])
  })

  it('新列键撞上已有的列：往后缀数字，不能覆盖', () => {
    // 表里只有「规格 / 材料」两列，CSV 的第三列表头也叫「规格」
    const grid = [['规格', '材料', '规格'], ['Q120', '45#', '副本值']]
    const plan = planCsvImport(grid, COLS.slice(0, 2), { allowNewColumns: true })
    expect(plan.addColumns.map((item) => item.键)).toEqual(['规格2'])
    expect(plan.rows[0]['规格2']).toBe('副本值')
    expect(plan.rows[0]['规格']).toBe('Q120')
  })

  it('没有表头时新列按「新列N」命名', () => {
    const grid = [['a', 'b', 'c', 'd']]
    const plan = planCsvImport(grid, COLS.slice(0, 2), { allowNewColumns: true })
    expect(plan.looksLikeHeader).toBe(false)
    expect(plan.addColumns.map((item) => item.键)).toEqual(['新列3', '新列4'])
  })

  it('整行空白的跳过（Excel 导出常在末尾留空行）', () => {
    const grid = [
      ['规格'],
      ['Q120'],
      ['', '  '],
      ['Q210']
    ]
    const plan = planCsvImport(grid, COLS, { allowNewColumns: false })
    expect(plan.rows.map((row) => row.规格)).toEqual(['Q120', 'Q210'])
  })

  it('空表格返回空计划', () => {
    expect(planCsvImport([], COLS, { allowNewColumns: true })).toEqual({
      addColumns: [],
      rows: [],
      looksLikeHeader: false,
      unmatched: 0
    })
  })

  it('返回的行里每一列都有键（缺的补空串，不是 undefined）', () => {
    const plan = planCsvImport([['Q120']], COLS, { allowNewColumns: false })
    expect(Object.keys(plan.rows[0]).sort()).toEqual(['材料', '规格', '长度'].sort())
  })

  it('不改入参：现有列与 grid 都原样', () => {
    const grid = [['规格', '新材料'], ['Q120', 'x']]
    const copy = JSON.parse(JSON.stringify(grid))
    planCsvImport(grid, COLS, { allowNewColumns: true })
    expect(grid).toEqual(copy)
    expect(COLS.map((item) => item.键)).toEqual(['规格', '材料', '长度'])
  })
})

/**
 * 反向：表格 → CSV（交给 WPS）。
 *
 * 这里钉住三件会让人「打开是乱码 / 列错位」的事：BOM（WPS 不认无 BOM 的
 * UTF-8 中文）、表头用显示名而不是列键、含逗号引号换行的值要加引号。
 */
describe('toCsv', () => {
  it('带 BOM、表头取显示名、CRLF 结尾', () => {
    const text = toCsv(COLS, [{ 规格: 'A', 材料: '铜', 长度: '10' }])
    expect(text.startsWith('\ufeff')).toBe(true)
    expect(text).toBe('\ufeff规格,材料,长度 mm\r\nA,铜,10\r\n')
  })

  it('没有显示名时用列键', () => {
    expect(toCsv([column('规格', [''])], [{ 规格: 'A' }])).toContain('规格')
  })

  it('含逗号 / 引号 / 换行的值加引号并翻倍', () => {
    const text = toCsv([column('备注', ['备注'])], [{ 备注: 'a,b' }, { 备注: '他说"好"' }, { 备注: '两\n行' }])
    expect(text).toContain('"a,b"')
    expect(text).toContain('"他说""好"""')
    expect(text).toContain('"两\n行"')
  })

  it('空行 / 缺值导出成空串，不写 null', () => {
    expect(toCsv([column('A', ['A']), column('B', ['B'])], [{ A: '1' }])).toContain('1,')
  })
})
