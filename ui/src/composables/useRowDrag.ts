/**
 * 表格行的拖动排序（指针事件）。
 *
 * 为什么不用 HTML5 拖放（`draggable` + `dragstart`）：WebView2 里从 `<tr>` 里的把手
 * 起拖根本触发不了 `dragstart`，实测完全拖不动。所以按住把手 → 跟手找光标下的行 →
 * 松手按那行落位，全程自己算。
 *
 * 从 `TemplateView.vue` 抽出来，块表与列表两处共用；视图只负责「挪完之后写回自己的数组」。
 * 每个实例只管自己那张表 —— 以前两处共用一个 `drag` 状态，拖列表时块表也会跟着高亮。
 */
import { onBeforeUnmount, ref } from 'vue'

/** 拖动状态：`from` 起始行，`over` 现在停在哪一行（都是 -1 = 没在拖）。 */
export interface RowDragState {
  from: number
  over: number
}

export interface RowDragOptions {
  /** 松手落位：把 `from` 那行挪到 `to`。索引都已校验过，直接改数组即可。 */
  onDrop: (from: number, to: number) => void
  /** 现在能不能拖（锁定模板时不能）。 */
  canDrag?: () => boolean
}

/** 光标下的行下标；不在表格行上就是 -1。 */
function rowIndexAt(x: number, y: number): number {
  const element = document.elementFromPoint(x, y)
  const row = element?.closest('tbody tr')
  if (!row || !row.parentElement) return -1
  return Array.from(row.parentElement.querySelectorAll('tr')).indexOf(row as HTMLTableRowElement)
}

export function useRowDrag(options: RowDragOptions) {
  const drag = ref<RowDragState>({ from: -1, over: -1 })

  function onMove(event: PointerEvent) {
    if (drag.value.from < 0) return
    const index = rowIndexAt(event.clientX, event.clientY)
    if (index >= 0 && index !== drag.value.over) drag.value.over = index
  }

  function detach() {
    window.removeEventListener('pointermove', onMove)
    window.removeEventListener('pointerup', onEnd)
  }

  function onEnd(event: PointerEvent) {
    detach()
    const state = drag.value
    drag.value = { from: -1, over: -1 }
    if (state.from < 0) return
    const to = rowIndexAt(event.clientX, event.clientY)
    if (to < 0 || to === state.from) return
    options.onDrop(state.from, to)
  }

  /** 在把手的 `pointerdown` 上调用。 */
  function begin(index: number, event: PointerEvent) {
    if (options.canDrag && !options.canDrag()) return
    event.preventDefault()
    drag.value = { from: index, over: index }
    window.addEventListener('pointermove', onMove)
    // once 只管「正常松手」；中途卸载要靠 detach（否则监听留在 window 上）
    window.addEventListener('pointerup', onEnd, { once: true })
  }

  /**
   * 给 `el-table` 的 `row-class-name` 用：起始行淡下去，落点行标一条线。
   *
   * 起始行先判 —— 拖动时它一直该淡着（`.drag-self`），而不是只在光标还没离开它时
   * 才淡（以前是「`over` 等于这一行才返回」，拖走之后起始行就不淡了）。
   */
  function rowClassOf({ rowIndex }: { rowIndex: number }): string {
    if (drag.value.from < 0) return ''
    if (drag.value.from === rowIndex) return 'drag-self'
    return drag.value.over === rowIndex ? 'drag-over' : ''
  }

  onBeforeUnmount(detach)

  return { drag, begin, rowClassOf }
}
