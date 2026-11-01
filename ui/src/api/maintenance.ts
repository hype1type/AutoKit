/** 维护类接口（对应 carre-tauri 的 commands/maintenance.rs）。 */

import { call } from './ipc'

export interface BackupRow {
  name: string
  dir: string
  files: number
  bytes: number
  summary: string
}

export interface RestoreResult {
  files: number
  dir: string
}

export interface OrphanRow {
  path: string
  rel: string
  size: number
  sizeText: string
}

export interface LicenseView {
  machine: string
  code: string
  ok: boolean
  hint: string
}

export interface PathsView {
  baseDir: string
  configDir: string
  dataDir: string
  logsDir: string
  backupsDir: string
}

export const listBackups = () => call<BackupRow[]>('list_backups')
export const makeBackup = (tag?: string) => call<BackupRow>('make_backup', { tag: tag ?? null })
export const restoreBackup = (name: string) => call<RestoreResult>('restore_backup', { name })

export const scanOrphans = () => call<OrphanRow[]>('scan_orphans')
export const trashOrphan = (path: string) => call<string>('trash_orphan', { path })
export const trashAllOrphans = () => call<[number, number]>('trash_all_orphans')

export const recentLogs = (lines?: number) => call<string>('recent_logs', { lines: lines ?? null })
export const licenseStatus = () => call<LicenseView>('license_status')
export const saveLicense = (code: string) => call<LicenseView>('save_license', { code })
export const pathsView = () => call<PathsView>('paths_view')
export const openDir = (kind: 'logs' | 'backups' | 'config' | 'data') =>
  call<void>('open_dir', { kind })
