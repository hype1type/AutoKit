/**
 * 触摸交互基础（ui/touch.ts）：长按合成右键菜单与移动容忍判定。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'

import {
  LONG_PRESS_MS,
  LONG_PRESS_TOLERANCE,
  installLongPressContextMenu,
  movedBeyondTapTolerance
} from '../src/ui/touch'

function touchEvent(
  type: string,
  x: number,
  y: number,
  options: { pointerId?: number; pointerType?: string; target?: EventTarget } = {}
): PointerEvent {
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    clientX: x,
    clientY: y,
    button: 0
  })
  Object.defineProperty(event, 'pointerType', { value: options.pointerType ?? 'touch' })
  Object.defineProperty(event, 'pointerId', { value: options.pointerId ?? 1 })
  Object.defineProperty(event, 'isPrimary', { value: true })
  return event as unknown as PointerEvent
}

afterEach(() => {
  vi.useRealTimers()
  document.body.innerHTML = ''
})

describe('长按容忍半径', () => {
  it('半径内不算移动，超出才算', () => {
    expect(movedBeyondTapTolerance(100, 100, 105, 105)).toBe(false)
    expect(movedBeyondTapTolerance(100, 100, 100 + LONG_PRESS_TOLERANCE, 100)).toBe(false)
    expect(movedBeyondTapTolerance(100, 100, 100 + LONG_PRESS_TOLERANCE + 1, 100)).toBe(true)
  })
})

describe('installLongPressContextMenu', () => {
  it('触摸按住不动到达时长后，在指下元素上派发一次右键事件', () => {
    vi.useFakeTimers()
    const box = document.createElement('div')
    document.body.appendChild(box)
    document.elementFromPoint = (() => box) as typeof document.elementFromPoint
    const onMenu = vi.fn((event: Event) => event.preventDefault())
    box.addEventListener('contextmenu', onMenu)

    const off = installLongPressContextMenu(document, { vibrate: () => {} })
    box.dispatchEvent(touchEvent('pointerdown', 40, 50))
    vi.advanceTimersByTime(LONG_PRESS_MS - 10)
    expect(onMenu).not.toHaveBeenCalled()
    vi.advanceTimersByTime(20)

    expect(onMenu).toHaveBeenCalledTimes(1)
    const fired = onMenu.mock.calls[0][0] as MouseEvent
    expect(fired.clientX).toBe(40)
    expect(fired.clientY).toBe(50)
    expect(fired.button).toBe(2)
    off()
  })

  it('按住期间滑动超过容忍半径则取消', () => {
    vi.useFakeTimers()
    const box = document.createElement('div')
    document.body.appendChild(box)
    document.elementFromPoint = (() => box) as typeof document.elementFromPoint
    const onMenu = vi.fn()
    box.addEventListener('contextmenu', onMenu)

    const off = installLongPressContextMenu(document, { vibrate: () => {} })
    box.dispatchEvent(touchEvent('pointerdown', 40, 50))
    vi.advanceTimersByTime(200)
    box.dispatchEvent(touchEvent('pointermove', 80, 50))
    vi.advanceTimersByTime(1000)
    expect(onMenu).not.toHaveBeenCalled()
    off()
  })

  it('输入框里长按不抢右键；鼠标指针保持原生右键', () => {
    vi.useFakeTimers()
    const input = document.createElement('input')
    const box = document.createElement('div')
    document.body.append(input, box)
    document.elementFromPoint = (() => box) as typeof document.elementFromPoint
    const onMenu = vi.fn()
    box.addEventListener('contextmenu', onMenu)

    const off = installLongPressContextMenu(document, { vibrate: () => {} })
    input.dispatchEvent(touchEvent('pointerdown', 10, 10))
    box.dispatchEvent(touchEvent('pointerdown', 10, 10, { pointerType: 'mouse' }))
    vi.advanceTimersByTime(LONG_PRESS_MS + 50)
    expect(onMenu).not.toHaveBeenCalled()
    off()
  })

  it('触发后短暂吞掉随后的 click，避免菜单弹出的同时点到底下节点', () => {
    vi.useFakeTimers()
    let clock = 1000
    const box = document.createElement('div')
    document.body.appendChild(box)
    document.elementFromPoint = (() => box) as typeof document.elementFromPoint
    const onClick = vi.fn()
    box.addEventListener('click', onClick)

    const off = installLongPressContextMenu(document, { now: () => clock, vibrate: () => {} })
    box.dispatchEvent(touchEvent('pointerdown', 20, 20))
    vi.advanceTimersByTime(LONG_PRESS_MS + 20)
    box.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
    expect(onClick).not.toHaveBeenCalled()

    clock += 2000
    box.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
    expect(onClick).toHaveBeenCalledTimes(1)
    off()
  })

  it('长按后一直按着很久再抬手，松开那一下的 click 仍被吞掉', () => {
    vi.useFakeTimers()
    const clock = { t: 1000 }
    const box = document.createElement('div')
    document.body.appendChild(box)
    document.elementFromPoint = (() => box) as typeof document.elementFromPoint
    const onClick = vi.fn()
    box.addEventListener('click', onClick)

    const off = installLongPressContextMenu(document, { now: () => clock.t, vibrate: () => {} })
    box.dispatchEvent(touchEvent('pointerdown', 20, 20))
    vi.advanceTimersByTime(LONG_PRESS_MS + 20)
    clock.t += LONG_PRESS_MS + 20
    // 按住不放超过旧的 500ms 抑制窗口，再抬手 —— 这正对应「长按一会儿菜单就被关掉」
    vi.advanceTimersByTime(2500)
    clock.t += 2500
    box.dispatchEvent(touchEvent('pointerup', 20, 20))
    box.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
    expect(onClick).not.toHaveBeenCalled()
    off()
  })

  it('触摸长按期间 WebView 原生右键被就地拦掉；外接鼠标右键照常到达目标', () => {
    const box = document.createElement('div')
    document.body.appendChild(box)
    const onMenu = vi.fn((event: Event) => event.preventDefault())
    box.addEventListener('contextmenu', onMenu)
    document.elementFromPoint = (() => box) as typeof document.elementFromPoint
    const off = installLongPressContextMenu(document, { vibrate: () => {} })

    box.dispatchEvent(touchEvent('pointerdown', 10, 10, { pointerId: 5 }))
    box.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }))
    expect(onMenu).not.toHaveBeenCalled()

    box.dispatchEvent(touchEvent('pointerdown', 10, 10, { pointerId: 6, pointerType: 'mouse' }))
    box.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }))
    expect(onMenu).toHaveBeenCalledTimes(1)
    off()
  })
})