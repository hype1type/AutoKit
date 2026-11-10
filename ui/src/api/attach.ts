/**
 * 附件块接口（对应 carre-tauri 的 commands/attach.rs）。
 *
 * 两种模式由模板决定，值都是**路径数组**：
 * - `链接`：绝对路径，文件留在原地（一份几十兆的 STEP 不必每条记录再存一份）；
 * - `复制`：`media/<页名>/文件名`，文件在数据目录里，换机器也打得开。
 */

import { call } from './ipc'

export type AttachMode = '链接' | '复制'

/**
 * 把一个或几个文件挂进块里。
 *
 * 返回**该写进块里的值**（不是原路径）：复制模式下后端已经把文件拷进数据目录，
 * 拿返回值覆盖原路径就等于「拷完了」。
 */
export const attachAdd = (page_name: string, mode: string, sources: string[]) =>
  call<string[]>('attach_add', { pageName: page_name, mode, sources })

/** 用系统默认程序打开（PDF 走阅读器、STEP 走 CAD，程序里不自己画）。 */
export const attachOpen = (path: string) => call<void>('attach_open', { path })

/** 在资源管理器里显示这个文件（链接失效时顺着目录去找）。 */
export const attachReveal = (path: string) => call<void>('attach_reveal', { path })

/** 这批路径里哪些还在（与输入等长；`false` = 文件已经不在了）。 */
export const attachCheck = (paths: string[]) => call<boolean[]>('attach_check', { paths })
