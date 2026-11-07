/**
 * PDF 取图的文案拼装：标题、文件名、状态栏、画布中央提示。
 *
 * 这些字的拼接规则容易被当成"无所谓"，但它们全是要给用户看的判断结果
 * （这页对应手册哪一页？现在是加载中还是渲染中还是没打开？），
 * 而且错了不会有异常、只会显示一句不成立的话。抽成纯函数就能逐条核对。
 */

export interface PageLineInput {
  /** 手册印的页次（0 = 没录）。 */
  pageNo: number
  /** 当前是 PDF 第几页（1-based）。 */
  pdfPage: number
  /** 这份 PDF 记的页码偏移。 */
  offset: number
  /** 总页数（0 = 还不知道）。 */
  pages: number
}

export function signed(value: number): string {
  return value >= 0 ? `+${value}` : `${value}`
}

export function titleText(code: string, name: string): string {
  return name ? `${code} · ${name}` : code || 'PDF 取图'
}

export function fileNameOf(path: string): string {
  if (!path) return '还没有打开 PDF'
  const parts = path.split(/[\\/]/)
  return parts[parts.length - 1] || path
}

/** 状态栏那句「手册 P? = PDF 第 ? 页」。 */
export function pageLineText(input: PageLineInput): string {
  if (input.pageNo > 0) {
    return `手册 P${input.pageNo} → PDF 第 ${input.pdfPage} 页（偏移 ${signed(input.offset)}）`
  }
  const total = input.pages > 0 ? ` / ${input.pages}` : ''
  return `PDF 第 ${input.pdfPage} 页${total} · 这个编号没有页次，自己翻到那页再「对齐」`
}

export interface HintInput {
  /** 渲染 / 打开失败的原文。 */
  error: string
  hasBitmap: boolean
  loading: boolean
  rendering: boolean
  /** 有没有打开过任何 PDF。 */
  hasPath: boolean
  pdfPage: number
}

/** 画布中央压的那句话（有内容就说明现在没图可看）。 */
export function hintText(input: HintInput): string {
  if (input.error) return input.error
  if (input.hasBitmap) return ''
  if (input.loading) return '正在打开 PDF…'
  if (input.rendering) return `正在渲染第 ${input.pdfPage} 页…`
  if (!input.hasPath) return '还没有打开 PDF：点上面「打开 PDF…」选一份标准手册'
  return '还没有页面'
}

export interface NoteInput {
  pdfPage: number
  srcW: number
  srcH: number
  /** 源图 1 像素占几个画布 CSS 像素。 */
  scale: number
  /** 整页适应模式。 */
  fit: boolean
  /** 光标在页面内的比例坐标；不在页面里（或鼠标不在画布上）就是 null。 */
  pointerRatio: { x: number; y: number } | null
}

export function noteText(input: NoteInput): string {
  if (input.srcW <= 0 || input.srcH <= 0) return ''
  // 倍率是「屏幕上 1 个源像素占几个 CSS 像素」，所以竖版手册页整页适应时只有 20%~30%，
  // 那个数才是真实的放大倍数（不是相对整页的 100%）。
  const zoomText = `显示 ${Math.round(input.scale * 100)}%`
  const parts = [`第 ${input.pdfPage} 页 · ${input.srcW}×${input.srcH}`]
  parts.push(input.fit ? `${zoomText}（整页）` : zoomText)
  const p = input.pointerRatio
  if (p && p.x >= 0 && p.x <= 1 && p.y >= 0 && p.y <= 1) {
    parts.push(`页内 ${Math.round(p.x * input.srcW)}, ${Math.round(p.y * input.srcH)}`)
  }
  return parts.join(' · ')
}
