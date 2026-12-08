import { describe, expect, it } from 'vitest'

import type { WireGroupRow } from '../src/api/harness'
import {
  drainText,
  duplicateCodes,
  emptyGroup,
  groupTitle,
  isShielded,
  isTwisted,
  memberText,
  nextGroupCode,
  removeWarning
} from '../src/ui/harnessGroup'

function group(over: Partial<WireGroupRow> = {}): WireGroupRow {
  return {
    id: 'g-0001',
    code: 'P1',
    name: '',
    kind: '双绞',
    pitchMm: null,
    shield: '',
    drain: '',
    remark: '',
    members: [],
    ...over
  }
}

describe('nextGroupCode', () => {
  it('按最大值数，不按组数', () => {
    const groups = [group({ code: 'P1' }), group({ code: 'P5' }), group({ code: 'CAN-P' })]
    expect(nextGroupCode(groups, '双绞')).toBe('P6')
  })

  it('前缀不同各数各的', () => {
    const groups = [group({ code: 'P3' })]
    expect(nextGroupCode(groups, '屏蔽')).toBe('S1')
    expect(nextGroupCode(groups, '双绞屏蔽')).toBe('PS1')
  })

  it('认不出的人改组号不参与取最大值', () => {
    const groups = [group({ code: 'CAN-P' }), group({ code: '' })]
    expect(nextGroupCode(groups, '双绞')).toBe('P1')
  })
})

describe('emptyGroup', () => {
  it('组号自动给，其余留空', () => {
    const row = emptyGroup([group({ code: 'P1' })])
    expect(row.id).toBe('')
    expect(row.code).toBe('P2')
    expect(row.kind).toBe('双绞')
    expect(row.members).toEqual([])
  })

  it('按类型给前缀', () => {
    expect(emptyGroup([], '屏蔽').code).toBe('S1')
  })
})

describe('kind 判定', () => {
  it('双绞屏蔽两样都是', () => {
    expect(isTwisted('双绞屏蔽')).toBe(true)
    expect(isShielded('双绞屏蔽')).toBe(true)
    expect(isTwisted('屏蔽')).toBe(false)
  })
})

describe('groupTitle', () => {
  it('组号 + 类型', () => {
    expect(groupTitle(group())).toBe('P1 双绞')
  })

  it('组号空着退回 id —— 报错里总得有个能指认的东西', () => {
    expect(groupTitle(group({ code: '', id: 'g-0007' }))).toBe('g-0007')
  })
})

describe('memberText', () => {
  it('没挂线时说得客气一点', () => {
    expect(memberText(group())).toBe('还没有线')
  })

  it('列前几个，多了报总数', () => {
    const row = group({ members: ['W0001', 'W0002', 'W0003', 'W0004', 'W0005', 'W0006', 'W0007'] })
    expect(memberText(row)).toBe('7 根：W0001、W0002、W0003、W0004、W0005、W0006…（共 7 根）')
    expect(memberText(group({ members: ['W0001', 'W0002'] }))).toBe('2 根：W0001、W0002')
  })
})

describe('drainText', () => {
  it('空着是「靠屏蔽夹接车身」，不是「未填」', () => {
    expect(drainText('')).toBe('靠屏蔽夹接车身')
  })

  it('拆成接插件 + 孔号', () => {
    expect(drainText('c-0001/3')).toBe('c-0001 的 3 号孔')
  })

  it('格式不对就原样显示，别猜', () => {
    expect(drainText('车身')).toBe('车身')
    expect(drainText('c-0001/')).toBe('c-0001/')
  })
})

describe('duplicateCodes', () => {
  it('忽略大小写，同名的每个都算', () => {
    const groups = [group({ code: 'P1' }), group({ code: 'p1' }), group({ code: 'P2' })]
    expect(duplicateCodes(groups)).toEqual(['p1', 'p1'])
  })

  it('没有重复就是空', () => {
    expect(duplicateCodes([group({ code: 'P1' }), group({ code: 'P2' })])).toEqual([])
    // 组号空着不算重复（那是另一条提示：组号空着）
    expect(duplicateCodes([group({ code: '' }), group({ code: '' })])).toEqual([])
  })
})

describe('removeWarning', () => {
  it('组里有线要说清线不会被删', () => {
    const text = removeWarning(group({ members: ['W0001', 'W0002'] }))
    expect(text).toContain('2 根线会变成未分组')
    expect(text).toContain('线本身不删')
  })

  it('空组只问一句', () => {
    expect(removeWarning(group())).toBe('删除线组「P1 双绞」？')
  })
})
