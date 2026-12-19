/**
 * 2.7 多页 / 分页出图：把各图页展开成导出清单（纯函数，可单测）。
 *
 * 单页时沿用原文件名（`HX-0101-原理图-图纸`），只有多页才追加 `-P2`，
 * 避免老用户脚本按固定文件名找不到导出件。文件名里 `/ \ : * ? " < > |` 一律替换成 `-`。
 */
import type { DrawingMeta } from './drawingSheet'
import type { BoardPageIndex } from './schematicPaging'
import { pageMetaFor } from './schematicPaging'

export interface PageExportItem {
  /** 空串表示「整束」单页，导出前把工作台切回「全部」。 */
  pageKey: string
  /** 不带扩展名的文件名。 */
  stem: string
  meta: DrawingMeta
}

function safeFilePart(text: string): string {
  return text.replace(/[\\/:*?"<>|]+/g, '-').replace(/^-+|-+$/g, '') || 'page'
}

/** 全部页的导出清单；只有一页时返回单条（`stem` 原样）。 */
export function pageExportItems(
  stem: string,
  index: BoardPageIndex,
  baseMeta: DrawingMeta
): PageExportItem[] {
  if (index.pages.length <= 1) {
    return [{ pageKey: '', stem, meta: { ...baseMeta, ...pageMetaFor(index, '') } }]
  }
  return index.pages.map((page) => ({
    pageKey: page.key,
    stem: `${stem}-${safeFilePart(page.short)}`,
    meta: { ...baseMeta, ...pageMetaFor(index, page.key) }
  }))
}

export function pageExportPath(dir: string, stem: string, ext: 'svg' | 'png'): string {
  const base = dir.replace(/[\\/]+$/, '')
  const sep = base.includes('\\') && !base.includes('/') ? '\\' : '/'
  return `${base}${sep}${stem}.${ext}`
}