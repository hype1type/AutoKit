import { describe, expect, it } from 'vitest'

import type { SchematicDoc, SchematicIssueRow, SchematicLine } from '../src/api/schematic'
import {
  SCHEMATIC_GEOM,
  buildSchematicLayout,
  colorText,
  fallbackIssues,
  filterOutline,
  issuesForLine,
  layoutIsEmpty,
  roleInfo,
  schematicPalette,
  severityOf,
  sizeText,
  summarize,
  truncate,
  wireColor,
  wireHalo,
  wireLabel
} from '../src/ui/schematic'

const pin = (no: string, signal = '', desc = '', extra: Record<string, unknown> = {}) => ({
  no,
  signal,
  desc,
  kind: '信号',
  wireReq: null,
  ...extra
})

function wire(over: Record<string, unknown> = {}) {
  return {
    id: 'w-0001',
    no: 'C1',
    size: 75 as number | null,
    color: '蓝',
    color2: '',
    group: '',
    lengthMm: null as number | null,
    lengthSrc: '',
    remark: '',
    groupName: '',
    groupKind: '',
    groupPitchMm: null as number | null,
    groupShield: '',
    ...over
  }
}

function line(over: Partial<SchematicLine> = {}): SchematicLine {
  return {
    near: pin('1', 'SPD', '车速信号输出(624*8)'),
    far: pin('1', 'SPD_IN', ''),
    farConnector: 'c-0002',
    farCode: 'CN1',
    wire: wire(),
    outward: true,
    farNode: null,
    ...over
  }
}

function doc(over: Partial<SchematicDoc> = {}): SchematicDoc {
  return {
    connector: 'c-0001',
    code: 'CN6A',
    name: '仪表插头',
    model: 'DJ7041-1.5-21',
    role: '插头',
    device: 'A1 组合仪表',
    mate: 'CN1',
    cavities: 4,
    rows: [],
    spare: [],
    empty: [],
    dangling: [],
    notes: [],
    issues: [],
    outline: [],
    ...over
  }
}

function issue(over: Partial<SchematicIssueRow> = {}): SchematicIssueRow {
  return {
    id: 'wire:w-0001:size',
    severity: 'error',
    targetKind: 'wire',
    target: 'w-0001',
    title: '线径与孔位要求不一致',
    detail: '1 号孔要求 0.75 的线，实际是 0.5（C1）',
    ...over
  }
}

describe('文字与颜色', () => {
  it('线径去尾零，没填是问号', () => {
    expect(sizeText(75)).toBe('0.75')
    expect(sizeText(150)).toBe('1.5')
    expect(sizeText(200)).toBe('2')
    expect(sizeText(null)).toBe('?')
    expect(wireLabel({ no: 'C1', size: 75 })).toBe('C1-0.75')
  })

  it('线色支持中文、字母和 hex；双色连写', () => {
    expect(wireColor('蓝')).toBe('#2f6fc4')
    expect(wireColor('Y')).toBe('#e3b505')
    expect(wireColor('R')).toBe('#d93b30')
    expect(wireColor('#123456')).toBe('#123456')
    expect(wireColor('不存在的颜色')).toBe('#7b8794')
    expect(colorText('白', '蓝')).toBe('白/蓝')
    expect(colorText('红')).toBe('红')
  })

  it('深色纸上的导线取提亮色，黑/白线靠对比描边可见', () => {
    const light = schematicPalette(false)
    const dark = schematicPalette(true)
    expect(wireColor('红', true)).not.toBe(wireColor('红', false))
    expect(wireColor('红', true)).toBe('#ef5a4d')
    // 显式 hex 与认不出的灰不跟主题变
    expect(wireColor('#d93b30', true)).toBe('#d93b30')
    expect(wireColor('不存在的颜色', true)).toBe('#7b8794')
    // 深色纸任何线都换 borderStrong 做底衬，不能再拿纸色托底（黑线会糊掉）
    expect(wireHalo(wireColor('黑', true), dark)).toBe(dark.borderStrong)
    expect(wireHalo(wireColor('白', true), dark)).toBe(dark.borderStrong)
    // 浅色纸非白线仍用纸色，白线才加描边
    expect(wireHalo(wireColor('红', false), light)).toBe(light.paper)
    expect(wireHalo('#fff', light)).toBe(light.borderStrong)
  })

  it('角色同时认插头/插座与公/母，映射到公母章', () => {
    expect(roleInfo('插头').gender).toBe('公头')
    expect(roleInfo('插座').gender).toBe('母头')
    expect(roleInfo('公').gender).toBe('公头')
    expect(roleInfo('母').gender).toBe('母头')
    expect(roleInfo('无线').gender).toBe('无线')
    expect(roleInfo('').gender).toBe('无线')
  })

  it('按宽度截断并补省略号', () => {
    expect(truncate('短文本', 100, 12)).toBe('短文本')
    expect(truncate('很长很长很长很长的功能描述', 48, 12)).toContain('…')
  })

  it('深浅两套画布配色完整且不同', () => {
    const light = schematicPalette(false)
    const dark = schematicPalette(true)
    expect(light.paper).not.toBe(dark.paper)
    expect(light.text).not.toBe(dark.text)
    expect(light.error).not.toBe(dark.error)
  })
})

