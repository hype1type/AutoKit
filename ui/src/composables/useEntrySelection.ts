/**
 * 条目清单的多选状态（多选模式 / 勾了哪些 / 点一下怎么走）。
 *
 * 从 `PageView.vue` 里提出来。这一块的边界很干净：只认「当前页有哪些条目」、
 * 「现在打开的是哪一条」，剩下全是自己的状态 —— 跟草稿、保存、表格都没关系。
 *
 * 两种点击语义，别混：
 * - 平时点一条 = 打开它（走 `open`，那边负责「存了没」）；
 * - 多选模式下点一条 = 勾选，按住 Shift 是连选（见 `ui/entrySelect.ts`）。
 */
import { computed, ref } from 'vue'

import type { Entry } from '../api/pages'
import { allPicked, pickAll, pickRange, togglePick as flip } from '../ui/entrySelect'

export interface EntrySelectionOptions {
  /** 当前页的条目（按显示顺序）。 */
  entries: () => Entry[]
  /** 现在打开的那一条。Shift 连选的锚点。 */
  activeId: () => string
  /** 刚拖完的那一下 click 要吞掉，否则拖拽结束会顺手把条目打开。 */
  suppressed: () => boolean
  /** 打开某一条（父组件的 `selectEntry`）。 */
  open: (id: string) => void
}

export function useEntrySelection(options: EntrySelectionOptions) {
  const multiMode = ref(false)
  const selected = ref(new Set<string>())

  const ids = () => options.entries().map((entry) => entry.id)

  const allOn = computed(() => allPicked(selected.value, ids()))

  function toggleMulti() {
    multiMode.value = !multiMode.value
    // 退出多选时把勾选清掉：否则下次进来还留着上一次的选中，
    // 而且「删除所选」会在用户看不见勾的情况下删东西
    if (!multiMode.value) selected.value = new Set()
  }

  function togglePick(entry: Entry, on: boolean) {
    selected.value = flip(selected.value, entry.id, on)
  }

  function toggleAll(on: boolean) {
    selected.value = pickAll(ids(), on)
  }

  /** 点条目：多选模式下是勾选（Shift 连选），平时是打开。 */
  function onEntryClick(entry: Entry, event: MouseEvent) {
    if (!multiMode.value) {
      if (!options.suppressed()) options.open(entry.id)
      return
    }
    if (event.shiftKey && options.activeId()) {
      const next = pickRange(selected.value, ids(), options.activeId(), entry.id)
      // `null` = 锚点那一条已经不在列表里了，这次 Shift 没意义，按普通点击走
      if (next) {
        selected.value = next
        return
      }
    }
    togglePick(entry, !selected.value.has(entry.id))
  }

  /** 删完之后收尾：退出多选、清空勾选。 */
  function reset() {
    selected.value = new Set()
    multiMode.value = false
  }

  return { multiMode, selected, allOn, toggleMulti, togglePick, toggleAll, onEntryClick, reset }
}
