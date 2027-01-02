/**
 * PDF 读图的纯逻辑：分类规则配置、有序正则分类、互斥归类、同文本聚合。
 *
 * 分类规则链按顺序匹配，**先命中先归类**，命中后不再进入后面的分类；
 * 都没命中的落到「其他」兜底。线号这一类先用正则粗筛（端子号形态），
 * 过了正则再复用设置里的端子代号册（`matchSignalLoose`，全匹配优先 + 前缀流水号兜底）。
 */
import type { PdfReaderRect, PdfReaderText } from '../api/pdf'
import {
  matchSignalLoose,
  type SignalLooseMatch,
  type SignalMatchMode,
  type SignalRule
} from './signalRules'

export type ReaderCategoryKind = 'terminal' | 'regex' | 'fallback'

export interface ReaderCategory {
  id: string
  name: string
  kind: ReaderCategoryKind
  /** 一类可写多条正则（OR）；空行在保存时被清掉，空表达式不允许保存。 */
  patterns: string[]
}

export interface ReaderConfig {
  categories: ReaderCategory[]
  matchMode: SignalMatchMode
  /** 自动裁边留白（mm）。 */
  marginMm: number
}

export const READER_MATCH_MODES: { value: SignalMatchMode; label: string; hint: string }[] = [
  {
    value: 'exact-then-prefix',
    label: '全匹配优先，再按前缀匹配',
    hint: '先认完整代号；认不出时若余下全是数字（流水号），按代号前几位匹配（如 12345 → 12 + 345）'
  },
  {
    value: 'exact-only',
    label: '仅全匹配',
    hint: '只认与代号 / 别名完全一致的文字，不做流水号前缀推断'
  }
]

/** 出厂默认：线号（端子代号）→ 方位 → 器件名称（中文）→ 其他。 */
export function defaultReaderConfig(): ReaderConfig {
  return {
    matchMode: 'exact-then-prefix',
    marginMm: 4,
    categories: [
      {
        id: 'wire',
        name: '线号',
        kind: 'terminal',
        // 先粗筛出像端子号的短代号（字母数字 + + . _ - /），再做端子册匹配
        patterns: ['^[A-Za-z0-9][A-Za-z0-9+._\\-/]{0,19}$']
      },
      {
        id: 'orientation',
        name: '方位',
        kind: 'regex',
        patterns: [
          '^(左前|右前|左后|右后|左侧|右侧|前部|后部|上部|下部|顶部|底部|中部|中间|前围|后围|顶棚|地板|仪表板|机舱|驾驶区|乘客区|左|右|前|后|上|下)$',
          '^(LF|RF|LR|RR|FL|FR|RL|LEFT|RIGHT|FRONT|REAR|UP|DOWN)$'
        ]
      },
      {
        id: 'device',
        name: '器件名称',
        kind: 'regex',
        patterns: [
          '^[\\u4e00-\\u9fff][\\u4e00-\\u9fffA-Za-z0-9（）()·\\-/\\s]{1,40}$'
        ]
      },
      { id: 'other', name: '其他', kind: 'fallback', patterns: [] }
    ]
  }
}

function isKind(value: unknown): value is ReaderCategoryKind {
  return value === 'terminal' || value === 'regex' || value === 'fallback'
}

/**
 * 读取本地保存的配置时的容错归一：
 * 保证有且只有一条端子线号分类、一条兜底「其他」，兜底永远排在最后。
 */
