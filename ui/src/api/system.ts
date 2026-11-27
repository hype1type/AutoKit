/** 系统级接口：探测连通性、应用信息、打开数据目录。 */

import { call } from './ipc'

export interface AppInfo {
  title: string
  version: string
  baseDir: string
  dataDir: string
  logsDir: string
  backupsDir: string
}

/** 阶段 0 的验收：必须拿到 `"pong"`。 */
export const ping = () => call<string>('ping')

export const appInfo = () => call<AppInfo>('app_info')

export const openDataDir = () => call<void>('open_data_dir')

/** 读一个文本文件（CSV 导入用；只收文本、有大小上限）。 */
export const readTextFile = (path: string) => call<string>('read_text_file', { path })

/** 写一个文本文件（表格块导出 CSV 用；路径来自「另存为」对话框）。 */
export const writeTextFile = (path: string, text: string) =>
  call<void>('write_text_file', { path, text })

/** 最近的运行日志（诊断用）。 */
export const recentLogs = (lines = 120) => call<string>('recent_logs', { lines })

/** 前端往运行日志里写一行（全局错误捕获用）。 */
export const logUi = (level: 'info' | 'warn' | 'error', text: string) =>
  call<void>('log_ui', { level, text })
