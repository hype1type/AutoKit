/**
 * 线束图纸的调色板：浅色纸（打印/白天）与深色纸（暗色主题）两套。
 *
 * 默认值在 `domainColorDefaults.ts`，设置页改完后这里读到的是当前值；
 * 导线颜色由统一的 `wirePaletteFor` 提供，跟导线表 / 回路图共用一套定义。
 */
import { domainColors, wirePaletteFor } from '../domainColors'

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

/** 深色主题用哪套颜色。`dark` 未传就是浅色纸（导出永远走浅色纸，见 `BoardCanvas` 的导出）。 */
export function paletteFor(dark: boolean | undefined): BoardPalette {
  const theme = dark === true ? 'dark' : 'light'
  const colors = domainColors.board[theme]
  return {
    ink: colors.ink,
    sheet: colors.sheet,
    houseFill: colors.houseFill,
    pinEdge: colors.pinEdge,
    muted: colors.muted,
    accent: colors.accent,
    splice: colors.splice,
    dimText: colors.dimText,
    freePin: colors.freePin,
    hotFill: colors.hotFill,
    danger: colors.danger,
    ok: colors.ok,
    info: colors.info,
    halo: { color: colors.haloColor, edge: colors.haloEdge },
    wire: wirePaletteFor(theme === 'dark'),
    wireUnknown: colors.wireUnknown
  }
}