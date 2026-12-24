/**
 * 原理图符号库数据与纯函数（方案 B 检视工作台 + 符号绘制器共用）。
 *
 * 内置符号数据写在 `symbolLibraryBuiltins.ts`（只读）；用户绘制的符号走
 * `symbols_list` 从 `data/symbol_library.json` 读出来，以 `elements` 矢量图元
 * 存盘，渲染时由 `symbolInner()` 拼成 SVG。
 */

export type SymbolStatus = '启用' | '待审核' | '草稿' | '已停用'

export interface SymbolElement {
  kind: 'line' | 'polyline' | 'rect' | 'circle' | 'arc' | 'text'
  x?: number
  y?: number
  x2?: number
  y2?: number
  w?: number
  h?: number
  r?: number
  points?: [number, number][]
  text?: string
  size?: number
  sweep?: number
}

export interface SymbolPin {
  code: string
  name: string
  defaultTarget: string
}

export interface SymbolDef {
  id: string
  name: string
  en: string
  category: string
  standard: string
  clause: string
  status: SymbolStatus
  source: string
  usage: number
  version: string
  description: string
  keywords: string[]
  pins: SymbolPin[]
  /** 2.2 参数化画法模板：'' / relay / switch / fuseBox / twoTerminal / multiPin。 */
  template?: string
  /** 内置符号的内联 SVG 内容；自定义符号由 elements 生成。 */
  svg?: string
  elements?: SymbolElement[]
  createdAt?: string
  updatedAt?: string
}

export const STATUS_OPTIONS: SymbolStatus[] = ['启用', '待审核', '草稿', '已停用']

export const STATUS_CLASS: Record<SymbolStatus, string> = {
  启用: 'ok',
  待审核: 'warn',
  草稿: 'draft',
  已停用: ''
}

export const STATUS_DOT: Record<SymbolStatus, string> = {
  启用: 'st-enable',
  待审核: 'st-review',
  草稿: 'st-draft',
  已停用: 'st-off'
}

export const SYMBOL_CATEGORIES = [
  '保护器件',
  '接地与电源',
  '控制与开关',
  '负载执行',
  '控制单元',
  '传感器',
  '电子元件',
  '连接器件',
  '通信与总线',
  '图纸辅助',
  '自定义'
]

export { BUILTIN_SYMBOLS } from './symbolLibraryBuiltins'

/** 参数化模板选项（自定义符号可选）。 */
export const SYMBOL_TEMPLATES = [
  { value: '', label: '无（自由绘制）' },
  { value: 'relay', label: '继电器（线圈 + 触点）' },
  { value: 'switch', label: '开关（多档位）' },
  { value: 'fuseBox', label: '配电盒（盒体 + 槽位）' },
  { value: 'twoTerminal', label: '两端子器件' },
  { value: 'multiPin', label: '多端子模块' }
]

/** 用户保存的自定义符号来自磁盘，字段可能不全；补默认值后使用。 */
export function normalizeCustomSymbol(raw: SymbolDef): SymbolDef {
  return {
    ...raw,
    name: raw.name ?? '',
    en: raw.en ?? '',
    category: raw.category || '自定义',
    standard: raw.standard ?? '',
    clause: raw.clause ?? '',
    status: raw.status || '草稿',
    source: raw.source || '项目自定义',
    usage: raw.usage ?? 0,
    version: raw.version || 'v0.1',
    description: raw.description ?? '',
    keywords: Array.isArray(raw.keywords) ? raw.keywords : [],
    pins: Array.isArray(raw.pins) ? raw.pins : [],
    template: raw.template ?? '',
    elements: Array.isArray(raw.elements) ? raw.elements : []
  }
}

/** 内置 + 自定义合并；自定义同 id 覆盖内置。 */
export function mergeSymbols(builtin: SymbolDef[], custom: SymbolDef[]): SymbolDef[] {
  const map = new Map<string, SymbolDef>()
  for (const s of builtin) map.set(s.id, s)
  for (const raw of custom) {
    const s = normalizeCustomSymbol(raw)
    if (s.id) map.set(s.id, s)
  }
  return [...map.values()]
}

/** 去掉多余小数位，减小落盘 / SVG 文本体积。 */
export function num(v: number): string {
  return String(Math.round(v * 100) / 100)
}

function escapeXml(text: string): string {
  return text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c] ?? c)
}

