/**
 * 条目历史的「开弹窗」那点状态。
 *
 * 视图里只留一行调用，是因为 `PageView.vue` 已经贴着 900 行的上限（AGENTS §1.2）：
 * 状态和「还原之后怎么重读」都是可以搬出去的，搬走之后视图里就剩接线。
 *
 * 两个入口：工具栏的「历史」按钮（给当前选中的那条，`pick` 负责取）和条目右键菜单。
 *
 * 注意 `reload` 由调用方给：还原是后端直接写的，**不能**走视图里那个会先
 * `flushDraft` 的 `load()` —— 一 flush 就把刚还原的内容用本地旧草稿盖回去了。
 */
import { ref } from 'vue'

import type { Entry } from '../api/pages'

export function usePageHistory(
  reload: (entryId: string) => Promise<void>,
  pick?: () => Entry | null
) {
  const open = ref(false)
  const entry = ref<Entry | null>(null)

  /** 右键某一项「历史记录…」：记住是哪一条，再开弹窗。 */
  function openFor(target: Entry) {
    entry.value = target
    open.value = true
  }

  /** 工具栏按钮：当前选中的那条（没选中就什么都不做，按钮本身也是灰的）。 */
  function openActive() {
    const target = pick?.() ?? null
    if (target) openFor(target)
  }

  /** 弹窗里点了还原：那块内容已经写回页面，这里重新读一遍并选中它。 */
  async function restored(target: Entry) {
    await reload(target.id)
  }

  return { open, entry, openFor, openActive, restored }
}
