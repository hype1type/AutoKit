/**
 * Android 原生 `<select>` 的系统弹层由 WebView / 系统主题绘制，CSS 改不到：
 * 不同平板上会出现黑底白字、巨大白字列表，和页面里的浅色下拉完全不搭。
 *
 * 这里在捕获阶段拦住原生 select 的点击，用一个页面内的浅色面板显示同样的选项，
 * 选中后写回 `selectedIndex` 并派发标准的 `input` / `change` 事件 —— Vue 的
 * `@change` / `v-model` 原样生效，所有页面的原生下拉一次性统一，不用逐页改组件。
 *
 * 只在 main.ts 的 Android 分支安装；桌面端仍是原生下拉。
 */

export interface SelectMenuAnchor {
  top: number
  bottom: number
  left: number
  width: number
}

export interface SelectMenuViewport {
  width: number
  height: number
}

export interface SelectMenuLayout {
  left: number
  top: number
  width: number
  maxHeight: number
  above: boolean
}

/**
 * 下拉面板的位置与尺寸：优先向下展开，下方不够且上方更宽裕时向上展开；
 * 左右夹在视口内，宽度至少 180px、最多贴到视口边。
 */
export function layoutSelectMenu(
  anchor: SelectMenuAnchor,
  viewport: SelectMenuViewport,
  menuHeight: number,
  margin = 8,
  gap = 4,
  maxPanel = 360
): SelectMenuLayout {
  const width = Math.min(Math.max(anchor.width, 180), Math.max(120, viewport.width - margin * 2))
  const left = Math.min(
    Math.max(margin, anchor.left),
    Math.max(margin, viewport.width - margin - width)
  )
  const below = viewport.height - anchor.bottom - gap - margin
  const above = anchor.top - gap - margin
  const wanted = Math.min(Math.max(menuHeight, 44), maxPanel)
  const openAbove = below < wanted && above > below
  const space = Math.max(44, openAbove ? above : below)
  const maxHeight = Math.min(menuHeight, maxPanel, space)
  const top = openAbove
    ? Math.max(margin, anchor.top - gap - maxHeight)
    : Math.min(anchor.bottom + gap, Math.max(margin, viewport.height - margin - maxHeight))
  return { left, top, width, maxHeight, above: openAbove }
}

const PANEL_CLASS = 'asel-panel'
const MAX_PANEL_HEIGHT = 360

