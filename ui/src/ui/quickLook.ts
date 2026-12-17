/**
 * 编号查询（QuickLook）的纯展示逻辑。
 *
 * 后端 `quick_lookup` 回来的是「标题 + 字段行 + 纯文本」；界面上要额外做三件事：
 * 1. 把编号拆成带标签的色块（只按解析结果里已有的代号还原，不自己猜规则）；
 * 2. 把字段行归到「基础信息 / 名称与标准 / 规格与处理」三组，未知字段兜到「其他信息」；
 * 3. 从字段行里取出告警 / 错误文案和规格核对状态。
 * 这些都不依赖 DOM，放在这里单独测。
 */
import type { QuickResult } from '../api/parser'

export type QuickRow = [string, string]
export type QuickTone = 'blue' | 'teal' | 'green' | 'amber' | 'purple' | 'rose'

export interface QuickSegment {
  text: string
  label: string
  tone: QuickTone
}

export interface QuickField {
  label: string
  value: string
  /** 独占一整行（长标准号、表面处理、错误信息等）。 */
  wide: boolean
}

export interface QuickGroup {
  title: string
  col: 'left' | 'right'
  items: QuickField[]
}

/** 字段分组（顺序即界面展示顺序；未列出的字段会落到「其他信息」）。 */
export const QUICK_GROUPS: { title: string; col: 'left' | 'right'; labels: string[] }[] = [
  {
    title: '基础信息',
    col: 'left',
    labels: ['原始编号', '企业代号', '特征代号', '品种代号', '类别', '分组号', '组内序号', '备注']
  },
  {
    title: '名称与标准',
    col: 'right',
    labels: ['品种名称', '采用标准', '变更代号', '目录备注']
  },
  {
    title: '规格与处理',
    col: 'right',
    labels: [
      '尺寸规格代号',
      '机械性能/材料代号',
      '表面处理代号',
      '分型代号',
      '分型含义',
      '规格核对',
      '规格明细'
    ]
  }
]

const WIDE_LABELS = new Set([
  '原始编号',
  '品种名称',
  '采用标准',
  '目录备注',
  '机械性能/材料代号',
  '表面处理代号',
  '分型含义',
  '规格核对',
  '规格明细',
  '备注',
  '⚠ 告警',
  '✗ 错误'
])

const ALERT_LABELS = new Set(['⚠ 告警', '✗ 错误'])

const MUTED_RE = /^（.*）$/

const MONO_FIELDS = new Set([
  '原始编号',
  '企业代号',
  '品种代号',
  '分组号',
  '组内序号',
  '尺寸规格代号',
  '变更代号',
  '分型代号'
])

const STRONG_FIELDS = new Set(['品种名称', '采用标准'])

/** 段位顺序 = 编号从前往后出现的顺序；值缺失或写成「（省略）」就跳过该段。 */
const SEGMENT_FIELDS: { label: string; tone: QuickTone }[] = [
  { label: '企业代号', tone: 'blue' },
  { label: '特征代号', tone: 'teal' },
  { label: '品种代号', tone: 'green' },
  { label: '变更代号', tone: 'green' },
  { label: '尺寸规格代号', tone: 'amber' },
  { label: '机械性能/材料代号', tone: 'purple' },
  { label: '表面处理代号', tone: 'rose' },
  { label: '分型代号', tone: 'purple' }
]

function valueOf(rows: QuickRow[], label: string): string {
  const found = rows.find(([key]) => key === label)
  return found ? found[1] : ''
}

/** 取字段值里的「代号部分」：目录字段常带「 - 中文解释」，企业代号缺失写作「（无）」。 */
function tokenOf(label: string, raw: string): string {
  const value = raw.trim()
  if (!value || MUTED_RE.test(value)) return ''
  if (label === '特征代号' || label === '机械性能/材料代号' || label === '表面处理代号') {
    return value.split(/\s+-\s+|\s+/)[0] ?? ''
  }
  return value
}

/**
 * 按解析结果里的字段值，把编号切成连续的段。
 *
 * 只接受「下一段正好从当前光标开始」的匹配：对不上就跳过该字段，最后把没匹配完的尾巴
 * 记成「其余部分」。这样规格式号和结果不一致时宁可少画一段，也不会把字切错位置。
 */
