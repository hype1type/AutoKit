/**
 * 触摸交互基础设施（Android 平板）。
 *
 * 桌面上大量操作挂在 `contextmenu`（右键）上：原理图节点 / 空白处、线束图节点 /
 * 边 / 导线、数据页条目、标准件行。平板没有右键，所以这里把「长按不动」合成为
 * 一次 `contextmenu` 事件派发到指下的元素上 —— 各处的 `@contextmenu` 处理器
 * 原样生效，不需要每个菜单再各写一套备用入口。
 *
 * 同时拦截 Android WebView 自己派发的原生 `contextmenu`（触摸期间未被我们标记的事件），
 * 避免和合成事件重复弹两次，也顺带压掉系统长按菜单。
 */

export const ANDROID_CLASS = 'is-android'
export const LONG_PRESS_MS = 480
/** 手指抖动容忍半径（px）：超过它就认为是在滑动，不是长按。 */
export const LONG_PRESS_TOLERANCE = 12

/** 输入框里长按要留给「选择文字 / 粘贴」，不能抢去当右键菜单。 */
export function isEditableElement(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (!el || typeof el.tagName !== 'string') return false
  const tag = el.tagName
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true
  return el.isContentEditable === true
}

/**
 * 明确允许选择 / 复制的文本区（`.selectable`）：长按交给系统选字与复制，
 * 不要合成业务右键菜单 —— 否则解析结果、检查器字段永远只能弹菜单、选不了字。
 */
export function isSelectableTextElement(target: EventTarget | null): boolean {
  const el = target as Element | null
  if (!el || typeof el.closest !== 'function') return false
  return el.closest('.selectable') !== null
}

/** 按下后是否已经移出长按容忍半径。 */
export function movedBeyondTapTolerance(
  startX: number,
  startY: number,
  x: number,
  y: number,
  tolerance = LONG_PRESS_TOLERANCE
): boolean {
  const dx = x - startX
  const dy = y - startY
  return dx * dx + dy * dy > tolerance * tolerance
}

/** 给 `<html>` 打 Android 标记，样式里用 `html.is-android ...` 覆盖触摸设备规则。 */
export function markAndroidDocument(doc: Document, android: boolean): void {
  doc.documentElement.classList.toggle(ANDROID_CLASS, android)
}

export interface LongPressContextMenuOptions {
  longPressMs?: number
  tolerance?: number
  now?: () => number
  /** 长按触发时的轻震动（毫秒），不传则用 navigator.vibrate（若存在）。 */
  vibrate?: (ms: number) => void
}

interface PressState {
  pointerId: number
  x: number
  y: number
  target: EventTarget | null
  timer: number
}

/**
 * 安装长按合成右键菜单。返回卸载函数。
 *
 * - 只认 `pointerType === 'touch'` 的主指针；鼠标 / 触控笔保持原生右键。
 * - 按下后移动超过容忍半径、或提前抬手 / 被系统取消，都会取消长按。
 * - 触发后短暂吞掉随后的 `click`，避免菜单弹出的同时把底下的节点又点了一次。
 */
