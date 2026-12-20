/**
 * 条目页 → PDF 的纸面整理（`ui/printSheet.ts`）。
 *
 * 守的是「打出来少东西 / 排歪」这类**不报错**的错：
 *  1. 默认全部块上纸；侧边栏勾了「不上纸」的块键（表单块 / 表格块）必须在纸面上消失；
 *  2. 表格块永远不进 EntryForm（它单独按表排），列宽必须是百分比且合计 100 —— 直接拿
 *     像素宽会顶出纸边；
 *  3. 「只导当前条目」找不到那条时不许打一张空白纸；
 *  4. 表头认「居左/居中/居右」和「左/中/右」两种写法。
 */
import { describe, expect, it } from 'vitest'

import type { BlockDef, ColumnDef, Entry, PagePayload } from '../src/api/pages'
import {
  LEGACY_HIDDEN_KINDS,
  alignOf,
  buildPrintSheet,
  legacyHiddenKeys,
  outlineBlocks,
  printBlockTable,
  printTable,
  printableBlocks,
  widthPercents
} from '../src/ui/printSheet'

const block = (键: string, 类型: string): BlockDef => ({ 键, 类型, 显示名: 键 }) as BlockDef

const column = (键: string, 表头: string, extra: Partial<ColumnDef> = {}): ColumnDef => ({
  键,
  表头: [表头],
  单位: '',
  类型: '文字',
  对齐: '',
  宽度: 0,
  ...extra
})

const entry = (id: string, 标题: string, extra: Partial<Entry> = {}): Entry =>
  ({ id, 标题, 块: {}, 更新时间: '2026/11/27 10:00', ...extra }) as Entry

function payload(overrides: Partial<PagePayload> = {}): PagePayload {
  return {
    page: { 格式版本: 1, 名称: '门总成', 模板: '', 图标: '', 说明: '', 条目: [] },
    template: { 格式版本: 1, 名称: '检查表', 说明: '', 单位: '', 块: [] },
    blocks: [],
    columns: {},
    widths: {},
    orphans: [],
    problems: [],
    ...overrides
  } as PagePayload
}

describe('printableBlocks', () => {
  it('默认把图片 / 附件 / 脚本 / 宏 / BOM 都交给纸面（旧规则只是一键预设）', () => {
    const blocks = [
      block('a', '文字'),
      block('b', '图片'),
      block('c', 'BOM清单'),
      block('d', '脚本'),
      block('e', '附件'),
      block('f', 'CATIA宏'),
      block('g', '长文本'),
      block('h', '分隔线'),
      block('i', '表格')
    ]
    expect(printableBlocks(blocks).map((item) => item.键)).toEqual([
      'a',
      'b',
      'c',
      'd',
      'e',
      'f',
      'g'
    ])
  })

  it('按块键隐藏：数组和 Set 都认', () => {
    const blocks = [block('a', '文字'), block('b', '图片'), block('c', '脚本')]
    expect(printableBlocks(blocks, ['b']).map((item) => item.键)).toEqual(['a', 'c'])
    expect(printableBlocks(blocks, new Set(['c'])).map((item) => item.键)).toEqual(['a', 'b'])
  })

  it('不改原数组', () => {
    const blocks = [block('a', '图片'), block('b', '文字')]
    printableBlocks(blocks, ['a'])
    expect(blocks).toHaveLength(2)
  })
})

describe('侧边栏候选与旧规则', () => {
  it('分隔线不进大纲（EntryForm 本来就不画它，列出来勾了没反应）', () => {
    const blocks = [block('a', '文字'), block('s', '分隔线'), block('b', '图片')]
    expect(outlineBlocks(blocks).map((item) => item.键)).toEqual(['a', 'b'])
  })

  it('旧规则只勾图片 / 附件 / 脚本 / CATIA 宏，不勾表格和普通文字', () => {
    const blocks = [
      block('a', '文字'),
      block('b', '图片'),
      block('c', '附件'),
      block('d', '脚本'),
      block('e', 'CATIA宏'),
      block('f', '表格'),
      block('g', 'BOM清单')
    ]
    expect(LEGACY_HIDDEN_KINDS).toEqual(['图片', '附件', '脚本', 'CATIA宏'])
    expect(legacyHiddenKeys(blocks)).toEqual(['b', 'c', 'd', 'e'])
  })
})

describe('alignOf', () => {
  it('两种写法都认，认不出就左对齐', () => {
    expect(alignOf('居中')).toBe('center')
    expect(alignOf('中')).toBe('center')
    expect(alignOf('居右')).toBe('right')
    expect(alignOf('右')).toBe('right')
    expect(alignOf('居左')).toBe('left')
    expect(alignOf('')).toBe('left')
    expect(alignOf('随便什么')).toBe('left')
  })
})

