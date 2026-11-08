/**
 * AI 校核预览的纯换算（`ui/checkAi.ts`）。
 *
 * 这里钉的是「用户改了格子之后保存下去的形状」—— 之前踩过的坑就是编辑框回写时
 * 把 `{min,max}` 写成了字符串，校核时整列判 unknown。所以每种 kind 都要有往返用例。
 */
import { describe, expect, it } from 'vitest'

import {
  blankCells,
  blankNote,
  blankShare,
  cellEditText,
  cellFromText,
  defaultSlot,
  draftColumns,
  draftRows,
  formatBytes,
  isNeedOverwrite,
  overwriteMessage,
  savedText,
  slotOptions,
  summarize,
  warningText
} from '../src/ui/checkAi'
import type { CheckFileDraft } from '../src/api/checksAi'

function draft(overrides: Partial<CheckFileDraft> = {}): CheckFileDraft {
  return {
    meta: {
      standard: 'GB/T 5782',
      part_name: '六角头螺栓',
      table_title: '表 1',
      default_unit: 'mm',
      notes: ''
    },
    columns: [
      { key: 'd', label: '螺纹规格', kind: 'key', unit: '' },
      { key: 'dk', label: 'dk', kind: 'range', unit: 'mm' },
      { key: 's', label: 's', kind: 'value', unit: 'mm' }
    ],
    rows: [{ d: '6', dk: { min: 9.64, max: 10 }, s: { value: 10 } }],
    ...overrides
  }
}

describe('cellEditText', () => {
  it('把四种单元格摊成能编辑的文字', () => {
    expect(cellEditText(null)).toBe('')
    expect(cellEditText(undefined)).toBe('')
    expect(cellEditText('ST2.9')).toBe('ST2.9')
    expect(cellEditText(6)).toBe('6')
    expect(cellEditText({ min: 5.3, max: 5.6 })).toBe('5.3~5.6')
    expect(cellEditText({ min: 5 })).toBe('≥5')
    expect(cellEditText({ max: 6 })).toBe('≤6')
    expect(cellEditText({ value: 10 })).toBe('10')
    expect(cellEditText({ text: '—' })).toBe('—')
  })

  it('浮点尾巴不带出来', () => {
    expect(cellEditText({ value: 5.300000000000001 })).toBe('5.3')
  })
})

describe('cellFromText', () => {
  it('空串回 null（不写成 0）', () => {
    expect(cellFromText('')).toBeNull()
    expect(cellFromText('   ')).toBeNull()
  })

  it('范围列写成上下限，单值列写成 value', () => {
    expect(cellFromText('5.3~5.6', 'range')).toEqual({ min: 5.3, max: 5.6 })
    expect(cellFromText('5.3～5.6', 'range')).toEqual({ min: 5.3, max: 5.6 })
    expect(cellFromText('6.9', 'value')).toEqual({ value: 6.9 })
    // 范围列只填一个数 = 「就是这么大」，不要悄悄当成 value
    expect(cellFromText('6.9', 'range')).toEqual({ min: 6.9, max: 6.9 })
  })

  it('单边范围', () => {
    expect(cellFromText('≥5', 'range')).toEqual({ min: 5 })
    expect(cellFromText('<=6', 'range')).toEqual({ max: 6 })
    expect(cellFromText('不大于 6', 'range')).toEqual({ max: 6 })
  })

  it('认不出的文字保留成 text，不丢用户输入', () => {
    expect(cellFromText('见备注', 'range')).toEqual({ text: '见备注' })
    expect(cellFromText('5~见备注', 'range')).toEqual({ text: '5~见备注' })
  })

  it('主键列原样保留字符串', () => {
    expect(cellFromText(' ST2.9 ', 'key')).toBe('ST2.9')
    // 主键就算全是数字也留成字符串：目录编号里的前导 0 有意义
    expect(cellFromText('06', 'key')).toBe('06')
  })

  it('往返一致（编辑框打开再保存不该改形状）', () => {
    const values = [{ min: 9.64, max: 10 }, { min: 5 }, { max: 6 }, { value: 10 }, 6, 'ST2.9']
    for (const value of values) {
      const text = cellEditText(value)
      const kind = typeof value === 'object' && 'min' in value && 'max' in value ? 'range' : 'value'
      expect(cellEditText(cellFromText(text, kind))).toBe(text)
    }
  })
})

describe('draftColumns / draftRows', () => {
  it('单位接在标题后面', () => {
    expect(draftColumns(draft()).map((column) => column.title)).toEqual([
      '螺纹规格',
      'dk（mm）',
      's（mm）'
    ])
    expect(draftColumns(null)).toEqual([])
  })

  it('空着的格子进 blanks（主键空着也算）', () => {
    const file = draft({
      rows: [
        { d: '6', dk: { min: 9.64, max: 10 }, s: { value: 10 } },
        { d: '', dk: null, s: { value: 12 } }
      ]
    })
    const rows = draftRows(file)
    expect(rows[0].blanks).toEqual([])
    expect(rows[1].blanks).toEqual(['d', 'dk'])
    expect(rows[1].index).toBe(2)
    expect(draftRows(null)).toEqual([])
  })
})

