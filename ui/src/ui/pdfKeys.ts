/**
 * PDF 取图窗口的键盘分派：按键 → 命令名。
 *
 * 抽成纯函数是为了能对着测。原来这段在组件的 `onKeyDown` 里，问题不在于写得不对，
 * 而在于**错的后果很隐蔽**：`PageUp` 要是退化成翻一页（而不是 5 页），或者
 * `Ctrl+R` 被当成旋转（那是刷新），都只有真按下去才发现，而且没人会顺手测它。
 *
 * 只认键位，不认状态 —— 「Esc 有框就清空、没框就关窗」那种判断由面板做，
 * 这里一律返回 `escape`。
 */

export type PdfCommand =
  | 'escape'
  | 'prev'
  | 'next'
  | 'prev-5'
  | 'next-5'
  | 'zoom-in'
  | 'zoom-out'
  | 'fit'
  | 'rotate'

/**
 * 光标在输入框里时，敲 `0` / `r` 是打字，不是快捷键。
 * 页码输入框就嵌在工具栏里，漏判的话在那个框里按左右键会翻页。
 */
export function isTypingTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (!el) return false
  return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable === true
}

/**
 * `key` 是 `KeyboardEvent.key`，`ctrl` 是 ctrl 或 meta 任意一个按下。
 * 不认识的键返回 `null`（调用方据此决定要不要 `preventDefault`）。
 */
export function pdfCommand(key: string, ctrl: boolean): PdfCommand | null {
  switch (key) {
    case 'Escape':
      return 'escape'
    case 'ArrowLeft':
      return 'prev'
    case 'PageUp':
      return 'prev-5'
    case 'ArrowRight':
      return 'next'
    case 'PageDown':
      return 'next-5'
    case '+':
    case '=':
      return 'zoom-in'
    case '-':
    case '_':
      return 'zoom-out'
    case '0':
      return 'fit'
    case 'r':
    case 'R':
      // Ctrl+R 是刷新，别抢
      return ctrl ? null : 'rotate'
    default:
      return null
  }
}