describe('widthPercents', () => {
  it('按比例折成百分比，合计 100', () => {
    const out = widthPercents([100, 200, 100], 3)
    expect(out[0]).toBeCloseTo(25, 1)
    expect(out[1]).toBeCloseTo(50, 1)
    expect(out[2]).toBeCloseTo(25, 1)
    expect(out.reduce((sum, value) => sum + value, 0)).toBeCloseTo(100, 1)
  })

  it('全都没有就均分', () => {
    expect(widthPercents(undefined, 4)).toEqual([25, 25, 25, 25])
    expect(widthPercents([0, 0], 2)).toEqual([50, 50])
  })

  it('个别是 0 的列按平均补，不能被挤没', () => {
    const out = widthPercents([300, 0], 2)
    expect(out[0]).toBeCloseTo(50, 1)
    expect(out[1]).toBeCloseTo(50, 1)
  })

  it('列数为 0 时返回空', () => {
    expect(widthPercents([1, 2], 0)).toEqual([])
  })
})

describe('printTable', () => {
  it('按列顺序取值，空值留空串', () => {
    const table = printTable(
      entry('e1', '支架', {
        表: { 行: [{ 名称: '螺栓', 数量: '2' }, { 名称: '螺母' }] }
      }),
      [column('名称', '名称'), column('数量', '数量', { 单位: '个', 对齐: '居右' })],
      [200, 100]
    )
    expect(table).not.toBeNull()
    expect(table!.columns.map((item) => item.label)).toEqual(['名称', '数量'])
    expect(table!.columns[1].unit).toBe('个')
    expect(table!.columns[1].align).toBe('right')
    expect(table!.rows).toEqual([
      ['螺栓', '2'],
      ['螺母', '']
    ])
  })

  it('没有行 / 没有列时不出表（空白表只有一圈框）', () => {
    expect(printTable(entry('e1', '空'), [column('a', 'A')])).toBeNull()
    expect(printTable(entry('e1', '空', { 表: { 行: [{ a: '1' }] } }), [])).toBeNull()
  })

  it('只留键不为空的列', () => {
    const table = printTable(
      entry('e1', 'x', { 表: { 行: [{ a: '1' }] } }),
      [column('a', 'A'), column('', '空列')]
    )
    expect(table!.columns).toHaveLength(1)
  })

  it('表头是空的时候退回列键', () => {
    const table = printTable(entry('e1', 'x', { 表: { 行: [{ a: '1' }] } }), [column('a', '')])
    expect(table!.columns[0].label).toBe('a')
  })
})

describe('buildPrintSheet', () => {
  const list = [entry('e1', '门锁'), entry('e2', '门铰链')]

  it('整页：所有条目按原顺序', () => {
    const sheet = buildPrintSheet(
      payload({ page: { ...payload().page, 条目: list } }),
      null,
      '2026/11/27 17:40'
    )
    expect(sheet.entries.map((item) => item.title)).toEqual(['门锁', '门铰链'])
    expect(sheet.single).toBe(false)
    expect(sheet.time).toBe('2026/11/27 17:40')
  })

  it('单条：只打那一条，并标 single', () => {
    const sheet = buildPrintSheet(
      payload({ page: { ...payload().page, 条目: list } }),
      'e2',
      '2026/11/27 17:40'
    )
    expect(sheet.entries).toHaveLength(1)
    expect(sheet.entries[0].title).toBe('门铰链')
    expect(sheet.single).toBe(true)
  })

  it('要打的那条已经没了 → 退化成整页，不打空白纸', () => {
    const sheet = buildPrintSheet(
      payload({ page: { ...payload().page, 条目: list } }),
      '不存在',
      '2026/11/27 17:40'
    )
    expect(sheet.entries).toHaveLength(2)
    expect(sheet.single).toBe(false)
  })

  it('没有标题的条目用 id 顶上（纸面上不能出现空标题）', () => {
    const sheet = buildPrintSheet(
      payload({ page: { ...payload().page, 条目: [entry('e9', '  ')] } }),
      null,
      't'
    )
    expect(sheet.entries[0].title).toBe('e9')
  })

  it('表格列优先用 payload.columns（模板算出来的），再退回条目自己的表列', () => {
    const withTable = entry('e1', '门锁', { 表: { 行: [{ a: '1', b: '2' }] } })
    const sheet = buildPrintSheet(
      payload({
        page: { ...payload().page, 条目: [withTable] },
        columns: { e1: [column('a', '来自模板')] },
        widths: { e1: [100] }
      }),
      null,
      't'
    )
    expect(sheet.entries[0].table!.columns.map((item) => item.label)).toEqual(['来自模板'])
    expect(sheet.entries[0].table!.rows).toEqual([['1']])
  })
})

