/**
 * 线束图独立窗口的接口（对应 carre-tauri 的 commands/board_window.rs）。
 *
 * 和 PDF 取图 / 看大图一样：**独立窗口**，不盖在主窗口上。窗口里的页面是新的
 * JS 上下文，`api/harness.ts` 记的当前项目不会自动带过去 —— 所以上下文里必须
 * 带 `project`，页面启动时先 `setHarnessProject(ctx.project)` 再读图。
 */

import { call } from './ipc'

export interface BoardWindowContext {
  /** 这条线束属于哪个项目（线束按项目分目录）。 */
  project: string
  /** 线束 id（如 `h-0001`）。 */
  harness: string
  /** 窗口标题用的「编号 + 名称」，空就只写「线束图」。 */
  title: string
}

/**
 * 打开线束图窗口。
 *
 * 窗口已经开着时不会开第二个：后端把它叫到前面并换成本次这条线束
 * （窗口里的页面监听 `carre:board-open` 自己换）。
 */
export const openBoardWindow = (project: string, harness: string, title?: string) =>
  call<boolean>('open_board_window', {
    project,
    harness,
    title: title ?? null
  })

/** 窗口里的页面启动时问一次「这次看哪条线束」。 */
export const boardWindowContext = () => call<BoardWindowContext>('board_window_context')