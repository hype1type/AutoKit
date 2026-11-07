/**
 * 校核文件（`prompt.md` 里那套 JSON）→ 预览表格的纯换算。
 *
 * 校核文件的单元格有四种形态，`kind` 说明它是哪种：
 * `{min,max}` 范围、`{value}` 单值、`{text}` 文本、主键列直接是字符串 / 数字。
 * 预览里统一成一行字，看不清的（null / 空对象）写 `—`。
 */
import type { CheckColumn, CheckDoc } from '../api/checks'

/** 一个数，去掉浮点尾巴（5.300000000000001 → 5.3）。 */
function num(value: unknown): string {
  const parsed = typeof value === 'number' ? value : Number(value)
  if (!Number.isFinite(parsed)) return String(value ?? '')
  return String(Math.round(parsed * 1e6) / 1e6)
}

/**
 * 一个单元格该显示什么。
 *
 * - 主键列：原样（`ST2.9` / `6`）；
 * - range：`min~max`，只有一边就写 `≥min` / `≤max`；
 * - value：数字本身；
 * - text：原文；
 * - 什么都没有：`—`。
 */
export function cellText(value: unknown, kind = ''): string {
  if (value === null || value === undefined) return '—'
  if (typeof value === 'string' || typeof value === 'number') return String(value)
  if (typeof value !== 'object') return String(value)

  const cell = value as { min?: unknown; max?: unknown; value?: unknown; text?: unknown }
  if (cell.text !== undefined && cell.text !== null) return String(cell.text)
  const hasMin = cell.min !== undefined && cell.min !== null
  const hasMax = cell.max !== undefined && cell.max !== null
  if (hasMin && hasMax) return `${num(cell.min)}~${num(cell.max)}`
  if (hasMin) return `≥${num(cell.min)}`
  if (hasMax) return `≤${num(cell.max)}`
  if (cell.value !== undefined && cell.value !== null) return num(cell.value)
  return kind === 'key' ? '—' : '—'
}

/** 预览表格的列：`label`（没有 label 退回 key），单位接在括号里。 */
export function docColumns(doc: CheckDoc | null): { key: string; title: string; kind: string }[] {
  if (!doc) return []
  return doc.columns.map((column: CheckColumn) => ({
    key: column.key,
    title: column.unit ? `${column.label || column.key}（${column.unit}）` : column.label || column.key,
    kind: column.kind
  }))
}

/** 一行数据按列顺序摊平（预览表格直接用）。 */
export function docRow(
  row: Record<string, unknown>,
  columns: { key: string; kind: string }[]
): string[] {
  return columns.map((column) => cellText(row[column.key], column.kind))
}

/** 标题行：`GB/T 5782-2016 · 六角头螺栓`（缺哪段就少哪段）。 */
export function docTitle(doc: CheckDoc | null): string {
  if (!doc) return '校核文件'
  const parts = [doc.meta.standard, doc.meta.part_name].filter((text) => text && text.trim())
  return parts.length > 0 ? parts.join(' · ') : '校核文件'
}
