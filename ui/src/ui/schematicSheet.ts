/**
 * 接线图「A3 图纸工作台」几何：页头 + 端子正视图 + 接线表 + 标题栏。
 *
 * 这里只算尺寸与孔位模型，不碰颜色与 Vue；画布、端子视图和导出共用同一套坐标，
 * 这样纸面高度会随接插件孔数和筛出来的行数增长，导出时也不会裁掉内容。
 */
import type { SchematicDoc, SchematicLine, SchematicPinRow } from '../api/schematic'
import {
  EMPTY_FILTERS,
  SCHEMATIC_GEOM,
  buildSchematicLayout,
  type SchematicFilters,
  type SchematicLayout
} from './schematic'

export const SHEET = {
  width: 1000,
  margin: 16,
  padX: 34,
  headerBottom: 130,
  terminalY: 134,
  terminalPanelX: 34,
  terminalPanelW: 932,
  tableHeadH: 26,
  titleBlockH: 44,
  bottomGap: 30,
  pinCols: 13,
  pinCell: 27,
  pinGap: 4
} as const

export interface TerminalMetrics {
  cavities: number
  cols: number
  rows: number
  cell: number
  gap: number
  gridW: number
  gridH: number
  centerX: number
  shellX: number
  shellY: number
  shellW: number
  shellH: number
  panelY: number
  panelH: number
  panelBottom: number
  tableHeadY: number
  tableTop: number
}

export type PinKind = 'wired' | 'spare' | 'empty' | 'dangling'

export interface TerminalPinCell {
  no: string
  kind: PinKind
  line: SchematicLine | null
  pin: SchematicPinRow | null
}

export interface TerminalPinCounts {
  wired: number
  spare: number
  empty: number
  dangling: number
}

export interface SchematicSheetLayout {
  metrics: TerminalMetrics
  layout: SchematicLayout
  width: number
  height: number
  titleTop: number
  bodyEmptyY: number
}

export function terminalMetrics(doc: SchematicDoc): TerminalMetrics {
  const cavities = Math.max(0, doc.cavities || 0)
  const cols = Math.min(Math.max(cavities, 1), SHEET.pinCols)
  const rows = Math.max(1, Math.ceil(Math.max(cavities, 1) / SHEET.pinCols))
  const cell = SHEET.pinCell
  const gap = SHEET.pinGap
  const gridW = cols * cell + (cols - 1) * gap
  const gridH = rows * cell + (rows - 1) * gap
  const shellW = gridW + 24
  const shellH = gridH + 18
  const panelH = Math.max(116, shellH + 30)
  const centerX = 481
  const shellX = centerX - shellW / 2
  const shellY = SHEET.terminalY + (panelH - shellH) / 2
  const panelBottom = SHEET.terminalY + panelH
  const tableHeadY = panelBottom + 12
  const tableTop = tableHeadY + SHEET.tableHeadH
  return {
    cavities,
    cols,
    rows,
    cell,
    gap,
    gridW,
    gridH,
    centerX,
    shellX,
    shellY,
    shellW,
    shellH,
    panelY: SHEET.terminalY,
    panelH,
    panelBottom,
    tableHeadY,
    tableTop
  }
}

function pinCompare(a: string, b: string): number {
  const na = Number(a)
  const nb = Number(b)
  if (Number.isFinite(na) && Number.isFinite(nb) && na !== nb) return na - nb
  return a.localeCompare(b, 'zh-Hans-CN', { numeric: true })
}

/** 按真实孔号铺满端子：已接线优先，其次悬空、备用，其余都算空置。 */
export function terminalPins(doc: SchematicDoc): TerminalPinCell[] {
  const wired = new Map<string, SchematicLine>()
  for (const line of doc.rows) {
    if (line.near.no !== '' && !wired.has(line.near.no)) wired.set(line.near.no, line)
  }
  const spare = new Map(doc.spare.map((pin) => [pin.no, pin]))
  const empty = new Map(doc.empty.map((pin) => [pin.no, pin]))
  const dangling = new Map(doc.dangling.map((pin) => [pin.no, pin]))
  const numbers = new Set<string>()
  for (let n = 1; n <= Math.max(0, doc.cavities || 0); n += 1) numbers.add(String(n))
  for (const no of wired.keys()) if (no !== '') numbers.add(no)
  for (const no of spare.keys()) if (no !== '') numbers.add(no)
  for (const no of empty.keys()) if (no !== '') numbers.add(no)
  for (const no of dangling.keys()) if (no !== '') numbers.add(no)

  return [...numbers].sort(pinCompare).map((no) => {
    const line = wired.get(no) ?? null
    if (line !== null) return { no, kind: 'wired' as const, line, pin: line.near }
    if (dangling.has(no)) return { no, kind: 'dangling' as const, line: null, pin: dangling.get(no) ?? null }
    if (spare.has(no)) return { no, kind: 'spare' as const, line: null, pin: spare.get(no) ?? null }
    if (empty.has(no)) return { no, kind: 'empty' as const, line: null, pin: empty.get(no) ?? null }
    return { no, kind: 'empty' as const, line: null, pin: null }
  })
}

export function countTerminalPins(pins: TerminalPinCell[]): TerminalPinCounts {
  const counts: TerminalPinCounts = { wired: 0, spare: 0, empty: 0, dangling: 0 }
  for (const pin of pins) counts[pin.kind] += 1
  return counts
}

/** 图纸整体布局：端子面板变高时表格自动下移，标题栏跟在最后一行之后。 */
export function buildSchematicSheet(
  doc: SchematicDoc,
  filters: SchematicFilters = EMPTY_FILTERS
): SchematicSheetLayout {
  const metrics = terminalMetrics(doc)
  const layout = buildSchematicLayout(doc, filters, metrics.tableTop)
  const ys = [...layout.wireRows.map((row) => row.y), ...layout.extras.map((row) => row.y)]
  const lastBottom = ys.length > 0 ? Math.max(...ys) + SCHEMATIC_GEOM.rowH / 2 : metrics.tableTop + 48
  const titleTop = Math.max(metrics.tableTop + 70, lastBottom + 16)
  const height = titleTop + SHEET.titleBlockH + SHEET.bottomGap
  return {
    metrics,
    layout,
    width: SHEET.width,
    height,
    titleTop,
    bodyEmptyY: Math.min(titleTop - 30, metrics.tableTop + 92)
  }
}