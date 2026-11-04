/**
 * 前端自己的一点界面状态（`carre/data/ui_extra.json`）。
 *
 * 为什么不走 `saveUi`：core 的 `UiState` 字段是固定的，重复保存时会把不认识的键丢掉，
 * 所以「分割条比例」这类界面状态单独存一份。
 */
import { call } from './ipc'

/** 读一个键（没有就是 null）。 */
export const uiExtraGet = <T>(key: string) => call<T | null>('ui_extra_get', { key })

/** 写一个键；传 null 等于删掉。 */
export const uiExtraSet = <T>(key: string, value: T | null) =>
  call<T | null>('ui_extra_set', { key, value })

/** 脚本目录（所有 Python 脚本都从这里找）。 */
export const scriptDirGet = () => call<string>('script_dir_get')

/** 设脚本目录（必须是存在的目录）。 */
export const scriptDirSet = (path: string) => call<string>('script_dir_set', { path })

/** 脚本目录里的 `.py` 文件名（脚本块的下拉框用）。 */
export const scriptList = () => call<string[]>('script_list')