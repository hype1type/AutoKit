/** 系统剪贴板（对应 carre-tauri 的 commands/clipboard.rs）。 */

import { call } from './ipc'

/**
 * 复制一段文本。
 *
 * 不走 `navigator.clipboard`：`tauri.localhost` 不是安全上下文，部分机器上
 * `navigator.clipboard` 是 undefined，「复制」点了没反应。
 */
export const copyText = (text: string) => call<void>('copy_text', { text })

/** 读剪贴板里的文本（「粘贴选型…」用：不用先弹框让人再粘一遍）。 */
export const readClipboardText = () => call<string>('read_clipboard_text')

/** 把剪贴板里的图挂到某编号的某槽位（先 Ctrl+V 粘贴）。 */
export const attachClipboardImage = (code: string, slot: string) =>
  call<string>('attach_clipboard_image', { code, slot })

/**
 * 把剪贴板里的图片贴进页面的 `media/` 目录（图片块用）。
 *
 * 返回的是块里该存的相对路径（`media/xxx.png`），落库规则和「选图」完全一样，
 * 所以粘贴进来的图也能被缩略图、导出、孤儿扫描正常认出来。
 */
export const pasteImage = (pageName: string) =>
  call<string>('paste_page_image', { pageName })
