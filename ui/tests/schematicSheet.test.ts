import { describe, expect, it } from 'vitest'

import type { SchematicDoc, SchematicLine } from '../src/api/schematic'
import type { SchematicProjection } from '../src/ui/schematicProjection'
import { SCHEMATIC_GEOM } from '../src/ui/schematic'
import {
  SHEET,
  buildSchematicSheet,
  countTerminalPins,
  terminalMetrics,
  terminalPins
} from '../src/ui/schematicSheet'

const pin = (no: string, extra: Record<string, unknown> = {}) => ({
  no,
  signal: '',
  desc: '',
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

function line(no: string, over: Partial<SchematicLine> = {}): SchematicLine {
  return {
    near: pin(no, { signal: 'SPD' }),
    far: pin('1', { signal: 'SPD_IN' }),
    farConnector: 'c-0002',
    farCode: 'CN1',
    wire: wire({ id: `w-${no}`, no: `C${no}` }),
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
    cavities: 6,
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

describe('接线图图纸几何', () => {
  it('端子孔位按数字排序，已接线优先，其余归到备用/空置/悬空', () => {
    const pins = terminalPins(
      doc({
        rows: [line('5'), line('1')],
        spare: [pin('3')],
        empty: [pin('2')],
        dangling: [pin('4')]
      })
    )
    expect(pins.map((item) => item.no)).toEqual(['1', '2', '3', '4', '5', '6'])
    expect(pins.map((item) => item.kind)).toEqual(['wired', 'empty', 'spare', 'dangling', 'wired', 'empty'])
    expect(countTerminalPins(pins)).toEqual({ wired: 2, spare: 1, empty: 2, dangling: 1 })
  })

  it('孔数多时端子面板自动加高，表格和标题栏顺延', () => {
    const small = terminalMetrics(doc({ cavities: 4 }))
    const large = terminalMetrics(doc({ cavities: 40 }))
    expect(small.panelH).toBe(116)
    expect(small.tableTop).toBeGreaterThanOrEqual(280)
    expect(large.rows).toBe(4)
    expect(large.panelH).toBeGreaterThan(small.panelH)
    expect(large.tableTop).toBeGreaterThan(small.tableTop)
    expect(large.tableTop).toBe(large.tableHeadY + SHEET.tableHeadH)
  })

  it('有逻辑投影时，投影区接在表格下面、标题栏顺延，且不改已有行几何', () => {
    const projection: SchematicProjection = {
      harnessId: 'h-1',
      connectorId: 'c-0001',
      pins: {},
      bindingCount: 0,
      logicalCount: 1,
      logicalWires: [
        {
          wireId: 'lw-1',
          code: 'L01',
          status: 'complete',
          summary: '物理贯通 · 1 根导线 · 0 个并接点 · 1 对配对',
          fromLabel: 'ECU.A1',
          toLabel: 'LAMP.B1',
          endpoints: 'ECU.A1 → LAMP.B1',
          steps: [
            { kind: 'port', key: 'port:d-1:A1', label: 'ECU.A1', detail: '' },
            { kind: 'pin', key: 'pin|h-1|c-0001|1', label: 'HX.CN6A.1', detail: '', harnessId: 'h-1', connectorId: 'c-0001', pin: '1' },
            { kind: 'wire', key: 'wire:1', label: '导线 C1', detail: '' },
            { kind: 'port', key: 'port:d-2:B1', label: 'LAMP.B1', detail: '' }
          ],
          notes: [],
          hitPins: ['1']
        }
      ]
    }
    const plain = buildSchematicSheet(doc({ rows: [line('1'), line('2')], spare: [pin('3')] }))
    const sheet = buildSchematicSheet(
      doc({ rows: [line('1'), line('2')], spare: [pin('3')] }),
      undefined,
      projection
    )
    expect(plain.projection).toBeNull()
    expect(sheet.projection).not.toBeNull()
    expect(sheet.projection!.cards).toHaveLength(1)
    expect(sheet.projection!.top).toBeGreaterThan(plain.titleTop - 16)
    expect(sheet.titleTop).toBeGreaterThan(sheet.projection!.bottom)
    expect(sheet.height).toBeGreaterThan(plain.height)
    expect(sheet.projection!.cards[0].chips.length).toBeGreaterThan(0)
    expect(sheet.projection!.cards[0].notes).toHaveLength(0)
  })

  it('表格第一行从端子面板下面起算，标题栏始终在最后一行下方', () => {
    const sheet = buildSchematicSheet(doc({ rows: [line('1'), line('2')], spare: [pin('3')] }))
    const first = sheet.layout.wireRows[0]
    expect(first.y).toBe(sheet.metrics.tableTop + SCHEMATIC_GEOM.rowH / 2)
    const lastY = Math.max(
      ...sheet.layout.wireRows.map((row) => row.y),
      ...sheet.layout.extras.map((row) => row.y)
    )
    expect(sheet.titleTop).toBeGreaterThan(lastY + SCHEMATIC_GEOM.rowH / 2)
    expect(sheet.height).toBeGreaterThan(sheet.titleTop + SHEET.titleBlockH)
    expect(sheet.titleTop).toBeGreaterThan(sheet.metrics.panelBottom)
  })
})