import { computed, nextTick, onBeforeUnmount, onMounted, ref, type CSSProperties, type Ref } from 'vue'

/**
 * 悬浮检查器：面板浮在画布上，按住标题栏可拖动到工作区内任意位置，并可隐藏 / 恢复。
 *
 * hostRef 指向铺满画布区域的定位容器（inset:0、pointer-events:none），
 * panelRef 指向真正可交互的面板。位置用相对 host 的 left / top 表示，
 * 并在拖动与工作区尺寸变化时限制在可视范围内。
 */
const EDGE = 8
const HEADER_KEEP = 42

export interface FloatingInspectorRefs {
  hostRef: Ref<HTMLElement | null>
  panelRef: Ref<HTMLElement | null>
}

export interface FloatingInspectorOptions {
  minWidth?: number
  maxWidth?: number
}

export type ResizeSide = 'left' | 'right'

export function useFloatingInspector(refs?: FloatingInspectorRefs, options: FloatingInspectorOptions = {}) {
  const hostRef = refs?.hostRef ?? ref<HTMLElement | null>(null)
  const panelRef = refs?.panelRef ?? ref<HTMLElement | null>(null)
  const hidden = ref(false)
  const dragging = ref(false)
  const resizing = ref(false)
  const pos = ref<{ x: number; y: number } | null>(null)
  const hostSize = ref({ w: 0, h: 0 })
  const width = ref<number | null>(null)
  const minWidth = options.minWidth ?? 260
  const maxWidthLimit = options.maxWidth ?? 760

  function measureHost(): { w: number; h: number } {
    const el = hostRef.value
    const size = { w: el?.clientWidth ?? 0, h: el?.clientHeight ?? 0 }
    hostSize.value = size
    return size
  }

  function clamp(x: number, y: number): { x: number; y: number } {
    const { w, h } = measureHost()
    const panelWidth = panelRef.value?.offsetWidth ?? 0
    const maxX = Math.max(EDGE, w - panelWidth - EDGE)
    const maxY = Math.max(EDGE, h - HEADER_KEEP - EDGE)
    return {
      x: Math.min(Math.max(EDGE, x), maxX),
      y: Math.min(Math.max(EDGE, y), maxY)
    }
  }

  function ensurePosition(): void {
    const { w } = measureHost()
    if (w <= 0) return
    if (pos.value === null) {
      const panelWidth = panelRef.value?.offsetWidth ?? 0
      pos.value = clamp(w - panelWidth - 10, 10)
    } else {
      pos.value = clamp(pos.value.x, pos.value.y)
    }
  }

  let dragStart = { px: 0, py: 0, x: 0, y: 0 }

  function onPointerMove(event: PointerEvent): void {
    if (!dragging.value) return
    pos.value = clamp(
      dragStart.x + event.clientX - dragStart.px,
      dragStart.y + event.clientY - dragStart.py
    )
  }

  function stopDrag(): void {
    if (!dragging.value) return
    dragging.value = false
    window.removeEventListener('pointermove', onPointerMove)
    window.removeEventListener('pointerup', stopDrag)
    window.removeEventListener('pointercancel', stopDrag)
  }

  function startDrag(event: PointerEvent): void {
    if (event.button !== 0 || hidden.value) return
    const target = event.target as HTMLElement | null
    // 标题栏上的按钮等交互控件不触发拖动
    if (target?.closest('button, input, select, textarea, a, [data-no-drag]')) return
    ensurePosition()
    if (!pos.value) return
    dragStart = {
      px: event.clientX,
      py: event.clientY,
      x: pos.value.x,
      y: pos.value.y
    }
    dragging.value = true
    event.preventDefault()
    window.addEventListener('pointermove', onPointerMove)
    window.addEventListener('pointerup', stopDrag)
    window.addEventListener('pointercancel', stopDrag)
  }

  let resizeStart = { px: 0, x: 0, width: 0, side: 'right' as ResizeSide }

  function onResizePointerMove(event: PointerEvent): void {
    if (!resizing.value || !pos.value) return
    const { w } = measureHost()
    const dx = event.clientX - resizeStart.px
    if (resizeStart.side === 'left') {
      // 拖左边：右边界不动，往左拖就是加宽
      const right = resizeStart.x + resizeStart.width
      const limit = Math.max(minWidth, Math.min(maxWidthLimit, w - EDGE * 2, right - EDGE))
      const nextWidth = Math.min(Math.max(minWidth, resizeStart.width - dx), limit)
      const nextX = Math.max(EDGE, right - nextWidth)
      width.value = nextWidth
      pos.value = { x: nextX, y: pos.value.y }
    } else {
      // 拖右边：左边界不动，往右拖就是加宽
      const limit = Math.max(minWidth, Math.min(maxWidthLimit, w - EDGE - resizeStart.x))
      width.value = Math.min(Math.max(minWidth, resizeStart.width + dx), limit)
      pos.value = { x: pos.value.x, y: pos.value.y }
    }
  }

  function stopResize(): void {
    if (!resizing.value) return
    resizing.value = false
    window.removeEventListener('pointermove', onResizePointerMove)
    window.removeEventListener('pointerup', stopResize)
    window.removeEventListener('pointercancel', stopResize)
  }

  function startResize(event: PointerEvent, side: ResizeSide = 'right'): void {
    if (event.button !== 0 || hidden.value) return
    ensurePosition()
    if (!pos.value) return
    const currentWidth = width.value ?? panelRef.value?.offsetWidth ?? minWidth
    width.value = currentWidth
    resizeStart = {
      px: event.clientX,
      x: pos.value.x,
      width: currentWidth,
      side
    }
    resizing.value = true
    event.preventDefault()
    event.stopPropagation()
    window.addEventListener('pointermove', onResizePointerMove)
    window.addEventListener('pointerup', stopResize)
    window.addEventListener('pointercancel', stopResize)
  }

  function hide(): void {
    stopDrag()
    stopResize()
    hidden.value = true
  }

  function show(): void {
    hidden.value = false
    void nextTick(() => ensurePosition())
  }

  const panelStyle = computed<CSSProperties>(() => {
    const style: CSSProperties = {}
    if (width.value !== null) style.width = `${width.value}px`
    if (pos.value) {
      style.left = `${pos.value.x}px`
      style.top = `${pos.value.y}px`
    }
    if (hostSize.value.h > 0) {
      const y = pos.value?.y ?? 10
      style.maxHeight = `${Math.max(140, hostSize.value.h - y - EDGE)}px`
    }
    return style
  })

  function onWindowResize(): void {
    if (!hidden.value) ensurePosition()
  }

  let observer: ResizeObserver | null = null
  onMounted(() => {
    window.addEventListener('resize', onWindowResize)
    void nextTick(() => {
      ensurePosition()
      if (typeof ResizeObserver !== 'undefined' && hostRef.value) {
        observer = new ResizeObserver(() => {
          if (!hidden.value) ensurePosition()
        })
        observer.observe(hostRef.value)
      }
    })
  })

  onBeforeUnmount(() => {
    stopDrag()
    stopResize()
    window.removeEventListener('resize', onWindowResize)
    observer?.disconnect()
    observer = null
  })

  return {
    hidden,
    dragging,
    resizing,
    panelStyle,
    startDrag,
    startResize,
    hide,
    show
  }
}