describe('buildPrintSheet · 编辑态的草稿', () => {
  const saved = entry('e1', '门锁（旧标题）', { 表: { 行: [{ a: '旧值' }] } })
  const draft = entry('e1', '门锁（新标题）', { 表: { 行: [{ a: '新值' }] } })

  it('草稿顶掉已保存的那条：屏幕上是啥就打啥', () => {
    const sheet = buildPrintSheet(
      payload({
        page: { ...payload().page, 条目: [saved] },
        columns: { e1: [column('a', 'A')] }
      }),
      null,
      't',
      draft
    )
    expect(sheet.entries[0].title).toBe('门锁（新标题）')
    expect(sheet.entries[0].table!.rows).toEqual([['新值']])
  })

  it('草稿的 id 不在列表里就不动（没保存的新条目不该混进整页）', () => {
    const sheet = buildPrintSheet(
      payload({ page: { ...payload().page, 条目: [saved] } }),
      null,
      't',
      entry('新条目', '刚建的')
    )
    expect(sheet.entries).toHaveLength(1)
    expect(sheet.entries[0].title).toBe('门锁（旧标题）')
  })

  it('不传草稿就是保存态', () => {
    const sheet = buildPrintSheet(
      payload({ page: { ...payload().page, 条目: [saved] } }),
      null,
      't'
    )
    expect(sheet.entries[0].title).toBe('门锁（旧标题）')
  })
})

/**
 * 表格块上纸。
 *
 * 表格块不走 `EntryForm`（那会把虚拟滚动控件裁成一屏），所以它必须被
 * `printableBlocks` 挡掉、再由 `printBlockTable` 单独排成真表；侧边栏隐藏它时
 * 还要按块键把整张表从 `entry.tables` 里拿掉 —— 这两步漏一步，纸面上要么少一张表，
 * 要么出现一条被裁的滚动条，或者勾了「不上纸」却还印出来。
 */
describe('表格块', () => {
  const value = {
    列: [
      { 键: '线号', 表头: ['线号'], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 },
      { 键: '长度', 表头: ['长度'], 单位: 'mm', 类型: '数值', 对齐: '右', 宽度: 0 }
    ],
    行: [{ 线号: 'W1', 长度: '1200' }]
  }

  it('整页默认不偷偷筛掉块：图片 / 脚本也进 blocks，表格仍单独排', () => {
    const sheet = buildPrintSheet(
      payload({
        blocks: [block('名', '文字'), block('图', '图片'), block('脚', '脚本'), block('表', '表格')],
        page: { ...payload().page, 条目: [entry('e1', '门锁')] }
      }),
      null,
      't'
    )
    expect(sheet.blocks.map((b) => b.键)).toEqual(['名', '图', '脚'])
  })

  it('hiddenKeys 按块键隐藏表单块和表格块（表格整张消失）', () => {
    const value = {
      列: [{ 键: '线号', 表头: ['线号'], 单位: '', 类型: '文字', 对齐: '', 宽度: 0 }],
      行: [{ 线号: 'W1' }]
    }
    const sheet = buildPrintSheet(
      payload({
        blocks: [block('导线表', '表格'), block('名称', '文字'), block('图', '图片')],
        page: {
          ...payload().page,
          条目: [entry('e1', '门锁', { 块: { 导线表: value, 名称: '前门', 图: ['x.png'] } })]
        }
      }),
      null,
      't',
      null,
      ['导线表', '图']
    )
    expect(sheet.blocks.map((b) => b.键)).toEqual(['名称'])
    expect(sheet.entries[0].tables).toEqual([])
  })

  it('值 → 纸面表：表名用块的显示名，列宽是百分比', () => {
    const table = printBlockTable(block('导线表', '表格'), value)
    expect(table).not.toBeNull()
    expect(table?.label).toBe('导线表')
    expect(table?.columns.map((c) => c.label)).toEqual(['线号', '长度'])
    expect(table?.columns[1]?.unit).toBe('mm')
    expect(table?.columns[1]?.align).toBe('right')
    expect(table?.columns.reduce((sum, c) => sum + c.width, 0)).toBeCloseTo(100, 1)
    expect(table?.rows).toEqual([['W1', '1200']])
  })

  it('没列 / 没行就当没这张表（空框不上纸）', () => {
    expect(printBlockTable(block('导线表', '表格'), null)).toBeNull()
    expect(printBlockTable(block('导线表', '表格'), { 列: [], 行: [{ a: '1' }] })).toBeNull()
    expect(printBlockTable(block('导线表', '表格'), { 列: value.列, 行: [] })).toBeNull()
  })

  it('整页铺纸时表格块进 entry.tables，按模板顺序', () => {
    const sheet = buildPrintSheet(
      payload({
        blocks: [block('导线表', '表格'), block('名称', '文字'), block('接插件表', '表格')],
        page: {
          格式版本: 1,
          名称: '门总成',
          模板: '',
          图标: '',
          说明: '',
          条目: [entry('e1', '前门线束', { 块: { 导线表: value, 接插件表: value } })]
        }
      }),
      null,
      '2026/11/27 10:00'
    )
    expect(sheet.entries[0]?.tables?.map((t) => t.label)).toEqual(['导线表', '接插件表'])
    // 块里不再出现表格（否则表单会画一个空壳）
    expect(sheet.blocks.map((b) => b.类型)).not.toContain('表格')
  })
})
