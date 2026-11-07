/**
 * 表格视图层（`ui/tableView.ts`）的用例：排序 / 筛选 / 列显隐 / 冻结。
 *
 * 关键性质只有一条：**算出来的是行下标，行数组本身不动** ——
 * 否则「点一下表头排序、保存时行顺序被改了」这种坑就会回来。
 */
import { describe, expect, it } from 'vitest'

import type { ColumnDef, TableRow } from '../src/api/pages'
import {
  emptyView,
  filteredOutCount,
  numericOf,
  shownColumns,
  viewIsActive,
  visibleRowOrder
} from '../src/ui/tableView'

const columns: ColumnDef[] = [
  { 键: 'd', 表头: ['规格'] } as ColumnDef,
  { 键: 'S', 表头: ['对边'] } as ColumnDef,
  { 键: '备注', 表头: ['备注'] } as ColumnDef
]

const rows: TableRow[] = [
  { d: 'M10', S: '16', 备注: 'b' },
  { d: 'M2', S: '3.5', 备注: 'a' },
  { d: '', S: '', 备注: '' },
  { d: 'M5', S: '8', 备注: 'a' }
]

describe('numericOf', () => {
  it('抓第一个数（带单位也能排）', () => {
    expect(numericOf('5mm')).toBe(5)
    expect(numericOf('M10')).toBe(10)
    expect(numericOf('0.5')).toBe(0.5)
  })

  it('没有数字返回 null（交给文字比较）', () => {
    expect(numericOf('')).toBeNull()
    expect(numericOf('备注')).toBeNull()
  })
})

describe('visibleRowOrder', () => {
  it('不排序不筛选：原样返回全部下标', () => {
    expect(visibleRowOrder(rows, columns, emptyView())).toEqual([0, 1, 2, 3])
  })

  it('按数值升序（M10 不会排到 M2 前面）', () => {
    const order = visibleRowOrder(rows, columns, { ...emptyView(), sortKey: 'd', sortDir: 'asc' })
    // 空值沉底
    expect(order).toEqual([1, 3, 0, 2])
  })

  it('按数值降序', () => {
    const order = visibleRowOrder(rows, columns, { ...emptyView(), sortKey: 'd', sortDir: 'desc' })
    expect(order).toEqual([0, 3, 1, 2])
  })

  it('筛选：包含文字（不区分大小写）', () => {
    const order = visibleRowOrder(rows, columns, {
      ...emptyView(),
      filters: { 备注: 'A' }
    })
    expect(order).toEqual([1, 3])
  })

  it('筛选 + 排序一起生效，且都不改行数组', () => {
    const before = JSON.stringify(rows)
    const order = visibleRowOrder(rows, columns, {
      ...emptyView(),
      filters: { 备注: 'a' },
      sortKey: 'S',
      sortDir: 'desc'
    })
    expect(order).toEqual([3, 1])
    expect(JSON.stringify(rows)).toBe(before)
  })

  it('筛选里写了不存在的列：忽略它，不当成「一行都不匹配」', () => {
    const order = visibleRowOrder(rows, columns, {
      ...emptyView(),
      filters: { 不存在的列: 'zzz' }
    })
    expect(order).toHaveLength(4)
  })

  it('filteredOutCount 报的是被筛掉的行数', () => {
    expect(filteredOutCount(rows, columns, { ...emptyView(), filters: { 备注: 'a' } })).toBe(2)
  })
})

describe('shownColumns', () => {
  it('隐藏的列不画；行键列永远冻结', () => {
    const { columns: shown, frozen } = shownColumns(
      columns,
      { ...emptyView(), hidden: ['备注'], frozen: ['S'] },
      'd'
    )
    expect(shown.map((column) => column.键)).toEqual(['d', 'S'])
    expect(frozen.sort()).toEqual(['S', 'd'])
  })

  it('冻结名单里有已被隐藏的列：剔掉（否则库会画一个不存在的固定列）', () => {
    const { frozen } = shownColumns(columns, { ...emptyView(), hidden: ['S'], frozen: ['S'] }, 'd')
    expect(frozen).toEqual(['d'])
  })
})

describe('viewIsActive', () => {
  it('只有空白筛选不算生效', () => {
    expect(viewIsActive({ ...emptyView(), filters: { d: '  ' } })).toBe(false)
    expect(viewIsActive({ ...emptyView(), sortKey: 'd' })).toBe(true)
  })
})