export function installLongPressContextMenu(
  doc: Document,
  options: LongPressContextMenuOptions = {}
): () => void {
  const view = doc.defaultView ?? window
  const longPressMs = options.longPressMs ?? LONG_PRESS_MS
  const tolerance = options.tolerance ?? LONG_PRESS_TOLERANCE
  const now = options.now ?? (() => Date.now())
  const vibrate =
    options.vibrate ??
    ((ms: number) => {
      try {
        if (typeof navigator !== 'undefined' && typeof navigator.vibrate === 'function') {
          navigator.vibrate(ms)
        }
      } catch {
        /* 没有震动能力（或 WebView 禁止）不影响菜单 */
      }
    })

  let press: PressState | null = null
  let suppressClickUntil = 0
  /** 最近一次 pointerdown 的指针类型：外接鼠标右键不能被当成触摸长按拦掉。 */
  let lastPointerType = ''
  /** 已经弹出菜单的那根手指：它抬起（哪怕按住很久）后仍要吞掉随之而来的 click。 */
  let longPressPointerId: number | null = null
  /** 自己派发的合成右键：捕获阶段要放行给业务处理器，不能和 WebView 原生右键混为一谈。 */
  const syntheticMenus = new WeakSet<Event>()

  function cancelPress(): void {
    if (!press) return
    view.clearTimeout(press.timer)
    press = null
  }

  function fire(): void {
    const active = press
    press = null
    if (!active) return
    const under = doc.elementFromPoint ? doc.elementFromPoint(active.x, active.y) : null
    const target = under ?? (active.target as Element | null)
    if (!target) return
    suppressClickUntil = now() + 500
    longPressPointerId = active.pointerId
    vibrate(8)
    const event = new MouseEvent('contextmenu', {
      bubbles: true,
      cancelable: true,
      clientX: active.x,
      clientY: active.y,
      button: 2,
      buttons: 2
    })
    syntheticMenus.add(event)
    target.dispatchEvent(event)
  }

  function onPointerDown(event: Event): void {
    const e = event as PointerEvent
    lastPointerType = e.pointerType || ''
    // 新手指落下（比如双指捏合的第三指）别把上一根长按手指的待吞 click 状态漏掉
    if (longPressPointerId !== null && e.pointerType !== 'touch') longPressPointerId = null
    if (e.pointerType !== 'touch') return
    // 双指捏合的第二根手指一落下就取消长按计时：否则第一根手指停住超过 480ms 会被误触发成右键菜单
    if (e.isPrimary === false) {
      cancelPress()
      return
    }
    cancelPress()
    if (isEditableElement(e.target) || isSelectableTextElement(e.target)) return
    const pointerId = e.pointerId ?? 1
    const timer = view.setTimeout(fire, longPressMs)
    press = { pointerId, x: e.clientX, y: e.clientY, target: e.target, timer }
  }

  function onPointerMove(event: Event): void {
    if (!press) return
    const e = event as PointerEvent
    if ((e.pointerId ?? 1) !== press.pointerId) return
    if (movedBeyondTapTolerance(press.x, press.y, e.clientX, e.clientY, tolerance)) cancelPress()
  }

  function onPointerEnd(event: Event): void {
    const e = event as PointerEvent
    const pointerId = e.pointerId ?? 1
    if (press && pointerId === press.pointerId) cancelPress()
    // 长按弹出菜单后手指还按着：松开那一刻的 click 才是真正会打到菜单遮罩上的那一下，
    // 从抬起时间重新计时，按多久都吞得掉。
    if (longPressPointerId !== null && pointerId === longPressPointerId) {
      suppressClickUntil = now() + 450
      longPressPointerId = null
    }
  }

  function onContextMenuCapture(event: Event): void {
    // 只拦 WebView 自己合成的原生右键；我们派发的合成事件带标记，照常冒泡给业务处理器。
    if (syntheticMenus.has(event)) return
    // 外接鼠标的右键（pointerdown 是 mouse）照常放行给业务处理器。
    if (lastPointerType !== 'touch') return
    // 可选文本区的长按要保留系统选字 / 复制菜单。
    if (isSelectableTextElement(event.target)) return
    // 触摸长按带出来的原生右键必须就地掐掉（只 preventDefault 还会继续派发到菜单遮罩上，
    // 把刚弹出的菜单又关掉）。
    event.preventDefault()
    event.stopPropagation()
  }

  function onClickCapture(event: Event): void {
    if (now() < suppressClickUntil) {
      event.stopPropagation()
      event.preventDefault()
    }
  }

  doc.addEventListener('pointerdown', onPointerDown, true)
  doc.addEventListener('pointermove', onPointerMove, true)
  doc.addEventListener('pointerup', onPointerEnd, true)
  doc.addEventListener('pointercancel', onPointerEnd, true)
  doc.addEventListener('contextmenu', onContextMenuCapture, true)
  doc.addEventListener('click', onClickCapture, true)

  return () => {
    cancelPress()
    doc.removeEventListener('pointerdown', onPointerDown, true)
    doc.removeEventListener('pointermove', onPointerMove, true)
    doc.removeEventListener('pointerup', onPointerEnd, true)
    doc.removeEventListener('pointercancel', onPointerEnd, true)
    doc.removeEventListener('contextmenu', onContextMenuCapture, true)
    doc.removeEventListener('click', onClickCapture, true)
  }
}