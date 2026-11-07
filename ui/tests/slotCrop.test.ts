/**
 * 裁剪会话的换算规则（`ui/src/ui/slotCrop.ts`）。
 *
 * 这里钉住的是旧版 `crop.rs` 的三条约定，它们不看界面看不出来、写错了要到「生成并挂图」
 * 之后发现挂错槽位：
 *  - 框上的标号按**组的顺序**编，不是按画框先后；
 *  - 合并成图按**槽位**分批（同一槽位的几组拼成一张），不是按组；
 *  - 批次内按画框顺序、批次之间按组号顺序。
 */
import { describe, expect, it } from 'vitest'

import {
  alternateSlot,
  boxesFrom,
  boxesOf,
  groupSlotOf,
  marksFor,
  mergeBySlot,
  nextGroupId,
  slotColor,
  type CropBox,
  type CropGroup
} from '../src/ui/slotCrop'

function box(id: number, group: number, srcSlot = '标准件'): CropBox {
  return { id, group, srcSlot, x: id * 10, y: 0, w: 20, h: 10 }
}

const GROUPS: CropGroup[] = [
  { id: 1, slot: '技术条件' },
  { id: 2, slot: '规格' },
  { id: 4, slot: '标准件' }
]

describe('slotColor / groupSlotOf', () => {
  it('三个槽位各有自己的颜色，认不出来的当标准件', () => {
    expect(slotColor('技术条件')).not.toBe(slotColor('规格'))
    expect(slotColor('不存在')).toBe(slotColor('标准件'))
  })

  it('组号找不到时按标准件算', () => {
    expect(groupSlotOf(GROUPS, 2)).toBe('规格')
    expect(groupSlotOf(GROUPS, 99)).toBe('标准件')
  })
})

describe('nextGroupId / alternateSlot', () => {
  it('新组号取最大值 +1，不重用删掉的号', () => {
    expect(nextGroupId(GROUPS)).toBe(5)
    expect(nextGroupId([])).toBe(1)
  })

  it('新组默认跟上一组错开', () => {
    expect(alternateSlot('技术条件')).toBe('规格')
    expect(alternateSlot('规格')).toBe('技术条件')
    expect(alternateSlot('标准件')).toBe('技术条件')
  })
})

describe('boxesOf / boxesFrom', () => {
  const boxes = [box(1, 1), box(2, 1, '规格'), box(3, 2, '规格')]

  it('按组数、按来源图数', () => {
    expect(boxesOf(boxes, 1)).toBe(2)
    expect(boxesOf(boxes, 2)).toBe(1)
    expect(boxesFrom(boxes, '规格')).toBe(2)
    expect(boxesFrom(boxes, '技术条件')).toBe(0)
  })
})

describe('marksFor', () => {
  it('只画当前这张图上的框', () => {
    const boxes = [box(1, 1, '技术条件'), box(2, 2, '规格')]
    expect(marksFor(boxes, GROUPS, '技术条件')).toHaveLength(1)
    expect(marksFor(boxes, GROUPS, '标准件')).toEqual([])
  })

  it('标号按组的顺序编：第 1 组是「1」，第 4 组是「3」', () => {
    const boxes = [box(1, 4), box(2, 1)]
    const marks = marksFor(boxes, GROUPS, '标准件')
    expect(marks.map((mark) => mark.label)).toEqual(['3', '1'])
  })

  it('框的颜色跟它要挂的槽位一致', () => {
    const marks = marksFor([box(1, 2)], GROUPS, '标准件')
    expect(marks[0]?.color).toBe(slotColor('规格'))
  })

  it('组被删掉之后退回用组号本身当标号（不会消失）', () => {
    const marks = marksFor([box(1, 9)], GROUPS, '标准件')
    expect(marks[0]?.label).toBe('9')
  })
})

describe('mergeBySlot', () => {
  it('按槽位分批：同一槽位的两组拼成一张', () => {
    const groups: CropGroup[] = [
      { id: 1, slot: '技术条件' },
      { id: 2, slot: '技术条件' },
      { id: 3, slot: '规格' }
    ]
    const plan = mergeBySlot([box(1, 1), box(2, 3), box(3, 2)], groups)
    expect(plan.map((item) => item.slot)).toEqual(['技术条件', '规格'])
    expect(plan[0]?.boxes.map((item) => item.id)).toEqual([1, 3])
    expect(plan[1]?.boxes.map((item) => item.id)).toEqual([2])
  })

  it('批次内按组号、同组内按画框顺序', () => {
    const groups: CropGroup[] = [
      { id: 1, slot: '标准件' },
      { id: 2, slot: '标准件' }
    ]
    const plan = mergeBySlot([box(1, 2), box(2, 1), box(3, 2)], groups)
    expect(plan[0]?.boxes.map((item) => item.id)).toEqual([2, 1, 3])
  })

  it('不改动传进来的数组（用户可能还要撤回）', () => {
    const boxes = [box(1, 2), box(2, 1)]
    const before = boxes.map((item) => item.id)
    mergeBySlot(boxes, GROUPS)
    expect(boxes.map((item) => item.id)).toEqual(before)
  })

  it('没有框时是空计划（不会生成空图）', () => {
    expect(mergeBySlot([], GROUPS)).toEqual([])
  })
})
