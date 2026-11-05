/**
 * CATIA 直连：把「零件号 / 实例名」交给 CATIA 里的 .catvbs 宏去搜索并居中。
 *
 * 为什么不在前端做：COM 调用只能在 Rust 侧发；而且一次调用的耗时（几百毫秒到
 * 几秒）必须离开主线程，所以命令本身是 async 的。
 *
 * 宏的约定见 `scripts/catia/SearchAndCenter.catvbs`：
 * `CATMain(target)`，结果由宏写到 `%TEMP%\carre_catia_result.txt` 再被后端读回
 * （自定义宏不写这个文件也能跑，只是拿不到「命中几个」这类信息）。
 */
import { call } from './ipc'

/** CATIA 在不在。 */
export interface CatiaStatus {
  running: boolean
  message: string
}

/** 一次「定位并居中」的结果。 */
export interface CatiaCenterResult {
  target: string
  /** 命中的对象个数（`Name` 可能多个，只居中第一个）。 */
  matched: number
  /** `PartNumber` / `Name` */
  byField: string
  /** 宏自报的毫秒数（搜索 + 居中）。 */
  elapsedMs: number
  message: string
}

/** CATIA 是否正在运行。 */
export const catiaStatus = () => call<CatiaStatus>('catia_status')

/** 在已打开的 CATIA 里找到 target 并居中；`script` 是宏文件名。`target` 为空 = 不传参。 */
export const catiaCenter = (script: string, target: string) =>
  call<CatiaCenterResult>('catia_center', { script, target })

/** 宏目录里的 CATIA 宏文件名（.catvbs / .CATScript）。 */
export const catiaMacroList = () => call<string[]>('catia_macro_list')

/** 宏目录（没单独配时等于脚本目录）。 */
export const catiaMacroDirGet = () => call<string>('catia_macro_dir_get')

/** 设宏目录（必须是存在的目录）。 */
export const catiaMacroDirSet = (path: string) =>
  call<string>('catia_macro_dir_set', { path })
