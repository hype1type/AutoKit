/**
 * 回路图纯函数：几何、筛选、并接点分组、统计。
 *
 * 配色与角色语义在 `./schematicStyle`，这里转出，调用方只认这个入口。
 */

import type {
  ConnectorOutlineRow,
  SchematicDoc,
  SchematicIssueRow,
  SchematicLine,
  SchematicPinRow,
  SchematicSpliceBranchRow,
  SchematicSpliceRow
} from '../api/schematic'
import { colorText } from './schematicStyle'

export { colorText, isWhiteWire, pinKindColor, roleInfo, schematicPalette, wireColor, wireHalo } from './schematicStyle'
export type { SchematicPalette } from './schematicStyle'

/** 画布世界坐标（未缩放）；接线图采用 A3 工程图纸式表格。 */
export const SCHEMATIC_GEOM = {
  width: 1000,
  headerH: 130,
  topPad: 288,
  rowH: 42,
  rowStep: 42,
  leftX: 34,
  leftW: 268,
  rightW: 304,
  rightX: 654,
  busX: 640,
  wireLabelX: 477,
  extraStep: 42,
  bottomPad: 70
} as const

export type Severity = 'error' | 'warn' | ''

export interface SchematicFilters {
  query: string
  issueOnly: boolean
  /** '' | 信号 | 电源 | 接地 | splice */
  kind: string
}

export const EMPTY_FILTERS: SchematicFilters = { query: '', issueOnly: false, kind: '' }

export interface SchematicSummary {
  lines: number
  spare: number
  empty: number
  dangling: number
  splices: number
  errors: number
  warns: number
}

export interface LayoutWireRow {
  key: string
  kind: 'wire'
  row: SchematicLine
  y: number
  issues: SchematicIssueRow[]
  severity: Severity
}

export interface LayoutExtraRow {
  key: string
  kind: 'spare' | 'empty' | 'dangling'
  pin: SchematicPinRow
  y: number
  issues: SchematicIssueRow[]
  severity: Severity
}

export interface LayoutSpliceGroup {
  id: string
  label: string
  wires: number
  branches: SchematicSpliceBranchRow[]
  x: number
  y: number
  yTop: number
  yBottom: number
}

export interface SchematicLayout {
  width: number
  height: number
  wireRows: LayoutWireRow[]
  extras: LayoutExtraRow[]
  splices: LayoutSpliceGroup[]
}

/** 线径文字：`0.75` / `1.5` / `?`（去掉尾零，和 core `size_text` 同一规则）。 */
export function sizeText(size: number | null | undefined): string {
  if (size === null || size === undefined) return '?'
  return (size / 100).toFixed(2).replace(/0+$/, '').replace(/\.$/, '')
}

export function wireLabel(wire: { no: string; size: number | null | undefined }): string {
  return `${wire.no}-${sizeText(wire.size)}`
}

export function pinRef(code: string, pinNo: string): string {
  if (!pinNo) return code
  if (!code) return pinNo
  return `${code}.${pinNo}`
}

/** 估算文字宽度（中文按 1 字宽，英文数字按 0.56 字宽），用来给标签让位。 */
export function textWidth(text: string, fontSize: number): number {
  let units = 0
  for (const ch of text) units += /[\u2e80-\u9fff\uff00-\uffef]/.test(ch) ? 1 : 0.56
  return Math.ceil(units * fontSize)
}

export function truncate(text: string, maxWidth: number, fontSize: number): string {
  if (textWidth(text, fontSize) <= maxWidth) return text
  let out = ''
  for (const ch of text) {
    if (textWidth(`${out}${ch}…`, fontSize) > maxWidth) break
    out += ch
  }
  return `${out}…`
}

/** 一行 / 一个孔 / 一个接插件受哪些问题影响。 */
export function issuesForLine(issues: SchematicIssueRow[] | undefined, line: SchematicLine): SchematicIssueRow[] {
  return (issues ?? []).filter(
    (issue) =>
      (issue.targetKind === 'wire' && issue.target === line.wire.id) ||
      (issue.targetKind === 'pin' && issue.target === line.near.no)
  )
}

