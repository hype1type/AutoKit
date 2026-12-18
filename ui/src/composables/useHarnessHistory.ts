/**
 * 线束检查器（右栏）用的「最近几条历史快照」摘要。
 *
 * 从 `HarnessView` 提出来：那张视图本来就贴着/超过 900 行上限，新功能不许再往里堆。
 * 这里只管读摘要与迟到结果丢弃；完整的列表 / 对比 / 恢复仍然在 `HarnessHistoryDialog`。
 */
import { ref, watch } from 'vue'

import { harnessHistory, type HarnessVersionInfo } from '../api/harness'

export function useHarnessHistory(getId: () => string, dialogOpen: () => boolean) {
  const entries = ref<HarnessVersionInfo[]>([])
  const loading = ref(false)
  let seq = 0

  /**
   * 读最近的历史摘要。读不到就空着 —— 它只是入口，不该因为它挡住打开线束。
   * 请求序号兜底：读完时可能已经换了一条线束，迟到的结果不能贴到新线束上。
   */
  async function load(): Promise<void> {
    const id = getId()
    if (!id) {
      entries.value = []
      return
    }
    const mine = ++seq
    loading.value = true
    try {
      const doc = await harnessHistory(id)
      if (mine === seq) entries.value = doc.entries
    } catch {
      if (mine === seq) entries.value = []
    } finally {
      if (mine === seq) loading.value = false
    }
  }

  function clear(): void {
    seq += 1
    entries.value = []
    loading.value = false
  }

  // 历史弹窗里可能恢复过整束：关掉之后检查器那几条摘要要跟上
  watch(dialogOpen, (open) => {
    if (!open && getId()) void load()
  })

  return { entries, loading, load, clear }
}