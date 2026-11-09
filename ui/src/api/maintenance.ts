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

/** 回收站里的一份文件（页面 / 模板共用这个形状）。 */
export interface TrashFileRow {
  path: string
  name: string
  time: string
  sizeText: string
  note: string
}

export const pageTrash = () => call<TrashFileRow[]>('page_trash')
export const restorePageTrash = (path: string) => call<string>('restore_page_trash', { path })
export const purgePageTrash = (path: string) => call<void>('purge_page_trash', { path })
export const purgeAllPageTrash = () => call<[number, number]>('purge_all_page_trash')

export const templateTrash = () => call<TrashFileRow[]>('template_trash')
export const restoreTemplateTrash = (path: string) =>
  call<string>('restore_template_trash', { path })
export const purgeTemplateTrash = (path: string) => call<void>('purge_template_trash', { path })
export const purgeAllTemplateTrash = () => call<[number, number]>('purge_all_template_trash')

export const listBackups = () => call<BackupRow[]>('list_backups')
// 三个长任务都收 `jobId`：进度走 `job:progress` 事件，取消靠 `cancel_job`。
// id 由前端先传进来（见 `api/jobs.ts` 的说明），不传也能跑，只是没有进度和取消。
export const makeBackup = (jobId: string, tag?: string) =>
  call<BackupRow>('make_backup', { tag: tag ?? null, jobId })
export const restoreBackup = (name: string, jobId: string) =>
  call<RestoreResult>('restore_backup', { name, jobId })

export const scanOrphans = (jobId: string) => call<OrphanRow[]>('scan_orphans', { jobId })
export const trashOrphan = (path: string) => call<string>('trash_orphan', { path })

/** 孤儿图片回收站里的一行（清理面板挪进来的图，回收站里要能看到 / 还原）。 */
export interface OrphanTrashRow {
  file: string
  name: string
  /** 挪进来之前在哪个路径（空的表示老文件、不知道原处）。 */
  original: string
  at: string
  sizeText: string
}

export const orphanTrash = () => call<OrphanTrashRow[]>('orphan_trash')
export const restoreOrphanTrash = (file: string) =>
  call<string>('restore_orphan_trash', { file })
export const purgeOrphanTrash = (file: string) => call<void>('purge_orphan_trash', { file })
export const trashAllOrphans = () => call<[number, number]>('trash_all_orphans')

export const recentLogs = (lines?: number) => call<string>('recent_logs', { lines: lines ?? null })
export const licenseStatus = () => call<LicenseView>('license_status')
export const saveLicense = (code: string) => call<LicenseView>('save_license', { code })
export const pathsView = () => call<PathsView>('paths_view')
export const openDir = (kind: 'logs' | 'backups' | 'config' | 'data') =>
  call<void>('open_dir', { kind })