export function normalizeReaderConfig(raw: unknown): ReaderConfig {
  const base = defaultReaderConfig()
  if (!raw || typeof raw !== 'object') return base
  const src = raw as Partial<ReaderConfig>
  const matchMode: SignalMatchMode =
    src.matchMode === 'exact-only' || src.matchMode === 'exact-then-prefix'
      ? src.matchMode
      : base.matchMode
  const marginMm =
    typeof src.marginMm === 'number' && Number.isFinite(src.marginMm)
      ? Math.min(50, Math.max(0, src.marginMm))
      : base.marginMm
  const rawCats = Array.isArray(src.categories) ? src.categories : []
  const normalized: ReaderCategory[] = []
  const usedIds = new Set<string>()
  let terminal: ReaderCategory | null = null
  let fallback: ReaderCategory | null = null
  for (const item of rawCats) {
    if (!item || typeof item !== 'object') continue
    const cat = item as Partial<ReaderCategory>
    if (!isKind(cat.kind)) continue
    if (cat.kind === 'terminal') {
      if (terminal) continue
      const terminalDefaults = base.categories.find((c) => c.kind === 'terminal')!
      const patterns = Array.isArray(cat.patterns)
        ? cat.patterns
            .filter((p): p is string => typeof p === 'string')
            .map((p) => p.trim())
            .filter(Boolean)
        : []
      terminal = {
        id: typeof cat.id === 'string' && cat.id ? cat.id : 'wire',
        name: typeof cat.name === 'string' && cat.name.trim() ? cat.name.trim() : '线号',
        kind: 'terminal',
        // 老配置里线号没有正则：补上默认粗筛表达式，保证升级后仍能读到端子号
        patterns: patterns.length ? patterns : [...terminalDefaults.patterns]
      }
      usedIds.add(terminal.id)
      continue
    }
    if (cat.kind === 'fallback') {
      if (fallback) continue
      fallback = {
        id: typeof cat.id === 'string' && cat.id ? cat.id : 'other',
        name: typeof cat.name === 'string' && cat.name.trim() ? cat.name.trim() : '其他',
        kind: 'fallback',
        patterns: []
      }
      usedIds.add(fallback.id)
      continue
    }
    let id = typeof cat.id === 'string' && cat.id ? cat.id : `cat-${normalized.length + 1}`
    while (usedIds.has(id)) id = `${id}-${normalized.length + 1}`
    usedIds.add(id)
    const name = typeof cat.name === 'string' && cat.name.trim() ? cat.name.trim() : '分类'
    const patterns = Array.isArray(cat.patterns)
      ? cat.patterns
          .filter((p): p is string => typeof p === 'string')
          .map((p) => p.trim())
          .filter(Boolean)
      : []
    normalized.push({ id, name, kind: 'regex', patterns })
  }
  if (!terminal) {
    terminal = base.categories.find((c) => c.kind === 'terminal')!
    // 避免 id 冲突
    if (usedIds.has(terminal.id)) terminal = { ...terminal, id: `${terminal.id}-1` }
    usedIds.add(terminal.id)
  }
  if (!fallback) {
    fallback = base.categories.find((c) => c.kind === 'fallback')!
    if (usedIds.has(fallback.id)) fallback = { ...fallback, id: `${fallback.id}-1` }
  }
  const ordered = [terminal, ...normalized, fallback]
  return { categories: ordered, matchMode, marginMm }
}

/** 正则表达式试编译：非法时给出可读错误（界面标红，不参与匹配）。 */
export function compilePattern(pattern: string): { ok: true; regex: RegExp } | { ok: false; error: string } {
  try {
    return { ok: true, regex: new RegExp(pattern) }
  } catch (err) {
    return { ok: false, error: err instanceof Error ? err.message : String(err) }
  }
}

