/**
 * 目录页的纯逻辑（`ui/src/ui/catalogPick.ts`）。
 *
 * 这些规则以前埋在 `CatalogView.vue` 的模板和 `computed` 里，只能手点验证。抽出来之后
 * 用用例钉住四条最容易错的：
 *  - 型号是「编号 + 三段代号去空白」直接拼，**不加分隔符**（贴进 CATIA 的零件号就是这样）；
 *  - 复制清单用 CRLF + Tab（CRLF 给记事本，Tab 给 Excel 分两列）；
 *  - ↑↓ 到顶 / 到底停住，不循环；
 *  - 并组的目标里不能出现自己两次（选型夹通常包含当前这一条）。
 */
import { describe, expect, it } from 'vitest'

import type { CatalogRow, PickOption } from '../src/api/catalog'
import {
  filterRows,
  groupTargets,
  missingCountOf,
  modelOf,
  neighborCode,
  pickListText,
  prunePicks,
  suggestOptions,
  type PickItem
} from '../src/ui/catalogPick'

function row(code: string, patch: Partial<CatalogRow> = {}): CatalogRow {
  return {
    code,
    name: `名称${code}`,
    standard: '',
    remark: '',
    page: 0,
    group: '',
    category: code.charAt(1),
    slots: [true, true, true],
    ...patch
  }
}

function pick(code: string, size = '', material = '', surface = ''): PickItem {
  return { code, name: `名称${code}`, size, material, surface }
}

describe('modelOf', () => {
  it('编号与三段代号直接拼在一起', () => {
    expect(modelOf(pick('Q1234', '1016', 'T13', 'F61'))).toBe('Q12341016T13F61')
  })

  it('每段都去掉首尾空白（用户常从表格里带空格复制进来）', () => {
    expect(modelOf(pick('Q1234', ' 1016', ' T13 ', 'F61 '))).toBe('Q12341016T13F61')
  })

  it('没填的段不占位置', () => {
    expect(modelOf(pick('Q1234'))).toBe('Q1234')
    expect(modelOf(pick('Q1234', '1016'))).toBe('Q12341016')
    expect(modelOf(pick('Q1234', '', 'T13'))).toBe('Q1234T13')
  })
})

describe('pickListText', () => {
  it('一行一个「型号<Tab>名称」，行间必须是 CRLF', () => {
    const text = pickListText([pick('Q1001', '1016', 'T13', 'F61'), pick('Q2002')])
    expect(text).toBe('Q10011016T13F61\t名称Q1001\r\nQ2002\t名称Q2002')
    expect(text.split('\r\n')).toHaveLength(2)
    expect(text).not.toMatch(/[^\r]\n/)
  })

  it('空选型夹复制出空串（不要一个只有换行的文本）', () => {
    expect(pickListText([])).toBe('')
  })
})

describe('filterRows', () => {
  const rows = [
    row('Q1001', { category: '1' }),
    row('Q1002', { category: '1', slots: [true, false, true] }),
    row('Q2001', { category: '2', slots: [false, false, true] }),
    row('Q2002', { category: '2' })
  ]

  it('默认原样返回，顺序不变', () => {
    expect(filterRows(rows).map((item) => item.code)).toEqual(['Q1001', 'Q1002', 'Q2001', 'Q2002'])
  })

  it('类别只看编号第 2 个字符', () => {
    expect(filterRows(rows, { category: '2' }).map((item) => item.code)).toEqual(['Q2001', 'Q2002'])
  })

  it('缺图：三个槽位里有一个没挂就算', () => {
    expect(filterRows(rows, { filter: 'missing' }).map((item) => item.code)).toEqual([
      'Q1002',
      'Q2001'
    ])
  })

  it('选型：按选型夹里的编号', () => {
    const picked = new Set(['Q1001', 'Q2002'])
    expect(filterRows(rows, { filter: 'picked', picked }).map((item) => item.code)).toEqual([
      'Q1001',
      'Q2002'
    ])
  })

  it('类别和筛子可以叠加', () => {
    const picked = new Set(['Q1001', 'Q2001'])
    expect(
      filterRows(rows, { category: '2', filter: 'picked', picked }).map((item) => item.code)
    ).toEqual(['Q2001'])
  })

  it('不改动传进来的数组', () => {
    const before = rows.map((item) => item.code)
    filterRows(rows, { category: '1', filter: 'missing' })
    expect(rows.map((item) => item.code)).toEqual(before)
  })
})

