/** 系统剪贴板（对应 carre-tauri 的 commands/clipboard.rs）。 */

import { call } from './ipc'

/**
 * 复制一段文本。
 *
 * 不走 `navigator.clipboard`：`tauri.localhost` 不是安全上下文，部分机器上
 * `navigator.clipboard` 是 undefined，「复制」点了没反应。
 */
export const copyText = (text: string) => call<void>('copy_text', { text })

/** 把剪贴板里的图挂到某编号的某槽位（先 Ctrl+V 粘贴）。 */
export const attachClipboardImage = (code: string, slot: string) =>
  call<string>('attach_clipboard_image', { code, slot })
