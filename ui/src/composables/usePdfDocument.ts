/**
 * PDF 文档的「打开 / 渲染 / 翻页 / 页次校准」。
 *
 * 从 `PdfCropPane.vue` 里摘出来的是**和画布无关的那一半**：哪个文件、第几页、
 * 位图是谁、页码偏移多少。剩下的一半（缩放平移、拖框、槽位清单）要读位图和页号，
 * 所以两边通过 `deps` 里那几个 ref 接线，谁都不持有对方的副本。
 *
 * 收进这里的三条规矩：
 *
 * 1. **渲染请求号**：翻页快于渲染完成时，旧结果必须丢掉，否则会把新页覆盖成旧页。
 *    迟到的位图要 `close()`，不然每翻一页漏一张（几十兆一张，翻一会儿就爆）。
 * 2. **换文件 / 换页就作废裁剪框**：框存的是页面比例，是照着上一页框的，
 *    留着就会把 A 的框挂到 B 上。
 * 3. **出错时清掉位图**：旧图留在新页上，用户以为框的位置对，其实裁出来是错的。
 */
import { shallowRef, ref, type Ref } from 'vue'

import { errorText } from '../api/ipc'
import { open } from '@tauri-apps/plugin-dialog'
import { pdfOpen, pdfPageIndex, pdfRender, pdfSetOffset } from '../api/pdf'
import { stageContentUri } from '../api/system'
import { resolvePdfSource } from '../ui/pdfSource'
import { toastError, toastOk } from '../ui/feedback'
import { signed } from '../ui/pdfStatus'

/**
 * 渲染倍率（1 倍 = 72 DPI，2.6 倍 ≈ 187 DPI）。
 *
 * 它同时是**裁剪图的来源分辨率**：技术条件那类小字裁下来还要能看清，低于
 * 2 倍不够用；再高则一次渲染几十兆，翻页会明显卡。后端裁剪用的是同一个倍率，
 * 所以屏幕上这张位图的像素数就是后端要裁的像素数（判断「框太小」用得上）。
 */
const RENDER_SCALE = 2.6

export interface PdfDocumentDeps {
  /** 状态栏文案（和框选那边共用一条）。 */
  status: Ref<string>
  /** 手册印的页次（0 = 没录）。 */
  pageNo: Ref<number>
  /** 换文件 / 换页时把裁剪框清掉（含拖动中的半拉框）。 */
  resetRects: () => void
  /** 换文件 / 换页时重新按「整页」适应。 */
  refit: () => void
  /** 位图换了（含被清掉）之后重画。 */
  scheduleDraw: () => void
  /** 状态栏那句「手册 P? = PDF 第 ? 页」。 */
  pageLine: () => string
  /** 当前文件名（提示里用）。 */
  fileName: () => string
}

