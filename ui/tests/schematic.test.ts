import { describe, expect, it } from 'vitest'

import type { SchematicLine } from '../src/api/harness'
import {
  GEOM,
  colorText,
  filterRows,
  layoutSchematic,
  matches,
  outlineText,
  pinText,
  signalText,
  sizeText,
  wireLabel
} from '../src/ui/schematic'

const pin = (no: string, signal = '', desc = '') => ({ no, signal, desc, kind: '信号' })

function line(over: Partial<SchematicLine> = {}): SchematicLine {
  return {
    near: pin('1', 'SPD', '车速信号输出(624*8)'),
    far: pin('1', 'SPD_IN', ''),
    farConnector: 'c-0002',
    farCode: 'CN1',
    wire: { id: 'w-0001', no: 'C1', size: 75, color: '蓝', color2: '', group: '' },
    outward: true,
    ...over
  }
}

describe('layoutSchematic', () => {
  it('行中心从 top 开始，每行一个行高', () => {
    const layout = layoutSchematic([line(), line(), line()])
    expect(layout.rowY).toEqual([73, 103, 133])
    expect(layout.height).toBe(GEOM.top + 3 * GEOM.rowH + GEOM.bottom)
    expect(layout.width).toBe(GEOM.width)
  })

  it('备用行排在连线行下面，并且撑高画布', () => {
    const layout = layoutSchematic([line(), line()], [pin('3'), pin('4')])
    expect(layout.rowY).toEqual([73, 103])
    expect(layout.spareY).toEqual([133, 163])
    expect(layout.height).toBe(GEOM.top + 4 * GEOM.rowH + GEOM.bottom)
  })

  it('一行都没有时框不能塌成 0 高', () => {
    const layout = layoutSchematic([])
    expect(layout.height).toBe(GEOM.top + GEOM.rowH + GEOM.bottom)
    expect(layout.nearBox.h).toBe(GEOM.rowH)
  })

  it('连续同一个对端接插件合成一段', () => {
    const layout = layoutSchematic([line(), line(), line()])
    expect(layout.blocks).toHaveLength(1)
    expect(layout.blocks[0]).toMatchObject({ code: 'CN1', y0: 58, y1: 148 })
  })

  it('对端换了接插件就另起一段', () => {
    const layout = layoutSchematic([
      line(),
      line({ farConnector: 'c-0003', farCode: 'CN2' }),
      line()
    ])
    expect(layout.blocks.map((block) => block.code)).toEqual(['CN1', 'CN2', 'CN1'])
  })
})

describe('标注文字', () => {
  it('线号与线径连写', () => {
    expect(wireLabel(line())).toBe('C1-0.75')
    expect(wireLabel(line({ wire: { ...line().wire, size: 150 } }))).toBe('C1-1.5')
  })

  it('没填线径写问号，不写 0', () => {
    expect(sizeText(null)).toBe('?')
    expect(sizeText(undefined)).toBe('?')
    expect(wireLabel(line({ wire: { ...line().wire, size: null } }))).toBe('C1-?')
  })

  it('线径去掉尾零（与表里同一个写法）', () => {
    expect(sizeText(50)).toBe('0.5')
    expect(sizeText(75)).toBe('0.75')
  })

  it('孔位是「接插件编号.孔号」', () => {
    expect(pinText('CN1', '13')).toBe('CN1.13')
  })

  it('功能描述优先于信号名，都没有就写破折号', () => {
    expect(signalText(pin('1', 'SPD', '车速信号输出'))).toBe('车速信号输出')
    expect(signalText(pin('1', 'SPD'))).toBe('SPD')
    expect(signalText(pin('1'))).toBe('—')
  })

  it('双色线写成白/蓝', () => {
    expect(colorText(line({ wire: { ...line().wire, color: '白', color2: '蓝' } }))).toBe('白/蓝')
    expect(colorText(line())).toBe('蓝')
  })
})

describe('搜索', () => {
  it('空查询命中全部', () => {
    expect(matches(line(), '   ')).toBe(true)
  })

  it('认线号、信号名、功能描述', () => {
    expect(matches(line(), 'c1')).toBe(true)
    expect(matches(line(), 'spd')).toBe(true)
    expect(matches(line(), '车速')).toBe(true)
  })

  it('认对端孔位的连写', () => {
    expect(matches(line(), 'CN1.1')).toBe(true)
    expect(matches(line(), 'CN1.9')).toBe(false)
  })

  it('过滤掉不命中的行，顺序不变', () => {
    const rows = [line(), line({ wire: { ...line().wire, no: 'E' } })]
    expect(filterRows(rows, 'CN1')).toHaveLength(2)
    expect(filterRows(rows, 'e')).toHaveLength(1)
    expect(filterRows(rows, 'C1')).toHaveLength(1)
    expect(filterRows(rows, '')).toHaveLength(2)
  })
})

describe('清单文字', () => {
  it('已用比连线多时把差额说出来', () => {
    expect(
      outlineText({ id: 'c-1', code: 'CN1', model: '', cavities: 8, used: 7, wired: 6 })
    ).toBe('8 孔 · 6 根线 · 缺 1')
    expect(
      outlineText({ id: 'c-1', code: 'CN1', model: '', cavities: 4, used: 2, wired: 2 })
    ).toBe('4 孔 · 2 根线')
  })
})
