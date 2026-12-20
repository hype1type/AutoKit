/**
 * 条目页 → PDF：**先预览，再决定导不导出**。
 *
 * 分两步：
 *
 * 1. `preview()` —— 把纸面铺到整屏（这一步就是预览本身）。内容对不对、条目漏没漏、
 *    表格是不是被压扁，一眼就能看出来。
 * 2. `exportNow()` —— 用户点了「保存为 PDF…」才弹保存框、才真的落盘。
 *
 * 为什么不再"先问路径再铺纸"：以前点一下菜单就弹保存框，选完路径直接出文件，
 * 用户只能等导完再打开文件才发现排版不对。铺纸这一步本来就有（打印时要它），
 * 现在只是把它挪到前面、停住，等用户点头。
 *
 * 注意预览和实际分页的差别：屏幕上是一张连着的长纸，WebView2 打印时按 A4 断页。
 * 内容、字号、列宽都是准的，**断点由打印引擎决定**，预览里不画分页线（画了也是骗人）。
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
  /** 正在生成 PDF。这期间预览层不许关，也不许重复点。 */
  const busy = ref(false)
  /**
   * 预览侧边栏里勾了「不上纸」的块键。每次重新铺纸都清空（默认全部上纸），
   * 只在这一次预览里生效，不写回模板。
   */
  const hiddenKeys = ref<string[]>([])
  /** 铺纸时算好的默认文件名（`exportNow` 用，不用再问一遍范围）。 */
  let pendingBase = '条目页'
  /** 这一次预览的铺纸参数：侧边栏勾选变化时用它原样重铺（时间戳不跳）。 */
  let pending: {
    payload: PagePayload
    entryId: string | null
    time: string
    current: Entry | null
  } | null = null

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

  /**
   * 第一步：把纸铺出来，停住等用户决定。
   *
   * 返回 `false` 表示没铺（页没加载完 / 没选条目 / 这一页是空的），调用处不用管。
   */
  function preview(scope: PrintScope, entryId = ''): boolean {
    if (sheet.value || busy.value) return false
    const payload = options.payload()
    if (!payload) {
      toastError('这一页还没加载完，稍等一下再导', '导出 PDF 失败')
      return false
    }
    const id = scope === 'entry' ? entryId : null
    if (scope === 'entry' && !id) {
      toastError('先在左边选一条条目', '导出 PDF 失败')
      return false
    }

    // 每次铺纸都从「全部上纸」开始
    hiddenKeys.value = []
    const current = options.current?.() ?? null
    const built = buildPrintSheet(payload, id, stamp(), current, hiddenKeys.value)
    if (built.entries.length === 0) {
      toastError('这一页还没有条目，没什么可导的', '导出 PDF 失败')
      return false
    }

    // 单条导出时页首不写「共 N 条」，文件名也该是那一条的标题
    pendingBase = scope === 'entry' ? built.entries[0]?.title ?? '' : built.pageTitle
    pending = { payload, entryId: id, time: built.time, current }
    sheet.value = built
    return true
  }

  /** 按当前 `hiddenKeys` 重铺纸面。参数用预览时拍下的那份，勾选不会改时间戳/范围。 */
  function rebuild(): void {
    if (!pending) return
    sheet.value = buildPrintSheet(
      pending.payload,
      pending.entryId,
      pending.time,
      pending.current,
      hiddenKeys.value
    )
  }

  /**
   * 侧边栏勾选变化：只改这一次预览的纸面，不动 `pendingBase`、不写盘、不改模板。
   * 传进来的键先排重，避免同一块被重复计数。
   */
  function setHiddenKeys(keys: string[]): void {
    hiddenKeys.value = Array.from(new Set(keys))
    rebuild()
  }

  /**
   * 第二步：确认了才落盘。
   *
   * 用户在保存框点「取消」→ **退回预览**（不收起纸面），可以换个想法再点一次。
   * 生成失败也留在预览里，看完错误提示能直接重试。
   */
  async function exportNow(): Promise<void> {
    if (!sheet.value || busy.value) return
    busy.value = true
    try {
      const path = await saveDialogFn({
        defaultPath: `${safeName(pendingBase)}.pdf`,
        filters: [{ name: 'PDF', extensions: ['pdf'] }]
      })
      if (!path) return

      // 纸面早铺稳了，但表格列宽要等一帧才量准；两帧是保守值，别省
      await nextTick()
      await new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
      })
      await printPagePdf(path)
      toastOk(`已导出 PDF：${path}`)
      // 成功才收纸：失败留着，用户能看清是哪一版出的问题
      sheet.value = null
      pending = null
      hiddenKeys.value = []
    } catch (err) {
      toastError(err, '导出 PDF 失败')
    } finally {
      busy.value = false
    }
  }

  /** 关掉预览（点了「取消」）。生成中不许关，避免留个半截文件。 */
  function close(): void {
    if (busy.value) return
    sheet.value = null
    pending = null
    hiddenKeys.value = []
  }

  return { sheet, busy, hiddenKeys, setHiddenKeys, preview, exportNow, close }
}
