/**
 * 12 栏栅格的取值规则（`ui/blockWidth.ts`）。
 *
 * 这一组守的是**升级不用迁移**：老模板里的 `"半栏"` / `"整栏"` 必须仍然读成
 * 6 / 12，而且写回去还得是那两个词（否则老版本打不开模板）。core 那边
 * `block_tests.rs` 有一组对称的用例，两边改一边就会对不上。
 */
import { describe, expect, it } from 'vitest'

import {
  COLUMNS,
  FULL,
  HALF,
  MIN_COLS,
  clampCols,
  colsOf,
  isSameRow,
  layoutCols,
  rowLayoutOf,
  setWidth,
  splitByDrag,
  widthOf,
  widthText
} from '../src/ui/blockWidth'

describe('colsOf', () => {
  it('老词照旧：半栏 6、整栏 12（含更老的别名）', () => {
    expect(colsOf('半栏')).toBe(HALF)
    expect(colsOf('整栏')).toBe(FULL)
    expect(colsOf('全宽')).toBe(FULL)
    expect(colsOf('整行')).toBe(FULL)
  })

  it('新写法：带「栏」的词和裸数字', () => {
    expect(colsOf('7栏')).toBe(7)
    expect(colsOf('9')).toBe(9)
    expect(colsOf(5)).toBe(5)
  })

  it('认不出就退回半栏 —— 和 core 的兜底一致，行为不突变', () => {
    expect(colsOf('')).toBe(HALF)
    expect(colsOf(undefined)).toBe(HALF)
    expect(colsOf(null)).toBe(HALF)
    expect(colsOf('奇宽')).toBe(HALF)
    expect(colsOf(Number.NaN)).toBe(HALF)
  })

  it('块的 `占宽` 字段直接读', () => {
    expect(widthOf({ 占宽: '整栏' })).toBe(FULL)
    expect(widthOf({ 占宽: 8 })).toBe(8)
    expect(widthOf({})).toBe(HALF)
    expect(widthOf(null)).toBe(HALF)
  })
})

describe('widthText', () => {
  it('6 / 12 写回老词 —— 存量模板序列化后与升级前一模一样', () => {
    expect(widthText(HALF)).toBe('半栏')
    expect(widthText(FULL)).toBe('整栏')
  })

  it('非标准档才写新词（老版本读到会退成半栏，是降级不是报错）', () => {
    expect(widthText(7)).toBe('7栏')
    expect(widthText(MIN_COLS)).toBe('2栏')
  })

  it('写出去再读回来不丢值', () => {
    for (let cols = MIN_COLS; cols <= COLUMNS; cols += 1) {
      expect(colsOf(widthText(cols))).toBe(cols)
    }
  })
})

describe('clampCols', () => {
  it('夹到 2..=12：手改文件写 0 或 40 也撑不破栅格', () => {
    expect(clampCols(0)).toBe(MIN_COLS)
    expect(clampCols(-5)).toBe(MIN_COLS)
    expect(clampCols(1)).toBe(MIN_COLS)
    expect(clampCols(40)).toBe(COLUMNS)
  })

  it('取整（拖动会算出小数）', () => {
    expect(clampCols(6.4)).toBe(6)
    expect(clampCols(6.6)).toBe(7)
  })
})

describe('splitByDrag', () => {
  it('此消彼长：总栏数不变', () => {
    const pair = splitByDrag(12, 0.7)
    expect(pair).not.toBeNull()
    const [left, right] = pair as [number, number]
    expect(left + right).toBe(12)
    expect(left).toBe(8)
  })

  it('拖到边上也不会把某一块压到最小档以下', () => {
    const [left, right] = splitByDrag(12, 0.01) as [number, number]
    expect(left).toBe(MIN_COLS)
    expect(right).toBe(12 - MIN_COLS)
  })

  it('总栏数连两个最小档都放不下就不许拖', () => {
    expect(splitByDrag(3, 0.5)).toBeNull()
    expect(splitByDrag(4, 0.5)).toEqual([2, 2])
    expect(splitByDrag(6, 0.5)).toEqual([3, 3])
  })
})

describe('isSameRow', () => {
  const row1 = { top: 0, bottom: 40 }

  it('同一行、右边缘接左边缘 = 可以拖', () => {
    expect(isSameRow({ ...row1, right: 200 }, { ...row1, left: 214 })).toBe(true)
  })

  it('换行了就不算（上一行末尾和下一行开头挨不着）', () => {
    expect(isSameRow({ ...row1, right: 200 }, { top: 48, bottom: 88, left: 0 })).toBe(false)
  })

  it('同一行但中间隔了块（左边缘对不上右边缘）也不算', () => {
    expect(isSameRow({ ...row1, right: 200 }, { ...row1, left: 320 })).toBe(false)
  })
})

describe('setWidth', () => {
  it('就地改块上的 `占宽`', () => {
    const block: { 占宽?: string | number } = { 占宽: '半栏' }
    setWidth(block, 8)
    expect(block.占宽).toBe('8栏')
    setWidth(block, FULL)
    expect(block.占宽).toBe('整栏')
  })
})

describe('layoutCols', () => {
  it('图片永远整栏（老模板写「半栏」也拉满，否则存量图片会缩成半行）', () => {
    expect(layoutCols({ 占宽: '半栏', 类型: '图片' })).toBe(FULL)
    expect(layoutCols({ 占宽: '半栏', 类型: '文字' })).toBe(HALF)
  })
})

describe('rowLayoutOf', () => {
  const b = (键: string, cols: number, 类型 = '文字') => ({ 键, 占宽: cols, 类型 })

  it('6+6 正好一行，第三块才是下一行行首', () => {
    const { starts, ends } = rowLayoutOf([b('a', 6), b('b', 6), b('c', 6)])
    expect([...starts]).toEqual(['a', 'c'])
    expect([...ends]).toEqual(['b', 'c'])
  })

  it('7+6 放不下，第二块就换行', () => {
    const { starts, ends } = rowLayoutOf([b('a', 7), b('b', 6)])
    expect([...starts]).toEqual(['a', 'b'])
    // 两块各自独占一行，都是行尾
    expect([...ends]).toEqual(['a', 'b'])
  })

  it('整栏块前后都换行', () => {
    const { starts, ends } = rowLayoutOf([b('a', 6), b('b', 12), b('c', 6), b('d', 6)])
    // a 占 6 → b(12) 放不下 → 换行，b 是行首；b 铺满后 c 也是行首
    expect([...starts]).toEqual(['a', 'b', 'c'])
    expect([...ends]).toEqual(['a', 'b', 'd'])
  })

  it('图片按整栏算，后面那块跟着换行', () => {
    const { starts } = rowLayoutOf([b('a', 6), b('图', 6, '图片'), b('c', 6)])
    expect([...starts]).toEqual(['a', '图', 'c'])
  })

  it('空组不炸', () => {
    const layout = rowLayoutOf([])
    expect(layout.starts.size).toBe(0)
    expect(layout.ends.size).toBe(0)
  })

  it('每块都在 ends 或 starts 里能被找到（不重不漏）', () => {
    const blocks = [b('a', 4), b('b', 4), b('c', 4), b('d', 5), b('e', 7)]
    const { ends } = rowLayoutOf(blocks)
    // 4+4+4 = 12 → a,b,c 一行（c 是行尾）；然后 d(5)+e(7) = 12 → e 是行尾
    expect([...ends]).toEqual(['c', 'e'])
  })
})
