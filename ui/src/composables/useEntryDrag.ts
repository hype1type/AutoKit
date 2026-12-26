//! 侧栏条目的拖动排序 / 拖动归类（指针事件版）。
//!
//! 为什么不用 HTML5 的 `dragstart` / `drop`：
//! 1. WebView2 里那套不可靠；
//! 2. 一旦给行加 `draggable="true"`，它就会吃掉 `pointerdown` 之后的指针事件，
//!    两个机制互相打架 —— 之前组标题上挂的 `@drop` 从来没触发过，原因就是这个。
//!
//! 所以只留指针这一套，**一次拖动管两种落点**：
//!
//! - 压在别的条目行上 → 上下排序
//! - 压在组标题上 → 整条归到那个组
//!
//! 判定完全靠 `document.elementFromPoint` + DOM 上的约定（`.entry[data-id]`、
//! `.group-head[data-group]`），所以这套逻辑跟具体页面无关，可以单独测。

import { ref } from 'vue'

/** 拖动时我们需要的最小条目形状。 */
export interface DraggableEntry {
  id: string
}

export interface EntryDragOptions<E extends DraggableEntry> {
  /** 什么时候不许拖（例如多选模式：拖动会跟框选打架）。 */
  disabled?: () => boolean
  /** 某条现在归在哪个组；空串表示「未分组」。 */
  groupOf: (id: string) => string
  /** 松手时压在组标题上。 */
  onMoveToGroup: (entry: E, group: string) => void | Promise<void>
  /** 松手时压在别的条目上：把 `id` 挪到 `targetId` 前（`after` 为真则后）。 */
  onReorder: (id: string, targetId: string, after: boolean) => void | Promise<void>
}

/** 手指/鼠标要移动多少像素才算「开始拖」，避免把点击误判成拖动。 */
const THRESHOLD = 5

/**
 * 触摸屏上要先按住这么久才进入拖动（长按拖动）：
 * 手指直接划列表是**滚动**，不是拖条目；长按 320ms 后仍未移动才认为想排序。
 */
const TOUCH_HOLD_MS = 320

/** 拖完之后紧接着的那次 click 要吞掉，否则会顺手把条目打开。 */
const CLICK_QUIET_MS = 120

