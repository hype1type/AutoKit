/**
 * PDF 取图窗口的「这张图挂给谁」：编号 / 名称 / 页次，以及主窗口换编号时的联动。
 *
 * 这个窗口是**独立窗口**（`label = "pdf"`），不读 store、不 import 视图层 ——
 * 编号从 `pdfWindowContext()` 问后端，主窗口换编号时后端广播 `carre:pdf-code`，
 * 收到后重新问一次（名称和页次跟着换）。窗口标题也由前端维护，因为后端在窗口
 * 已经开着时只会广播，不会再设一次。
 *
 * 抽出来的原因不是行数，而是这三件事（问上下文、换编号作废旧框、跳页）原来和
 * 键盘、绘制混在一个 `onMounted` 里，看不出「换编号 = 旧框作废」这条因果关系。
 */
import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

import { pdfWindowContext } from '../api/pdf'
import { isSlot, type SlotName } from '../ui/pdfSlots'

export interface PdfContextDeps {
  status: Ref<string>
  pages: Ref<number>
  /** 手册印的页次（0 = 没录）。由面板持有：`usePdfDocument` 也要读同一个。 */
  pageNo: Ref<number>
  pageLine: () => string
  gotoPage: (index: number) => Promise<void>
  /** 当前页下标（手册页次 → PDF 页，靠它反查）。 */
  pageNoIndexOf: () => Promise<number | null>
  scheduleDraw: () => void
  /** 换编号时作废旧框：框是照着上一份 PDF 框出来的，留着就会挂错。 */
  resetCrops: () => void
  applySlot: (slot: SlotName) => void
}

export function usePdfWindowContext(deps: PdfContextDeps) {
  const code = ref('')
  const name = ref('')

  let unlisten: UnlistenFn | null = null

  async function refresh(): Promise<void> {
    try {
      const context = await pdfWindowContext()
      if (context.code) code.value = context.code
      name.value = context.name
      deps.pageNo.value = context.pageNo
      if (isSlot(context.slot)) deps.applySlot(context.slot)
      // 独立窗口的标题由前端维护：主窗口换编号时后端不会再设一次
      document.title = context.code ? `PDF 取图 · ${context.code}` : 'PDF 取图'
    } catch {
      /* 取不到上下文就先空着：自己开一份 PDF 也照样能框、能挂 */
    }
  }

  /** 主窗口换了编号（窗口已经开着时后端只广播事件，不再建窗口）。 */
  async function applyCode(next: string, nextSlot?: string): Promise<void> {
    const target = next.trim().toUpperCase()
    if (!target && !nextSlot) return
    deps.resetCrops()
    await refresh()
    if (deps.pages.value === 0) {
      deps.status.value = '正在打开 PDF…（加载完会跳到这个编号的页次）'
      return
    }
    await deps.gotoPage((await deps.pageNoIndexOf()) ?? 0)
    deps.status.value = deps.pageLine()
    deps.scheduleDraw()
  }

  onMounted(async () => {
    try {
      unlisten = await listen<{ code?: string; slot?: string }>('carre:pdf-code', (event) => {
        void applyCode(event.payload?.code ?? '', event.payload?.slot)
      })
    } catch {
      /* 事件不可用就只靠窗口标题里的编号 */
    }
  })

  onBeforeUnmount(() => {
    unlisten?.()
    unlisten = null
  })

  return { code, name, refresh, applyCode }
}
