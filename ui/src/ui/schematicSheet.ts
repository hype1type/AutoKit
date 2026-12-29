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
  textWidth,
  truncate,
  type SchematicFilters,
  type SchematicLayout
} from './schematic'
import type {
  ProjectedLogicalWire,
  SchematicProjection
} from './schematicProjection'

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

export type ProjectionChipKind = 'port' | 'fuse' | 'ground' | 'pin' | 'wire' | 'splice' | 'mate'

export interface ProjectionChipLayout {
  x: number
  y: number
  w: number
  text: string
  kind: ProjectionChipKind
  title: string
  /** 后面是否还有同一行的下一枚 chip（画 › 分隔）。 */
  arrow: boolean
}

export interface ProjectionNoteLayout {
  x: number
  y: number
  text: string
}

export interface ProjectionCardLayout {
  key: string
  top: number
  height: number
  badgeX: number
  badgeY: number
  badgeW: number
  badgeText: string
  endpointX: number
  endpointText: string
  summaryX: number
  summaryY: number
  summaryW: number
  summaryText: string
  status: string
  chips: ProjectionChipLayout[]
  notes: ProjectionNoteLayout[]
}

export interface SchematicProjectionLayout {
  top: number
  headerY: number
  dividerY: number
  bottom: number
  cards: ProjectionCardLayout[]
}

export interface SchematicSheetLayout {
  metrics: TerminalMetrics
  layout: SchematicLayout
  width: number
  height: number
  titleTop: number
  bodyEmptyY: number
  projection: SchematicProjectionLayout | null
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

const PROJ_LEFT = 46
const PROJ_RIGHT = 954
const PROJ_CONTENT_W = PROJ_RIGHT - PROJ_LEFT
const PROJ_CARD_GAP = 8
const CHIP_H = 18
const CHIP_GAP = 11
const NOTE_LINE_H = 13

function wrapTextLines(value: string, maxWidth: number, fontPx: number): string[] {
  const raw = String(value ?? '').trim()
  if (!raw) return []
  const lines: string[] = []
  let line = ''
  for (const ch of [...raw]) {
    if (line !== '' && textWidth(line + ch, fontPx) > maxWidth) {
      lines.push(line)
      line = ch
    } else {
      line += ch
    }
  }
  if (line !== '') lines.push(line)
  return lines
}

function buildProjectionCard(
  item: ProjectedLogicalWire,
  top: number
): ProjectionCardLayout {
  const badgeText = truncate(item.code || '逻辑导线', 140, 9.5)
  const badgeW = Math.max(28, textWidth(badgeText, 9.5) + 12)
  const summaryText = item.summary
  const summaryW = Math.max(58, textWidth(summaryText, 8.5) + 16)
  const summaryX = PROJ_RIGHT - summaryW
  const endpointX = PROJ_LEFT + badgeW + 10
  const endpointText = truncate(item.endpoints || '—', Math.max(80, summaryX - endpointX - 10), 9.5)

  const chips: ProjectionChipLayout[] = []
  let chipLineTop = top + 28
  let cursorX = PROJ_LEFT
  for (const step of item.steps) {
    const raw = step.label || step.detail || step.kind
    const chipText = truncate(raw, 176, 9)
    const w = Math.max(24, textWidth(chipText, 9) + 12)
    if (cursorX > PROJ_LEFT && cursorX + w > PROJ_RIGHT) {
      if (chips.length > 0) chips[chips.length - 1].arrow = false
      cursorX = PROJ_LEFT
      chipLineTop += CHIP_H + 4
    }
    chips.push({
      x: cursorX,
      y: chipLineTop,
      w,
      text: chipText,
      kind: step.kind,
      title: step.detail || step.label,
      arrow: true
    })
    cursorX += w + CHIP_GAP
  }
  if (chips.length > 0) chips[chips.length - 1].arrow = false

  const notes: ProjectionNoteLayout[] = []
  const chipsBottom = chips.length > 0 ? chipLineTop + CHIP_H : top + 26
  let noteBaseline = chips.length > 0 ? chipsBottom + 14 : top + 32
  for (const note of item.notes) {
    for (const line of wrapTextLines(note, PROJ_CONTENT_W, 8.5)) {
      notes.push({ x: PROJ_LEFT, y: noteBaseline, text: line })
      noteBaseline += NOTE_LINE_H
    }
  }
  const contentBottom = notes.length > 0
    ? notes[notes.length - 1].y + 7
    : chips.length > 0
      ? chipsBottom + 10
      : top + 48
  const height = Math.max(52, contentBottom - top)
  return {
    key: `lw:${item.wireId || item.code}`,
    top,
    height,
    badgeX: PROJ_LEFT,
    badgeY: top + 5,
    badgeW,
    badgeText,
    endpointX,
    endpointText,
    summaryX,
    summaryY: top + 16,
    summaryW,
    summaryText,
    status: item.status,
    chips,
    notes
  }
}

function buildSchematicProjectionLayout(
  projection: SchematicProjection,
  top: number
): SchematicProjectionLayout | null {
  if (!projection.logicalWires.length) return null
  const cards: ProjectionCardLayout[] = []
  let cursor = top + 30
  for (const item of projection.logicalWires) {
    const card = buildProjectionCard(item, cursor)
    cards.push(card)
    cursor += card.height + PROJ_CARD_GAP
  }
  return {
    top,
    headerY: top + 14,
    dividerY: top + 22,
    bottom: cards.length > 0 ? cards[cards.length - 1].top + cards[cards.length - 1].height : top + 30,
    cards
  }
}

/** 图纸整体布局：端子面板变高时表格自动下移，逻辑投影区接在表格后，标题栏始终在最后。 */
export function buildSchematicSheet(
  doc: SchematicDoc,
  filters: SchematicFilters = EMPTY_FILTERS,
  projection: SchematicProjection | null = null
): SchematicSheetLayout {
  const metrics = terminalMetrics(doc)
  const layout = buildSchematicLayout(doc, filters, metrics.tableTop)
  const ys = [...layout.wireRows.map((row) => row.y), ...layout.extras.map((row) => row.y)]
  const hasRows = ys.length > 0
  const lastBottom = hasRows ? Math.max(...ys) + SCHEMATIC_GEOM.rowH / 2 : metrics.tableTop + 48
  const projectionTop = hasRows ? lastBottom + 14 : metrics.tableTop + 124
  const projectionLayout = projection ? buildSchematicProjectionLayout(projection, projectionTop) : null
  const contentBottom = projectionLayout ? projectionLayout.bottom : lastBottom
  const titleTop = Math.max(metrics.tableTop + 70, contentBottom + 16)
  const height = titleTop + SHEET.titleBlockH + SHEET.bottomGap
  return {
    metrics,
    layout,
    width: SHEET.width,
    height,
    titleTop,
    bodyEmptyY: Math.min(titleTop - 30, metrics.tableTop + 92),
    projection: projectionLayout
  }
}