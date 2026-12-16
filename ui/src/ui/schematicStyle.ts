/**
 * 回路图配色与颜色语义：浅/深两套画布配色、线色名 → 色值、角色 → 公母章。
 */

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

export function schematicPalette(dark: boolean): SchematicPalette {
  if (dark) {
    return {
      dark: true,
      canvas: '#121418',
      paper: '#1a1d22',
      panel: '#20242b',
      panelAlt: '#242932',
      border: '#3a4048',
      borderStrong: '#4b5564',
      text: '#e6e9ef',
      muted: '#9aa3b2',
      faint: '#6d7685',
      accent: '#7f9be0',
      accentDeep: '#35406a',
      accentSoft: '#2a3550',
      accentBorder: '#51699e',
      wireEdge: 'rgba(0, 0, 0, 0.55)',
      wireFallback: '#a8b0be',
      junction: '#f0b35a',
      warn: '#f0b35a',
      warnSoft: 'rgba(240, 179, 90, 0.16)',
      error: '#ef6b68',
      errorSoft: 'rgba(239, 107, 104, 0.16)',
      ok: '#7fd8cb',
      chipBg: '#28303c',
      shadow: 'rgba(0, 0, 0, 0.5)',
      font: "'Microsoft YaHei UI', 'Microsoft YaHei', system-ui, sans-serif",
      mono: "Consolas, 'Courier New', monospace"
    }
  }
  return {
    dark: false,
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
    junction: '#c97a16',
    warn: '#b26a00',
    warnSoft: '#fff4e5',
    error: '#c62828',
    errorSoft: '#fdeceb',
    ok: '#1f7a3d',
    chipBg: '#eef1f6',
    shadow: 'rgba(31, 36, 48, 0.12)',
    font: "'Microsoft YaHei UI', 'Microsoft YaHei', system-ui, sans-serif",
    mono: "Consolas, 'Courier New', monospace"
  }
}

const COLOR_MAP: Record<string, string> = {
  黑: '#1f2430',
  BK: '#1f2430',
  白: '#ffffff',
  W: '#ffffff',
  红: '#d93b30',
  R: '#d93b30',
  绿: '#2e7d32',
  G: '#2e7d32',
  黄: '#e3b505',
  Y: '#e3b505',
  蓝: '#2f6fc4',
  B: '#2f6fc4',
  灰: '#7b8794',
  GR: '#7b8794',
  棕: '#8b5a2b',
  BR: '#8b5a2b',
  橙: '#e8791f',
  O: '#e8791f',
  紫: '#7b4fa0',
  V: '#7b4fa0',
  粉: '#e0699a',
  P: '#e0699a',
  青: '#1a9a9a',
  浅蓝: '#5aa9e6',
  LB: '#5aa9e6',
  深蓝: '#1f4e9c',
  黄绿: '#8ab82f',
  '黄/绿': '#8ab82f',
  YG: '#8ab82f'
}

/** 线色名（中文 / 字母 / `#hex`）→ 可画的颜色；认不出来给中性灰。 */
export function wireColor(name: string | undefined | null): string {
  const key = (name ?? '').trim()
  if (!key) return '#7b8794'
  if (key.startsWith('#') && (key.length === 4 || key.length === 7)) return key
  return COLOR_MAP[key] ?? COLOR_MAP[key.toUpperCase()] ?? '#7b8794'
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