describe('buildSchematicLayout', () => {
  it('导线行按输入顺序排，行中心间距固定', () => {
    const layout = buildSchematicLayout(doc({ rows: [line(), line({ near: pin('2', 'KL30') })] }))
    expect(layout.wireRows).toHaveLength(2)
    expect(layout.wireRows[0].y).toBe(SCHEMATIC_GEOM.topPad + SCHEMATIC_GEOM.rowH / 2)
    expect(layout.wireRows[1].y - layout.wireRows[0].y).toBe(SCHEMATIC_GEOM.rowStep)
    expect(layout.width).toBe(SCHEMATIC_GEOM.width)
    expect(layout.extras).toHaveLength(0)
  })

  it('备用/空置/悬空排在导线下面，悬空带错误级别', () => {
    const layout = buildSchematicLayout(
      doc({
        rows: [line()],
        spare: [pin('3', '', '备用')],
        empty: [pin('4')],
        dangling: [pin('5', 'NC')],
        issues: [issue({ id: 'pin:5:dangling', targetKind: 'pin', target: '5', detail: '5 号孔已用但没接线' })]
      })
    )
    expect(layout.wireRows).toHaveLength(1)
    expect(layout.extras.map((row) => row.kind)).toEqual(['spare', 'empty', 'dangling'])
    expect(layout.extras[0].y).toBeGreaterThan(layout.wireRows[0].y)
    expect(layout.extras[2].severity).toBe('error')
    expect(layout.height).toBeGreaterThan(layout.extras[2].y)
  })

  it('同一并接点的多根线合成一个圆点组，取平均 y', () => {
    const node = { id: 'n-0001', label: '466', wires: 3, branches: [
      { connector: 'c-0001', code: 'CN1', pin: '1', wire: '466A', wireId: 'w-0001' },
      { connector: 'c-0002', code: 'CN2', pin: '2', wire: '466B', wireId: 'w-0002' }
    ] }
    const rows = [
      line({ near: pin('1', 'KL30'), farNode: node, farConnector: '', farCode: '466', far: pin('') }),
      line({ near: pin('2', 'KL30B'), wire: wire({ id: 'w-0002', no: '466B' }), farNode: node, farConnector: '', farCode: '466', far: pin('') })
    ]
    const layout = buildSchematicLayout(doc({ rows }))
    expect(layout.splices).toHaveLength(1)
    const g = layout.splices[0]
    expect(g.label).toBe('466')
    expect(g.wires).toBe(3)
    expect(g.branches).toHaveLength(2)
    expect(g.y).toBe((layout.wireRows[0].y + layout.wireRows[1].y) / 2)
    expect(g.yTop).toBe(layout.wireRows[0].y)
    expect(g.yBottom).toBe(layout.wireRows[1].y)
  })

  it('没有线也没有孔时仍给出可画的画布高度', () => {
    const layout = buildSchematicLayout(doc())
    expect(layout.height).toBeGreaterThanOrEqual(360)
    expect(layoutIsEmpty(layout)).toBe(true)
  })
})

