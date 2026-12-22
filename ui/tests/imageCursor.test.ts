/**
 * 标准件目录三个槽位共用一张画布，但各自的光标（钉住点）必须分开。
 */
import { describe, expect, it } from 'vitest'

import { switchCursorPin } from '../src/ui/imageCursor'

describe('switchCursorPin', () => {
  it('三个槽位各自记住自己的钉住点，切回来能恢复', () => {
    const store = new Map<string, { x: number; y: number }>()
    const a = { x: 10, y: 20 }
    const b = { x: 30, y: 40 }

    expect(switchCursorPin(store, 'Q1001/标准件', a, 'Q1001/技术条件')).toBeNull()
    expect(switchCursorPin(store, 'Q1001/技术条件', b, 'Q1001/规格')).toBeNull()
    expect(switchCursorPin(store, 'Q1001/规格', null, 'Q1001/标准件')).toEqual(a)
    expect(switchCursorPin(store, 'Q1001/标准件', a, 'Q1001/技术条件')).toEqual(b)
  })

  it('当前槽位松开十字后再切走，那个槽位不会残留旧钉住点', () => {
    const store = new Map<string, { x: number; y: number }>()
    store.set('A', { x: 1, y: 2 })
    expect(switchCursorPin(store, 'A', null, 'B')).toBeNull()
    expect(switchCursorPin(store, 'B', null, 'A')).toBeNull()
  })

  it('同键刷新保持当前点不变', () => {
    const store = new Map<string, { x: number; y: number }>()
    const p = { x: 5, y: 6 }
    expect(switchCursorPin(store, 'A', p, 'A')).toBe(p)
    expect(store.has('A')).toBe(true)
  })
})