export function usePdfDocument(deps: PdfDocumentDeps) {
  const path = ref('')
  const pages = ref(0)
  /** 0-based 页下标（界面上一律 +1 显示）。 */
  const index = ref(0)
  /** 这份 PDF 记的页码偏移：手册页次 = PDF 下标 + 1 + 偏移。 */
  const offset = ref(0)

  const loading = ref(false)
  const rendering = ref(false)
  /** 渲染 / 打开失败的原文；有它时画布中间压一句话。 */
  const errorMessage = ref('')
  /** 当前页的位图（2.6 倍渲染的 PNG 解出来的）。shallowRef：几何计算要跟着它变，但位图本身不该被代理。 */
  const bitmap = shallowRef<ImageBitmap | null>(null)

  /** 渲染请求号：翻页快于渲染完成时，旧结果必须丢掉。 */
  let renderRequest = 0

  async function renderPage(): Promise<void> {
    if (!path.value) return
    const request = renderRequest + 1
    renderRequest = request
    const target = index.value
    rendering.value = true
    try {
      const bytes = await pdfRender(path.value, target, RENDER_SCALE)
      if (request !== renderRequest) return
      const next = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
      if (request !== renderRequest) {
        // 迟到的那张自己还回来，别等 GC（一张几十兆）
        next.close()
        return
      }
      bitmap.value?.close()
      bitmap.value = next
      errorMessage.value = ''
      deps.scheduleDraw()
    } catch (err) {
      if (request !== renderRequest) return
      // 旧页的图不能留在新页上：框是照着新页框的，配旧图会裁错地方
      bitmap.value?.close()
      bitmap.value = null
      errorMessage.value = `第 ${target + 1} 页渲染失败：${errorText(err)}`
      toastError(err, 'PDF 渲染失败')
      deps.scheduleDraw()
    } finally {
      if (request === renderRequest) rendering.value = false
    }
  }

  async function loadPdf(target: string): Promise<void> {
    loading.value = true
    errorMessage.value = ''
    deps.status.value = '正在打开 PDF…'
    try {
      const resolved = await resolvePdfSource(target, stageContentUri)
      const info = await pdfOpen(resolved)
      path.value = info.path
      pages.value = info.pages
      offset.value = info.offset
      // 框是照着上一份 PDF 框的：换文件就作废，别把 A 的框挂到 B 上
      deps.resetRects()
      bitmap.value?.close()
      bitmap.value = null
      // 打开就翻到这个编号的页次（封面 / 目录 / 前言在前面，不跳就得自己翻几十页）
      const targetIndex =
        deps.pageNo.value > 0
          ? await pdfPageIndex(deps.pageNo.value, info.offset, info.pages)
          : null
      index.value = Math.min(
        Math.max(0, targetIndex ?? info.lastPage ?? 0),
        Math.max(0, info.pages - 1)
      )
      deps.refit()
      await renderPage()
      deps.status.value = deps.pageLine()
      toastOk(`已打开 PDF：${deps.fileName()}（${info.pages} 页）`)
    } catch (err) {
      errorMessage.value = `PDF 打不开：${errorText(err)}`
      deps.status.value = '换一份 PDF 试试（点上面「打开 PDF…」）'
      toastError(err, '打开 PDF 失败')
    } finally {
      loading.value = false
    }
  }

  async function pickPdf(): Promise<void> {
    try {
      const picked = await open({
        multiple: false,
        filters: [{ name: 'PDF', extensions: ['pdf'] }]
      })
      if (!picked || Array.isArray(picked)) return
      await loadPdf(picked)
    } catch (err) {
      toastError(err, '打开 PDF 失败')
    }
  }

  async function gotoPage(next: number): Promise<void> {
    if (pages.value === 0) return
    const target = Math.min(Math.max(0, next), pages.value - 1)
    if (target === index.value && bitmap.value) return
    index.value = target
    // 换页重新按「整页」适应：手册是竖版，沿用上一页的缩放常常只看得见半页
    deps.refit()
    errorMessage.value = ''
    deps.status.value = deps.pageLine()
    await renderPage()
  }

  /** 上一页 / 下一页；一次一档的是翻页键，PageUp / PageDown 是一次 5 档。 */
  function go(delta: number): void {
    if (pages.value === 0) return
    void gotoPage(index.value + delta)
  }

  /** 翻到这个编号的页次（手册印的页号 → PDF 下标）。 */
  async function jumpToPageNo(): Promise<void> {
    if (pages.value === 0) {
      deps.status.value = '还没有打开 PDF'
      return
    }
    try {
      const target =
        deps.pageNo.value > 0
          ? await pdfPageIndex(deps.pageNo.value, offset.value, pages.value)
          : null
      if (target === null) {
        deps.status.value = '这个编号没有页次，或者页次落在文件外面'
        return
      }
      await gotoPage(target)
      deps.status.value = deps.pageLine()
    } catch (err) {
      toastError(err, '换算页次失败')
    }
  }

  /** 校准：把当前这一页认作「手册 P{页次}」，以后打开同一份 PDF 自动对上。 */
  async function calibrate(): Promise<void> {
    if (!path.value) {
      deps.status.value = '还没有打开 PDF'
      return
    }
    if (deps.pageNo.value <= 0) {
      deps.status.value = '这个编号没有页次，校准不了（在目录里「编辑条目」补一下页次）'
      return
    }
    try {
      offset.value = await pdfSetOffset(path.value, index.value + 1 - deps.pageNo.value)
      deps.status.value = `已校准：手册 P${deps.pageNo.value} = PDF 第 ${index.value + 1} 页（这份 PDF 以后都按这个偏移）`
      toastOk(`页码偏移已记为 ${signed(offset.value)}`)
    } catch (err) {
      toastError(err, '保存页码偏移失败')
    }
  }

  /** 偏移 ±1：改完顺手跳到「页次」现在指向的那一页，看得出改没改对。 */
  async function nudgeOffset(delta: number): Promise<void> {
    if (!path.value) {
      deps.status.value = '还没有打开 PDF'
      return
    }
    try {
      offset.value = await pdfSetOffset(path.value, offset.value + delta)
      if (deps.pageNo.value <= 0) {
        deps.status.value = `偏移已改成 ${signed(offset.value)}（这个编号没有页次，跳不了）`
        return
      }
      const target = await pdfPageIndex(deps.pageNo.value, offset.value, pages.value)
      if (target === null) {
        deps.status.value = `偏移 ${signed(offset.value)} 时页次 P${deps.pageNo.value} 落在文件外面了（共 ${pages.value} 页）`
        return
      }
      await gotoPage(target)
      deps.status.value = `偏移 ${signed(offset.value)} → 跳到 PDF 第 ${target + 1} 页`
    } catch (err) {
      toastError(err, '调整页码偏移失败')
    }
  }

  /**
   * 「手册页次」对应 PDF 第几页（0-based）；没有页次或者落在文件外时是 null。
   * 主窗口换编号时要靠它跳到新编号那一页。
   */
  async function pageNoIndexOf(): Promise<number | null> {
    if (deps.pageNo.value <= 0) return null
    return pdfPageIndex(deps.pageNo.value, offset.value, pages.value)
  }

  /** 卸载时把位图还回去（ImageBitmap 不归 GC 管）。 */
  function dispose(): void {
    bitmap.value?.close()
    bitmap.value = null
  }

  return {
    path,
    pages,
    index,
    offset,
    loading,
    rendering,
    errorMessage,
    bitmap,
    renderPage,
    loadPdf,
    pickPdf,
    gotoPage,
    go,
    jumpToPageNo,
    calibrate,
    nudgeOffset,
    pageNoIndexOf,
    dispose
  }
}
