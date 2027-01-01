/** 局域网双端同步接口（对应 carre-tauri 的 commands/sync.rs）。 */

import { call } from './ipc'

export type SyncMode = 'incremental' | 'overwrite'

export interface SyncDeviceInfo {
  platform: string
  deviceName: string
  dataDir: string
  defaultPort: number
}

export interface SyncHostStatus {
  active: boolean
  port: number
  addresses: string[]
  deviceName: string
  snapshotId: string
  createdAt: string
  files: number
  bytes: number
  /** 本机是否存在 data/library/（不计入上面的基础快照文件数，按需同步）。 */
  libraryAvailable: boolean
}

export interface SyncPeer {
  name: string
  host: string
  port: number
  snapshotId: string
  createdAt: string
  files: number
  bytes: number
}

export interface SyncSummary {
  mode: SyncMode
  includeLibrary: boolean
  deviceName: string
  filesTotal: number
  downloaded: number
  copied: number
  skipped: number
  trashed: number
  mergedRows: number
  backupName: string
  backupDir: string
  message: string
}

export const syncDeviceInfo = () => call<SyncDeviceInfo>('sync_device_info')
/** 当前是否具备局域网访问权限（Android 17+ 需要运行时授权；桌面端恒为 true）。 */
export const syncLocalNetworkGranted = () => call<boolean>('sync_local_network_granted')
/** 申请本地网络权限（Android 17+ 弹系统授权框），返回最终是否已授权。 */
export const syncRequestLocalNetwork = () => call<boolean>('sync_request_local_network')
export const syncHostStatus = () => call<SyncHostStatus>('sync_host_status')
export const syncHostStart = (deviceName?: string) =>
  call<SyncHostStatus>('sync_host_start', { deviceName: deviceName?.trim() || null })
export const syncHostStop = () => call<SyncHostStatus>('sync_host_stop')
export const syncDiscover = (timeoutMs = 2500) =>
  call<SyncPeer[]>('sync_discover', { timeoutMs })
export const syncPreview = (address: string, includeLibrary = false) =>
  call<SyncPeer>('sync_preview', { address: address.trim(), includeLibrary })
/** 把共享端地址编码成二维码模块矩阵（true = 黑块，不含静区）。 */
export const syncQrMatrix = (text: string) =>
  call<boolean[][]>('sync_qr_matrix', { text: text.trim() })
/** 安卓端调起系统相机拍二维码并识别出文本；用户取消返回 null。 */
export const syncScanQr = () => call<string | null>('sync_scan_qr')
export const syncPull = (address: string, mode: SyncMode, includeLibrary: boolean, jobId: string) =>
  call<SyncSummary>('sync_pull', { address: address.trim(), mode, includeLibrary, jobId })