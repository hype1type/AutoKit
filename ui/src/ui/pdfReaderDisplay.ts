/**
 * PDF 读图的纯换算：高亮框、坐标文案、小地图、高清层目标与裁剪区域。
 *
 * 这些函数只吃数字和只读数据，不碰组件状态；画布、详情、小地图共用同一份口径。
 */
import type { PdfReaderPage, PdfReaderRect } from '../api/pdf'
import {
  ptToMm,
  tightenShxRect,
  type ReaderCategoryBucket,
  type ReaderOccurrence
} from './pdfReader'

export const READER_ZOOM_MIN = 0.35
export const READER_ZOOM_MAX = 40
export const READER_DETAIL_MIN_ZOOM = 1.35
export const READER_DETAIL_CACHE_MAX = 12
/** 最近打开的 PDF 最多保留多少条。 */
export const READER_RECENT_MAX = 10

export type ReaderMatchFilter = 'all' | 'exact' | 'prefix'

/** 小地图里的一个标记（选中分类的全部出现位置）。 */
export interface ReaderMinimapMarker {
  id: number
  left: string
  top: string
  active: boolean
}

/** 一条文字实际该高亮的框（坐标是页面显示坐标 pt）。 */
export function occurrenceBox(raw: PdfReaderRect, subtype: string): PdfReaderRect {
  // 批注外框带一圈固定留白，Square 批注按文字实际笔画收紧后再往外留一点边。
  if (subtype === 'Square') return tightenShxRect(raw)
  const inset = raw.w * 0.08
  return { x: raw.x + inset, y: raw.y, w: Math.max(0.5, raw.w - inset * 2), h: raw.h }
}

/** 高亮框相对整页图层的百分比样式。 */
export function boxStyleFor(
  meta: PdfReaderPage | null,
  occurrence: ReaderOccurrence
): Record<string, string> {
  if (!meta) return {}
  const r = occurrenceBox(occurrence.item.rect, occurrence.item.subtype)
  const left = Math.max(0, Math.min(100, ((r.x - meta.view.x) / meta.view.w) * 100))
  const top = Math.max(0, Math.min(100, ((r.y - meta.view.y) / meta.view.h) * 100))
  const width = Math.max(0, Math.min(100 - left, (r.w / meta.view.w) * 100))
  const height = Math.max(0, Math.min(100 - top, (r.h / meta.view.h) * 100))
  return {
    left: `${left}%`,
    top: `${top}%`,
    width: `${width}%`,
    height: `${height}%`
  }
}

/** 右侧信息区的框选坐标文案（pt → mm）。 */
export function coordText(occurrence: ReaderOccurrence | null): string {
  if (!occurrence) return '—'
  const r = occurrenceBox(occurrence.item.rect, occurrence.item.subtype)
  const cx = ptToMm(r.x + r.w / 2)
  const cy = ptToMm(r.y + r.h / 2)
  return `X ${cx.toFixed(1)} mm · Y ${cy.toFixed(1)} mm · ${ptToMm(r.w).toFixed(1)} × ${ptToMm(r.h).toFixed(1)} mm`
}

/** 端子规则里的线径（后端存的是 0.01 mm² 整数）。 */
export function ruleWireText(wire?: number | null): string {
  if (typeof wire !== 'number' || !Number.isFinite(wire) || wire <= 0) return '—'
  return `${(wire / 100).toFixed(2)} mm²`
}

/** 一页所有 /Annots 的统计说明（没有 SHX 批注时给用户一个解释）。 */
export function readerAnnotationSummary(meta: PdfReaderPage): string {
  const parts = (meta.annotationSubtypes ?? [])
    .slice(0, 4)
    .map((it) => `${it.subtype} ${it.count}`)
  const total = meta.annotationTotal ?? 0
  if (!total) return '本页没有任何 PDF 批注（/Annots 为空）'
  const detail = parts.length ? `：${parts.join('、')}` : ''
  const more = (meta.annotationSubtypes?.length ?? 0) > 4 ? ' 等' : ''
  return `本页共 ${total} 条 PDF 批注${detail}${more}`
}

export function readerNoTextNotice(meta: PdfReaderPage | null): string {
  if (!meta || meta.texts.length > 0) return ''
  const summary = readerAnnotationSummary(meta)
  if ((meta.annotationTotal ?? 0) > 0) {
    return `${summary}，但没有读到带 SHX / AUTOCAD 标记的 Square / FreeText 文字批注。`
  }
  return summary
}

