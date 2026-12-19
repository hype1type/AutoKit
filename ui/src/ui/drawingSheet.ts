/**
 * 图纸标题栏 / 图框 / 图例的共享数据（1.1–1.3）。
 *
 * 线束拓扑图和原理图各画各的，但「标题栏填什么、空着怎么回退、图例是哪几条」
 * 只能有一份：两边各写一套，改一次字段就会有一边漏（0.2 的 M8）。
 */

import type { DrawingProps, RevisionEntry } from '../api/harness'

/** 解析后的标题栏数据：所有字段都已填好（空值已经回退），可直接画。 */
export interface DrawingMeta {
  code: string
  name: string
  kind: string
  number: string
  title: string
  sheetSize: string
  scale: string
  unit: string
  version: string
  date: string
  designer: string
  checker: string
  approver: string
  status: string
  page: number
  pages: number
  /** 最近一条修订摘要（没有修订时为空串）。 */
  latestRevision: string
  revisions: RevisionEntry[]
}

export interface DrawingMetaSource {
  code?: string
  name?: string
  drawings?: string[]
  drawingProps?: DrawingProps
  revisions?: RevisionEntry[]
}

function localDate(now: Date): string {
  const pad = (value: number) => String(value).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

/** 标题栏里的默认状态（0.1 §4：每张正式图都要能看出是不是生产图）。 */
export const DEFAULT_STATUS = '设计校核图（非生产）'
export const DEFAULT_SCALE = '不按比例'
export const DEFAULT_UNIT = 'mm'
export const DEFAULT_SHEET = 'A3'

/**
 * 把线束文档 + 图纸种类拼成可直接渲染的标题栏数据。
 *
 * 回退次序固定：属性里填了就用属性；没填时图号取线束 `图号` 第一条，图名取线束名称
 * （再退到线束号），日期取生成当天。**不修改原始数据**，只是显示层的解析。
 */
export function resolveDrawingMeta(
  source: DrawingMetaSource,
  kind: string,
  options: { page?: number; pages?: number; today?: Date } = {}
): DrawingMeta {
  const props = source.drawingProps
  const code = (source.code ?? '').trim()
  const name = (source.name ?? '').trim()
  const drawings = (source.drawings ?? []).map((item) => item.trim()).filter(Boolean)
  const revisions = (source.revisions ?? []).filter((item) => {
    return (
      item.version.trim() !== '' ||
      item.date.trim() !== '' ||
      item.description.trim() !== '' ||
      item.by.trim() !== ''
    )
  })
  const last = revisions.length > 0 ? revisions[revisions.length - 1] : undefined
  const number = (props?.number ?? '').trim() || drawings[0] || code || '—'
  const title = (props?.title ?? '').trim() || name || code || '未命名线束'
  return {
    code: code || '—',
    name: name || code || '—',
    kind,
    number,
    title,
    sheetSize: (props?.sheetSize ?? '').trim() || DEFAULT_SHEET,
    scale: (props?.scale ?? '').trim() || DEFAULT_SCALE,
    unit: (props?.unit ?? '').trim() || DEFAULT_UNIT,
    version: (props?.version ?? '').trim() || 'A',
    date: (props?.date ?? '').trim() || localDate(options.today ?? new Date()),
    designer: (props?.designer ?? '').trim(),
    checker: (props?.checker ?? '').trim(),
    approver: (props?.approver ?? '').trim(),
    status: (props?.status ?? '').trim() || DEFAULT_STATUS,
    page: options.page ?? 1,
    pages: Math.max(1, options.pages ?? 1),
    latestRevision: last ? last.description.trim() || last.version.trim() : '',
    revisions
  }
}

/** 图纸种类：拓扑图（总图 / 分支 / 功能）与原理图。 */
export function boardDrawingKind(feature: string | null, branchId: string | null): string {
  if (feature !== null && feature !== '') return `线束拓扑图（功能：${feature}）`
  if (branchId !== null && branchId !== '') return `线束拓扑图（分支）`
  return '线束拓扑图（总图）'
}

/** 图例条目（0.2 冻结版）。画布与 SVG 用 `key` 分派画哪个符号。 */
export interface LegendItem {
  key:
    | 'joint'
    | 'cross'
    | 'splice'
    | 'ground'
    | 'branch'
    | 'openBranch'
    | 'male'
    | 'female'
    | 'blank'
    | 'reserved'
    | 'wire'
  label: string
}

export const LEGEND_ITEMS: LegendItem[] = [
  { key: 'joint', label: '连通点' },
  { key: 'cross', label: '跨线不连' },
  { key: 'splice', label: '并接点 / 分支编号' },
  { key: 'ground', label: '搭铁点' },
  { key: 'branch', label: '拓扑分支点' },
  { key: 'openBranch', label: '未画分支断口' },
  { key: 'male', label: '公头（插头）' },
  { key: 'female', label: '母头（插座）' },
  { key: 'blank', label: '空置孔（盲堵）' },
  { key: 'reserved', label: '预留孔' },
  { key: 'wire', label: '线色 / 线号按导线色' }
]

/** 0.2 冻结的符号色：并接点紫、搭铁琥珀、未画分支橙、空置灰。 */
export const DRAWING_COLORS = {
  ink: '#1f2430',
  muted: '#6b7280',
  border: '#c8d0de',
  paper: '#fbfcfd',
  panel: '#ffffff',
  splice: '#6a4bb0',
  ground: '#c07a10',
  info: '#ef6c00',
  danger: '#d93b30',
  ok: '#2e7d32',
  accent: '#3b58a5'
} as const

/** 按中文字宽估算一行文字宽度（与 boardLabels.textW 同口径：中文 9、西文 5.4）。 */
export function drawingTextW(text: string, fontPx = 9): number {
  let width = 0
  for (const ch of text) width += ch.charCodeAt(0) > 255 ? fontPx : fontPx * 0.6
  return width
}

/** 画不下就截断加省略号（标题栏字段长不能顶出格子）。 */
export function fitDrawingText(text: string, maxPx: number, fontPx = 9): string {
  if (drawingTextW(text, fontPx) <= maxPx) return text
  let out = ''
  for (const ch of text) {
    if (drawingTextW(`${out}${ch}…`, fontPx) > maxPx) break
    out += ch
  }
  return `${out}…`
}