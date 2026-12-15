/**
 * 校验聚焦时端子引线的三档画法。
 *
 * 校验提醒点中以后，图上要能一眼看到「是哪几个孔、走的是哪几段束」。孔格子和束段
 * 已经在强调了，但**端子引线**没被强调，十几根同色线挨在一起根本认不出是哪一根。
 *
 * 这一组钉住 `pinLineLook` 的三档：
 * - 被点到的孔：加粗 + 光晕；
 * - 不在这条功能上（功能视图）：0.16，结构还要能读；
 * - 不是这条提醒的孔（校验聚焦）：0.05，几乎只剩要点的那几根。
 */
import { describe, expect, it } from 'vitest'

import { pinLineLook } from '../src/ui/harnessBoard/boardDraw'

describe('端子引线三档', () => {
  it('被点到的孔：加粗一倍并铺光晕', () => {
    const look = pinLineLook(true, 'none')
    expect(look.halo).toBe(true)
    expect(look.opacity).toBe(1)
    expect(look.width).toBeGreaterThan(pinLineLook(false, 'none').width)
  })

  it('普通状态：本色、原宽、不透明', () => {
    expect(pinLineLook(false, 'none')).toEqual({ width: 1.2, opacity: 1, halo: false })
  })

  it('功能视图里不属于这条功能的线压到 0.16（结构和孔位还要能读）', () => {
    expect(pinLineLook(false, 'feature')).toEqual({ width: 1.2, opacity: 0.16, halo: false })
  })

  it('校验聚焦里不是这条提醒的孔压到 0.05（只留要点的那几根）', () => {
    expect(pinLineLook(false, 'focus')).toEqual({ width: 1.2, opacity: 0.05, halo: false })
  })

  it('聚焦和功能视图同时成立时，聚焦更狠：0.05 优先于 0.16', () => {
    // 调用点按 'focus' 先判，这里保证两档的值确实不同，否则顺序写错也看不出来
    expect(pinLineLook(false, 'focus').opacity).toBeLessThan(pinLineLook(false, 'feature').opacity)
  })

  it('被点到的孔即使同时不在功能上，也照常强调（聚焦优先）', () => {
    const look = pinLineLook(true, 'focus')
    expect(look.halo).toBe(true)
    expect(look.opacity).toBe(1)
  })
})