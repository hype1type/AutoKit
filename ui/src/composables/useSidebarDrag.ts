//! 侧栏数据页的拖动（指针事件版）。
//!
//! 与 `useEntryDrag` 同一套路数，不引 HTML5 拖放：WebView2 里那套不可靠，
//! 而且元素一旦 `draggable="true"`，它会吃掉 `pointerdown` 之后的指针事件。
//!
//! 落点判定靠 DOM 约定，所以这段能单独测（`tests/sidebarDrag.test.ts`）：
//!
//! - `.sb-group[data-group]` —— 组容器（拖到组标题或空白处 = 放这一组末尾）；
//! - `.sb-item[data-tool]` —— 组里的可拖项（数据页）。
//!
//! 「汽车标准件」组不收数据页：拖上去只亮禁止光标，松手什么都不发生。

import { ref } from 'vue'

export interface SidebarDropTarget {
  groupId: string
  /** 插在这一项前面；`null` = 这一组的末尾。 */
  beforeId: string | null
}

export interface SidebarDragOptions {
  /** 这一项能不能被拖（只有数据页能）。 */
  canDrag: (toolId: string) => boolean
  /** 这一组收不收数据页。 */
  canDropInto: (groupId: string) => boolean
  onDrop: (toolId: string, target: SidebarDropTarget) => void | Promise<void>
}

/** 移动多少像素才算开始拖，避免把点击当成拖动。 */
const THRESHOLD = 5

/** 拖完之后紧跟着的那次 click 要吞掉，否则会顺手把工具打开。 */
const CLICK_QUIET_MS = 120

/** 组里所有项的 id（**排除正在拖的那一项**，否则「拖到自己下面一位」会算错）。 */
function itemIdsIn(groupEl: HTMLElement, selfId: string): string[] {
  return Array.from(groupEl.querySelectorAll<HTMLElement>('.sb-item'))
    .map((el) => el.dataset.tool ?? '')
    .filter((id) => id !== '' && id !== selfId)
}

export function useSidebarDrag(options: SidebarDragOptions) {
  /** 正在拖的工具 id（空串 = 没在拖）。 */
  const dragId = ref('')
  /** 松手会落到哪儿（`null` = 没有落点）。 */
  const dropTarget = ref<SidebarDropTarget | null>(null)
  /** 指针正压在哪个不收数据页的组上（空串 = 没有）。 */
  const blockedGroupId = ref('')

  let suppressClick = false
  let quietTimer: ReturnType<typeof setTimeout> | undefined

  function clickSuppressed(): boolean {
    return suppressClick
  }

  function reset() {
    dragId.value = ''
    dropTarget.value = null
    blockedGroupId.value = ''
  }

  function track(event: PointerEvent, selfId: string) {
    const under = document.elementFromPoint(event.clientX, event.clientY)
    const groupEl = under?.closest('.sb-group') as HTMLElement | null
    const groupId = groupEl?.dataset.group ?? ''
    if (!groupEl || !groupId) {
      dropTarget.value = null
      blockedGroupId.value = ''
      return
    }
    if (!options.canDropInto(groupId)) {
      dropTarget.value = null
      blockedGroupId.value = groupId
      return
    }
    blockedGroupId.value = ''

    const item = under?.closest('.sb-item') as HTMLElement | null
    const overId = item?.dataset.tool ?? ''
    if (!item || !overId || overId === selfId) {
      dropTarget.value = { groupId, beforeId: null }
      return
    }

    const ids = itemIdsIn(groupEl, selfId)
    const at = ids.indexOf(overId)
    const rect = item.getBoundingClientRect()
    const after = event.clientY > rect.top + rect.height / 2
    // 压在项的下半截 = 插到它的**下一个**前面；没有了就是末尾
    const beforeId = after ? (ids[at + 1] ?? null) : overId
    dropTarget.value = { groupId, beforeId }
  }

  function startDrag(toolId: string, event: PointerEvent) {
    if (event.button !== 0 || !options.canDrag(toolId)) return
    const target = event.target as HTMLElement | null
    // 组标题上按下是「折叠/展开」，不是在拖项
    if (target?.closest('.sb-group-head')) return

    const startX = event.clientX
    const startY = event.clientY
    let active = false

    const move = (moveEvent: PointerEvent) => {
      if (!active) {
        const moved =
          Math.abs(moveEvent.clientY - startY) + Math.abs(moveEvent.clientX - startX)
        if (moved < THRESHOLD) return
        active = true
        dragId.value = toolId
      }
      track(moveEvent, toolId)
    }

    const up = async () => {
      window.removeEventListener('pointermove', move)
      window.removeEventListener('pointerup', up)
      if (!active) {
        reset()
        return
      }
      suppressClick = true
      if (quietTimer !== undefined) clearTimeout(quietTimer)
      quietTimer = setTimeout(() => (suppressClick = false), CLICK_QUIET_MS)
      const landed = dropTarget.value
      const refused = blockedGroupId.value !== ''
      reset()
      if (!refused && landed) await options.onDrop(toolId, landed)
    }

    window.addEventListener('pointermove', move)
    window.addEventListener('pointerup', up)
  }

  return { dragId, dropTarget, blockedGroupId, clickSuppressed, startDrag }
}