describe('missingCountOf', () => {
  it('数「缺图」的条数，不是缺几个槽位', () => {
    expect(
      missingCountOf([
        row('Q1001'),
        row('Q1002', { slots: [false, false, false] }),
        row('Q2001', { slots: [true, false, true] })
      ])
    ).toBe(2)
  })
})

describe('prunePicks', () => {
  it('丢掉指向已不存在编号的那些，顺序保持不变', () => {
    const picks = [pick('Q1001'), pick('GONE'), pick('Q2002')]
    expect(prunePicks(picks, [row('Q2002'), row('Q1001')]).map((item) => item.code)).toEqual([
      'Q1001',
      'Q2002'
    ])
  })

  it('目录为空时全丢（换过数据目录的极端情况）', () => {
    expect(prunePicks([pick('Q1001')], [])).toEqual([])
  })

  it('留下的是原来那些对象，已填的代号不会丢', () => {
    const item = pick('Q1001', '1016')
    expect(prunePicks([item], [row('Q1001')])[0]).toBe(item)
  })
})

describe('groupTargets', () => {
  it('选型夹空着就只并当前这一条', () => {
    expect(groupTargets(row('Q1001'), [])).toEqual(['Q1001'])
  })

  it('选型夹里的其它编号跟在后面，顺序照选型夹', () => {
    expect(groupTargets(row('Q1001'), ['Q1003', 'Q1001', 'Q1002'])).toEqual([
      'Q1001',
      'Q1003',
      'Q1002'
    ])
  })

  it('当前这条自己在选型夹里也只出现一次', () => {
    expect(groupTargets(row('Q1001'), ['Q1001'])).toEqual(['Q1001'])
  })
})

describe('neighborCode', () => {
  const rows = [row('A'), row('B'), row('C')]

  it('往下一条 / 往上一条', () => {
    expect(neighborCode(rows, 'A', 1)).toBe('B')
    expect(neighborCode(rows, 'C', -1)).toBe('B')
  })

  it('到底 / 到顶就停住，不循环', () => {
    expect(neighborCode(rows, 'C', 1)).toBe('C')
    expect(neighborCode(rows, 'A', -1)).toBe('A')
  })

  it('当前这条被筛掉了：按 ↓ 落到第一条，按 ↑ 也停在第一条', () => {
    expect(neighborCode(rows, 'B', 1)).toBe('C')
    expect(neighborCode(rows, 'ZZZ', 1)).toBe('A')
    expect(neighborCode(rows, 'ZZZ', -1)).toBe('A')
  })

  it('没有可选项时返回 null（不然会拿 undefined 去开详情）', () => {
    expect(neighborCode([], 'A', 1)).toBeNull()
  })
})

describe('suggestOptions', () => {
  const options: PickOption[] = [
    { value: 'T13', note: '碳钢' },
    { value: 'T20', note: '不锈钢' },
    { value: 't9', note: '铝合金' },
    { value: 'F61', note: '镀锌' }
  ]

  it('按值包含匹配，且忽略大小写', () => {
    expect(suggestOptions(options, 't1').map((item) => item.value)).toEqual(['T13'])
    expect(suggestOptions(options, 'T').map((item) => item.value)).toEqual(['T13', 'T20', 't9'])
  })

  it('备注也能搜（「不锈」能搜到 T20）', () => {
    expect(suggestOptions(options, '不锈').map((item) => item.value)).toEqual(['T20'])
  })

  it('空输入返回前 limit 条', () => {
    expect(suggestOptions(options, '  ')).toHaveLength(4)
    expect(suggestOptions(options, '', 2)).toHaveLength(2)
  })

  it('搜不到就是空数组，不回退成全部', () => {
    expect(suggestOptions(options, 'ZZZ')).toEqual([])
  })
})