/** 配置保存前校验：空名称、空表达式、非法正则、非法留白都要拦住。 */
export function validateReaderConfig(config: ReaderConfig): string[] {
  const errors: string[] = []
  if (!Number.isFinite(config.marginMm) || config.marginMm < 0 || config.marginMm > 50) {
    errors.push('裁边留白要在 0 ~ 50 mm 之间')
  }
  if (config.matchMode !== 'exact-then-prefix' && config.matchMode !== 'exact-only') {
    errors.push('未知的端子匹配方式')
  }
  const terminalCount = config.categories.filter((c) => c.kind === 'terminal').length
  const fallbackCount = config.categories.filter((c) => c.kind === 'fallback').length
  if (terminalCount !== 1) errors.push('「线号」分类必须保留一个')
  if (fallbackCount !== 1) errors.push('「其他」兜底分类必须保留一个')
  const last = config.categories[config.categories.length - 1]
  if (!last || last.kind !== 'fallback') errors.push('「其他」必须排在最后')
  config.categories.forEach((cat, idx) => {
    if (cat.kind === 'fallback') return
    const name = cat.name.trim()
    if (cat.kind === 'regex' && !name) errors.push(`第 ${idx + 1} 个分类缺少名称`)
    if (!cat.patterns.length) {
      errors.push(`分类「${name || idx + 1}」至少写一条正则表达式`)
      return
    }
    cat.patterns.forEach((pattern, pidx) => {
      if (!pattern.trim()) {
        errors.push(`分类「${name || idx + 1}」第 ${pidx + 1} 条正则为空（空表达式禁止）`)
        return
      }
      const compiled = compilePattern(pattern.trim())
      if (!compiled.ok) {
        errors.push(`分类「${name || idx + 1}」第 ${pidx + 1} 条正则不合法：${compiled.error}`)
      }
    })
  })
  return errors
}

/** 一条被分类后的文字（带命中的端子解析结果，若有）。 */
export interface ClassifiedItem {
  item: PdfReaderText
  text: string
  categoryId: string
  terminal: SignalLooseMatch | null
}

/** 同一文本在图纸中的一处出现。 */
export interface ReaderOccurrence {
  item: PdfReaderText
  text: string
  terminal: SignalLooseMatch | null
}

/** 左侧列表的一组：同分类 + 同文本，可能有多处。 */
export interface ReaderGroup {
  /** `分类id + \u0000 + 文本`，稳定 key。 */
  key: string
  text: string
  categoryId: string
  occurrences: ReaderOccurrence[]
  terminal: SignalLooseMatch | null
}

export interface ReaderCategoryBucket {
  category: ReaderCategory
  groups: ReaderGroup[]
  /** 这一分类下的总出现次数（不是去重后的组数）。 */
  total: number
}

/**
 * 把批注文字按分类规则链分类并聚合。
 *
 * - 顺序即优先级；命中一个分类后立即停止（互斥，不再进入后面的分类）。
 * - 端子分类用端子代号册解析（`rules` 已包含当前册 + 内置 DIN 兜底）。
 * - 正则非法时这一条不参与匹配（配置对话框保存前会拦住；读旧配置也不能崩）。
 * - 兜底「其他」收所有没命中的文字。
 */
export function classifyReaderTexts(
  texts: PdfReaderText[],
  categories: ReaderCategory[],
  rules: SignalRule[],
  matchMode: SignalMatchMode = 'exact-then-prefix'
): ReaderCategoryBucket[] {
  const compiled = categories.map((category) => {
    const regexes: RegExp[] = []
    // 端子分类同样要正则粗筛：先过正则，再过端子代号册
    if (category.kind !== 'fallback') {
      for (const pattern of category.patterns) {
        const trimmed = pattern.trim()
        if (!trimmed) continue
        const res = compilePattern(trimmed)
        if (res.ok) regexes.push(res.regex)
      }
    }
    return { category, regexes }
  })
  const fallback = compiled.find((entry) => entry.category.kind === 'fallback')?.category ?? {
    id: 'other',
    name: '其他',
    kind: 'fallback' as const,
    patterns: []
  }

  const byCategory = new Map<string, Map<string, ReaderGroup>>()
  const totals = new Map<string, number>()
  for (const category of categories) {
    byCategory.set(category.id, new Map())
    totals.set(category.id, 0)
  }
  if (!byCategory.has(fallback.id)) {
    byCategory.set(fallback.id, new Map())
    totals.set(fallback.id, 0)
  }

  for (const item of texts) {
    const text = (item.text ?? '').trim()
    if (!text) continue
    let chosen: ReaderCategory | null = null
    let terminal: SignalLooseMatch | null = null
    for (const entry of compiled) {
      const cat = entry.category
      if (cat.kind === 'terminal') {
        // 端子号必须先经过该分类的正则粗筛；表达式为空 / 全非法时不参与端子匹配
        if (!entry.regexes.length) continue
        if (!entry.regexes.some((regex) => regex.test(text))) continue
        const hit = matchSignalLoose(text, rules, matchMode)
        if (hit) {
          chosen = cat
          terminal = hit
          break
        }
      } else if (cat.kind === 'regex') {
        if (entry.regexes.some((regex) => regex.test(text))) {
          chosen = cat
          break
        }
      }
      // fallback 留到最后兜底，不在规则链中途命中
    }
    if (!chosen) chosen = fallback

    const groups = byCategory.get(chosen.id) ?? new Map<string, ReaderGroup>()
    if (!byCategory.has(chosen.id)) byCategory.set(chosen.id, groups)
    totals.set(chosen.id, (totals.get(chosen.id) ?? 0) + 1)
    const key = `${chosen.id}\u0000${text}`
    const existing = groups.get(key)
    const occurrence: ReaderOccurrence = { item, text, terminal }
    if (existing) {
      existing.occurrences.push(occurrence)
    } else {
      groups.set(key, {
        key,
        text,
        categoryId: chosen.id,
        occurrences: [occurrence],
        terminal
      })
    }
  }

  const ordered = categories.some((c) => c.id === fallback.id) ? categories : [...categories, fallback]
  return ordered.map((category) => {
    const groups = [...(byCategory.get(category.id)?.values() ?? [])]
    return {
      category,
      groups,
      total: totals.get(category.id) ?? 0
    }
  })
}

