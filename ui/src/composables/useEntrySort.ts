/**
 * 条目侧栏的排序偏好：「默认顺序」（存储顺序，也就是手工/新建顺序）⇄「按名称」。
 *
 * 单拎出来是因为它跟「分组」是两件事，而且 `useEntryGroups` 已经贴着 300 行上限。
 * 这边的职责只有三条：读回来、切、存住。怎么排是 `ui/groupTree.sortByTitle` 的事。
 *
 * 存 `ui_extra.json` 的 `entrySort:<页名>`（一个字符串）。**按页存**：不同页
 * 想看的东西不一样（结构图那页按名称、台账那页按新建）都能各自生效。
 */
import { ref } from 'vue'

import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { toastError } from '../ui/feedback'
import type { SortMode } from '../ui/groupTree'

export function useEntrySort(key: () => string) {
  const mode = ref<SortMode>('default')

  /**
   * 读偏好。读不到 / 值不认识都算「默认顺序」—— 这个键不存在是正常情况
   * （第一次用），不该弹错，也不该把用户吓一跳。
   */
  async function load() {
    try {
      const saved = await uiExtraGet<string>(key())
      mode.value = saved === 'name' ? 'name' : 'default'
    } catch {
      mode.value = 'default'
    }
  }

  /** 切到指定方式。存盘失败不回滚：这一眼已经按新方式排了，回滚更让人困惑。 */
  async function set(next: SortMode) {
    if (mode.value === next) return
    mode.value = next
    try {
      await uiExtraSet(key(), next)
    } catch (err) {
      toastError(err, '保存排序方式失败')
    }
  }

  /** 默认顺序 ⇄ 按名称（侧栏那个图标按钮调它）。 */
  function toggle() {
    return set(mode.value === 'name' ? 'default' : 'name')
  }

  return { mode, load, set, toggle }
}
