/**
 * 校验提醒 → 图上挑出来什么。
 *
 * 两个坑值得用测试钉住：
 * 1. `pins` 是 `编号-孔号` 的字面量，编号自己带 `-`（`HX-0101.CN1`），**不能反解**；
 * 2. 导线两头只要有一头是挑出来的孔，这条导线走过的分支段就要算进「经过的线」。
 */
import { describe, expect, it } from 'vitest'

import { pinFocusOf, type FocusHouse, type FocusWire } from '../src/ui/harnessBoard/issueFocus'

function house(id: string, code: string, used: string[], free: string[] = []): FocusHouse {
  return {
    id,
    code,
    pins: [
      ...used.map((no) => ({ no, state: '已用' })),
      ...free.map((no) => ({ no, state: '空置' }))
    ]
  }
}

function wire(from: string, fromPin: string, to: string, toPin: string, segments: string[]): FocusWire {
  return { fromConnector: from, fromPin, toConnector: to, toPin, segments }
}

describe('校验提醒聚焦：挑出哪几个孔、哪几段束', () => {
  it('编号里带 `-` 也不会切错位（`HX-0101.CN1-4`）', () => {
    const focus = pinFocusOf(
      { connectors: ['c1'], pins: ['HX-0101.CN1-4'] },
      [house('c1', 'HX-0101.CN1', ['1', '4', '7'])],
      []
    )
    expect([...(focus.pins.get('c1') ?? [])]).toEqual(['4'])
  })

  it('同一个孔号在另一台上不误中（按 `code-孔` 整串比）', () => {
    const focus = pinFocusOf(
      { connectors: ['c1', 'c2'], pins: ['CN1-4'] },
      [house('c1', 'CN1', ['4']), house('c2', 'CN10', ['4'])],
      []
    )
    expect(focus.pins.has('c1')).toBe(true)
    expect(focus.pins.has('c2')).toBe(false)
  })

  it('没有孔信息的提醒：只挑这台的已用孔，空置孔不挑', () => {
    const focus = pinFocusOf(
      { connectors: ['c1'], pins: [] },
      [house('c1', 'CN1', ['1', '2'], ['3'])],
      []
    )
    expect([...(focus.pins.get('c1') ?? [])].sort()).toEqual(['1', '2'])
  })

  it('导线任意一头命中，它经过的分支段都算「经过的线」', () => {
    const focus = pinFocusOf(
      { connectors: ['c1'], pins: ['CN1-2'] },
      [house('c1', 'CN1', ['2']), house('c2', 'CN2', ['5'])],
      [wire('c1', '2', 'c2', '5', ['s-0001', 's-0002']), wire('c1', '1', 'c2', '6', ['s-0009'])]
    )
    expect([...focus.segments].sort()).toEqual(['s-0001', 's-0002'])
  })

  it('提醒里的孔不在这张图上（被裁掉了）：什么都不挑，不报错', () => {
    const focus = pinFocusOf({ connectors: ['c9'], pins: ['CN9-1'] }, [house('c1', 'CN1', ['1'])], [])
    expect(focus.pins.size).toBe(0)
    expect(focus.segments.size).toBe(0)
  })

  it('结论自己点了段（分支点的空支）：没有孔也挑得出那一段', () => {
    /*
     * 「分支点 A 朝 X 的那一支走到头没有接插件」既没有孔也没有台。
     * 如果只认孔，这条在图上点了等于没点 —— 所以结论可以自己带 `segments`。
     */
    const focus = pinFocusOf(
      { connectors: [], pins: [], segments: ['s-0008', 's-0011'] },
      [house('c1', 'CN1', ['1'])],
      [wire('c1', '1', 'c1', '1', ['s-0001'])]
    )
    expect(focus.pins.size).toBe(0)
    expect([...focus.segments].sort()).toEqual(['s-0008', 's-0011'])
  })
})