/**
 * AutoCAD 导出的 SHX `/Square` 批注外框并不是贴着文字笔画的：
 * 左 / 上 / 右 / 下各留了一圈固定磅值的空白（实测约 3.6 / 2.25 / 2.5 / 3.85 pt，
 * 小到单个数字、大到几十磅的中文标题都一样），所以小子号的框看起来格外大。
 * 这里先剪掉这圈空白，再往文字外留 `OUT` pt 的呼吸边，得到贴着文字的框。
 * 剪裁量再按外框比例封顶，避免遇到本来就贴边的异常小框被剪穿。
 */
const SHX_RECT_GAP = { left: 3.6, top: 2.25, right: 2.5, bottom: 3.85 }
const READER_BOX_OUT = 1.1
const MAX_TRIM_RATIO = 0.34

export function tightenShxRect(rect: PdfReaderRect): PdfReaderRect {
  const capX = rect.w * MAX_TRIM_RATIO
  const capY = rect.h * MAX_TRIM_RATIO
  const tl = Math.min(Math.max(0, SHX_RECT_GAP.left - READER_BOX_OUT), capX)
  const tr = Math.min(Math.max(0, SHX_RECT_GAP.right - READER_BOX_OUT), capX)
  const tt = Math.min(Math.max(0, SHX_RECT_GAP.top - READER_BOX_OUT), capY)
  const tb = Math.min(Math.max(0, SHX_RECT_GAP.bottom - READER_BOX_OUT), capY)
  const w = Math.max(0.5, rect.w - tl - tr)
  const h = Math.max(0.5, rect.h - tt - tb)
  return { x: rect.x + tl, y: rect.y + tt, w, h }
}

/**
 * 画布尺寸变化（如收起/展开左右侧栏）时，保持页面的实际显示比例不变。
 * zoom 是相对“适应视口”的倍率，视口一变 fitScale 就会变；这里按
 * oldZoom * oldFit 算出原实际比例，再换算成新视口下的倍率。
 */
export function holdZoomOnResize(
  oldZoom: number,
  oldFit: number,
  newFit: number,
  min: number,
  max: number
): number {
  if (!(oldFit > 0) || !(newFit > 0) || !(oldZoom > 0)) return oldZoom
  const next = (oldZoom * oldFit) / newFit
  if (!Number.isFinite(next)) return oldZoom
  return Math.min(max, Math.max(min, next))
}

/** 页面显示坐标 pt → mm（给右侧信息区显示）。 */
export function ptToMm(pt: number): number {
  return (pt * 25.4) / 72
}

/** 把一行字符串切成去空白的正则列表（配置对话框用）。 */
export function splitPatterns(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
}
