import { describe, expect, it } from 'vitest'

import { isTypingTarget, pdfCommand } from '../src/ui/pdfKeys'

describe('pdfCommand：按键 → 命令', () => {
  it('左右方向键翻一页，PageUp / PageDown 翻五页', () => {
    expect(pdfCommand('ArrowLeft', false)).toBe('prev')
    expect(pdfCommand('ArrowRight', false)).toBe('next')
    expect(pdfCommand('PageUp', false)).toBe('prev-5')
    expect(pdfCommand('PageDown', false)).toBe('next-5')
  })

  it('加减号放大缩小，主键盘和小键盘的写法都认', () => {
    expect(pdfCommand('+', false)).toBe('zoom-in')
    expect(pdfCommand('=', false)).toBe('zoom-in')
    expect(pdfCommand('-', false)).toBe('zoom-out')
    expect(pdfCommand('_', false)).toBe('zoom-out')
  })

  it('0 是整页，Esc 交给面板去决定清框还是关窗', () => {
    expect(pdfCommand('0', false)).toBe('fit')
    expect(pdfCommand('Escape', false)).toBe('escape')
  })

  it('r 转 90°，但 Ctrl+R 是刷新，不抢', () => {
    expect(pdfCommand('r', false)).toBe('rotate')
    expect(pdfCommand('R', false)).toBe('rotate')
    expect(pdfCommand('r', true)).toBeNull()
  })

  it('不认识的键返回 null，调用方据此不 preventDefault', () => {
    expect(pdfCommand('a', false)).toBeNull()
    expect(pdfCommand('F5', false)).toBeNull()
    expect(pdfCommand('Enter', false)).toBeNull()
  })
})

describe('isTypingTarget：输入框里不算快捷键', () => {
  function el(tagName: string, extra: Record<string, unknown> = {}): EventTarget {
    return Object.assign({ tagName }, extra) as unknown as EventTarget
  }

  it('input / textarea / contenteditable 都算打字', () => {
    expect(isTypingTarget(el('INPUT'))).toBe(true)
    expect(isTypingTarget(el('TEXTAREA'))).toBe(true)
    expect(isTypingTarget(el('DIV', { isContentEditable: true }))).toBe(true)
  })

  it('画布和按钮不算，null 也不算', () => {
    expect(isTypingTarget(el('CANVAS'))).toBe(false)
    expect(isTypingTarget(el('BUTTON'))).toBe(false)
    expect(isTypingTarget(null)).toBe(false)
  })
})
