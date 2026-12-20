/**
 * 线束领域颜色的唯一默认值表（导线 / 线束图纸 / 图框 / 回路图）。
 *
 * 这些颜色只属于图纸语义，跟界面主题令牌（`styles/tokens.css`）是两回事：
 * 界面主题决定按钮和面板，这里决定「红线画成什么红」「深色纸底有多深」。
 * 设置页只改这里定义的字段，渲染层统一从 `domainColors.ts` 取当前值。
 */
export type ColorThemeKey = 'light' | 'dark'

export interface BoardColorSet {
  ink: string
  sheet: string
  houseFill: string
  pinEdge: string
  muted: string
  accent: string
  splice: string
  dimText: string
  freePin: string
  hotFill: string
  danger: string
  ok: string
  info: string
  haloColor: string
  haloEdge: string
  wireUnknown: string
}

export interface ChromeColorSet {
  ink: string
  muted: string
  border: string
  paper: string
  panel: string
  splice: string
  ground: string
  info: string
  danger: string
  ok: string
  accent: string
}

export interface SchematicColorSet {
  canvas: string
  paper: string
  panel: string
  panelAlt: string
  border: string
  borderStrong: string
  text: string
  muted: string
  faint: string
  accent: string
  accentDeep: string
  accentSoft: string
  accentBorder: string
  wireEdge: string
  wireFallback: string
  junction: string
  warn: string
  warnSoft: string
  error: string
  errorSoft: string
  ok: string
  chipBg: string
  shadow: string
}

export interface DomainColorSettings {
  /** 用户改过的导线色（空 = 全部用默认；值同时用于浅色 / 深色图纸）。 */
  wires: Record<string, string>
  board: Record<ColorThemeKey, BoardColorSet>
  chrome: Record<ColorThemeKey, ChromeColorSet>
  schematic: Record<ColorThemeKey, SchematicColorSet>
}

/** 国标 11 色 + 4 个扩展色（顺序与导线下拉一致）。 */
export const WIRE_COLOR_NAMES = [
  '黑',
  '白',
  '红',
  '黄',
  '绿',
  '蓝',
  '棕',
  '灰',
  '橙',
  '紫',
  '粉',
  '青',
  '浅蓝',
  '深蓝',
  '黄绿'
] as const

/** 线色代号 / 别名 → 中文色名（回路图与图纸标注都走同一张表）。 */
export const WIRE_COLOR_ALIASES: Record<string, string> = {
  BK: '黑',
  黑: '黑',
  W: '白',
  白: '白',
  R: '红',
  红: '红',
  Y: '黄',
  黄: '黄',
  G: '绿',
  绿: '绿',
  B: '蓝',
  蓝: '蓝',
  BR: '棕',
  棕: '棕',
  GR: '灰',
  灰: '灰',
  O: '橙',
  橙: '橙',
  V: '紫',
  紫: '紫',
  P: '粉',
  粉: '粉',
  C: '青',
  青: '青',
  LB: '浅蓝',
  浅蓝: '浅蓝',
  DB: '深蓝',
  深蓝: '深蓝',
  YG: '黄绿',
  黄绿: '黄绿',
  '黄/绿': '黄绿'
}

/** 默认导线色：浅色纸 / 数据表 / 回路图共用的基准色。 */
export const WIRE_DEFAULT_LIGHT: Record<string, string> = {
  黑: '#1f2430',
  白: '#ffffff',
  红: '#d93b30',
  黄: '#e3b505',
  绿: '#2e7d32',
  蓝: '#2f6fc4',
  棕: '#8b5a2b',
  灰: '#7b8794',
  橙: '#e8791f',
  紫: '#7b4fa0',
  粉: '#e0699a',
  青: '#1a9a9a',
  浅蓝: '#5aa9e6',
  深蓝: '#1f4e9c',
  黄绿: '#8ab82f'
}

/**
 * 默认深色纸导线色：在浅色基准上提亮，黑 / 白保持本身（靠 halo 描边可见）。
 * 用户一旦自定义某个导线色，浅、深纸统一使用自定义值。
 */