export function buildQuickSegments(code: string, rows: QuickRow[]): QuickSegment[] {
  const source = code.trim()
  if (!source) return []
  const upper = source.toUpperCase()
  const segments: QuickSegment[] = []
  let cursor = 0
  for (const field of SEGMENT_FIELDS) {
    const token = tokenOf(field.label, valueOf(rows, field.label))
    if (!token) continue
    const upperToken = token.toUpperCase()
    if (!upper.startsWith(upperToken, cursor)) continue
    segments.push({
      text: source.slice(cursor, cursor + upperToken.length),
      label: field.label,
      tone: field.tone
    })
    cursor += upperToken.length
  }
  if (cursor < source.length && segments.length > 0) {
    segments.push({ text: source.slice(cursor), label: '其余部分', tone: 'purple' })
  }
  return segments
}

/** 告警 / 错误文案取现行（`⚠ 告警` / `✗ 错误`），没有就返回空串。 */
export function quickNotice(rows: QuickRow[], kind: string): string {
  const label = kind === 'error' ? '✗ 错误' : '⚠ 告警'
  return valueOf(rows, label)
}

/** 结果卡头部那行名称：品种名称优先，异常情况给说明。 */
export function quickPartName(rows: QuickRow[], kind: string): string {
  const name = valueOf(rows, '品种名称').trim()
  if (name) return name
  if (kind === 'error') return '无法解析该编号'
  if (kind === 'warn') return '品种未收录（仅拆分为基础字段）'
  return ''
}

export function quickKindText(kind: string): string {
  if (kind === 'normal') return '正常'
  if (kind === 'warn') return '告警'
  if (kind === 'error') return '错误'
  if (kind === 'dup') return '重复'
  return kind
}

/** 规格核对的状态类：符合 / 可能超出 / 未找到规格行，其余按普通标签画。 */
export function specStatusClass(value: string): 'ok' | 'warn' | 'missing' | 'plain' {
  if (value === '符合') return 'ok'
  if (value === '可能超出') return 'warn'
  if (value === '未找到规格行') return 'missing'
  return 'plain'
}

export function isMonoField(label: string): boolean {
  return MONO_FIELDS.has(label)
}

export function isStrongField(label: string): boolean {
  return STRONG_FIELDS.has(label)
}

export function isMutedValue(value: string): boolean {
  return MUTED_RE.test(value)
}

export function isAlertLabel(label: string): boolean {
  return ALERT_LABELS.has(label)
}

/**
 * 字段行 → 分组。
 *
 * 错误结果只有 `✗ 错误`（以及可能的告警行），单独归一组「解析信息」，不再按正常字段分组；
 * 告警 / 错误行本身由卡片顶部的提示条展示，不重复塞进字段表里（错误组除外，保留原始行）。
 */
export function buildQuickGroups(rows: QuickRow[], kind: string): QuickGroup[] {
  if (kind === 'error') {
    const items = rows
      .filter(([label]) => label === '✗ 错误' || label === '备注')
      .map(([label, value]) => ({ label, value, wide: true }))
    return items.length ? [{ title: '解析信息', col: 'left', items }] : []
  }

  const rowMap = new Map(rows.filter(([label]) => !isAlertLabel(label)))
  const consumed = new Set<string>()
  const groups: QuickGroup[] = []
  for (const def of QUICK_GROUPS) {
    const items: QuickField[] = []
    for (const label of def.labels) {
      if (!rowMap.has(label)) continue
      const value = rowMap.get(label) ?? ''
      consumed.add(label)
      items.push({ label, value, wide: WIDE_LABELS.has(label) || value.length > 22 })
    }
    if (items.length) groups.push({ title: def.title, col: def.col, items })
  }
  const extra: QuickField[] = []
  for (const [label, value] of rowMap) {
    if (consumed.has(label)) continue
    extra.push({ label, value, wide: true })
  }
  if (extra.length) groups.push({ title: '其他信息', col: 'right', items: extra })
  return groups
}

/** 整份结果 → 页面展示用的派生数据（集中算一次，模板里不再各算各的）。 */
export function quickViewOf(result: QuickResult) {
  return {
    kind: result.kind,
    kindText: quickKindText(result.kind),
    partName: quickPartName(result.rows, result.kind),
    notice: quickNotice(result.rows, result.kind),
    segments: buildQuickSegments(result.code, result.rows),
    groups: buildQuickGroups(result.rows, result.kind)
  }
}