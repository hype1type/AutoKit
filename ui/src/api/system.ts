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