export function useEntryDrag<E extends DraggableEntry>(options: EntryDragOptions<E>) {
  /** 正在拖的那条（空串 = 没在拖）。 */
  const dragId = ref('')
  /** 松手会落到哪一条上。 */
  const dragOverId = ref('')
  /** 落在那一条的后面（否则是前面）。 */
  const dragAfter = ref(false)
  /**
   * 松手会落到哪个组（`null` = 没压在组标题上）。
   *
   * 用 `null` 而不是空串：空串是「未分组」这个**真实存在**的组名，两者必须能区分，
   * 否则拖到「未分组」标题上会被当成「没拖到组上」。
   */
  const dragOverGroup = ref<string | null>(null)

  let suppressClick = false
  let quietTimer: ReturnType<typeof setTimeout> | undefined

  /** 这一次 click 是不是刚拖完的尾巴（是就别打开条目）。 */
  function clickSuppressed(): boolean {
    return suppressClick
  }

  function reset() {
    dragId.value = ''
    dragOverId.value = ''
    dragAfter.value = false
    dragOverGroup.value = null
  }

  /** 指针移到哪儿了：先看组标题，再看条目行，顺带算出落点在行前还是行后。 */
  function track(event: PointerEvent, self: E) {
    const under = document.elementFromPoint(event.clientX, event.clientY)
    // 组标题优先于条目行：压上标题就整条归组，不再算排序落点
    const head = under?.closest('.group-head') as HTMLElement | null
    if (head) {
      dragOverGroup.value = head.dataset.group ?? ''
      dragOverId.value = ''
      return
    }
    dragOverGroup.value = null
    const row = under?.closest('.entry') as HTMLElement | null
    if (!row) return
    const id = row.dataset.id ?? ''
    if (!id || id === self.id) {
      dragOverId.value = ''
      return
    }
    const rect = row.getBoundingClientRect()
    dragOverId.value = id
    dragAfter.value = event.clientY > rect.top + rect.height / 2
  }

  /** 松手：按落点决定是「归组」还是「排序」，也可能两个都做。 */
  async function drop(self: E) {
    const targetId = dragOverId.value
    const after = dragAfter.value
    const group = dragOverGroup.value
    reset()
    if (group !== null) {
      await options.onMoveToGroup(self, group)
      return
    }
    if (!targetId) return
    // 落在别的组的条目上 = 既想进那个组、又想排在那一条旁边。
    // 只排序不改组的话，条目会从眼睛里「消失」（跑到原来的组里重新排），
    // 所以这里先把组跟上。
    const targetGroup = options.groupOf(targetId)
    if (targetGroup !== options.groupOf(self.id)) {
      await options.onMoveToGroup(self, targetGroup)
    }
    await options.onReorder(self.id, targetId, after)
  }

  /**
   * 在条目行上按下指针时调用（模板里是 `@pointerdown="startDrag(entry, $event)"`）。
   *
   * 按下时只是挂监听；真的移动超过阈值才进入拖动状态 —— 不这样的话，
   * 每次点击都会亮起「正在拖」的样式。
   */
  function startDrag(entry: E, event: PointerEvent) {
    if (options.disabled?.()) return
    const target = event.target as HTMLElement | null
    // 复选框、选择框、组标题自己：按在这些地方不是在拖条目
    if (event.button !== 0 || target?.closest('.pick, .el-checkbox, .group-head')) return
    const startX = event.clientX
    const startY = event.clientY
    const touch = event.pointerType === 'touch'
    // 鼠标 / 触控笔可以立刻拖；手指必须先长按，否则和列表滚动打架
    let ready = !touch
    let active = false
    let holdTimer: ReturnType<typeof setTimeout> | undefined
    // 长按进入拖动后，用非 passive 的 touchmove 阻止浏览器接管成滚动
    const blockScroll = (e: TouchEvent) => e.preventDefault()

    const cleanup = () => {
      if (holdTimer !== undefined) clearTimeout(holdTimer)
      holdTimer = undefined
      window.removeEventListener('pointermove', move)
      window.removeEventListener('pointerup', up)
      window.removeEventListener('pointercancel', cancel)
      window.removeEventListener('touchmove', blockScroll)
    }

    const enterDrag = () => {
      ready = true
      active = true
      dragId.value = entry.id
      window.addEventListener('touchmove', blockScroll, { passive: false })
      try {
        navigator.vibrate?.(8)
      } catch {
        /* 没有震动能力不影响拖动 */
      }
    }

    const move = (moveEvent: PointerEvent) => {
      if (!ready) {
        // 长按还没到时间就动了：当成滚动 / 点击，直接放弃这次拖动
        if (Math.abs(moveEvent.clientY - startY) + Math.abs(moveEvent.clientX - startX) >= THRESHOLD) {
          cleanup()
        }
        return
      }
      if (!active) {
        if (Math.abs(moveEvent.clientY - startY) + Math.abs(moveEvent.clientX - startX) < THRESHOLD) {
          return
        }
        active = true
        dragId.value = entry.id
      }
      track(moveEvent, entry)
    }
    const up = async () => {
      cleanup()
      if (!active) {
        reset()
        return
      }
      suppressClick = true
      if (quietTimer !== undefined) clearTimeout(quietTimer)
      quietTimer = setTimeout(() => (suppressClick = false), CLICK_QUIET_MS)
      await drop(entry)
    }
    const cancel = () => {
      cleanup()
      reset()
      active = false
    }
    if (!ready) {
      holdTimer = setTimeout(enterDrag, TOUCH_HOLD_MS)
    }
    window.addEventListener('pointermove', move)
    window.addEventListener('pointerup', up)
    window.addEventListener('pointercancel', cancel)
  }

  return { dragId, dragOverId, dragAfter, dragOverGroup, startDrag, clickSuppressed }
}
