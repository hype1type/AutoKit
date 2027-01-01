/**
 * 原理图版面模板：把当前视图的节点坐标存成可复用模板。
 * 套用到别的线束时先按节点 key 精确匹配；key 对不上（不同线束 id 不同）再按「类型 + 编号」匹配。
 */
import type { BoardModel, BoardView } from './schematicBoard'
import { autoBoardLayout } from './schematicBoardAuto'
import type { BoardPositions } from './schematicBoardLayout'

export interface BoardLayoutTemplateEntry {
  key: string
  kind: string
  code: string
  x: number
  y: number
}

export interface BoardLayoutTemplate {
  id: string
  name: string
  view: BoardView
  savedAt: string
  entries: BoardLayoutTemplateEntry[]
}

export interface ApplyTemplateResult {
  positions: BoardPositions
  matched: number
  total: number
}

const VIEWS: BoardView[] = ['sheet', 'blocks', 'lanes']

function makeId(): string {
  return `tpl-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`
}

export function createLayoutTemplate(
  model: BoardModel,
  view: BoardView,
  positions: BoardPositions,
  name: string,
  savedAt = new Date().toISOString(),
  id = makeId()
): BoardLayoutTemplate {
  const entries: BoardLayoutTemplateEntry[] = []
  for (const node of model.nodes) {
    const pos = positions[node.key]
    if (!pos || !Number.isFinite(pos.x) || !Number.isFinite(pos.y)) continue
    entries.push({ key: node.key, kind: node.kind, code: node.code, x: pos.x, y: pos.y })
  }
  return {
    id,
    name: name.trim() || '未命名版面',
    view,
    savedAt,
    entries
  }
}

export function applyLayoutTemplate(
  model: BoardModel,
  template: BoardLayoutTemplate,
  fallback: BoardPositions,
  targetView: BoardView = template.view
): ApplyTemplateResult {
  // 不同视图（标准横向 / 四区模块 / 泳道）的自动兜底各按当前视图算，
  // 不能让套用到四区模块的模板把没匹配到的元件退回标准横向坐标。
  const auto = autoBoardLayout(model, targetView)
  const used = new Set<number>()
  const byKey = new Map(template.entries.map((entry, index) => [entry.key, index]))
  const positions: BoardPositions = {}
  let matched = 0
  for (const node of model.nodes) {
    let index = byKey.get(node.key)
    if (index === undefined || used.has(index)) {
      index = template.entries.findIndex(
        (entry, i) => !used.has(i) && entry.kind === node.kind && entry.code === node.code
      )
      if (index < 0) index = undefined
    }
    if (index !== undefined) {
      const entry = template.entries[index]
      used.add(index)
      positions[node.key] = { x: entry.x, y: entry.y }
      matched += 1
      continue
    }
    const current = fallback[node.key]
    const base = auto[node.key]
    positions[node.key] =
      current && Number.isFinite(current.x) && Number.isFinite(current.y)
        ? { x: current.x, y: current.y }
        : base
          ? { x: base.x, y: base.y }
          : { x: 64, y: 112 }
  }
  return { positions, matched, total: model.nodes.length }
}

function finite(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value)
}

/** 读 ui_extra / 导入文件时做一次清洗，坏条目丢掉而不是让整页崩。 */
export function normalizeLayoutTemplates(raw: unknown): BoardLayoutTemplate[] {
  const list = Array.isArray(raw)
    ? raw
    : raw && typeof raw === 'object' && Array.isArray((raw as { templates?: unknown }).templates)
      ? (raw as { templates: unknown[] }).templates
      : []
  const out: BoardLayoutTemplate[] = []
  const seen = new Set<string>()
  for (const item of list) {
    if (!item || typeof item !== 'object') continue
    const row = item as Record<string, unknown>
    const view = typeof row.view === 'string' && VIEWS.includes(row.view as BoardView) ? (row.view as BoardView) : null
    const name = typeof row.name === 'string' ? row.name.trim() : ''
    if (!view || !name) continue
    const entries: BoardLayoutTemplateEntry[] = []
    const rawEntries = Array.isArray(row.entries) ? row.entries : []
    for (const rawEntry of rawEntries) {
      if (!rawEntry || typeof rawEntry !== 'object') continue
      const e = rawEntry as Record<string, unknown>
      if (typeof e.key !== 'string' || !e.key || !finite(e.x) || !finite(e.y)) continue
      entries.push({
        key: e.key,
        kind: typeof e.kind === 'string' ? e.kind : '',
        code: typeof e.code === 'string' ? e.code : '',
        x: e.x,
        y: e.y
      })
    }
    if (entries.length === 0) continue
    const id = typeof row.id === 'string' && row.id ? row.id : makeId()
    if (seen.has(id)) continue
    seen.add(id)
    out.push({
      id,
      name,
      view,
      savedAt: typeof row.savedAt === 'string' ? row.savedAt : '',
      entries
    })
  }
  return out.slice(0, 100)
}

export function layoutTemplatePayload(templates: BoardLayoutTemplate[]): string {
  return JSON.stringify({ version: 1, templates }, null, 2)
}

export function parseLayoutTemplatesJson(text: string): BoardLayoutTemplate[] {
  let raw: unknown
  try {
    raw = JSON.parse(text)
  } catch {
    throw new Error('不是有效的 JSON 文件')
  }
  const list = normalizeLayoutTemplates(raw)
  if (list.length === 0) throw new Error('文件里没有可用的版面模板')
  return list
}