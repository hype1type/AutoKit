import { describe, expect, it } from 'vitest'

import { isSlot, planBatches, SLOT_COLORS, SLOTS, type BatchRect } from '../src/ui/pdfSlots'

function rect(page: number, slot: BatchRect['slot'], x = 0.1, y = 0.2, w = 0.3, h = 0.4): BatchRect {
  return { page, x, y, w, h, slot }
}

describe('SLOTS', () => {
  it('每个槽位都有自己的颜色（画布和清单靠它区分归属）', () => {
    for (const slot of SLOTS) {
      expect(SLOT_COLORS[slot]).toMatch(/^#[0-9a-f]{6}$/i)
    }
    expect(new Set(SLOTS.map((slot) => SLOT_COLORS[slot])).size).toBe(SLOTS.length)
  })

  it('isSlot 只认这三个名字', () => {
    expect(isSlot('标准件')).toBe(true)
    expect(isSlot('技术条件')).toBe(true)
    expect(isSlot('规格')).toBe(true)
    expect(isSlot('标准零件')).toBe(false)
    expect(isSlot('')).toBe(false)
  })
})

describe('planBatches', () => {
  it('按槽位分组，只传有内容的组', () => {
    const batches = planBatches([rect(0, '标准件'), rect(1, '规格'), rect(2, '标准件')])
    expect(batches.map((batch) => batch.slot)).toEqual(['标准件', '规格'])
    expect(batches[0].rects).toHaveLength(2)
    expect(batches[1].rects).toHaveLength(1)
  })

  it('组内保持框的先后顺序（后端的上下拼接按这个来）', () => {
    const batches = planBatches([rect(2, '技术条件'), rect(0, '技术条件'), rect(1, '技术条件')])
    expect(batches[0].rects.map((item) => item.page)).toEqual([2, 0, 1])
  })

  it('组的顺序跟 SLOTS 走，跟用户框的先后无关', () => {
    const batches = planBatches([rect(0, '规格'), rect(0, '技术条件'), rect(0, '标准件')])
    expect(batches.map((batch) => batch.slot)).toEqual(['标准件', '技术条件', '规格'])
  })

  it('交给后端的矩形不带 slot 字段（槽位在组的层级上）', () => {
    const batches = planBatches([rect(0, '标准件')])
    expect(batches[0].rects[0]).toEqual({ page: 0, x: 0.1, y: 0.2, w: 0.3, h: 0.4 })
  })

  it('一个框都没有时返回空数组（后端据此认为没东西要拼）', () => {
    expect(planBatches([])).toEqual([])
  })

  it('不改动传进来的数组', () => {
    const input = [rect(0, '标准件'), rect(1, '规格')]
    planBatches(input)
    expect(input).toHaveLength(2)
    expect(input[0].slot).toBe('标准件')
  })
})
