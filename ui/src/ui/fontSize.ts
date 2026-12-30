/**
 * 界面字体大小：全局默认字号 + 按页面覆盖。
 *
 * 现有各页样式大量使用固定 px，所以这里不逐个改字号，而是把「字号 px」换算成
 * 页面内容区的缩放比（13px 是当前界面的基准，缩放比 1 表示保持原样）。各页根节点
 * 按这个比例缩放，视觉上等价于整页字号一起变大 / 变小。
 *
 * 设置存 `ui_extra`（纯前端界面偏好，不进 core 的 UiState）：{ default, pages }。
 */

import { normalizeToolId } from './legacyToolIds'

export const FONT_SIZE_DEFAULT = 13
export const FONT_SIZE_MIN = 10
export const FONT_SIZE_MAX = 20

export interface FontSettings {
  /** 所有页面的默认字号（px）。 */
  default: number
  /** 单独覆盖的页面：页面 key → 字号 px。没写的用 default。 */
  pages: Record<string, number>
}

export interface FontPageDef {
  key: string
  label: string
  group: string
  /** 未单独设置时跟随哪一项；不写就跟随全局默认字号。 */
  follow?: string
}

/** 设置页出现的页面清单（数据页是多页共用 `page` 这一项）。 */
export const FONT_PAGES: FontPageDef[] = [
  { key: 'template', label: '数据模板', group: '数据工具' },
  // 模板工作区中间是字段纸面预览、右边是字段属性检查器；两块各有缩放边界，
  // 没单独设置时跟着「数据模板」走，设置后只放大 / 缩小自己那一块。
  { key: 'template-preview', label: '数据模板 · 字段预览', group: '数据工具', follow: 'template' },
  { key: 'template-inspector', label: '数据模板 · 字段属性', group: '数据工具', follow: 'template' },
  { key: 'page', label: '数据页（条目页）', group: '数据工具' },
  // 数据页中间那张条目纸面（标题 / 字段 / 表格）；没单独设置时跟着「数据页（条目页）」，
  // 设置后只改变中间这一条的内容，顶部工具栏和左侧条目库仍按页面字号。
  { key: 'page-entry', label: '数据页 · 中间条目', group: '数据工具', follow: 'page' },
  { key: 'bench', label: '数据工具台', group: '数据工具' },
  { key: 'parser', label: '标准件解析', group: '汽车标准件' },
  { key: 'quicklook', label: '编号查询', group: '汽车标准件' },
  { key: 'catalog', label: '标准件目录', group: '汽车标准件' },
  { key: 'coverage', label: '资料进度', group: '汽车标准件' },
  { key: 'connector', label: '接插件解析', group: '汽车标准件' },
  { key: 'terminal', label: '端子查询', group: '汽车标准件' },
  { key: 'harness', label: '线束清单', group: '电气' },
  { key: 'nodes', label: '节点', group: '电气' },
  { key: 'wires', label: '导线', group: '电气' },
  { key: 'schematic', label: '图纸', group: '电气' },
  { key: 'devices', label: '器件', group: '电气' },
  { key: 'connector_library', label: '接插件库', group: '电气' },
  { key: 'symbols', label: '符号库', group: '电气' },
  { key: 'index', label: '反查', group: '电气' },
  { key: 'power', label: '电源接地', group: '电气' },
  { key: 'recycle', label: '回收站', group: '其他' }
]

/** 工具 id → 字号设置的页面 key。所有自建数据页共用 `page` 这一份配置。 */
export function fontPageKeyOfTool(toolId: string): string {
  return toolId.startsWith('page:') ? 'page' : toolId
}

/** 这一页是否参与字号设置（设置页本身不缩放，避免调字号时设置面板跟着跳）。 */
export function hasFontSizeSetting(toolId: string): boolean {
  if (toolId === 'settings') return false
  const key = fontPageKeyOfTool(toolId)
  return FONT_PAGES.some((page) => page.key === key)
}

export function defaultFontSettings(): FontSettings {
  return { default: FONT_SIZE_DEFAULT, pages: {} }
}

/** 把任意输入收敛成合法字号；不合法返回 null（由调用方决定回退值）。 */
export function parseFontPx(value: unknown): number | null {
  if (value === null || value === undefined) return null
  if (typeof value === 'string' && value.trim() === '') return null
  if (typeof value !== 'number' && typeof value !== 'string') return null
  const num = typeof value === 'number' ? value : Number(value)
  if (!Number.isFinite(num)) return null
  return Math.min(FONT_SIZE_MAX, Math.max(FONT_SIZE_MIN, Math.round(num)))
}

/** 读盘 / 手改坏的文件兜底：任何非法项都丢掉，不影响其余页面。 */
export function normalizeFontSettings(raw: unknown): FontSettings {
  const fallback = defaultFontSettings()
  if (!raw || typeof raw !== 'object') return fallback
  const source = raw as { default?: unknown; pages?: unknown }
  const def = parseFontPx(source.default) ?? fallback.default
  const pages: Record<string, number> = {}
  if (source.pages && typeof source.pages === 'object') {
    for (const [rawKey, value] of Object.entries(source.pages as Record<string, unknown>)) {
      const px = parseFontPx(value)
      const key = normalizeToolId(rawKey)
      // 旧键（electric）只在新键没设置时兜底；新键永远优先。
      if (px !== null && !(rawKey !== key && key in pages)) pages[key] = px
    }
  }
  return { default: def, pages }
}

export function isFontPageKey(key: string): boolean {
  return FONT_PAGES.some((page) => page.key === key)
}

/** 页面实际使用的字号：有单独覆盖用覆盖值；没覆盖先跟随父项（如数据模板的两个分区），最后才是全局默认。 */
export function effectiveFontPx(settings: FontSettings, pageKey: string): number {
  const own = isFontPageKey(pageKey) ? settings.pages[pageKey] : undefined
  const parsedOwn = parseFontPx(own)
  if (parsedOwn !== null) return parsedOwn
  const parent = FONT_PAGES.find((page) => page.key === pageKey)?.follow
  if (parent !== undefined && parent !== pageKey) return effectiveFontPx(settings, parent)
  return parseFontPx(settings.default) ?? FONT_SIZE_DEFAULT
}

/** 页面内容区的缩放比（13px = 1）。 */
export function fontZoomOf(settings: FontSettings, pageKey: string): number {
  const zoom = effectiveFontPx(settings, pageKey) / FONT_SIZE_DEFAULT
  return Math.round(zoom * 10000) / 10000
}

/** 某个工具页的缩放比；不参与字号设置的页面（设置页等）固定为 1。 */
export function toolFontZoom(settings: FontSettings, toolId: string): number {
  if (!hasFontSizeSetting(toolId)) return 1
  return fontZoomOf(settings, fontPageKeyOfTool(toolId))
}