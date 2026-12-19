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

/** 线色名（中文 / 字母 / `#hex`）→ 可画的颜色；认不出来给中性灰。 */
export function wireColor(name: string | undefined | null): string {
  const key = (name ?? '').trim()
  if (!key) return WIRE_FALLBACK
  if (key.startsWith('#') && (key.length === 4 || key.length === 7)) return key
  return wireColorHex(key) || WIRE_FALLBACK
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