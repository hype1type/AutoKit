/**
 * 「标准件」块右栏那张图：选中哪一件、图从哪来、点开放大。
 *
 * 单独搬出来是因为 `PartsField.vue` 早就过了 600 行的上限（AGENTS §1.2）：
 * 这段只管状态和取图，和块的值（`型号` 行）没有任何关系，挪走不影响别处。
 *
 * `resolveCode` 由调用方给：型号可能是完整件号（`Q3201016`），要先去目录里换成
 * 目录编号（`Q320`）才能问到图。**必须等这一步**，否则拿件号去问图会一张都问不到。
 */
import { onBeforeUnmount, ref, watch } from 'vue'

import { imageBytes, slotImages } from '../api/image'
import { openImageWindow } from '../api/imageWindow'
import { makeBlobUrl, releaseBlobUrl } from '../ui/blobUrl'

export function usePartImage(resolveCode: (model: string) => Promise<string>) {
  /** 当前选中的那一行（型号原文）。 */
  const picked = ref('')
  const imageUrl = ref('')
  /** 这一件挂的全部图（**标准件排第一**：缩略图和大图的起始位置都按它）。 */
  const previewPaths = ref<string[]>([])
  const previewStart = ref(0)
  /** 连续点几行时只认最后一次的图（前面那次晚回来不能盖掉后面的）。 */
  let seq = 0

  watch(picked, (model) => {
    void show(model)
  })

  async function show(model: string) {
    const mine = ++seq
    // 换图前先把上一张的 blob URL 还回去，否则每点一次就漏一份原图
    releaseBlobUrl(imageUrl.value)
    imageUrl.value = ''
    previewPaths.value = []
    previewStart.value = 0
    if (!model) return
    const code = await resolveCode(model)
    if (mine !== seq) return
    try {
      const bundle = await slotImages(code)
      // 标准件提到最前（稳定排序：其余保持后端给的顺序）
      const ordered = bundle.slots
        .filter((slot) => Boolean(slot.path))
        .map((slot, index) => ({ slot, index }))
        .sort((a, b) => {
          if (a.slot.slot === b.slot.slot) return a.index - b.index
          if (a.slot.slot === '标准件') return -1
          if (b.slot.slot === '标准件') return 1
          return a.index - b.index
        })
        .map((item) => item.slot)
      if (mine !== seq) return
      previewPaths.value = ordered.map((slot) => String(slot.path))
      const first = ordered[0]
      if (!first?.path) return
      const bytes = await imageBytes(first.path)
      if (mine !== seq) return
      imageUrl.value = makeBlobUrl(bytes)
    } catch {
      /* 没有标准件图就留空，界面会退化成一句提示 */
    }
  }

  /**
   * 点图放大：开**独立**的大图窗口（和 PDF 取图一个路数）。
   *
   * 不再盖在主窗口上 —— 对位时要一边看主窗口的数据一边看图。
   */
  function openPreview() {
    if (previewPaths.value.length === 0) return
    void openImageWindow(previewPaths.value, previewStart.value, picked.value)
  }

  onBeforeUnmount(() => releaseBlobUrl(imageUrl.value))

  return { picked, imageUrl, previewPaths, previewStart, openPreview }
}