export const WIRE_DEFAULT_DARK: Record<string, string> = {
  黑: '#1f2430',
  白: '#ffffff',
  红: '#ef5a4d',
  黄: '#f0b429',
  绿: '#4caf50',
  蓝: '#4c9be8',
  棕: '#a98477',
  灰: '#aab2be',
  橙: '#ff8a3d',
  紫: '#a86bd6',
  粉: '#e87ab0',
  青: '#4fc3c3',
  浅蓝: '#86c5ee',
  深蓝: '#5b8dd8',
  黄绿: '#a9cf4f'
}

const BOARD_LIGHT: BoardColorSet = {
  ink: '#1f2430',
  sheet: '#fbfcfd',
  houseFill: '#f4f7fc',
  pinEdge: '#c8d0de',
  muted: '#6b7280',
  accent: '#3b58a5',
  splice: '#6a4bb0',
  dimText: '#3a4150',
  freePin: '#c2c9d3',
  hotFill: '#dce6fa',
  danger: '#d93b30',
  ok: '#2e7d32',
  info: '#ef6c00',
  haloColor: '#ffffff',
  haloEdge: '#8d94a1',
  wireUnknown: '#9aa1ad'
}

const BOARD_DARK: BoardColorSet = {
  ink: '#e6e9ef',
  sheet: '#1a1d22',
  houseFill: '#1e2229',
  pinEdge: '#48525f',
  muted: '#9aa3b2',
  accent: '#7f9be0',
  splice: '#b49ae6',
  dimText: '#c7cdd8',
  freePin: '#5c6675',
  hotFill: '#2c3b57',
  danger: '#ef6b68',
  ok: '#57b96a',
  info: '#f29a3d',
  haloColor: '#1f2430',
  haloEdge: '#6f7a8c',
  wireUnknown: '#8b94a3'
}

const CHROME_LIGHT: ChromeColorSet = {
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
}

const CHROME_DARK: ChromeColorSet = {
  ...CHROME_LIGHT,
  ink: '#e6e9ef',
  muted: '#9aa3b2',
  border: '#3a4454',
  paper: '#1a1d22',
  panel: '#22262d',
  accent: '#8fb1ff'
}

const SCHEMATIC_LIGHT: SchematicColorSet = {
  canvas: '#eef1f5',
  paper: '#fbfcfd',
  panel: '#ffffff',
  panelAlt: '#f4f6fa',
  border: '#d9dee5',
  borderStrong: '#b9c2cf',
  text: '#1f2430',
  muted: '#6b7280',
  faint: '#9aa3b2',
  accent: '#4a69bd',
  accentDeep: '#3b58a5',
  accentSoft: '#e8edf9',
  accentBorder: '#a9bce6',
  wireEdge: 'rgba(31, 36, 48, 0.2)',
  wireFallback: '#7b8794',
  junction: '#6a4bb0',
  warn: '#b26a00',
  warnSoft: '#fff4e5',
  error: '#c62828',
  errorSoft: '#fdeceb',
  ok: '#1f7a3d',
  chipBg: '#eef1f6',
  shadow: 'rgba(31, 36, 48, 0.12)'
}

const SCHEMATIC_DARK: SchematicColorSet = {
  canvas: '#121418',
  paper: '#1c2128',
  panel: '#252c37',
  panelAlt: '#2e3643',
  border: '#586476',
  borderStrong: '#7a889d',
  text: '#f4f6fa',
  // SVG 纸面缩小后小字只有 6–9px，细笔画在深底上会被抗锯齿吃掉；
  // 次要文字也按正文的亮度档给（对比度 > 9:1），不能用界面面板那套 9aa3b2/6d7685。
  muted: '#e0e5ee',
  faint: '#bcc6d6',
  accent: '#a8c3ff',
  accentDeep: '#3a4870',
  accentSoft: '#34446b',
  accentBorder: '#738fc9',
  wireEdge: 'rgba(0, 0, 0, 0.6)',
  wireFallback: '#d0d6e0',
  junction: '#cdb8f7',
  warn: '#ffcb75',
  warnSoft: 'rgba(255, 203, 117, 0.2)',
  error: '#ff9490',
  errorSoft: 'rgba(255, 148, 144, 0.2)',
  ok: '#99ecdf',
  chipBg: '#3a4657',
  shadow: 'rgba(0, 0, 0, 0.5)'
}

