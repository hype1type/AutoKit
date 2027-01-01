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

export interface ClearDataResult {
  backupName: string
  backupDir: string
  files: number
  bytes: number
  summary: string
  stoppedSharing: boolean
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

/** 原理图绘制模式删除的图纸（`.trash/schematic/<id>-<时间戳>.json`）。 */
export interface SchematicTrashRow {
  file: string
  id: string
  name: string
  project: string
  time: string
  sizeBytes: number
  sizeText: string
}

export const schematicTrash = () => call<SchematicTrashRow[]>('schematic_editor_trash_list')
export const restoreSchematicTrash = (file: string) =>
  call<unknown>('schematic_editor_trash_restore', { file })
export const purgeSchematicTrash = (file: string) =>
  call<boolean>('schematic_editor_trash_purge', { file })
export const emptySchematicTrash = () =>
  call<[number, number]>('schematic_editor_trash_empty')

export const templateTrash = () => call<TrashFileRow[]>('template_trash')
export const restoreTemplateTrash = (path: string) =>
  call<string>('restore_template_trash', { path })
export const purgeTemplateTrash = (path: string) => call<void>('purge_template_trash', { path })
export const purgeAllTemplateTrash = () => call<[number, number]>('purge_all_template_trash')

/** 同步覆盖时留在 `data/.trash/sync-*` 的本机旧文件快照。 */
export interface SyncTrashRow {
  /** `.trash/` 下的目录名（还原 / 彻底删除按它定位）。 */
  dir: string
  /** 覆盖同步 / 增量同步。 */
  mode: string
  time: string
  files: number
  bytes: number
  sizeText: string
  /** 快照内文件相对 `data/` 的路径（最多 100 条），回收站展开查看。 */
  paths: string[]
}

export const syncTrash = () => call<SyncTrashRow[]>('sync_trash')
/** 返回还原结果说明（已还原几份、几份因已存在而跳过）。 */
export const restoreSyncTrash = (dir: string) => call<string>('restore_sync_trash', { dir })
export const purgeSyncTrash = (dir: string) => call<void>('purge_sync_trash', { dir })
export const emptySyncTrash = () => call<[number, number]>('empty_sync_trash')

/** 留在 `data/.trash/` 根部、不是同步快照也不是原理图回收站的历史遗留条目。 */
export interface LeftoverTrashRow {
  /** `.trash/` 下的目录名或文件名（彻底删除按它定位）。 */
  name: string
  label: string
  time: string
  isDir: boolean
  files: number
  bytes: number
  sizeText: string
  paths: string[]
}

export const leftoverTrash = () => call<LeftoverTrashRow[]>('leftover_trash')
export const purgeLeftoverTrash = (name: string) =>
  call<void>('purge_leftover_trash', { name })
export const emptyLeftoverTrash = () => call<[number, number]>('empty_leftover_trash')

export const listBackups = () => call<BackupRow[]>('list_backups')
// 三个长任务都收 `jobId`：进度走 `job:progress` 事件，取消靠 `cancel_job`。
// id 由前端先传进来（见 `api/jobs.ts` 的说明），不传也能跑，只是没有进度和取消。
export const makeBackup = (jobId: string, tag?: string) =>
  call<BackupRow>('make_backup', { tag: tag ?? null, jobId })
export const deleteBackup = (name: string) => call<void>('delete_backup', { name })
export const restoreBackup = (name: string, jobId: string) =>
  call<RestoreResult>('restore_backup', { name, jobId })
/** 清空全部业务数据；后端先把旧数据整份移入备份再重建空库。 */
export const clearData = (jobId: string) =>
  call<ClearDataResult>('clear_data', { jobId })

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

/**
 * 回收站里的一份**目录**快照（线束 / 项目）。
 *
 * 和上面那些「一份 json 文件」不同：线束和项目是一整个目录（`meta.json` + `pins/`
 * + `wires/`），删的时候整目录 rename 进 `.trash/`，所以目录名是
 * `{原 id}-{20261214-195039.367}`。`id` / `code` / `name` 是删之前的身份 ——
 * 目录名被改了，清单那一行也没了，界面只能靠这几个字段认人。
 */
export interface HarnessTrashRow {
  /** `harness`（线束）或 `project`（项目）。 */
  kind: 'harness' | 'project'
  /** `.trash/` 里的目录名（还原 / 彻底删都拿它定位）。 */
  dir: string
  /** 线束属于哪个项目；项目自己这一栏是空串。 */
  project: string
  /** 删之前的 id（`h-0002` / `p-0002`）。 */
  id: string
  code: string
  name: string
  /** `2026-12-14 19:50`。 */
  time: string
  /** 目录名里那串时间戳，排序用。 */
  stamp: string
  /** 占多大地方，字节。 */
  bytes: number
  /** 项目里当时有几条线束（线束这一栏是 0）。 */
  harnesses: number
}

export const harnessTrash = () => call<HarnessTrashRow[]>('harness_trash_list')

/**
 * 还原一份快照，返回落到的 id。
 *
 * **撞号会换号**：原 id 已被新东西占用时另给一个（线束 `h-` / 项目 `p-`），
 * 换号时 `meta.json` 里的 id 也一起改 —— 所以返回值和 `row.id` 可能不一样，
 * 提示要照着返回值说。
 */
export const restoreHarnessTrash = (kind: string, project: string, dir: string) =>
  call<string>('harness_trash_restore', { kind, project, dir })

/** 彻底删掉一份快照（不可恢复）。 */
export const purgeHarnessTrash = (kind: string, project: string, dir: string) =>
  call<boolean>('harness_trash_purge', { kind, project, dir })

/** 清空一栏：`project` 空串 = 不按项目过滤（所有项目的线束一起清）。 */
export const emptyHarnessTrash = (kind: string, project: string) =>
  call<{ count: number; bytes: number }>('harness_trash_empty', { kind, project })

export const recentLogs = (lines?: number) => call<string>('recent_logs', { lines: lines ?? null })
export const licenseStatus = () => call<LicenseView>('license_status')
export const saveLicense = (code: string) => call<LicenseView>('save_license', { code })
export const pathsView = () => call<PathsView>('paths_view')
export const openDir = (kind: 'logs' | 'backups' | 'config' | 'data') =>
  call<void>('open_dir', { kind })
