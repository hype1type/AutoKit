/**
 * 读图整页概览图：打开一页后先渲染一张适应窗口的底图，放大后的清晰度交给高清层。
 * blob URL 的创建与回收都收在这里，换页 / 卸载时一并还回去。
 */
import { ref, shallowRef, type Ref } from 'vue'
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
  /** 画布直接绘制用的已解码位图；和 imageUrl 用的是同一张概览图。 */
  const imageBitmap = shallowRef<ImageBitmap | null>(null)
  const basePixelWidth = ref(0)
  let imageUrlOwner = ''
  let renderSeq = 0

  function revokeImageUrl(): void {
    if (imageUrlOwner) {
      URL.revokeObjectURL(imageUrlOwner)
      imageUrlOwner = ''
    }
    imageUrl.value = ''
    const oldBitmap = imageBitmap.value
    imageBitmap.value = null
    if (oldBitmap) oldBitmap.close()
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
      const blob = new Blob([buf], { type: 'image/png' })
      const bitmap = await createImageBitmap(blob)
      if (seq !== renderSeq || page.value !== meta || filePath.value !== path) {
        bitmap.close()
        return
      }
      basePixelWidth.value = targetW
      const url = URL.createObjectURL(blob)
      const old = imageUrlOwner
      const oldBitmap = imageBitmap.value
      imageUrlOwner = url
      imageUrl.value = url
      imageBitmap.value = bitmap
      if (old) URL.revokeObjectURL(old)
      if (oldBitmap) oldBitmap.close()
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
    imageBitmap,
    basePixelWidth,
    revokeImageUrl,
    renderPageImage,
    dispose
  }
}
