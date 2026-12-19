/**
 * 线束图纸的调色板：浅色纸（打印/白天）与深色纸（暗色主题）两套。
 */
export interface BoardPalette {
  /** 主干、汇总线、吊线的墨色。 */
  ink: string
  /** 纸（画布底色、空心环/断口的内芯）。 */
  sheet: string
  /**
   * 护套的底色。比纸亮（浅色纸）/ 亮一档（深色纸），让一件在空处也有个「面」。
   *
   * 孔**不用**这个色：孔是白的（= 纸色），所以孔看起来是挖穿的空腔 —— 这是跑道图形的
   * 关键一笔，孔和护套底一个色就成了一片糊。
   */
  houseFill: string
  /**
   * 母头孔圈的描边色（公头用 `muted`，比它实一档）。
   *
   * 一台上光孔就有八圈，孔边要是和护套外框一个份量，件看起来就是一叠圆环。
   */
  pinEdge: string
  muted: string
  /** 正在看的那一处（分支点、二级环）：强调色。 */
  accent: string
  /** 并接点：紫色实心点。和分支点的空心环、断口的橙色虚线都不同。 */
  splice: string
  /** 段长数字这类「次要但要读」的字。 */
  dimText: string
  /** 空置孔的叉。 */
  freePin: string
  /** 被挑出来的孔（校验提醒聚焦）的孔号块底。 */
  hotFill: string
  danger: string
  ok: string
  info: string
  /**
   * 和纸几乎同色的那一种导线颜色 + 它的描边色（`null` = 这纸上不需要描边）。
   * 浅色纸上是「白」，深色纸上是「黑」。
   */
  halo: { color: string; edge: string } | null
  wire: Record<string, string>
  wireUnknown: string
}

const PALETTE_LIGHT: BoardPalette = {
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
  halo: { color: '#ffffff', edge: '#8d94a1' },
  wire: {
    红: '#d93b30',
    黑: '#1f2430',
    白: '#ffffff',
    蓝: '#1976d2',
    绿: '#2e7d32',
    黄: '#e6a400',
    棕: '#8d6e63',
    灰: '#9aa1ad',
    橙: '#ef6c00',
    紫: '#6a1b9a',
    粉: '#d4518c'
  },
  wireUnknown: '#9aa1ad'
}

/**
 * 深色纸的取值和 `styles/base.css` 的 `--sheet-bg` / `--text` / `--muted` 同一档，别各写一套。
 * 导线只提亮、不改色相：数据说「绿」，看的还是绿，只是亮到黑底上看得见。
 *
 * 边框比 `--border`（#3a4048）亮一档：护套的底色就是纸色，框再和纸一个亮度，
 * 那一排接插件在没有吊线的地方就只剩一团糊 —— 纸深了，框得相应亮。
 */
const PALETTE_DARK: BoardPalette = {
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
  halo: { color: '#1f2430', edge: '#6f7a8c' },
  wire: {
    红: '#ef5a4d',
    黑: '#1f2430',
    白: '#ffffff',
    蓝: '#4c9be8',
    绿: '#4caf50',
    黄: '#f0b429',
    棕: '#a98477',
    灰: '#aab2be',
    橙: '#ff8a3d',
    紫: '#a86bd6',
    粉: '#e87ab0'
  },
  wireUnknown: '#8b94a3'
}

/** 深色主题用哪套颜色。`dark` 未传就是浅色纸（导出永远走浅色纸，见 `BoardCanvas` 的导出）。 */
export function paletteFor(dark: boolean | undefined): BoardPalette {
  return dark === true ? PALETTE_DARK : PALETTE_LIGHT
}
