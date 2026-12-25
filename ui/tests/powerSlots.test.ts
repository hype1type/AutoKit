import { describe, expect, it } from 'vitest'

import type { BoxRow, FuseRow } from '../src/api/harness'
import { buildBoxSlots, buildSlotBoard } from '../src/ui/powerSlots'

function box(over: Partial<BoxRow> = {}): BoxRow {
  return {
    id: 'box-0001',
    code: 'FB-1',
    name: '前舱配电盒',
    supply: 'BAT',
    feeds: [
      { code: 'BAT', upstream: 'BAT' },
      { code: 'IG', upstream: 'IG' }
    ],
    remark: '',
    ...over
  }
}

function fuse(over: Partial<FuseRow> = {}): FuseRow {
  return {
    id: 'f-0001',
    code: 'F01',
    ratingMa: 15000,
    kind: '片式',
    upstream: 'BAT',
    place: '',
    remark: '',
    boxId: 'box-0001',
    ...over
  }
}

describe('buildBoxSlots', () => {
  const target = box({ slotCount: 5 })
  const fuses: FuseRow[] = [
    fuse({ id: 'f-01', code: 'F01', slot: '1', feed: 'BAT' }),
    fuse({ id: 'f-02', code: 'F02', slot: '2', feed: 'IG' }),
    fuse({ id: 'f-03', code: 'F03', slot: '2', feed: 'MISSING' }),
    fuse({ id: 'f-04', code: 'F04', slot: '6' }),
    fuse({ id: 'f-05', code: 'F05', slot: '' }),
    fuse({ id: 'f-06', code: 'F06', slot: 'A1' }),
    fuse({ id: 'f-07', code: 'F07', boxId: undefined, slot: '1' })
  ]

  it('按槽位总数排出 1..N 网格并区分占用 / 重复 / 空槽', () => {
    const model = buildBoxSlots(target, 0, fuses)
    expect(model.slotCount).toBe(5)
    expect(model.cells.map((cell) => cell.slot)).toEqual([1, 2, 3, 4, 5])
    expect(model.cells.map((cell) => cell.label)).toEqual(['01', '02', '03', '04', '05'])
    expect(model.cells.map((cell) => cell.status)).toEqual([
      'used',
      'conflict',
      'empty',
      'empty',
      'empty'
    ])
    expect(model.cells[0].fuses.map((item) => item.label)).toEqual(['F01'])
    expect(model.cells[0].fuses[0].feed).toBe('BAT')
    expect(model.cells[1].fuses.map((item) => item.label)).toEqual(['F02', 'F03'])
    expect(model.cells[1].fuses[0].feed).toBe('IG')
    expect(model.cells[1].feedMissing).toBe(true)
    expect(model.occupiedCells).toBe(2)
    expect(model.emptyCells).toBe(3)
    expect(model.conflictSlots).toBe(1)
  })

  it('去掉已落格的槽位，越界 / 非数字槽位进 extras，未填槽位进 unassigned', () => {
    const model = buildBoxSlots(target, 0, fuses)
    expect(model.extras.map((item) => item.slot)).toEqual(['6', 'A1'])
    expect(model.extras[0].outOfRange).toBe(true)
    expect(model.extras[1].outOfRange).toBe(false)
    expect(model.unassigned.map((item) => item.label)).toEqual(['F05'])
    expect(model.outOfRangeSlots).toBe(1)
    expect(model.unassignedCount).toBe(1)
    expect(model.feedMissingCount).toBe(1)
    expect(model.totalFuses).toBe(6)
  })

  it('槽位总数 0 = 不设：不排空槽、不判越界，已用槽位按数字自然排序', () => {
    const looseBox = box({ id: 'box-0002', slotCount: 0 })
    const rows = [
      fuse({ id: 'a', code: 'F10', boxId: 'box-0002', slot: '10' }),
      fuse({ id: 'b', code: 'F02', boxId: 'box-0002', slot: '2' }),
      fuse({ id: 'c', code: 'FZ', boxId: 'box-0002', slot: 'A1' })
    ]
    const model = buildBoxSlots(looseBox, 1, rows)
    expect(model.cells).toEqual([])
    expect(model.emptyCells).toBe(0)
    expect(model.extras.map((item) => item.slot)).toEqual(['2', '10', 'A1'])
    expect(model.extras.every((item) => !item.outOfRange)).toBe(true)
    expect(model.outOfRangeSlots).toBe(0)
  })

  it('没有槽位总数时，重复槽位也计入冲突', () => {
    const looseBox = box({ id: 'box-0002', slotCount: 0 })
    const rows = [
      fuse({ id: 'a', code: 'F10', boxId: 'box-0002', slot: '10' }),
      fuse({ id: 'b', code: 'F11', boxId: 'box-0002', slot: '10' })
    ]
    const model = buildBoxSlots(looseBox, 0, rows)
    expect(model.extras).toHaveLength(1)
    expect(model.extras[0].fuses).toHaveLength(2)
    expect(model.conflictSlots).toBe(1)
    expect(model.outOfRangeSlots).toBe(0)
  })

  it('整页模型把没进盒 / 指向不存在盒体的保险丝归到 loose', () => {
    const orphan = fuse({ id: 'f-99', code: 'F99', boxId: 'box-9999', slot: '1' })
    const board = buildSlotBoard([target], [...fuses, orphan])
    expect(board.loose.map((item) => item.label)).toEqual(['F07', 'F99'])
    expect(board.totals).toEqual({
      boxes: 1,
      occupied: 2,
      capacity: 5,
      empty: 3,
      conflicts: 1,
      outOfRange: 1,
      unassigned: 1,
      feedMissing: 1,
      loose: 2
    })
  })
})