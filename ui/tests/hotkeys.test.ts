/**
 * 快捷键层（`ui/src/ui/hotkeys.ts`）。
 *
 * 规则来自旧版 gpui 的分发顺序（文件头那段注释），漏掉哪一条的表现都是
 * 「在别的窗口好使、在这个窗口不灵」，很难靠手点发现：
 *  - 后注册的先匹配（视图晚于外壳挂载，视图该优先）；
 *  - 无修饰键只在焦点不在输入框时生效；
 *  - `inEditable` 的表项例外（Ctrl+S 在输入框里也要能保存）。
 */
import { mount } from '@vue/test-utils'
import { defineComponent } from 'vue'
import { afterEach, describe, expect, it, vi } from 'vitest'

import { isEditable, useHotkeys, type HotkeySpec } from '../src/ui/hotkeys'

/** 挂一个只为了注册快捷键的空组件；返回 wrapper 以便卸载。 */
function mountHotkeys(specs: HotkeySpec[]) {
  const Comp = defineComponent({
    setup() {
      useHotkeys(() => specs)
      return () => null
    }
  })
  return mount(Comp)
}

/** 发一次 keydown，默认发在 window 上。 */
function press(init: KeyboardEventInit, target: EventTarget = window): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init })
  target.dispatchEvent(event)
  return event
}

let wrappers: ReturnType<typeof mountHotkeys>[] = []

afterEach(() => {
  for (const wrapper of wrappers) wrapper.unmount()
  wrappers = []
  document.body.innerHTML = ''
})

describe('isEditable', () => {
  it('输入类元素算「正在打字」', () => {
    for (const tag of ['input', 'textarea', 'select']) {
      expect(isEditable(document.createElement(tag))).toBe(true)
    }
  })

  it('contenteditable 也算', () => {
    const div = document.createElement('div')
    div.contentEditable = 'true'
    // jsdom 不会自己把属性同步成 isContentEditable，这里补上
    Object.defineProperty(div, 'isContentEditable', { value: true })
    expect(isEditable(div)).toBe(true)
  })

  it('普通元素与 null 不算', () => {
    expect(isEditable(document.createElement('div'))).toBe(false)
    expect(isEditable(null)).toBe(false)
  })
})

describe('分发', () => {
  it('匹配的快捷键会触发，并自动 preventDefault', () => {
    const handler = vi.fn()
    wrappers.push(mountHotkeys([{ key: 'enter', handler }]))

    const event = press({ key: 'Enter' })

    expect(handler).toHaveBeenCalledTimes(1)
    expect(event.defaultPrevented).toBe(true)
  })

  it('修饰键必须严格一致（没按 ctrl 就不算 ctrl 组合）', () => {
    const plain = vi.fn()
    const withCtrl = vi.fn()
    wrappers.push(
      mountHotkeys([
        { key: 's', handler: plain },
        { key: 's', ctrl: true, handler: withCtrl }
      ])
    )

    press({ key: 's' })
    expect(plain).toHaveBeenCalledTimes(1)
    expect(withCtrl).not.toHaveBeenCalled()

    press({ key: 's', ctrlKey: true })
    expect(withCtrl).toHaveBeenCalledTimes(1)
    expect(plain).toHaveBeenCalledTimes(1)
  })

  it('逗号归一成 comma', () => {
    const handler = vi.fn()
    wrappers.push(mountHotkeys([{ key: 'comma', handler }]))
    press({ key: ',' })
    expect(handler).toHaveBeenCalledTimes(1)
  })

  it('key 缺失的事件不抛错，也不误触快捷键', () => {
    const handler = vi.fn()
    wrappers.push(mountHotkeys([{ key: 'enter', handler }]))

    const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true })
    Object.defineProperty(event, 'key', { value: undefined })
    expect(() => window.dispatchEvent(event)).not.toThrow()
    expect(handler).not.toHaveBeenCalled()
  })

  it('焦点在输入框里时，无修饰键的快捷键让位给打字', () => {
    const handler = vi.fn()
    wrappers.push(mountHotkeys([{ key: 'arrowdown', handler }]))

    const input = document.createElement('input')
    document.body.appendChild(input)

    press({ key: 'ArrowDown' }, input)
    expect(handler).not.toHaveBeenCalled()

    press({ key: 'ArrowDown' })
    expect(handler).toHaveBeenCalledTimes(1)
  })

  it('inEditable 的表项在输入框里也响应（Ctrl+S 保存）', () => {
    const handler = vi.fn()
    wrappers.push(mountHotkeys([{ key: 's', ctrl: true, inEditable: true, handler }]))

    const input = document.createElement('input')
    document.body.appendChild(input)

    press({ key: 's', ctrlKey: true }, input)
    expect(handler).toHaveBeenCalledTimes(1)
  })

  it('输入框里的 Ctrl+C/X/V/A/Z 留给浏览器，不抢', () => {
    const handler = vi.fn()
    wrappers.push(mountHotkeys([{ key: 'z', ctrl: true, handler }]))

    const input = document.createElement('input')
    document.body.appendChild(input)

    press({ key: 'z', ctrlKey: true }, input)
    expect(handler).not.toHaveBeenCalled()
  })

  it('后注册的先匹配（视图优先于外壳）', () => {
    const shell = vi.fn()
    const view = vi.fn()
    wrappers.push(mountHotkeys([{ key: 'f1', handler: shell }]))
    wrappers.push(mountHotkeys([{ key: 'f1', handler: view }]))

    press({ key: 'F1' })

    expect(view).toHaveBeenCalledTimes(1)
    expect(shell).not.toHaveBeenCalled()
  })

  it('卸载后不再响应', () => {
    const handler = vi.fn()
    const wrapper = mountHotkeys([{ key: 'f2', handler }])
    wrapper.unmount()

    press({ key: 'F2' })
    expect(handler).not.toHaveBeenCalled()
  })

  it('别人已经 preventDefault 的事件不再处理', () => {
    const handler = vi.fn()
    wrappers.push(mountHotkeys([{ key: 'f3', handler }]))

    const event = new KeyboardEvent('keydown', { key: 'F3', cancelable: true })
    event.preventDefault()
    window.dispatchEvent(event)

    expect(handler).not.toHaveBeenCalled()
  })
})
