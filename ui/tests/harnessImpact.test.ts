/**
 * 变更影响文案的单测。
 *
 * 钉住两件事：**两档不能混**（断引用是删完要收拾的，一起没了是删前要想清的），
 * 以及**没影响就不弹框**（多一次无谓确认最招人烦，人会开始闭眼点「确定」）。
 */

import { describe, expect, it } from 'vitest'

import { IMPACT_LIST_LIMIT, impactMessage, impactSummary, needsImpactConfirm } from '../src/ui/harnessImpact'
import type { ImpactDoc, ImpactItemRow } from '../src/api/harness'

function item(kind: string, place: string, level = '断引用'): ImpactItemRow {
  return { kind, level, place, detail: '删了就悬空' }
}

function doc(items: ImpactItemRow[], broken = 0, lost = 0): ImpactDoc {
  return { target: 'HX-0101.C01', items, broken, lost }
}

describe('impactSummary', () => {
  it('两档分开数', () => {
    expect(impactSummary(doc([item('导线', 'HX-0101 · W0001')], 1, 0))).toBe('1 处断引用')
    expect(impactSummary(doc([item('孔位', 'HX-0101', '一起没了')], 0, 1))).toBe('1 处会一起删掉')
    expect(impactSummary(doc([item('导线', 'x'), item('孔位', 'y')], 2, 3))).toBe(
      '2 处断引用，3 处会一起删掉'
    )
  })

  it('没影响就是空串（不要写「0 处影响」）', () => {
    expect(impactSummary(doc([]))).toBe('')
  })
})

describe('needsImpactConfirm', () => {
  it('查不出来不拦（删还是要能删）', () => {
    expect(needsImpactConfirm(null)).toBe(false)
  })

  it('没有引用直接删，不弹框', () => {
    expect(needsImpactConfirm(doc([]))).toBe(false)
  })

  it('有引用才弹框', () => {
    expect(needsImpactConfirm(doc([item('导线', 'HX-0101 · W0001')], 1, 0))).toBe(true)
  })
})

describe('impactMessage', () => {
  it('列清单：类别 · 位置 —— 会怎样', () => {
    const text = impactMessage(
      doc(
        [
          { kind: '导线', level: '断引用', place: 'HX-0101 · W0001', detail: 'C01:1 → C02:2' },
          { kind: '配对件', level: '断引用', place: 'HX-0102 · HX-0102.C01', detail: '配对到它，删了就悬空' }
        ],
        2,
        0
      ),
      '删接插件'
    )
    const lines = text.split('\n')
    expect(lines[0]).toBe('删接插件「HX-0101.C01」会留下：')
    expect(lines[1]).toBe('· 导线 · HX-0101 · W0001 —— C01:1 → C02:2')
    expect(lines[2]).toBe('· 配对件 · HX-0102 · HX-0102.C01 —— 配对到它，删了就悬空')
    // 末尾单独一句总数：中间夹了空行，人才分得清这是结论
    expect(lines.at(-1)).toBe('2 处断引用要人工收拾。')
    expect(lines.at(-2)).toBe('')
  })

  it('动作名可以换（删线束 / 删接插件物料）', () => {
    expect(impactMessage(doc([]), '删除线束')).toBe('删除线束「HX-0101.C01」？')
  })

  it('太长就截断，但总数仍然报全量', () => {
    const items = Array.from({ length: IMPACT_LIST_LIMIT + 2 }, (_, index) =>
      item('导线', `HX-0101 · W${index}`)
    )
    const lines = impactMessage(doc(items, items.length, 0)).split('\n')
    expect(lines).toContain(`…还有 2 处`)
    // 摘要说的是真的全部条数，不是列出来的条数
    expect(lines.at(-1)).toBe(`${items.length} 处断引用要人工收拾。`)
  })

  it('只有「一起没了」时不提断引用', () => {
    const text = impactMessage(doc([item('孔位', 'HX-0101 · C01', '一起没了')], 0, 1))
    expect(text).not.toContain('断引用')
    expect(text).toContain('1 处数据会跟着删掉')
  })
})
