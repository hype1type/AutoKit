/**
 * 看大图窗口的接口（对应 carre-tauri 的 commands/image_window.rs）。
 *
 * 和 PDF 取图一样：**独立窗口**，不是盖在主窗口上的一层。看大图常常要把主窗口里的
 * 数据当参照一起看，盖住了就什么也看不见；也能拖到副屏去，主窗口继续翻条目。
 */

import { call } from './ipc'

export interface ImageWindowContext {
  /** 这一组图的绝对路径，← → 按这个顺序换。 */
  paths: string[]
  /** 打开时停在第几张。 */
  start: number
  /** 标题里那半句（条目名 / 型号 / 编号），空就只写「看大图」。 */
  title: string
}

/**
 * 打开看大图窗口。
 *
 * 窗口已经开着时不会开第二个：后端把它叫到前面并换成本次这组图
 * （窗口里的页面监听 `carre:image-open` 自己换）。
 */
export const openImageWindow = (paths: string[], start = 0, title?: string) =>
  call<boolean>('open_image_window', {
    paths,
    start,
    title: title ?? null
  })

/** 窗口里的页面启动时问一次「这次要看哪几张」。 */
export const imageWindowContext = () => call<ImageWindowContext>('image_window_context')
