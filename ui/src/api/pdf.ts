/** PDF 取图接口（对应 carre-tauri 的 commands/pdf.rs）。 */

import { call } from './ipc'

export interface PdfInfo {
  path: string
  pages: number
  lastPage: number
  offset: number
}

/** 旧的单框裁剪用的矩形（页面比例 0~1）。 */
export interface PageRect {
  x: number
  y: number
  w: number
  h: number
}

/** 多框挂图里的一块：哪一页 + 页面比例矩形。 */
export interface PdfPageRect extends PageRect {
  /** 0-based 页下标。 */
  page: number
}

/** 一个槽位要挂的那一批框。 */
export interface PdfSlotBatch {
  slot: string
  rects: PdfPageRect[]
}

/** 挂完一个槽位的结果（界面显示「哪个槽位 ← 多大（几块）」）。 */
export interface PdfAttachRow {
  slot: string
  name: string
  width: number
  height: number
  count: number
}

/**
 * 开一个**独立的 PDF 取图窗口**（旧版也是单独一个窗口，不是工具页）。
 *
 * 窗口已经开着时后端只把它叫到前面，并把编号换成本次传的这个。
 */
export const openPdfWindow = (code: string, slot?: string) =>
  call<boolean>('open_pdf_window', { code, slot: slot ?? null })

/** PDF 窗口的初始上下文（窗口刚建好时问一次：挂哪个编号、哪个槽位）。 */
export interface PdfWindowContext {
  code: string
  name: string
  /** 手册上的页次（0 = 没录）。 */
  pageNo: number
  slot: string
}

/**
 * 目录里换了编号：让**已经开着的**取图窗口跟着换页（窗口没开就什么都不做）。
 *
 * 返回 `true` 表示窗口开着并已通知；`false` 表示窗口没开。
 */
export const syncPdfWindow = (code: string, slot?: string) =>
  call<boolean>('pdf_sync_window', { code, slot: slot ?? null })

export const pdfWindowContext = () => call<PdfWindowContext>('pdf_window_context')

export const pdfOpen = (path: string) => call<PdfInfo>('pdf_open', { path })
export const pdfLast = () => call<string | null>('pdf_last')

/** 渲染某一页 → PNG 字节（二进制 IPC）。 */
export async function pdfRender(path: string, index: number, scale: number): Promise<ArrayBuffer> {
  return await call<ArrayBuffer>('pdf_render', { path, index, scale })
}

/** 单框裁剪挂图（保留给旧调用点；多框走 [pdfAttachRects]）。 */
export const pdfCropToSlot = (input: {
  code: string
  slot: string
  path: string
  index: number
  rect: PageRect
  note?: string
}) =>
  call<string>('pdf_crop_to_slot', {
    code: input.code,
    slot: input.slot,
    path: input.path,
    index: input.index,
    rect: input.rect,
    note: input.note ?? null
  })

/**
 * 多框挂图：每个槽位把它的几块**上下拼成一张**再挂（旧版「生成并挂图」）。
 *
 * 同一页只渲染一次；文件名固定 `{编号}-{槽位}-裁剪.png`，重裁就是覆盖上一张。
 */
export const pdfAttachRects = (
  code: string,
  path: string,
  pageNo: number | null,
  batches: PdfSlotBatch[]
) => call<PdfAttachRow[]>('pdf_attach_rects', { code, path, pageNo, batches })

export const pdfSetOffset = (path: string, offset: number) =>
  call<number>('pdf_set_offset', { path, offset })

export const pdfPageIndex = (pageNo: number, offset: number, pages: number) =>
  call<number | null>('pdf_page_index', { pageNo, offset, pages })

// ----------------------------------------------------------------------
// PDF 读图工作台（只读批注 + 自动裁边 + 按区域渲染）
// ----------------------------------------------------------------------

/** 页面显示坐标里的矩形（左上原点，单位 pt）。 */
export interface PdfReaderRect {
  x: number
  y: number
  w: number
  h: number
}

/** 从 SHX 批注里读到的一条文字。 */
export interface PdfReaderText {
  id: number
  text: string
  rect: PdfReaderRect
  rotation: number
  subtype: string
}

/** 按 `/Subtype` 统计的批注数量。 */
export interface PdfReaderAnnotSubtype {
  subtype: string
  count: number
}

/** 一页的读图数据。 */
export interface PdfReaderPage {
  index: number
  width: number
  height: number
  rotation: number
  view: PdfReaderRect
  content: PdfReaderRect
  trimmed: boolean
  texts: PdfReaderText[]
  /** `/Annots` 里的批注总数（含不认识的类型）。 */
  annotationTotal: number
  annotationSubtypes: PdfReaderAnnotSubtype[]
}

export interface PdfReaderOpen {
  path: string
  pages: number
}

/** 打开读图 PDF（只读页数）。 */
export const pdfReaderOpen = (path: string) =>
  call<PdfReaderOpen>('pdf_reader_open', { path })

/** 读某一页的批注和裁边视口（marginMm 省略时后端用 4mm）。 */
export const pdfReaderPage = (path: string, index: number, marginMm?: number) =>
  call<PdfReaderPage>('pdf_reader_page', { path, index, marginMm: marginMm ?? null })

/** 把指定页面区域渲染成 PNG 字节。 */
export async function pdfReaderRender(
  path: string,
  index: number,
  view: PdfReaderRect,
  targetWidth: number
): Promise<ArrayBuffer> {
  return await call<ArrayBuffer>('pdf_reader_render', { path, index, view, targetWidth })
}
