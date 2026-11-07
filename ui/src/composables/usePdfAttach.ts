/**
 * 「生成并挂图」：把框交给后端合成、挂到编号上、广播给目录窗口。
 *
 * 从 `PdfCropPane.vue` 搬出来的。这一段是**唯一会写盘**的地方，混在视图里时
 * 最怕的是一次改动顺手把「失败要留框」那条丢了 —— 框是照着 PDF 一格格拖出来的，
 * 重来一次几十秒就没了。搬出来以后这条约定写在 `catch` 上，改的人一眼能看见。
 */
import { ref, type Ref } from 'vue'
import { emit } from '@tauri-apps/api/event'

import { errorText } from '../api/ipc'
import { pdfAttachRects } from '../api/pdf'
import { toastError, toastOk } from '../ui/feedback'
import { planBatches, type BatchRect } from '../ui/pdfSlots'

export interface PdfAttachDeps {
  code: Ref<string>
  path: Ref<string>
  /** 手册页次（0 = 没录）。后端拿它校准页码。 */
  pageNo: Ref<number>
  rects: Ref<BatchRect[]>
  /** 状态栏那句话：进度和错误都往这儿写。 */
  status: Ref<string>
  scheduleDraw: () => void
}

export function usePdfAttach(deps: PdfAttachDeps) {
  const attaching = ref(false)

  /**
   * 按槽位分组交给后端 —— 同一槽位的几块在那边上下拼成一张图，
   * 文件名固定 `{编号}-{槽位}-裁剪.png`，重裁就是覆盖上一张。
   */
  async function attach(): Promise<void> {
    if (attaching.value) return
    if (!deps.path.value) {
      deps.status.value = '还没有打开 PDF：点上面「打开 PDF…」选一份标准手册'
      return
    }
    if (deps.rects.value.length === 0) {
      deps.status.value = '还没有框任何区域：在页面上拖一下'
      return
    }
    if (!deps.code.value) {
      deps.status.value = '编号是空的，不知道挂给谁'
      return
    }
    attaching.value = true
    deps.status.value = `正在合成 ${deps.rects.value.length} 块…`
    try {
      const batches = planBatches(deps.rects.value)
      const rows = await pdfAttachRects(
        deps.code.value,
        deps.path.value,
        deps.pageNo.value > 0 ? deps.pageNo.value : null,
        batches
      )
      deps.rects.value = []
      deps.scheduleDraw()
      deps.status.value = `已挂上：${rows
        .map((row) => `${row.slot} ← ${row.width}×${row.height}（${row.count} 块）`)
        .join(' · ')}`
      toastOk(`已挂上：${rows.map((row) => row.slot).join('、')}`)
      // 广播给目录窗口，它收到后重新读这一条的挂图状态（同页的组员也一起更新）。
      // 广播失败不影响结果：图已经挂上去了，别把成功报成失败。
      for (const row of rows) {
        try {
          await emit('carre:image-attached', { code: deps.code.value, slot: row.slot })
        } catch {
          /* 事件通道不可用就算了 */
        }
      }
    } catch (err) {
      // 失败时框必须留着：重新框一遍几十秒就没了
      deps.status.value = `挂图失败：${errorText(err)}（框还留着，可以再试一次）`
      toastError(err, '生成并挂图失败')
    } finally {
      attaching.value = false
    }
  }

  return { attaching, attach }
}
