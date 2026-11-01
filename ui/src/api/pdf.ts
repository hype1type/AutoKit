/** PDF 取图接口（对应 carre-tauri 的 commands/pdf.rs）。 */

import { call } from './ipc'

export interface PdfInfo {
  path: string
  pages: number
  lastPage: number
  offset: number
}

export interface PageRect {
  x: number
  y: number
  w: number
  h: number
}

export const pdfOpen = (path: string) => call<PdfInfo>('pdf_open', { path })
export const pdfLast = () => call<string | null>('pdf_last')

/** 渲染某一页 → PNG 字节（二进制 IPC）。 */
export async function pdfRender(path: string, index: number, scale: number): Promise<ArrayBuffer> {
  return await call<ArrayBuffer>('pdf_render', { path, index, scale })
}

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

export const pdfSetOffset = (path: string, offset: number) =>
  call<number>('pdf_set_offset', { path, offset })

export const pdfPageIndex = (pageNo: number, offset: number, pages: number) =>
  call<number | null>('pdf_page_index', { page_no: pageNo, offset, pages })