/** 左侧筛选与线号匹配方式筛选后的分类桶。 */
export function filterReaderBuckets(
  buckets: ReaderCategoryBucket[],
  query: string,
  mode: ReaderMatchFilter
): ReaderCategoryBucket[] {
  const q = query.trim().toLowerCase()
  const mapped = buckets.map((bucket) => {
    const catHit = !!q && bucket.category.name.toLowerCase().includes(q)
    const groups = bucket.groups.filter((g) => {
      if (q && !catHit && !g.text.toLowerCase().includes(q)) return false
      if (mode !== 'all' && g.terminal?.mode !== mode) return false
      return true
    })
    return {
      ...bucket,
      groups,
      total: groups.reduce((n, g) => n + g.occurrences.length, 0)
    }
  })
  return mode === 'all' && !q ? mapped : mapped.filter((bucket) => bucket.groups.length > 0)
}

/** 整页概览图层的尺寸与位置（相对画布视口）。 */
export function layerStyleFor(
  meta: PdfReaderPage | null,
  fitScale: number,
  zoom: number,
  panX: number,
  panY: number,
  viewportW: number,
  viewportH: number
): Record<string, string> {
  if (!meta) return {}
  const scale = fitScale * zoom
  const w = meta.view.w * scale
  const h = meta.view.h * scale
  const left = viewportW / 2 - w / 2 + panX
  const top = viewportH / 2 - h / 2 + panY
  return { left: `${left}px`, top: `${top}px`, width: `${w}px`, height: `${h}px` }
}

/** 高清层在整页概览图层里的位置与尺寸。 */
export function detailStyleFor(
  meta: PdfReaderPage | null,
  detailView: PdfReaderRect | null,
  fitScale: number,
  zoom: number
): Record<string, string> | null {
  if (!meta || !detailView) return null
  const scale = fitScale * zoom
  return {
    left: `${(detailView.x - meta.view.x) * scale}px`,
    top: `${(detailView.y - meta.view.y) * scale}px`,
    width: `${detailView.w * scale}px`,
    height: `${detailView.h * scale}px`
  }
}

/** 小地图里当前视野在整页中的位置（百分比）。 */
export function minimapViewportBox(
  meta: PdfReaderPage | null,
  fitScale: number,
  zoom: number,
  panX: number,
  panY: number,
  viewportW: number,
  viewportH: number
): Record<string, string> | null {
  if (!meta || !meta.view.w || !meta.view.h) return null
  if (viewportW <= 1 || viewportH <= 1) return null
  const scale = fitScale * zoom
  if (!Number.isFinite(scale) || scale <= 0) return null
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const left = viewportW / 2 - dispW / 2 + panX
  const top = viewportH / 2 - dispH / 2 + panY
  const maxX = meta.view.x + meta.view.w
  const maxY = meta.view.y + meta.view.h
  const x0 = Math.max(meta.view.x, meta.view.x + (0 - left) / scale)
  const x1 = Math.min(maxX, meta.view.x + (viewportW - left) / scale)
  const y0 = Math.max(meta.view.y, meta.view.y + (0 - top) / scale)
  const y1 = Math.min(maxY, meta.view.y + (viewportH - top) / scale)
  if (x1 - x0 < 0.1 || y1 - y0 < 0.1) return null
  return {
    left: `${((x0 - meta.view.x) / meta.view.w) * 100}%`,
    top: `${((y0 - meta.view.y) / meta.view.h) * 100}%`,
    width: `${((x1 - x0) / meta.view.w) * 100}%`,
    height: `${((y1 - y0) / meta.view.h) * 100}%`
  }
}

/**
 * 小地图拖动时，指针相对当前视野中心在整页里的偏移（归一化 0–1）。
 * 指针落在当前视野框内时保留抓取偏移，避免一按下视野就跳到手指下；
 * 落在框外时偏移为 0，按点击位置直接居中。
 */
export function minimapGrabOffset(
  meta: PdfReaderPage | null,
  fitScale: number,
  zoom: number,
  viewportW: number,
  viewportH: number,
  panX: number,
  panY: number,
  fx: number,
  fy: number
): { dx: number; dy: number } {
  const none = { dx: 0, dy: 0 }
  if (!meta || !meta.view.w || !meta.view.h) return none
  if (viewportW <= 1 || viewportH <= 1) return none
  const scale = fitScale * zoom
  if (!Number.isFinite(scale) || scale <= 0) return none
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const centerFx = 0.5 - panX / dispW
  const centerFy = 0.5 - panY / dispH
  const halfViewW = viewportW / (2 * dispW)
  const halfViewH = viewportH / (2 * dispH)
  if (Math.abs(fx - centerFx) <= halfViewW && Math.abs(fy - centerFy) <= halfViewH) {
    return { dx: fx - centerFx, dy: fy - centerFy }
  }
  return none
}

