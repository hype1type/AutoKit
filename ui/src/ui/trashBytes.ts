/**
 * 回收站里「占多大地方」的短标签。
 *
 * 线束 / 项目的快照是一整个目录，后端只报字节数（`TrashEntry.bytes`），
 * 格式化成 `38 KB` / `1.4 MB` 是界面的事 —— 后端先前那个 `size_text`
 * 和 `schematic.rs` 的重名，最后是这边自己做。
 */
export function bytesText(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '—'
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}