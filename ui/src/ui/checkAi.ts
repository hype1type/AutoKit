/**
 * AI 识别校核表：预览表格的换算 + 保存口径的文案。
 *
 * 这里只做「值 ↔ 单元格文字」和「哪些格子是空的」，不判断对错 ——
 * 结构与数值范围是 Rust 那边 `check::parse_model_output` 定的（§8.3：界面不复制业务规则）。
 * 但用户手改格子时必须**原样还原成 JSON 形态**（`{min,max}` / `{value}` / `{text}`），
 * 否则保存下去的就是一张形状不对的表。
 */
import type { CheckFileDraft, AiRecognizeResult } from '../api/checksAi'
import type { CheckRow } from '../api/checks'
import type { SlotInfo } from '../api/image'
import { errorText } from '../api/ipc'

/** `check_ai_save` 拒绝覆盖时加的前缀（后端 `OVERWRITE_FLAG`）。 */
export const OVERWRITE_FLAG = 'NEED_OVERWRITE|'

/** 三位小数够表示尺寸表（0.001 mm 比图纸公差还细）。 */
function num(value: number): string {
  return String(Math.round(value * 1e6) / 1e6)
}

/** 单元格 → 可编辑文字。空的返回空串（`cellText` 那边返回 `—`，编辑框里不能是破折号）。 */
export function cellEditText(value: unknown, kind = ''): string {
  if (value === null || value === undefined) return ''
  if (typeof value === 'string') return value
  if (typeof value === 'number') return num(value)
  if (typeof value !== 'object') return String(value)

  const cell = value as { min?: unknown; max?: unknown; value?: unknown; text?: unknown }
  if (cell.text !== undefined && cell.text !== null) return String(cell.text)
  const min = typeof cell.min === 'number' ? cell.min : null
  const max = typeof cell.max === 'number' ? cell.max : null
  if (min !== null && max !== null) return `${num(min)}~${num(max)}`
  if (min !== null) return `≥${num(min)}`
  if (max !== null) return `≤${num(max)}`
  if (cell.value !== undefined && cell.value !== null) return num(Number(cell.value))
  return kind === 'key' ? '' : ''
}

/** 数字里的全角符号、千分位、毫米单位都容错掉（用户从 PDF 里粘过来的常有）。 */
function parseNum(text: string): number | null {
  const cleaned = text
    .replace(/[，,\s]/g, '')
    .replace(/[．。]/g, '.')
    .replace(/[－–—]/g, '-')
    .replace(/mm$/i, '')
  if (cleaned === '' || cleaned === '-') return null
  const parsed = Number(cleaned)
  return Number.isFinite(parsed) ? parsed : null
}

/**
 * 可编辑文字 → 单元格值。**空串一律变 `null`**（认不出来就老实标空，
 * 别写成 0 让校核以为有值）。
 *
 * 认不出的文字保留成 `{text}`：用户写错了能看见，也不会被悄悄吞掉。
 */
export function cellFromText(text: string, kind = ''): unknown {
  const raw = text.trim()
  if (!raw) return null
  if (kind === 'key') return raw

  // `5.3~5.6` / `5.3～5.6`（全角波浪号是中文输入法默认）
  const range = raw.split(/[~～]/)
  if (range.length === 2) {
    const left = range[0].trim()
    const right = range[1].trim()
    const min = parseNum(left)
    const max = parseNum(right)
    if (min !== null && max !== null) return { min, max }
    // 一边空着才是单边范围；两边都有字却有一边不是数 → 原文留着，别把「5~表下」截成 5
    if (left === '' && max !== null) return { max }
    if (right === '' && min !== null) return { min }
    return { text: raw }
  }

  const lower = raw.match(/^(?:≥|>=|不小于)\s*(.+)$/)
  if (lower) {
    const min = parseNum(lower[1])
    return min === null ? { text: raw } : { min }
  }
  const upper = raw.match(/^(?:≤|<=|不大于)\s*(.+)$/)
  if (upper) {
    const max = parseNum(upper[1])
    return max === null ? { text: raw } : { max }
  }

  const single = parseNum(raw)
  if (single !== null) {
    // 单值列写成裸数字，范围列写成「上下限相等」—— 后者表示「就是这个尺寸」
    return kind === 'range' ? { min: single, max: single } : { value: single }
  }
  return { text: raw }
}

/** 预览表的列（`label` 优先，单位接进标题）。 */
export function draftColumns(file: CheckFileDraft | null): { key: string; title: string; kind: string }[] {
  if (!file) return []
  return file.columns.map((column) => ({
    key: column.key,
    title: column.unit ? `${column.label || column.key}（${column.unit}）` : column.label || column.key,
    kind: column.kind
  }))
}