export function issuesForPin(issues: SchematicIssueRow[] | undefined, pinNo: string): SchematicIssueRow[] {
  return (issues ?? []).filter((issue) => issue.targetKind === 'pin' && issue.target === pinNo)
}

export function severityOf(issues: SchematicIssueRow[]): Severity {
  if (issues.some((issue) => issue.severity === 'error')) return 'error'
  if (issues.length > 0) return 'warn'
  return ''
}

export function summarize(doc: SchematicDoc | null | undefined): SchematicSummary {
  if (doc === null || doc === undefined) {
    return { lines: 0, spare: 0, empty: 0, dangling: 0, splices: 0, errors: 0, warns: 0 }
  }
  const splices = new Set<string>()
  for (const row of doc.rows) {
    if (row.farNode !== null && row.farNode !== undefined) splices.add(row.farNode.id)
  }
  const issues = doc.issues ?? []
  return {
    lines: doc.rows.length,
    spare: doc.spare.length,
    empty: doc.empty.length,
    dangling: doc.dangling.length,
    splices: splices.size,
    errors: issues.filter((issue) => issue.severity === 'error').length,
    warns: issues.filter((issue) => issue.severity !== 'error').length
  }
}

/** 左侧目录的搜索 + 过滤：按编号 / 名称 / 型号 / 角色 / 是否有问题。 */
export function filterOutline(outline: ConnectorOutlineRow[], query: string, issueOnly: boolean): ConnectorOutlineRow[] {
  const q = query.trim().toLowerCase()
  return outline.filter((item) => {
    if (issueOnly && (item.issues ?? 0) === 0) return false
    if (!q) return true
    return [item.code, item.name ?? '', item.model, item.role ?? '', (item.issues ?? 0) > 0 ? '有问题' : '']
      .join(' ')
      .toLowerCase()
      .includes(q)
  })
}

function lineMatches(line: SchematicLine, q: string, issueOnly: boolean, kind: string, issues: SchematicIssueRow[]): boolean {
  if (kind === 'splice') {
    if (line.farNode === null || line.farNode === undefined) return false
  } else if (kind !== '' && line.near.kind !== kind) {
    return false
  }
  if (issueOnly && issues.length === 0) return false
  if (!q) return true
  const haystack = [
    line.wire.no,
    wireLabel(line.wire),
    line.wire.color,
    line.wire.color2,
    colorText(line.wire.color, line.wire.color2),
    line.wire.group,
    line.wire.groupName ?? '',
    line.wire.remark ?? '',
    line.near.no,
    line.near.signal,
    line.near.desc,
    line.near.kind,
    line.far.no,
    line.far.signal,
    line.far.desc,
    line.farCode,
    pinRef(line.farCode, line.far.no),
    pinRef('', line.near.no),
    line.farNode?.label ?? '',
    ...issues.map((issue) => `${issue.title} ${issue.detail}`)
  ]
    .join(' ')
    .toLowerCase()
  return q.split(/\s+/).every((word) => haystack.includes(word))
}

function extraMatches(row: LayoutExtraRow, q: string, issueOnly: boolean, kind: string): boolean {
  if (kind === 'splice') return false
  if (kind !== '' && row.pin.kind !== kind) return false
  if (issueOnly && row.kind !== 'dangling') return false
  if (!q) return true
  const label = row.kind === 'spare' ? '预留 备用' : row.kind === 'empty' ? '空置 盲堵' : '悬空 已用未接线'
  const haystack = [
    row.pin.no,
    row.pin.signal,
    row.pin.desc,
    row.pin.kind,
    label,
    ...row.issues.map((issue) => `${issue.title} ${issue.detail}`)
  ]
    .join(' ')
    .toLowerCase()
  return q.split(/\s+/).every((word) => haystack.includes(word))
}

/**
 * 把一张图算成可绘制的行：导线行（按孔号排）、备用/空置/悬空行、并接点合并组。
 * 搜索或筛选后只留下命中的行；并接点圆点只在还有可见分支时保留。
 */
