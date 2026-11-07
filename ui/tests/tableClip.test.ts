/**
 * 表格剪贴板 / 填充（`ui/tableClip.ts`）的用例。
 *
 * 这两件事最容易错在边界上：粘贴超出列、行不够、序列步长、空值。
 * 它们是纯函数，不涉及 DOM，所以直接喂数组断言。
 */
import { describe, expect, it } from 'vitest'

import { fillDown, fillValues, parseMatrix, pasteMatrix } from '../src/ui/tableClip'

describe('parseMatrix', () => {
  it('Tab 分隔 + CRLF（Excel 复制出来的样子）', () => {
    expect(parseMatrix('1\t2\r\n3\t4\r\n')).toEqual([
      ['1', '2'],
      ['3', '4']
    ])
  })

  it('一行一个值（竖着粘一列）也要认', () => {
    expect(parseMatrix('M1\nM2\nM3')).toEqual([['M1'], ['M2'], ['M3']])
  })

  it('空文本不算矩阵（避免把整表清空）', () => {
    expect(parseMatrix('')).toEqual([])
    expect(parseMatrix('   \n  ')).toEqual([])
  })

  it('行内空格保留（单元格里的「M1 ×1」不该被拆开）', () => {
    expect(parseMatrix('M1 ×1\t2')).toEqual([['M1 ×1', '2']])
  })
})

describe('pasteMatrix', () => {
  const columns = ['d', 'D', 'S']
  const rows = [
    { d: '1', D: 'a', S: 'x' },
    { d: '2', D: 'b', S: 'y' }
  ]

  it('从中间往右粘一片：只改盖住的那几格', () => {
    const result = pasteMatrix(rows, columns, 0, 1, [
      ['A1', 'B1'],
      ['A2', 'B2']
    ])
    expect(result.rows[0]).toEqual({ d: '1', D: 'A1', S: 'B1' })
    expect(result.rows[1]).toEqual({ d: '2', D: 'A2', S: 'B2' })
    expect(result.pasted).toBe(4)
    expect(result.addedRows).toBe(0)
  })

  it('行不够就追加空行（从 Excel 粘 5 行不用先手动加）', () => {
    const result = pasteMatrix(rows, columns, 1, 0, [['3'], ['4'], ['5']])
    expect(result.rows).toHaveLength(4)
    expect(result.addedRows).toBe(2)
    expect(result.rows[3].d).toBe('5')
    // 追加出来的行不该凭空多出别的列的值
    expect(result.rows[3].D).toBeUndefined()
  })

  it('列不够就丢多余的格并报数（加列要用户确认，不在这一步偷偷加）', () => {
    const result = pasteMatrix(rows, ['d'], 0, 0, [['1', '2', '3']])
    expect(result.pasted).toBe(1)
    expect(result.skipped).toBe(2)
    expect(result.rows[0]).toEqual({ d: '1', D: 'a', S: 'x' })
  })

  it('不改动传进来的行（父组件的草稿不能被就地改）', () => {
    const before = JSON.stringify(rows)
    pasteMatrix(rows, columns, 0, 0, [['9']])
    expect(JSON.stringify(rows)).toBe(before)
  })
})

describe('fillValues', () => {
  it('copy：一直重复最后一个值', () => {
    expect(fillValues(['A', 'B'], 3, 'copy')).toEqual(['B', 'B', 'B'])
  })

  it('series：两个数按差值续（1.2、1.4 → 1.6、1.8）', () => {
    expect(fillValues(['1.2', '1.4'], 2, 'series')).toEqual(['1.6', '1.8'])
  })

  it('series：只有一个值时按 +1 续', () => {
    expect(fillValues(['5'], 3, 'series')).toEqual(['6', '7', '8'])
  })

  it('series：不是数字就退化成复制，不报错', () => {
    expect(fillValues(['M5'], 2, 'series')).toEqual(['M5', 'M5'])
  })

  it('小数位数跟着源数据（0.5 → 1.0 而不是 1）', () => {
    expect(fillValues(['0.5'], 2, 'series')).toEqual(['1.5', '2.5'])
  })
})

describe('fillDown', () => {
  const rows = [
    { d: '1', S: '10' },
    { d: '2', S: '20' },
    { d: '', S: '' },
    { d: '', S: '' }
  ]

  it('从种子行往下填：复制', () => {
    const result = fillDown(rows, ['d', 'S'], 1, 2, 3, 'copy')
    expect(result.rows[2]).toEqual({ d: '2', S: '20' })
    expect(result.rows[3]).toEqual({ d: '2', S: '20' })
    expect(result.filled).toBe(4)
    expect(result.addedRows).toBe(0)
  })

  it('从种子行往下填：按上一行与种子的步长递增', () => {
    // d: 1 → 2，步长 1；S: 10 → 20，步长 10
    const result = fillDown(rows, ['d', 'S'], 1, 2, 3, 'series')
    expect(result.rows[2]).toEqual({ d: '3', S: '30' })
    expect(result.rows[3]).toEqual({ d: '4', S: '40' })
  })

  it('目标超出表尾：自动补行并报数', () => {
    const result = fillDown(rows, ['d'], 1, 2, 4, 'copy')
    expect(result.rows).toHaveLength(5)
    expect(result.addedRows).toBe(1)
  })

  it('种子行不存在时原样返回（右键在空处按了也不炸）', () => {
    const result = fillDown(rows, ['d'], 9, 10, 12, 'copy')
    expect(result.filled).toBe(0)
    expect(result.rows).toHaveLength(4)
  })
})
