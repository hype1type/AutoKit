/**
 * CATIA 直连：把参数交给 CATIA 里的 .catvbs 宏去执行，再把宏的结论取回来。
 *
 * 为什么不在前端做：COM 调用只能在 Rust 侧发；而且一次调用的耗时（几百毫秒到
 * 几秒）必须离开主线程，所以命令本身是 async 的。
 *
 * 宏的约定（宏文件放在「设置 → CATIA 宏」的目录里，程序不内置）：
 * - 入口 `CATMain(...)`，参数按宏头里 `' @param 名字 说明` 的**声明顺序**传；
 * - 不接收参数的宏写 `' @args 0`，否则按老规则最多塞一个 target，CATIA 会报参数个数错；
 * - 回写 `%TEMP%\carre_catia_result.txt`，一行一个 `键=值`；
 * - `ok/err/ms` 必写，`count/by/sel/cmd` 是协议字段；
 *   其余键（如 `path=/…/a.bmp`）会当输出写回块。
 * 宏不写这个文件也能跑，只是拿不到任何结论。
 */
import { call } from './ipc'

/** CATIA 在不在。 */
export interface CatiaStatus {
  running: boolean
  message: string
}

/** 宏头里声明的一个参数 / 一个输出。 */
export interface MacroField {
  /** 宏 `CATMain` 的形参名（`@out` 时是结果文件的键名）。 */
  name: string
  /** 给人看的说明；宏里没写就用名字顶上。 */
  label: string
}

/** 宏自己声明的接口。`declared` 为 false = 老宏，只认「最多一个 target」。 */
export interface MacroSchema {
  declared: boolean
  params: MacroField[]
  outputs: MacroField[]
}

/** 一次宏执行的结果。 */
export interface CatiaCenterResult {
  /** 第一个参数（定位宏里就是查找值）。 */
  target: string
  /** 命中的对象个数（`Name` 可能多个，只居中第一个）。 */
  matched: number
  /** `PartNumber` / `Name`；通用宏没有这个字段。 */
  byField: string
  /** 宏自报的毫秒数（搜索 + 居中）。 */
  elapsedMs: number
  message: string
  /** 协议字段之外的键值，键名通常就是条目里的块键。 */
  outputs: Record<string, string>
}

/** CATIA 是否正在运行。 */
export const catiaStatus = () => call<CatiaStatus>('catia_status')

/** 跑一个宏：`args` 按宏里 `@param` 的声明顺序给。 */
export const catiaCenter = (script: string, args: string[]) =>
  call<CatiaCenterResult>('catia_center', { script, args })

/** 读宏头的 `@param` / `@out` 声明（切宏时用来生成参数表单）。 */
export const catiaMacroSchema = (script: string) =>
  call<MacroSchema>('catia_macro_schema', { script })

/** 宏目录里的 CATIA 宏文件名（.catvbs / .CATScript）。 */
export const catiaMacroList = () => call<string[]>('catia_macro_list')

/** 宏目录（没单独配时等于脚本目录）。 */
export const catiaMacroDirGet = () => call<string>('catia_macro_dir_get')

/** 设宏目录（必须是存在的目录）。 */
export const catiaMacroDirSet = (path: string) =>
  call<string>('catia_macro_dir_set', { path })
