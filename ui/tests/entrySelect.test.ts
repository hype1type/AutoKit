/**
 * 条目清单多选的集合运算（纯函数）。
 *
 * 这几条以前藏在 `PageView.vue` 的点击处理里，只有手点才验得了。最容易错的两处：
 * Shift 连选是不是**含两端**、锚点不在列表里时会不会算出一个莫名其妙的范围。
 */
import { describe, expect, it } from 'vitest'

import { allPicked, pickAll, pickRange, togglePick } from '../src/ui/entrySelect'

describe('togglePick', () => {
  it('勾上 / 取消一条都不改原集合', () => {
    const prev = new Set(['a'])
    const next = togglePick(prev, 'b', true)
    expect([...next]).toEqual(['a', 'b'])
    expect([...prev]).toEqual(['a'])
    expect([...togglePick(next, 'a', false)]).toEqual(['b'])
  })

  it('取消一条本来就没勾的：集合原样（不报错、不多一个 undefined）', () => {
    expect([...togglePick(new Set(['a']), 'x', false)]).toEqual(['a'])
  })
})

describe('pickRange', () => {
  const ids = ['a', 'b', 'c', 'd']

  it('含头含尾：从 a 拉到 c 是三条', () => {
    expect([...pickRange(new Set(), ids, 'a', 'c')!]).toEqual(['a', 'b', 'c'])
  })

  it('反着拉一样（从下往上拖）', () => {
    expect([...pickRange(new Set(), ids, 'c', 'a')!]).toEqual(['a', 'b', 'c'])
  })

  it('在原有勾选上**加**，不是替换', () => {
    const prev = new Set(['d'])
    const next = pickRange(prev, ids, 'a', 'b')!
    expect([...next].sort()).toEqual(['a', 'b', 'd'])
    // 原集合还是那份
    expect([...prev]).toEqual(['d'])
  })

  it('两端是同一格时只加这一条', () => {
    expect([...pickRange(new Set(), ids, 'b', 'b')!]).toEqual(['b'])
  })

  it('锚点已经不在列表里 → null（调用方按普通点击处理）', () => {
    expect(pickRange(new Set(), ids, 'gone', 'b')).toBeNull()
    expect(pickRange(new Set(), ids, 'a', 'gone')).toBeNull()
  })
})

describe('pickAll / allPicked', () => {
  it('全选、全不选', () => {
    expect([...pickAll(['a', 'b'], true)]).toEqual(['a', 'b'])
    expect([...pickAll(['a', 'b'], false)]).toEqual([])
  })

  it('都勾上了才算全选', () => {
    expect(allPicked(new Set(['a', 'b']), ['a', 'b'])).toBe(true)
    expect(allPicked(new Set(['a']), ['a', 'b'])).toBe(false)
  })

  it('空列表不算全选（否则空页面上会显示「已全选」）', () => {
    expect(allPicked(new Set(), [])).toBe(false)
  })
})
