/**
 * 读图整页概览图：打开一页后先渲染一张适应窗口的底图，放大后的清晰度交给高清层。
 * blob URL 的创建与回收都收在这里，换页 / 卸载时一并还回去。
 */
import { ref, type Ref } from 'vue'
import { ElMessage } from 'element-plus'

import { pdfReaderRender, type PdfReaderPage } from '../api/pdf'

export function usePdfReaderPageImage(
  page: Ref<PdfReaderPage | null>,
  filePath: Ref<string>,
  viewportW: Ref<number>,
  viewportH: Ref<number>,
  onRendered: (delay?: number) => void
) {
  const imageUrl = ref('')
  const basePixelWidth = ref(0)
  let imageUrlOwner = ''
  let renderSeq = 0

  function revokeImageUrl(): void {
    if (imageUrlOwner) {
      URL.revokeObjectURL(imageUrlOwner)
      imageUrlOwner = ''
    }
    imageUrl.value = ''
    basePixelWidth.value = 0
  }

  /** 整页概览：分辨率只求适应窗口时清楚，放大后的清晰度交给 detail 重绘。 */
  async function renderPageImage(): Promise<void> {
    const meta = page.value
    const path = filePath.value
    if (!meta || !path) {
      revokeImageUrl()
      return
    }
    const seq = ++renderSeq
    try {
      const dpr = window.devicePixelRatio || 1
      const longSide = Math.max(meta.view.w, meta.view.h)
      const desiredLong = Math.min(
        1800,
        Math.max(1200, Math.max(viewportW.value, viewportH.value, 800) * dpr)
      )
      const targetW = Math.max(120, Math.round((desiredLong * meta.view.w) / longSide))
      const buf = await pdfReaderRender(path, meta.index, meta.view, targetW)
      if (seq !== renderSeq || page.value !== meta || filePath.value !== path) return
      basePixelWidth.value = targetW
      const url = URL.createObjectURL(new Blob([buf], { type: 'image/png' }))
      const old = imageUrlOwner
      imageUrlOwner = url
      imageUrl.value = url
      if (old) URL.revokeObjectURL(old)
      onRendered(0)
    } catch (err) {
      if (seq === renderSeq) {
        ElMessage.error(String(err))
      }
    }
  }

  /** 换 PDF / 卸载：作废还没回来的渲染请求，并释放当前 blob URL。 */
  function dispose(): void {
    renderSeq += 1
    revokeImageUrl()
  }

  return {
    imageUrl,
    basePixelWidth,
    revokeImageUrl,
    renderPageImage,
    dispose
  }
}
