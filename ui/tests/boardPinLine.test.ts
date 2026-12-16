/**
 * 校验聚焦时端子引线的三档画法。
 *
 * 校验提醒点中以后，图上只留「这根线从哪到哪」：要点的那几个孔、走过的那几段束，
 * 别的线一律不画（不是画得淡）。十几根同色线挨在一起，淡一点仍然认不出是哪一根；
 * 而聚焦这件事本身就是「只看这一条回路」——和功能视图里的「只看这条回路」同一口径。
 *
 * 这一组钉住 `pinLineLook` 的三档：
 * - 被点到的孔：加粗 + 光晕；
 * - 不在这条功能上（功能视图）：0.16，结构还要能读，线仍在；
 * - 不是这条提醒的孔（校验聚焦）：不画。
 */
import { describe, expect, it } from 'vitest'

import type { Board } from '../src/ui/harnessBoard/boardModel'
import { focusCutsOf, pinLineLook } from '../src/ui/harnessBoard/boardDraw'

describe('端子引线三档', () => {
  it('被点到的孔：加粗一倍并铺光晕', () => {
    const look = pinLineLook(true, 'none')
    expect(look.draw).toBe(true)
    expect(look.halo).toBe(true)
    expect(look.opacity).toBe(1)
    expect(look.width).toBeGreaterThan(pinLineLook(false, 'none').width)
  })

  it('普通状态：本色、原宽、不透明', () => {
    expect(pinLineLook(false, 'none')).toEqual({ width: 1.2, opacity: 1, halo: false, draw: true })
  })

  it('功能视图里不属于这条功能的线压到 0.16（结构和孔位还要能读，线仍画）', () => {
    expect(pinLineLook(false, 'feature')).toEqual({ width: 1.2, opacity: 0.16, halo: false, draw: true })
  })

  it('校验聚焦里不是这条提醒的孔：不画，不是画得很淡', () => {
    const look = pinLineLook(false, 'focus')
    expect(look.draw).toBe(false)
    expect(look.halo).toBe(false)
  })

  it('功能视图宁可淡也留着线，校验聚焦直接不画 —— 两档不能混成一个', () => {
    expect(pinLineLook(false, 'feature').draw).toBe(true)
    expect(pinLineLook(false, 'focus').draw).toBe(false)
  })

  it('被点到的孔即使同时不在功能上，也照常强调（聚焦优先）', () => {
    const look = pinLineLook(true, 'focus')
    expect(look.draw).toBe(true)
    expect(look.halo).toBe(true)
    expect(look.opacity).toBe(1)
  })
})

/** 只填判定要读到的那几个字段。 */
function board(patch: Partial<Board> = {}): Board {
  return {
    houses: [
      { id: 'c1' } as never,
      { id: 'c2' } as never
    ],
    runs: [{ id: 's-0001' } as never, { id: 's-0002' } as never],
    ...patch
  } as unknown as Board
}

describe('校验聚焦：无关的线隐藏掉，不是淡下去', () => {
  it('不聚焦时什么都不裁', () => {
    const cuts = focusCutsOf(board(), undefined)
    expect(cuts.dimHouses.size).toBe(0)
    expect(cuts.runs).toBeNull()
    expect(cuts.others).toBe(true)
  })

  it('聚焦：没命中的台只剩护套轮廓，命中的台照常画', () => {
    const cuts = focusCutsOf(board(), { pins: new Map([['c1', new Set(['4'])]]), segments: new Set() })
    expect([...cuts.dimHouses]).toEqual(['c2'])
  })

  it('聚焦：主干只留命中的那几段', () => {
    const cuts = focusCutsOf(board(), { pins: new Map([['c1', new Set(['4'])]]), segments: new Set(['s-0002']) })
    expect(cuts.runs === null ? null : [...cuts.runs]).toEqual(['s-0002'])
  })

  it('导线没填「经过分支」：主干不裁（裁了就只剩两台孤岛）', () => {
    const cuts = focusCutsOf(board(), { pins: new Map([['c1', new Set(['4'])]]), segments: new Set() })
    expect(cuts.runs).toBeNull()
  })

  it('经过分支的 id 一段都对不上主干段：主干整条留着，不许裁成空白', () => {
    const cuts = focusCutsOf(board(), {
      pins: new Map([['c1', new Set(['4'])]]),
      segments: new Set(['n-0002', 'n-0003'])
    })
    expect(cuts.runs).toBeNull()
  })

  it('聚焦时分支环、并接点、断口、段长数字、出口竖段全不画', () => {
    const cuts = focusCutsOf(board(), { pins: new Map([['c1', new Set(['4'])]]), segments: new Set(['s-0001']) })
    expect(cuts.others).toBe(false)
  })

  it('提醒里的孔一个都不在这张图上：所有台只剩轮廓，不报错', () => {
    const cuts = focusCutsOf(board(), { pins: new Map([['c9', new Set(['1'])]]), segments: new Set() })
    expect([...cuts.dimHouses].sort()).toEqual(['c1', 'c2'])
  })
})