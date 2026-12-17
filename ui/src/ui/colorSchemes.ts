/**
 * 界面配色方案（与 tokens.css 里的 `data-scheme` 规则一一对应）。
 *
 * 只放元数据（名称 / 展示色 / 缩略图色），真正的颜色值写在 `styles/tokens.css`：
 * 那里才是全应用唯一来源，这里抄一份只用于设置页卡片展示。
 */

export type ColorSchemeId = 'blue' | 'teal' | 'purple' | 'amber' | 'green' | 'slate'

export interface ColorSchemeOption {
  id: ColorSchemeId
  name: string
  tag: string
  code: string
  /** 卡片底部的四个小圆点：强调色 / 浅底 / 次浅底 / 页面底 */
  swatches: [string, string, string, string]
  /** 卡片上半部分的迷你界面缩略图 */
  thumb: {
    bg: string
    side: string
    surface: string
    line: string
    accent: string
    soft: string
  }
}

export const DEFAULT_COLOR_SCHEME: ColorSchemeId = 'blue'

export const COLOR_SCHEMES: ColorSchemeOption[] = [
  {
    id: 'blue',
    name: '经典钴蓝',
    tag: '默认',
    code: '#4A69BD',
    swatches: ['#4a69bd', '#e8edf9', '#eef2fb', '#f5f6f8'],
    thumb: { bg: '#f1f3f7', side: '#ffffff', surface: '#ffffff', line: '#e2e6ec', accent: '#4a69bd', soft: '#e8edf9' }
  },
  {
    id: 'teal',
    name: '松石青',
    tag: '冷静',
    code: '#1F8079',
    swatches: ['#1f8079', '#e2f2f0', '#edf8f6', '#f4f7f7'],
    thumb: { bg: '#eef4f3', side: '#ffffff', surface: '#ffffff', line: '#dfe9e7', accent: '#1f8079', soft: '#e2f2f0' }
  },
  {
    id: 'purple',
    name: '黛紫',
    tag: '柔和',
    code: '#7357C2',
    swatches: ['#7357c2', '#eee9fa', '#f5f2fc', '#f6f5f8'],
    thumb: { bg: '#f2f0f8', side: '#ffffff', surface: '#ffffff', line: '#e6e2ef', accent: '#7357c2', soft: '#eee9fa' }
  },
  {
    id: 'amber',
    name: '暖琥珀',
    tag: '温和',
    code: '#B06A2C',
    swatches: ['#b06a2c', '#fbeee2', '#fdf5ed', '#f8f6f3'],
    thumb: { bg: '#f7f2ec', side: '#ffffff', surface: '#ffffff', line: '#ece3d8', accent: '#b06a2c', soft: '#fbeee2' }
  },
  {
    id: 'green',
    name: '松叶绿',
    tag: '护眼',
    code: '#2F7D54',
    swatches: ['#2f7d54', '#e6f3eb', '#eff8f2', '#f3f7f4'],
    thumb: { bg: '#eef5f0', side: '#ffffff', surface: '#ffffff', line: '#deebe2', accent: '#2f7d54', soft: '#e6f3eb' }
  },
  {
    id: 'slate',
    name: '墨石蓝灰',
    tag: '中性',
    code: '#3F566E',
    swatches: ['#3f566e', '#e8eef4', '#f0f4f8', '#f5f6f8'],
    thumb: { bg: '#eef1f5', side: '#ffffff', surface: '#ffffff', line: '#e0e5eb', accent: '#3f566e', soft: '#e8eef4' }
  }
]

/** 认不出的值（老配置 / 手改坏）一律回到默认蓝，绝不把界面卡成无色。 */
export function normalizeColorScheme(value: unknown): ColorSchemeId {
  if (typeof value === 'string') {
    const id = value.trim().toLowerCase()
    if (COLOR_SCHEMES.some((item) => item.id === id)) return id as ColorSchemeId
  }
  return DEFAULT_COLOR_SCHEME
}

export function schemeById(value: unknown): ColorSchemeOption {
  const id = normalizeColorScheme(value)
  return COLOR_SCHEMES.find((item) => item.id === id) ?? COLOR_SCHEMES[0]
}

/** 给配色卡片注入的 CSS 变量（缩略图用固定色，不随当前主题变化）。 */
export function schemeCardStyle(option: ColorSchemeOption): Record<string, string> {
  const [accent, soft] = option.swatches
  const t = option.thumb
  return {
    '--sc-accent': accent,
    '--sc-soft': soft,
    '--sc-border': `${accent}66`,
    '--sc-ring': `${accent}2e`,
    '--sc-bg': t.bg,
    '--sc-side': t.side,
    '--sc-surface': t.surface,
    '--sc-line': t.line
  }
}