describe('筛选与问题', () => {
  const full = doc({
    rows: [
      line(),
      line({
        near: pin('2', 'REV_PWR', '倒车电源', { kind: '电源' }),
        far: pin('4', 'REV'),
        farCode: 'CN1',
        wire: wire({ id: 'w-0002', no: 'E', color: '白', color2: '蓝' })
      }),
      line({
        near: pin('3', 'KL30', '常电', { kind: '电源' }),
        far: pin(''),
        farConnector: '',
        farCode: '466',
        wire: wire({ id: 'w-0003', no: '466A', color: '红' }),
        farNode: { id: 'n-0001', label: '466', wires: 3, branches: [] }
      })
    ],
    spare: [pin('9', '', '备用')],
    dangling: [pin('8', 'NC')],
    issues: [
      issue({ id: 'wire:w-0001:size', target: 'w-0001' }),
      issue({ id: 'pin:8:dangling', severity: 'error', targetKind: 'pin', target: '8', title: '已用孔未接线', detail: '8 号孔已用但没接线' })
    ]
  })

  it('搜索命中线号后，不相关的行和备用孔一起收起', () => {
    const layout = buildSchematicLayout(full, { query: 'C1', issueOnly: false, kind: '' })
    expect(layout.wireRows).toHaveLength(1)
    expect(layout.wireRows[0].row.wire.no).toBe('C1')
    expect(layout.extras).toHaveLength(0)
  })

  it('搜索可命中对端孔号（CN1.4）与颜色', () => {
    const byPin = buildSchematicLayout(full, { query: 'CN1.4', issueOnly: false, kind: '' })
    expect(byPin.wireRows.map((row) => row.row.wire.no)).toEqual(['E'])
    const byColor = buildSchematicLayout(full, { query: '白/蓝', issueOnly: false, kind: '' })
    expect(byColor.wireRows.map((row) => row.row.wire.no)).toEqual(['E'])
  })

  it('仅看问题只留有问题的导线和悬空孔', () => {
    const layout = buildSchematicLayout(full, { query: '', issueOnly: true, kind: '' })
    expect(layout.wireRows.map((row) => row.row.wire.no)).toEqual(['C1'])
    expect(layout.extras.map((row) => row.kind)).toEqual(['dangling'])
    expect(layout.wireRows[0].severity).toBe('error')
  })

  it('按类型筛选：电源只留电源孔，并接点只留有并接点的行', () => {
    const power = buildSchematicLayout(full, { query: '', issueOnly: false, kind: '电源' })
    expect(power.wireRows.map((row) => row.row.near.no)).toEqual(['2', '3'])
    const splice = buildSchematicLayout(full, { query: '', issueOnly: false, kind: 'splice' })
    expect(splice.wireRows.map((row) => row.row.wire.no)).toEqual(['466A'])
  })

  it('问题按导线 id / 孔号定位', () => {
    const target = full.rows[0]
    const found = issuesForLine(full.issues, target)
    expect(found.map((item) => item.id)).toEqual(['wire:w-0001:size'])
    expect(severityOf(found)).toBe('error')
    expect(severityOf([])).toBe('')
    expect(severityOf([issue({ severity: 'warn' })])).toBe('warn')
  })

  it('总览统计与旧 notes 兜底', () => {
    const summary = summarize(full)
    expect(summary.lines).toBe(3)
    expect(summary.splices).toBe(1)
    expect(summary.spare).toBe(1)
    expect(summary.dangling).toBe(1)
    expect(summary.errors).toBe(2)

    const empty = doc({ notes: ['旧版提示一', '旧版提示二'] })
    const fallback = fallbackIssues(empty)
    expect(fallback).toHaveLength(2)
    expect(fallback[0].title).toBe('校核提示')
    expect(fallback[0].targetKind).toBe('connector')
    expect(fallbackIssues(full)).toHaveLength(2)
  })

  it('目录按编号/名称/问题筛选', () => {
    const outline = [
      { id: 'c-0001', code: 'CN6A', name: '仪表插头', model: 'DJ7041', role: '插头', cavities: 4, used: 3, wired: 2, issues: 1 },
      { id: 'c-0002', code: 'CN1', name: '车身插头', model: 'DJ7081', role: '插座', cavities: 8, used: 7, wired: 2, issues: 0 }
    ]
    expect(filterOutline(outline, '仪表', false)).toHaveLength(1)
    expect(filterOutline(outline, '', true).map((item) => item.code)).toEqual(['CN6A'])
    expect(filterOutline(outline, 'CN1', false).map((item) => item.code)).toEqual(['CN1'])
  })
})