describe('空白格子统计', () => {
  it('只数数据格（主键不算）', () => {
    const file = draft({
      rows: [
        { d: '6', dk: { min: 1, max: 2 }, s: { value: 3 } },
        { d: '8', dk: null, s: null }
      ]
    })
    expect(blankCells(file)).toBe(2)
    expect(blankShare(file)).toBeCloseTo(2 / 4)
  })

  it('低于 30% 只是提醒，超过就建议换图', () => {
    // 3 行 × 2 个数据格 = 6 格，空 1 格（17%）：只说「这些会判 unknown」
    const low = draft({
      rows: [
        { d: '6', dk: { min: 1, max: 2 }, s: { value: 3 } },
        { d: '8', dk: { min: 1, max: 2 }, s: null },
        { d: '10', dk: { min: 1, max: 2 }, s: { value: 4 } }
      ]
    })
    expect(blankNote(low)).toContain('会判「unknown」')

    const high = draft({ rows: [{ d: '6', dk: null, s: null }] })
    expect(blankNote(high)).toContain('比例偏高')

    expect(blankNote(draft())).toBe('')
    expect(blankNote(null)).toBe('')
  })
})

describe('summarize / formatBytes', () => {
  it('单张不写「切片」，多张写清楚', () => {
    const base = {
      file: draft(),
      warnings: [],
      model: 'demo-vl',
      images: 1,
      width: 1200,
      height: 1300,
      elapsedMs: 6400
    }
    expect(summarize(base)).toBe('demo-vl · 1200×1300 · 6.4 秒')
    expect(summarize({ ...base, images: 3, height: 3900 })).toBe(
      'demo-vl · 3 张切片（1200×3900） · 6.4 秒'
    )
    expect(summarize(null)).toBe('')
  })

  it('字节按量级换单位', () => {
    expect(formatBytes(0)).toBe('0 KB')
    expect(formatBytes(2048)).toBe('2 KB')
    expect(formatBytes(3 * 1024 * 1024)).toBe('3.0 MB')
  })
})

describe('槽位选项', () => {
  const slots = [
    { slot: '标准件', path: null, owner: null, bytes: 0, rotation: 0, note: '', page: 0 },
    { slot: '技术条件', path: '/x/b.png', owner: null, bytes: 1024, rotation: 0, note: '', page: 0 },
    { slot: '规格', path: '/x/c.png', owner: null, bytes: 2048, rotation: 0, note: '', page: 0 }
  ]

  it('没挂图的置灰并说明', () => {
    const options = slotOptions(slots)
    expect(options[0]).toMatchObject({ slot: '标准件', disabled: true, hint: '还没挂图' })
    expect(options[2]).toMatchObject({ disabled: false, hint: '已挂 2 KB' })
  })

  it('默认选「规格」，没有就落到第一个有图的', () => {
    expect(defaultSlot(slots)).toBe('规格')
    expect(defaultSlot([slots[0], slots[1]])).toBe('技术条件')
    expect(defaultSlot([slots[0]])).toBe('')
  })
})

describe('保存口径', () => {
  it('只认前缀，不解析文案', () => {
    expect(isNeedOverwrite('NEED_OVERWRITE|Q320 已经有校核文件了')).toBe(true)
    expect(isNeedOverwrite(new Error('NEED_OVERWRITE|Q320 已经有校核文件了'))).toBe(true)
    expect(isNeedOverwrite('写入失败：磁盘满')).toBe(false)
  })

  it('覆盖提示去掉前缀并说明旧文件去哪了', () => {
    const text = overwriteMessage('NEED_OVERWRITE|Q320 已经有校核文件了')
    expect(text).toBe('Q320 已经有校核文件了。覆盖后旧文件会留 5 份在 checks/_history/，要退回还能找回。')
  })

  it('保存成功的那句带组名与行列数', () => {
    const text = savedText({
      file: 'Q320.json',
      variety: 'Q320',
      group: 'Q320',
      partName: '六角头螺栓',
      standard: 'GB/T 5782',
      columns: 12,
      rows: 8,
      ok: true,
      error: ''
    })
    expect(text).toBe('已保存校核文件：Q320 组 · 12 列 / 8 行（同页共用）')
  })
})

describe('warningText', () => {
  it('去空白、去重、保序', () => {
    expect(warningText([' 第一 ', '第一', '', '第二'])).toEqual(['第一', '第二'])
  })
})