/**
 * 把指针在小地图上的比例位置（0–1）换算成新的平移量，
 * 使视野中心落在「指针位置 − 抓取偏移」处。
 */
export function minimapPanForPoint(
  meta: PdfReaderPage | null,
  fitScale: number,
  zoom: number,
  viewportW: number,
  viewportH: number,
  fx: number,
  fy: number,
  grabDx = 0,
  grabDy = 0
): { panX: number; panY: number } | null {
  if (!meta || !meta.view.w || !meta.view.h) return null
  if (viewportW <= 1 || viewportH <= 1) return null
  const scale = fitScale * zoom
  if (!Number.isFinite(scale) || scale <= 0) return null
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const tx = Math.min(1, Math.max(0, fx - grabDx))
  const ty = Math.min(1, Math.max(0, fy - grabDy))
  return {
    panX: dispW * (0.5 - tx),
    panY: dispH * (0.5 - ty)
  }
}

/** 小地图里当前高亮框中心的标记位置（百分比）。 */
export function minimapMarkerPos(
  meta: PdfReaderPage | null,
  occurrence: ReaderOccurrence | null
): { left: string; top: string } | null {
  if (!meta || !occurrence) return null
  const r = occurrenceBox(occurrence.item.rect, occurrence.item.subtype)
  const cx = r.x + r.w / 2
  const cy = r.y + r.h / 2
  return {
    left: `${((cx - meta.view.x) / meta.view.w) * 100}%`,
    top: `${((cy - meta.view.y) / meta.view.h) * 100}%`
  }
}

/** 小型地图里选中文本的全部出现位置：当前项标红，其余用浅色圆点。 */
export function minimapMarkersFor(
  meta: PdfReaderPage | null,
  occurrences: ReaderOccurrence[],
  activeId: number | null
): ReaderMinimapMarker[] {
  if (!meta) return []
  const markers: ReaderMinimapMarker[] = []
  for (const occurrence of occurrences) {
    const pos = minimapMarkerPos(meta, occurrence)
    if (!pos) continue
    markers.push({
      id: occurrence.item.id,
      left: pos.left,
      top: pos.top,
      active: activeId !== null && occurrence.item.id === activeId
    })
  }
  return markers
}

/** 最近打开记录里展示的文件名。 */
export function recentPdfName(path: string): string {
  const parts = path.split(/[\\/]/)
  return parts[parts.length - 1] || path
}

/** 接收本地存储里的最近记录，容错、去重并限制条数。 */
export function normalizeRecentPdfs(raw: unknown, max = READER_RECENT_MAX): string[] {
  if (!Array.isArray(raw)) return []
  const out: string[] = []
  for (const item of raw) {
    if (typeof item !== 'string') continue
    const path = item.trim()
    if (!path || out.includes(path)) continue
    out.push(path)
    if (out.length >= max) break
  }
  return out
}

/** 打开成功后把路径放到最近记录最前面。 */
export function rememberRecentPdf(
  list: string[],
  path: string,
  max = READER_RECENT_MAX
): string[] {
  const clean = path.trim()
  if (!clean) return list.slice(0, max)
  return [clean, ...list.filter((item) => item !== clean)].slice(0, max)
}

/** 从最近记录里移除一条路径。 */
export function removeRecentPdf(list: string[], path: string): string[] {
  return list.filter((item) => item !== path)
}

/** 高清重绘缓存键。 */
export function readerDetailKey(pageIndex: number, rect: PdfReaderRect, targetW: number): string {
  return `${pageIndex}|${rect.x.toFixed(2)}|${rect.y.toFixed(2)}|${rect.w.toFixed(2)}|${rect.h.toFixed(2)}|${targetW}`
}

/** 目标像素宽度，以及它是否真的比整页概览底图更密。 */
export function readerDetailTarget(
  meta: PdfReaderPage,
  rect: PdfReaderRect,
  fitScale: number,
  zoomVal: number,
  basePixelWidth: number,
  dpr: number
): { targetW: number; useful: boolean } {
  const screenW = rect.w * fitScale * zoomVal
  const targetW = Math.max(256, Math.min(4200, Math.round(screenW * dpr)))
  const basePixelsInRect = basePixelWidth * (rect.w / meta.view.w)
  return { targetW, useful: targetW > basePixelsInRect * 1.12 }
}

