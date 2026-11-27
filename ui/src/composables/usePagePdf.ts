/**
 * 条目页 → PDF 的编排（菜单项里点一下就走完）。
 *
 * 顺序是刻意的：**先问保存路径，再切打印视图**。反过来的话，用户在保存对话框上
 * 点「取消」，纸面已经铺满了整个屏幕，还得收回去闪一下。
 *
 * 打印视图挂出来以后要等一次绘制再叫后端 —— WebView2 点的时候页面是什么样，
 * PDF 就是什么样；表格刚插进去还没排版就点名，量出来的列宽会是错的。
 */
import { nextTick, ref } from 'vue'
import { save as saveDialogFn } from '@tauri-apps/plugin-dialog'

import type { Entry, PagePayload } from '../api/pages'
import { printPagePdf } from '../api/print'
import { toastError, toastOk } from '../ui/feedback'
import { buildPrintSheet, type PrintSheet } from '../ui/printSheet'

/** 导整页，还是只导当前这一条。 */
export type PrintScope = 'page' | 'entry'

export function usePagePdf(options: {
  payload: () => PagePayload | null
  pageName: () => string
  /** 编辑态手上那份草稿（没保存的改动也要上纸）。 */
  current?: () => Entry | null
}) {
  const sheet = ref<PrintSheet | null>(null)
  const busy = ref(false)

  /** `2026/11/27 17:40` —— 和 core 的 `now_text` 一个写法，纸面上不要两种时间格式。 */
  function stamp(): string {
    const now = new Date()
    const pad = (value: number) => String(value).padStart(2, '0')
    return `${now.getFullYear()}/${now.getMonth() + 1}/${now.getDate()} ${pad(now.getHours())}:${pad(now.getMinutes())}`
  }

  /** 文件名里不能出现的字符（页名 / 条目标题是用户随手起的）。 */
  function safeName(raw: string): string {
    const cleaned = (raw || '').replace(/[\\/:*?"<>|]/g, '_').trim()
    return cleaned || '条目页'
  }

  async function exportPdf(scope: PrintScope, entryId = '') {
    if (busy.value) return
    const payload = options.payload()
    if (!payload) {
      toastError('这一页还没加载完，稍等一下再导', '导出 PDF 失败')
      return
    }
    const id = scope === 'entry' ? entryId : null
    if (scope === 'entry' && !id) {
      toastError('先在左边选一条条目', '导出 PDF 失败')
      return
    }

    const built = buildPrintSheet(payload, id, stamp(), options.current?.() ?? null)
    if (built.entries.length === 0) {
      toastError('这一页还没有条目，没什么可导的', '导出 PDF 失败')
      return
    }

    busy.value = true
    try {
      const base = scope === 'entry' ? built.entries[0]?.title ?? '' : built.pageTitle
      const path = await saveDialogFn({
        defaultPath: `${safeName(base)}.pdf`,
        filters: [{ name: 'PDF', extensions: ['pdf'] }]
      })
      if (!path) return

      sheet.value = built
      await nextTick()
      await new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
      })
      await printPagePdf(path)
      toastOk(`已导出 PDF：${path}`)
    } catch (err) {
      toastError(err, '导出 PDF 失败')
    } finally {
      // 失败也要收纸：留着的话用户会以为卡在打印预览里了
      sheet.value = null
      busy.value = false
    }
  }

  return { sheet, busy, exportPdf }
}
