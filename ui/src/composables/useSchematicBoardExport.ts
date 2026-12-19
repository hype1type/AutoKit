/**
 * 原理图工作台导出（含 2.7 多页 / 分页出图）。
 *
 * 从 `SchematicBoardWorkbench.vue` 抽出的有副作用的一段：序列化 SVG、补图框、
 * 循环切页写文件。组件只传 getter（§1.5），不复制组件的版面状态。
 */
import { nextTick, ref } from 'vue'
import { ElMessage } from 'element-plus'

import type { BoardView } from '../ui/schematicBoard'
import type { DrawingMeta } from '../ui/drawingSheet'
import type { BoardPageIndex } from '../ui/schematicPaging'
import { pageExportItems, pageExportPath } from '../ui/schematicPageExport'
import {
  exportSchematicPng,
  exportSchematicPngTo,
  exportSchematicSvg,
  pickExportDirectory,
  schematicSvgMarkup,
  withDrawingFrame
} from '../ui/schematicExport'
import { writeTextFile } from '../api/system'

export interface BoardExportOptions {
  svg: () => SVGSVGElement | null
  bounds: () => { width: number; height: number }
  view: () => BoardView
  pageIndex: () => BoardPageIndex
  activePage: () => string
  setPage: (key: string) => void
  baseMeta: () => DrawingMeta
  stem: () => string
}

export function useSchematicBoardExport(opts: BoardExportOptions) {
  const exporting = ref(false)

  async function snapshot(pageKey: string, meta: DrawingMeta): Promise<{ markup: string; width: number; height: number }> {
    opts.setPage(pageKey)
    await nextTick()
    const svg = opts.svg()
    if (!svg) throw new Error('画布还没准备好')
    const { width, height } = opts.bounds()
    let markup = schematicSvgMarkup(svg, width, height)
    let outW = width
    let outH = height
    // 模块 / 泳道视图屏幕上不放图框（会挡节点），但导出件必须带标题栏与图例（1.1 / 1.3）
    if (opts.view() !== 'sheet') {
      const framed = withDrawingFrame(markup, outW, outH, meta)
      markup = framed.markup
      outW = framed.width
      outH = framed.height
    }
    return { markup, width: outW, height: outH }
  }

  async function exportFile(kind: 'svg' | 'png'): Promise<void> {
    if (!opts.svg()) return
    exporting.value = true
    await nextTick()
    try {
      const pageKey = opts.activePage()
      const matched = pageExportItems(opts.stem(), opts.pageIndex(), opts.baseMeta()).find(
        (item) => item.pageKey === pageKey
      )
      const meta = matched?.meta ?? {
        ...opts.baseMeta(),
        page: 1,
        pages: opts.pageIndex().pages.length
      }
      const snap = await snapshot(pageKey, meta)
      const stem = matched?.stem ?? opts.stem()
      if (kind === 'svg') {
        const path = await exportSchematicSvg(snap.markup, stem)
        if (path) ElMessage.success('SVG 已导出')
      } else {
        const res = await exportSchematicPng(snap.markup, stem, snap.width, snap.height)
        if (res) ElMessage.success(`PNG 已导出（${res.bytes} 字节）`)
      }
    } catch (error) {
      ElMessage.error(error instanceof Error ? error.message : String(error))
    } finally {
      exporting.value = false
    }
  }

  /** 2.7：选一个文件夹，按图页逐张导出（每页切页 → 序列化 → 写盘），完成后切回原页。 */
  async function exportPages(kind: 'svg' | 'png'): Promise<void> {
    if (!opts.svg()) return
    const items = pageExportItems(opts.stem(), opts.pageIndex(), opts.baseMeta())
    if (items.length <= 1) {
      await exportFile(kind)
      return
    }
    const dir = await pickExportDirectory()
    if (!dir) return
    const previous = opts.activePage()
    exporting.value = true
    await nextTick()
    try {
      let done = 0
      for (const item of items) {
        const snap = await snapshot(item.pageKey, item.meta)
        const path = pageExportPath(dir, item.stem, kind)
        if (kind === 'svg') await writeTextFile(path, snap.markup)
        else await exportSchematicPngTo(snap.markup, path, snap.width, snap.height)
        done += 1
      }
      ElMessage.success(`已导出 ${done} 张图页到所选文件夹`)
    } catch (error) {
      ElMessage.error(error instanceof Error ? error.message : String(error))
    } finally {
      opts.setPage(previous)
      exporting.value = false
      await nextTick()
    }
  }

  return { exporting, exportFile, exportPages }
}