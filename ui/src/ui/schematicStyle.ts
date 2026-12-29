/**
 * 回路图配色与颜色语义：浅/深两套画布配色、线色名 → 色值、角色 → 公母章。
 *
 * 配色值统一来自 `domainColors.ts`（设置 → 线束颜色可改）；这里只把领域字段
 * 组装成回路图需要的形状，并补上字体常量。
 */
import { domainColors, wireColorHex } from './domainColors'

export interface SchematicPalette {
  dark: boolean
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
  font: string
  mono: string
}

const FONT = "'Microsoft YaHei UI', 'Microsoft YaHei', system-ui, sans-serif"
const MONO = "Consolas, 'Courier New', monospace"

export function schematicPalette(dark: boolean): SchematicPalette {
  const colors = domainColors.schematic[dark ? 'dark' : 'light']
  return {
    dark,
    canvas: colors.canvas,
    paper: colors.paper,
    panel: colors.panel,
    panelAlt: colors.panelAlt,
    border: colors.border,
    borderStrong: colors.borderStrong,
    text: colors.text,
    muted: colors.muted,
    faint: colors.faint,
    accent: colors.accent,
    accentDeep: colors.accentDeep,
    accentSoft: colors.accentSoft,
    accentBorder: colors.accentBorder,
    wireEdge: colors.wireEdge,
    wireFallback: colors.wireFallback,
    junction: colors.junction,
    warn: colors.warn,
    warnSoft: colors.warnSoft,
    error: colors.error,
    errorSoft: colors.errorSoft,
    ok: colors.ok,
    chipBg: colors.chipBg,
    shadow: colors.shadow,
    font: FONT,
    mono: MONO
  }
}

const WIRE_FALLBACK = '#7b8794'

/**
 * 线色名（中文 / 字母 / `#hex`）→ 可画的颜色；认不出来给中性灰。
 * `dark` 为真时走深色纸的提亮默认色（用户自定义色两边通用），否则白/黑线会糊在深色纸上。
 */
export function wireColor(name: string | undefined | null, dark = false): string {
  const key = (name ?? '').trim()
  if (!key) return WIRE_FALLBACK
  if (key.startsWith('#') && (key.length === 4 || key.length === 7)) return key
  return wireColorHex(key, dark) || WIRE_FALLBACK
}

/** 是否纯白线（`#fff` / `#ffffff`）：浅色纸和白底同色，需要靠描边才看得见。 */
export function isWhiteWire(color: string): boolean {
  const c = color.trim().toLowerCase()
  return c === '#fff' || c === '#ffffff'
}

/**
 * 导线底衬（画在线本体下面一层，用来把线从背景/交叉线里托出来）。
 * 浅色纸保持原来的纸色托底；深色纸用 borderStrong 做对比圈，
 * 否则深色纸上的黑线（提亮后接近纸色）和白线都没有轮廓。
 */
export function wireHalo(color: string, p: SchematicPalette, lightFallback?: string): string {
  if (p.dark) return p.borderStrong
  if (isWhiteWire(color)) return p.borderStrong
  return lightFallback ?? p.paper
}

export function colorText(color: string, color2 = ''): string {
  const first = (color || '—').trim()
  const second = color2.trim()
  return second ? `${first}/${second}` : first
}

/** 接插件角色 → 公母章。模型里同时出现过「插头/插座」与「公/母」，都认。 */
export function roleInfo(role: string | undefined): { gender: string; role: string; cls: 'male' | 'female' | 'none' } {
  const raw = (role ?? '').trim()
  if (raw === '插头' || raw === '公' || raw === '公头') return { gender: '公头', role: raw, cls: 'male' }
  if (raw === '插座' || raw === '母' || raw === '母头') return { gender: '母头', role: raw, cls: 'female' }
  return { gender: '无线', role: raw || '未填', cls: 'none' }
}

export function pinKindColor(kind: string, p: SchematicPalette): string {
  if (kind === '电源') return p.warn
  if (kind === '接地') return p.ok
  return p.accent
}

/** 逻辑投影小标 / 路径 chip 的配色：统一从调色板取，不散落在各个 SVG 组件里。 */
export function projectionToneStyle(
  tone: string,
  p: SchematicPalette
): { fill: string; stroke: string; text: string } {
  if (tone === 'dangling') return { fill: p.errorSoft, stroke: p.error, text: p.error }
  if (tone === 'fuse' || tone === 'splice') {
    return { fill: p.warnSoft, stroke: p.warn, text: p.warn }
  }
  if (tone === 'ground') return { fill: p.panelAlt, stroke: p.borderStrong, text: p.text }
  if (tone === 'wire') return { fill: p.panelAlt, stroke: p.border, text: p.text }
  if (tone === 'logical' || tone === 'mate') {
    return { fill: p.chipBg, stroke: p.accentBorder, text: p.accentDeep }
  }
  // port / pin 等默认走主题强调色
  return { fill: p.accentSoft, stroke: p.accentBorder, text: p.accentDeep }
}
