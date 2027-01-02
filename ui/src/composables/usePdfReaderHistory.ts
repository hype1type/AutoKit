/**
 * 读图 · 最近打开的 PDF 历史。
 *
 * 路径按本机保存（`ui_extra.json`），因为 Windows / Android 的路径互不相通；
 * 历史读取失败或存储不可用都不能挡住正常读图。
 */
import { onBeforeUnmount, onMounted, ref } from 'vue'

import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import {
  normalizeRecentPdfs,
  rememberRecentPdf,
  removeRecentPdf
} from '../ui/pdfReaderDisplay'

const RECENT_KEY = 'pdfReaderRecentPdfs'

export function usePdfReaderHistory() {
  const recentPdfs = ref<string[]>([])
  let disposed = false

  function persist(list: string[]): void {
    void uiExtraSet(RECENT_KEY, list).catch(() => undefined)
  }

  onMounted(async () => {
    try {
      const raw = await uiExtraGet<unknown>(RECENT_KEY)
      if (disposed) return
      // 加载完成前用户可能已经打开了新文件：把本次打开的排到最前面
      let merged = normalizeRecentPdfs(raw)
      for (let i = recentPdfs.value.length - 1; i >= 0; i -= 1) {
        merged = rememberRecentPdf(merged, recentPdfs.value[i])
      }
      const hadBefore = recentPdfs.value.length > 0
      recentPdfs.value = merged
      if (hadBefore && merged.length) persist(merged)
    } catch {
      /* 读不到历史就当作空列表 */
    }
  })

  onBeforeUnmount(() => {
    disposed = true
  })

  function rememberPdf(path: string): void {
    const next = rememberRecentPdf(recentPdfs.value, path)
    if (next.length === recentPdfs.value.length && next.every((p, i) => p === recentPdfs.value[i])) {
      return
    }
    recentPdfs.value = next
    persist(next)
  }

  function removePdf(path: string): void {
    const next = removeRecentPdf(recentPdfs.value, path)
    if (next.length === recentPdfs.value.length) return
    recentPdfs.value = next
    persist(next)
  }

  function clearPdfs(): void {
    if (!recentPdfs.value.length) return
    recentPdfs.value = []
    persist([])
  }

  return {
    recentPdfs,
    rememberPdf,
    removePdf,
    clearPdfs
  }
}
