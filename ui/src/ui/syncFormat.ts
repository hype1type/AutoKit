/** 双端同步界面用的纯展示换算。 */

import type { SyncMode } from '../api/sync'

/** 字节数 → 人看的短文本（同步面板里文件 / 快照大小都用它）。 */
export function fmtBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0)} KB`
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`
}

export function syncModeLabel(mode: SyncMode): string {
  return mode === 'incremental' ? '增量同步' : '覆盖同步'
}