/** 安装 Android 原生 select 的替代表层。返回卸载函数（清理监听与面板）。 */
export function installAndroidSelectMenu(doc: Document): () => void {
  const view = doc.defaultView ?? window
  let panel: HTMLDivElement | null = null
  let currentSelect: HTMLSelectElement | null = null

  function ensurePanel(): HTMLDivElement {
    if (panel) return panel
    panel = doc.createElement('div')
    panel.className = PANEL_CLASS
    panel.setAttribute('role', 'listbox')
    panel.style.display = 'none'
    doc.body.appendChild(panel)
    return panel
  }

  function close(): void {
    if (panel) {
      panel.style.display = 'none'
      panel.replaceChildren()
    }
    currentSelect = null
  }

  function choose(select: HTMLSelectElement, index: number, option: HTMLOptionElement): void {
    if (option.disabled) return
    if (select.selectedIndex !== index) {
      select.selectedIndex = index
      select.dispatchEvent(new Event('input', { bubbles: true }))
      select.dispatchEvent(new Event('change', { bubbles: true }))
    }
    close()
  }

  function open(select: HTMLSelectElement): void {
    close()
    currentSelect = select
    const p = ensurePanel()
    p.replaceChildren()
    let lastGroup: HTMLOptGroupElement | null = null

    Array.from(select.options).forEach((option, index) => {
      const parent = option.parentElement
      const group = parent && parent.tagName === 'OPTGROUP' ? (parent as HTMLOptGroupElement) : null
      if (group && group !== lastGroup) {
        const head = doc.createElement('div')
        head.className = 'asel-group'
        head.textContent = group.label
        p.appendChild(head)
      }
      lastGroup = group

      const item = doc.createElement('button')
      item.type = 'button'
      item.className = 'asel-item'
      item.dataset.index = String(index)
      item.setAttribute('role', 'option')
      const selected = index === select.selectedIndex
      item.setAttribute('aria-selected', selected ? 'true' : 'false')
      if (selected) item.classList.add('selected')
      item.disabled = option.disabled
      item.textContent = (option.textContent ?? '').replace(/\s+/g, ' ').trim() || option.value || '—'
      item.addEventListener('click', (event) => {
        event.preventDefault()
        event.stopPropagation()
        choose(select, index, option)
      })
      p.appendChild(item)
    })

    // 先显示但不可见，量出内容高度后按锚点选上下方向。
    p.style.display = 'block'
    p.style.visibility = 'hidden'
    p.style.left = '0px'
    p.style.top = '0px'
    p.style.width = '180px'
    p.style.maxHeight = `${MAX_PANEL_HEIGHT}px`
    const rect = select.getBoundingClientRect()
    const menuHeight = Math.min(p.scrollHeight, MAX_PANEL_HEIGHT)
    const layout = layoutSelectMenu(
      rect,
      { width: view.innerWidth, height: view.innerHeight },
      menuHeight
    )
    p.style.left = `${layout.left}px`
    p.style.top = `${layout.top}px`
    p.style.width = `${layout.width}px`
    p.style.maxHeight = `${layout.maxHeight}px`
    p.style.visibility = 'visible'

    const active = p.querySelector<HTMLElement>('.asel-item.selected')
    if (active) p.scrollTop = Math.max(0, active.offsetTop - p.clientHeight / 2 + active.offsetHeight / 2)
  }

  function selectOf(target: EventTarget | null): HTMLSelectElement | null {
    const el = target as Element | null
    if (!el || typeof el.closest !== 'function') return null
    const select = el.closest('select') as HTMLSelectElement | null
    if (!select || select.disabled || select.multiple || select.size > 1) return null
    return select
  }

  function onClickCapture(event: Event): void {
    const target = event.target as Node | null
    if (panel && panel.style.display !== 'none' && target && panel.contains(target)) return
    const select = selectOf(event.target)
    if (!select) {
      if (currentSelect) close()
      return
    }
    // 在捕获阶段同时掐掉默认弹层与父级 click（select 可能包在 label 里）。
    event.preventDefault()
    event.stopPropagation()
    if (currentSelect === select && panel && panel.style.display !== 'none') return
    open(select)
  }

  /**
   * 触屏上原生 select 在 `touchstart` / `pointerdown` 就唤起系统弹层，等 click 再
   * preventDefault 已经晚了 —— 系统黑底白字会和我们自绘的浅色面板同时出现。
   * 所以必须在触摸按下阶段就拦住默认行为，并直接打开自绘面板。
   */
  function onTouchStartCapture(event: TouchEvent): void {
    const target = event.target as Node | null
    if (panel && panel.style.display !== 'none' && target && panel.contains(target)) return
    const select = selectOf(event.target)
    if (!select) {
      if (currentSelect) close()
      return
    }
    event.preventDefault()
    event.stopPropagation()
    if (currentSelect === select && panel && panel.style.display !== 'none') {
      close()
      return
    }
    open(select)
  }

  function onPointerDownCapture(event: PointerEvent): void {
    // 触摸由 touchstart 统一处理（pointerdown 先触发，两者只处理一次）；
    // 鼠标 / 触控笔走这里，避免等 click 时原生弹层已经弹出来。
    if (event.pointerType === 'touch') return
    const target = event.target as Node | null
    if (panel && panel.style.display !== 'none' && target && panel.contains(target)) return
    const select = selectOf(event.target)
    if (!select) {
      if (currentSelect) close()
      return
    }
    event.preventDefault()
    event.stopPropagation()
    if (currentSelect === select && panel && panel.style.display !== 'none') {
      close()
      return
    }
    open(select)
  }

  function onScroll(event: Event): void {
    if (!currentSelect) return
    const target = event.target as Node | null
    if (panel && target && panel.contains(target)) return
    close()
  }

  function onResize(): void {
    if (currentSelect) close()
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (event.key === 'Escape' && currentSelect) {
      event.preventDefault()
      close()
    }
  }

  doc.addEventListener('click', onClickCapture, true)
  doc.addEventListener('touchstart', onTouchStartCapture, { capture: true, passive: false })
  doc.addEventListener('pointerdown', onPointerDownCapture, true)
  doc.addEventListener('scroll', onScroll, true)
  view.addEventListener('resize', onResize)
  doc.addEventListener('keydown', onKeyDown, true)

  return () => {
    close()
    doc.removeEventListener('click', onClickCapture, true)
    doc.removeEventListener('touchstart', onTouchStartCapture, true)
    doc.removeEventListener('pointerdown', onPointerDownCapture, true)
    doc.removeEventListener('scroll', onScroll, true)
    view.removeEventListener('resize', onResize)
    doc.removeEventListener('keydown', onKeyDown, true)
    panel?.remove()
    panel = null
  }
}