/** 预览表的一行：`cells` 已摊平成文字，`blanks` 是空着的列键（模板据此标黄）。 */
export interface DraftRow {
  /** 行号（1 起，界面上显示「第几行」） */
  index: number
  cells: Record<string, string>
  blanks: string[]
}

export function draftRows(file: CheckFileDraft | null): DraftRow[] {
  if (!file) return []
  return file.rows.map((row, index) => {
    const cells: Record<string, string> = {}
    const blanks: string[] = []
    for (const column of file.columns) {
      const text = cellEditText(row[column.key], column.kind)
      cells[column.key] = text
      // 主键列空着是硬错（后端 already 会丢这行），这里也标出来
      if (text === '') blanks.push(column.key)
    }
    return { index: index + 1, cells, blanks }
  })
}

/** 空着的格子总数（不含主键列：主键空着整行都不该在）。 */
export function blankCells(file: CheckFileDraft | null): number {
  if (!file) return 0
  let count = 0
  for (const row of file.rows) {
    for (const column of file.columns) {
      if (column.kind === 'key') continue
      if (cellEditText(row[column.key], column.kind) === '') count += 1
    }
  }
  return count
}

/** 空格子占「数据格」的比例（0~1）。 */
export function blankShare(file: CheckFileDraft | null): number {
  if (!file) return 0
  const keys = file.columns.filter((column) => column.kind !== 'key').length
  const total = keys * file.rows.length
  if (total === 0) return 0
  return blankCells(file) / total
}

/**
 * 空格子超过 30% 时的一句提醒。低于这个数不值得打扰（尺寸表本来就常有「—」）。
 * 返回空串表示不用提示。
 */
export function blankNote(file: CheckFileDraft | null): string {
  const count = blankCells(file)
  if (count === 0) return ''
  const share = Math.round(blankShare(file) * 100)
  if (share < 30) return `有 ${count} 个格子没认出来（${share}%），保存后这些参数会判「unknown」`
  return `有 ${count} 个格子没认出来（${share}%），比例偏高 —— 建议换一张更清楚的图，或只截表格那一块重新识别`
}

/** 本次识别的开销：`demo-vl · 2 张切片（1200×2400）· 6.4 秒`。 */
export function summarize(result: AiRecognizeResult | null): string {
  if (!result) return ''
  const size = `${result.width}×${result.height}`
  const image = result.images > 1 ? `${result.images} 张切片（${size}）` : size
  return [result.model || '未知模型', image, `${(result.elapsedMs / 1000).toFixed(1)} 秒`].join(' · ')
}

/** 字节数 → `1.2 MB`（槽位旁边标「已挂多大」）。 */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 KB'
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

/** 槽位单选的一项：没挂图的置灰并说明（用户一眼知道该先挂图）。 */
export interface SlotOption {
  slot: string
  label: string
  hint: string
  disabled: boolean
}

export function slotOptions(slots: SlotInfo[]): SlotOption[] {
  return slots.map((info) => ({
    slot: info.slot,
    label: info.slot,
    hint: info.path ? `已挂 ${formatBytes(info.bytes)}` : '还没挂图',
    disabled: !info.path
  }))
}

/** 默认选哪个槽位：优先「规格」（尺寸表在那儿），否则第一个有图的。 */
export function defaultSlot(slots: SlotInfo[]): string {
  const filled = slots.filter((info) => info.path)
  if (filled.length === 0) return ''
  return (filled.find((info) => info.slot === '规格') ?? filled[0]).slot
}

/** 这条报错是不是「要覆盖」的信号。 */
export function isNeedOverwrite(err: unknown): boolean {
  return errorText(err).startsWith(OVERWRITE_FLAG)
}

/** 覆盖确认框里的那句话（去掉前缀，补一句旧文件去哪了）。 */
export function overwriteMessage(err: unknown): string {
  const text = errorText(err)
  const clean = text.startsWith(OVERWRITE_FLAG) ? text.slice(OVERWRITE_FLAG.length) : text
  return `${clean}。覆盖后旧文件会留 5 份在 checks/_history/，要退回还能找回。`
}

/** 保存成功后的一句（状态栏 + 提示都用它）。 */
export function savedText(row: CheckRow): string {
  return `已保存校核文件：${row.group || row.variety} 组 · ${row.columns} 列 / ${row.rows} 行（同页共用）`
}

/** warnings 去重（后端可能会把同一条切片提示说两遍）。 */
export function warningText(warnings: string[]): string[] {
  const seen = new Set<string>()
  const out: string[] = []
  for (const raw of warnings) {
    const text = raw.trim()
    if (!text || seen.has(text)) continue
    seen.add(text)
    out.push(text)
  }
  return out
}