/** 单个图元 → SVG 片段（24×24 坐标系）。 */
export function elementMarkup(el: SymbolElement): string {
  const x = el.x ?? 0
  const y = el.y ?? 0
  switch (el.kind) {
    case 'line':
      return `<line x1="${num(x)}" y1="${num(y)}" x2="${num(el.x2 ?? 0)}" y2="${num(el.y2 ?? 0)}"/>`
    case 'rect': {
      const w = Math.max(0, el.w ?? 0)
      const h = Math.max(0, el.h ?? 0)
      return `<rect x="${num(x)}" y="${num(y)}" width="${num(w)}" height="${num(h)}" rx="0.6"/>`
    }
    case 'circle':
      return `<circle cx="${num(x)}" cy="${num(y)}" r="${num(Math.max(0, el.r ?? 0))}"/>`
    case 'polyline': {
      const pts = (el.points ?? []).map((p) => `${num(p[0])},${num(p[1])}`).join(' ')
      return pts ? `<polyline points="${pts}" fill="none"/>` : ''
    }
    case 'arc': {
      const x2 = el.x2 ?? 0
      const y2 = el.y2 ?? 0
      const r = Math.max(0.01, Math.hypot(x2 - x, y2 - y) / 2)
      const sweep = (el.sweep ?? 1) < 0 ? 0 : 1
      return `<path d="M ${num(x)} ${num(y)} A ${num(r)} ${num(r)} 0 0 ${sweep} ${num(x2)} ${num(y2)}" fill="none"/>`
    }
    case 'text': {
      const size = el.size ?? 5
      return `<text x="${num(x)}" y="${num(y)}" text-anchor="middle" font-size="${num(size)}" fill="currentColor" stroke="none" font-weight="700">${escapeXml(el.text ?? '')}</text>`
    }
    default:
      return ''
  }
}

/** 符号的 SVG 内联内容：内置用 svg，自定义由 elements 生成。 */
export function symbolInner(sym: SymbolDef): string {
  if (sym.svg) return sym.svg
  return (sym.elements ?? []).map(elementMarkup).join('')
}

/** 完整 `<svg>` 标签字符串（用于导出 / 画布预览缩略图）。 */
export function symbolSvgTag(sym: SymbolDef, cls = '', extraStyle = ''): string {
  return `<svg class="${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"${extraStyle ? ` style="${extraStyle}"` : ''}>${symbolInner(sym)}</svg>`
}

/** 新建自定义符号的空草稿。 */
export function emptySymbolDraft(id?: string): SymbolDef {
  return {
    id: id ?? newCustomId(),
    name: '',
    en: '',
    category: '自定义',
    standard: '项目约定',
    clause: '',
    status: '草稿',
    source: '项目自定义',
    usage: 0,
    version: 'v0.1',
    description: '',
    keywords: [],
    template: '',
    pins: [],
    elements: []
  }
}

export function newCustomId(): string {
  const rand = Math.random().toString(36).slice(2, 6)
  return `custom-${Date.now().toString(36)}-${rand}`
}

/** 关键词文本 ↔ 数组（中英文逗号 / 顿号 / 空格分隔）。 */
export function splitKeywords(text: string): string[] {
  return [...new Set(text.split(/[,，、\s]+/).map((s) => s.trim()).filter(Boolean))]
}

export function joinKeywords(words: string[]): string {
  return words.join('、')
}

/** 自定义符号的元素清洗（坐标限制在 0–24，便于后端校验通过）。 */
export function clampCoord(v: number): number {
  return Math.max(0, Math.min(24, v))
}

export function roundHalf(v: number): number {
  return Math.round(v * 2) / 2
}

export type SymbolSort = 'usage' | 'name' | 'standard'

export interface SymbolFilterOptions {
  query?: string
  category?: string
  status?: string
  sort?: SymbolSort
}

/** 符号库检索 / 筛选 / 排序（纯函数）。 */
export function filterSymbols(list: SymbolDef[], opts: SymbolFilterOptions = {}): SymbolDef[] {
  const tokens = (opts.query ?? '')
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
  const category = opts.category && opts.category !== '全部' ? opts.category : ''
  const status = opts.status && opts.status !== '全部' ? opts.status : ''
  const rows = list.filter((sym) => {
    if (category && sym.category !== category) return false
    if (status && sym.status !== status) return false
    if (tokens.length === 0) return true
    const hay = [
      sym.name,
      sym.en,
      sym.id,
      sym.category,
      sym.standard,
      sym.clause,
      sym.description,
      ...(sym.keywords ?? [])
    ]
      .join(' ')
      .toLowerCase()
    return tokens.every((t) => hay.includes(t))
  })
  const sort = opts.sort ?? 'usage'
  return rows.slice().sort((a, b) => {
    if (sort === 'name') return a.name.localeCompare(b.name, 'zh-Hans-CN')
    if (sort === 'standard') {
      return (a.standard || '').localeCompare(b.standard || '') || a.clause.localeCompare(b.clause)
    }
    return b.usage - a.usage || a.name.localeCompare(b.name, 'zh-Hans-CN')
  })
}