export const DEFAULT_DOMAIN_COLORS: DomainColorSettings = {
  wires: {},
  board: { light: BOARD_LIGHT, dark: BOARD_DARK },
  chrome: { light: CHROME_LIGHT, dark: CHROME_DARK },
  schematic: { light: SCHEMATIC_LIGHT, dark: SCHEMATIC_DARK }
}

function cloneRecord<T extends object>(value: T): T {
  return { ...value } as T
}

/** 深拷贝一份默认值，调用方可以放心改。 */
export function cloneDomainDefaults(): DomainColorSettings {
  return {
    wires: {},
    board: {
      light: cloneRecord(BOARD_LIGHT),
      dark: cloneRecord(BOARD_DARK)
    },
    chrome: {
      light: cloneRecord(CHROME_LIGHT),
      dark: cloneRecord(CHROME_DARK)
    },
    schematic: {
      light: cloneRecord(SCHEMATIC_LIGHT),
      dark: cloneRecord(SCHEMATIC_DARK)
    }
  }
}

/** 颜色值的基础校验：只收 hex / rgb / rgba，避免把任意字符串塞进 canvas 或内联样式。 */
export function isValidColor(value: unknown): value is string {
  if (typeof value !== 'string') return false
  const text = value.trim()
  if (!text) return false
  if (/^#([0-9a-f]{3}|[0-9a-f]{4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(text)) return true
  return /^rgba?\(\s*\d{1,3}%?\s*,\s*\d{1,3}%?\s*,\s*\d{1,3}%?\s*(?:,\s*(?:0|1|0?\.\d+)\s*)?\)$/i.test(
    text
  )
}

function pickColor(value: unknown, fallback: string): string {
  return isValidColor(value) ? value.trim() : fallback
}

function normalizeSet<T extends object>(raw: unknown, defaults: T): T {
  const source = raw !== null && typeof raw === 'object' ? (raw as Record<string, unknown>) : {}
  const base = defaults as Record<string, string>
  const out: Record<string, string> = { ...base }
  for (const key of Object.keys(base)) {
    out[key] = pickColor(source[key], base[key])
  }
  return out as T
}

/** 把磁盘上的 / 手改坏的配置归一成完整结构：缺字段补默认，非法色值回落默认。 */
export function normalizeDomainColors(raw: unknown): DomainColorSettings {
  const source = raw !== null && typeof raw === 'object' ? (raw as Record<string, unknown>) : {}
  const defaults = cloneDomainDefaults()
  const wiresSource =
    source.wires !== null && typeof source.wires === 'object'
      ? (source.wires as Record<string, unknown>)
      : {}
  const wires: Record<string, string> = {}
  for (const name of WIRE_COLOR_NAMES) {
    const value = wiresSource[name]
    if (isValidColor(value)) wires[name] = value.trim()
  }
  const pickTheme = (key: 'board' | 'chrome' | 'schematic', theme: ColorThemeKey): unknown => {
    const group = source[key]
    if (group === null || typeof group !== 'object') return undefined
    return (group as Record<string, unknown>)[theme]
  }
  return {
    wires,
    board: {
      light: normalizeSet(pickTheme('board', 'light'), defaults.board.light),
      dark: normalizeSet(pickTheme('board', 'dark'), defaults.board.dark)
    },
    chrome: {
      light: normalizeSet(pickTheme('chrome', 'light'), defaults.chrome.light),
      dark: normalizeSet(pickTheme('chrome', 'dark'), defaults.chrome.dark)
    },
    schematic: {
      light: normalizeSet(pickTheme('schematic', 'light'), defaults.schematic.light),
      dark: normalizeSet(pickTheme('schematic', 'dark'), defaults.schematic.dark)
    }
  }
}