/** 给定缩放与平移时，屏幕可见区域（带一圈余量）换算成页面显示坐标。 */
export function computeDetailRectFor(
  meta: PdfReaderPage | null,
  zoomVal: number,
  panXVal: number,
  panYVal: number,
  fitScale: number,
  viewportW: number,
  viewportH: number,
  dpr = 1
): PdfReaderRect | null {
  if (!meta || !meta.view.w || !meta.view.h) return null
  if (zoomVal < READER_DETAIL_MIN_ZOOM) return null
  if (viewportW <= 1 || viewportH <= 1) return null
  const scale = fitScale * zoomVal
  if (!Number.isFinite(scale) || scale <= 0) return null
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const left = viewportW / 2 - dispW / 2 + panXVal
  const top = viewportH / 2 - dispH / 2 + panYVal
  const sx0 = Math.max(0, left)
  const sy0 = Math.max(0, top)
  const sx1 = Math.min(viewportW, left + dispW)
  const sy1 = Math.min(viewportH, top + dispH)
  if (sx1 - sx0 < 2 || sy1 - sy0 < 2) return null
  // 多取上下左右各半屏：小幅平移或缩小（最多约 2 倍）时旧高清层仍能盖住整个
  // 视口，不用等防抖重渲染，也不会露出四周被放大的低清底图。
  // 大视口 / 高 DPI 下若两倍会超过后端 4200 长边上限，就把余量收窄到刚好保持 1:1 密度。
  const visW = sx1 - sx0
  const visH = sy1 - sy0
  const visMax = Math.max(visW, visH)
  const maxCss = 4200 / Math.max(1, dpr)
  const padFrac = Math.min(0.5, Math.max(0, (maxCss - visMax) / (2 * visMax)))
  const padX = visW * padFrac
  const padY = visH * padFrac
  const ex0 = Math.max(left, sx0 - padX)
  const ey0 = Math.max(top, sy0 - padY)
  const ex1 = Math.min(left + dispW, sx1 + padX)
  const ey1 = Math.min(top + dispH, sy1 + padY)
  const maxX = meta.view.x + meta.view.w
  const maxY = meta.view.y + meta.view.h
  const x0 = Math.min(maxX, Math.max(meta.view.x, meta.view.x + (ex0 - left) / scale))
  const y0 = Math.min(maxY, Math.max(meta.view.y, meta.view.y + (ey0 - top) / scale))
  const x1 = Math.min(maxX, Math.max(meta.view.x, meta.view.x + (ex1 - left) / scale))
  const y1 = Math.min(maxY, Math.max(meta.view.y, meta.view.y + (ey1 - top) / scale))
  if (x1 - x0 < 1 || y1 - y0 < 1) return null
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

/** 当前高清层是否已经以足够像素密度盖住可见视口（小范围平移就不用重绘）。 */
export function detailCoversViewport(
  meta: PdfReaderPage,
  zoomVal: number,
  detailView: PdfReaderRect | null,
  detailDensity: number,
  fitScale: number,
  viewportW: number,
  viewportH: number,
  panX: number,
  panY: number,
  dpr: number
): boolean {
  if (!detailView || detailDensity <= 0) return false
  if (viewportW <= 1 || viewportH <= 1) return false
  const scale = fitScale * zoomVal
  if (!Number.isFinite(scale) || scale <= 0) return false
  if (detailDensity < fitScale * zoomVal * dpr * 0.98) return false
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const left = viewportW / 2 - dispW / 2 + panX
  const top = viewportH / 2 - dispH / 2 + panY
  const vx0 = Math.max(meta.view.x, meta.view.x + (0 - left) / scale)
  const vx1 = Math.min(meta.view.x + meta.view.w, meta.view.x + (viewportW - left) / scale)
  const vy0 = Math.max(meta.view.y, meta.view.y + (0 - top) / scale)
  const vy1 = Math.min(meta.view.y + meta.view.h, meta.view.y + (viewportH - top) / scale)
  if (vx1 - vx0 < 0.1 || vy1 - vy0 < 0.1) return false
  return (
    vx0 >= detailView.x - 0.5 &&
    vx1 <= detailView.x + detailView.w + 0.5 &&
    vy0 >= detailView.y - 0.5 &&
    vy1 <= detailView.y + detailView.h + 0.5
  )
}
