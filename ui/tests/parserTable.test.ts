/**
 * 解析结果表：一条 `RecordRow` → 一行单元格。
 *
 * 这里钉的是「哪一列取哪个字段」和「异常挂什么标签」—— 表格里算错不会报错，
 * 只会表现为「这一格空着」或「重复行看起来和正常行一样」，很难在实机上发现。
 */
import { describe, expect, it } from 'vitest'

import type { RecordRow } from '../src/api/parser'
import {
  EMPTY_CELL,
  inputLineCount,
  splitCode,
  TABLE_FIELDS,
  tableRowOf,
  tableRowsOf
} from '../src/ui/parserTable'

function record(patch: Partial<RecordRow> = {}): RecordRow {
  return {
    index: 1,
    code: 'Q32012T13F61',
    kind: 'normal',
    title: '【1】编号：Q32012T13F61',
    rows: [],
    plain: '',
    values: {
      [TABLE_FIELDS.name]: '六角头螺栓 全螺纹 M12×30',
      [TABLE_FIELDS.spec]: '13',
      [TABLE_FIELDS.material]: 'F',
      [TABLE_FIELDS.surface]: '61',
      [TABLE_FIELDS.standard]: 'QC/T 340',
      备注: '车门铰链用'
    },
    markText: '未录入',
    historyMarked: false,
    batchMarked: false,
    ...patch
  }
}

describe('表格行的取值', () => {
  it('六列各取对应的输出字段', () => {
    const row = tableRowOf(record())
    expect(row.code).toBe('Q32012T13F61')
    expect(row.name).toBe('六角头螺栓 全螺纹 M12×30')
    expect(row.spec).toBe('13')
    expect(row.material).toBe('F')
    expect(row.surface).toBe('61')
    expect(row.standard).toBe('QC/T 340')
  })

  it('备注单独摆，不混进名称', () => {
    const row = tableRowOf(record())
    expect(row.remark).toBe('车门铰链用')
    expect(row.name).not.toContain('车门铰链用')
  })

  it('字段没勾选（values 里没有）就是占位符，不是空串', () => {
    const row = tableRowOf(record({ values: { [TABLE_FIELDS.name]: '螺母' } }))
    expect(row.spec).toBe(EMPTY_CELL)
    expect(row.material).toBe(EMPTY_CELL)
    expect(row.standard).toBe(EMPTY_CELL)
  })

  it('只有空白的值也算没有（后端偶尔给空串）', () => {
    const row = tableRowOf(record({ values: { [TABLE_FIELDS.spec]: '   ' } }))
    expect(row.spec).toBe(EMPTY_CELL)
  })
})

describe('异常与录入状态', () => {
  it('重复行：挂「重复」标签 + 红色编号', () => {
    const row = tableRowOf(record({ kind: 'dup' }))
    expect(row.tag).toEqual({ text: '重复', cls: 'dup' })
    expect(row.codeClass).toBe('dup')
    expect(row.rowClass).toBe('is-dup')
  })

  it('告警行：挂「告警」标签', () => {
    const row = tableRowOf(record({ kind: 'warn' }))
    expect(row.tag).toEqual({ text: '告警', cls: 'warn' })
    expect(row.rowClass).toBe('is-warn')
  })

  it('错误行：名称列放错误原因，不是「【6】编号：…」那种标题', () => {
    const row = tableRowOf(
      record({
        kind: 'error',
        code: 'Q999B1234',
        title: '【6】编号：Q999B1234',
        values: {},
        rows: [['✗ 错误', '特征代号 Q 不认识']]
      })
    )
    expect(row.name).toBe('特征代号 Q 不认识')
    expect(row.isError).toBe(true)
    expect(row.tag).toEqual({ text: '错误', cls: 'err' })
    expect(row.rowClass).toBe('is-err')
    expect(row.codeClass).toBe('bad')
  })

  it('错误行没有原因时用占位符，不拿标题顶上', () => {
    const row = tableRowOf(record({ kind: 'error', values: {}, rows: [] }))
    expect(row.name).toBe(EMPTY_CELL)
  })

  it('本批标记 > 历史标记：两个都在时圆圈只画「已录入」', () => {
    expect(tableRowOf(record({ batchMarked: true })).mark).toBe('on')
    expect(tableRowOf(record({ historyMarked: true })).mark).toBe('hist')
    expect(tableRowOf(record({ batchMarked: true, historyMarked: true })).mark).toBe('on')
    expect(tableRowOf(record()).mark).toBe('')
  })

  it('正常行不挂任何状态标签（录入状态由圆圈表示，不重复占一格）', () => {
    expect(tableRowOf(record({ batchMarked: true })).tag).toBeNull()
  })
})

describe('展开区与 key', () => {
  it('展开区原样保留后端的全部字段（含表格里没有的）', () => {
    const rows: [string, string][] = [
      ['备注', '车门铰链用'],
      ['是否重复', '否'],
      ['目录备注（对照表）', '见第 3 页']
    ]
    expect(tableRowOf(record({ rows })).detail).toEqual(rows)
  })

  it('key 用 index + 编号：改标记、切筛选都不变，展开状态不会错位', () => {
    const before = tableRowOf(record({ batchMarked: false }))
    const after = tableRowOf(record({ batchMarked: true }))
    expect(after.key).toBe(before.key)
  })

  it('同编号的两条记录 key 不同（一条原始一条重复）', () => {
    const a = tableRowOf(record({ index: 3, code: 'Q614B14' }))
    const b = tableRowOf(record({ index: 5, code: 'Q614B14' }))
    expect(a.key).not.toBe(b.key)
  })

  it('整批转换保持顺序', () => {
    const list = tableRowsOf([record({ index: 3 }), record({ index: 1 }), record({ index: 2 })])
    expect(list.map((row) => row.index)).toEqual([3, 1, 2])
  })
})

describe('代号 / 解释拆列', () => {
  it('「T13 - 钢 10」拆成代号与解释', () => {
    expect(splitCode('T13 - 钢 10')).toEqual({ code: 'T13', note: '钢 10' })
  })

  it('解释里再出现「 - 」时只按第一个拆，解释完整保留', () => {
    expect(splitCode('F39 - 镀锌 漂白钝化（三价铬钝化）')).toEqual({
      code: 'F39',
      note: '镀锌 漂白钝化（三价铬钝化）'
    })
  })

  it('没有分隔符就整串当代号，解释为空（不会自己猜）', () => {
    expect(splitCode('T13')).toEqual({ code: 'T13', note: '' })
    expect(splitCode(EMPTY_CELL)).toEqual({ code: EMPTY_CELL, note: '' })
    expect(splitCode('（省略）')).toEqual({ code: '（省略）', note: '' })
  })
})

describe('输入栏行数', () => {
  it('只数有内容的行（与解析侧「空行已忽略」一致）', () => {
    expect(inputLineCount('Q1\n\nQ2\n   \nQ3')).toBe(3)
  })

  it('空输入是 0 行，不是 1 行', () => {
    expect(inputLineCount('')).toBe(0)
    expect(inputLineCount('\n\n')).toBe(0)
  })

  it('末行没有换行也算一行', () => {
    expect(inputLineCount('Q1\nQ2')).toBe(2)
  })
})