export function buildSchematicLayout(
  doc: SchematicDoc,
  filters: SchematicFilters = EMPTY_FILTERS,
  topPad: number = SCHEMATIC_GEOM.topPad
): SchematicLayout {
  const q = filters.query.trim().toLowerCase()
  const issues = doc.issues ?? []
  const wireRows: LayoutWireRow[] = []
  const extras: LayoutExtraRow[] = []
  let cursor = topPad

  for (const line of doc.rows) {
    const lineIssues = issuesForLine(issues, line)
    if (!lineMatches(line, q, filters.issueOnly, filters.kind, lineIssues)) continue
    wireRows.push({
      key: `wire:${line.wire.id}`,
      kind: 'wire',
      row: line,
      y: cursor + SCHEMATIC_GEOM.rowH / 2,
      issues: lineIssues,
      severity: severityOf(lineIssues)
    })
    cursor += SCHEMATIC_GEOM.rowStep
  }

  const rawExtras: { kind: 'spare' | 'empty' | 'dangling'; pin: SchematicPinRow }[] = [
    ...doc.spare.map((pin) => ({ kind: 'spare' as const, pin })),
    ...doc.empty.map((pin) => ({ kind: 'empty' as const, pin })),
    ...doc.dangling.map((pin) => ({ kind: 'dangling' as const, pin }))
  ]
  if (wireRows.length > 0 && rawExtras.length > 0) cursor += 8
  for (const item of rawExtras) {
    const pinIssues = item.kind === 'dangling' ? issuesForPin(issues, item.pin.no) : []
    const candidate: LayoutExtraRow = {
      key: `${item.kind}:${item.pin.no}`,
      kind: item.kind,
      pin: item.pin,
      y: cursor + SCHEMATIC_GEOM.rowH / 2,
      issues: pinIssues,
      severity: severityOf(pinIssues)
    }
    if (!extraMatches(candidate, q, filters.issueOnly, filters.kind)) continue
    extras.push(candidate)
    cursor += SCHEMATIC_GEOM.extraStep
  }

  const bySplice = new Map<string, { node: SchematicSpliceRow; ys: number[] }>()
  for (const row of wireRows) {
    const node = row.row.farNode
    if (node === null || node === undefined) continue
    const entry = bySplice.get(node.id) ?? { node, ys: [] }
    entry.ys.push(row.y)
    bySplice.set(node.id, entry)
  }
  const splices: LayoutSpliceGroup[] = []
  for (const [id, entry] of bySplice) {
    const ys = entry.ys
    splices.push({
      id,
      label: entry.node.label,
      wires: entry.node.wires,
      branches: entry.node.branches ?? [],
      x: SCHEMATIC_GEOM.busX,
      y: (Math.min(...ys) + Math.max(...ys)) / 2,
      yTop: Math.min(...ys),
      yBottom: Math.max(...ys)
    })
  }

  const height = Math.max(360, cursor + SCHEMATIC_GEOM.bottomPad)
  return { width: SCHEMATIC_GEOM.width, height, wireRows, extras, splices }
}

export function layoutIsEmpty(layout: SchematicLayout): boolean {
  return layout.wireRows.length === 0 && layout.extras.length === 0
}

/** 问题的兜底：后端没给 `issues` 时用旧 `notes` 生成只读提示项。 */
export function fallbackIssues(doc: SchematicDoc | null | undefined): SchematicIssueRow[] {
  if (doc === null || doc === undefined) return []
  if ((doc.issues ?? []).length > 0) return doc.issues ?? []
  return doc.notes.map((note, index) => ({
    id: `note:${index}`,
    severity: 'warn',
    targetKind: 'connector',
    target: doc.connector,
    title: '校核提示',
    detail: note
  }))
}

/** 选中态统一结构（画布和检查器共用）。 */
export type SchematicSelection =
  | { kind: 'wire'; id: string }
  | { kind: 'pin'; pin: string }
  | { kind: 'splice'; id: string }
  | { kind: 'issue'; id: string }
  | null

export function selectionKey(sel: SchematicSelection): string {
  return sel === null ? '' : `${sel.kind}:${sel.kind === 'pin' ? sel.pin : sel.id}`
}

export function sameSelection(a: SchematicSelection, b: SchematicSelection): boolean {
  return selectionKey(a) === selectionKey(b)
}


/** 跳回线束编辑页要定位的页签与对象。 */
export interface SchematicEditTarget {
  tab: 'wires' | 'pins' | 'connectors' | 'logical'
  connectorId: string
  wireId?: string
}
