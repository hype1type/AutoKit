/**
 * blob URL 的建与回收。
 *
 * `<img>` 要显示后端给的字节，只能先 `URL.createObjectURL` 包一层。这个 URL
 * **不会自己回收**：同一个组件里换文件、或者组件卸载了，旧 URL 连同它背后那份
 * 图片数据会一直留在内存里（WebView 里尤其明显 —— 条目里挂几十张图，来回翻一遍
 * 就是几十份原图堆着）。
 *
 * 所以规矩是：**在哪儿建，就得在换掉它和卸载组件时回收**。这三个函数就是配套用的。
 */

/** 把字节包成能直接给 `<img>` 的 URL。 */
export function makeBlobUrl(bytes: ArrayBuffer | Blob): string {
  return URL.createObjectURL(bytes instanceof Blob ? bytes : new Blob([bytes]))
}

/** 回收一个 URL（空串 / 没建过的都安全跳过）。 */
export function releaseBlobUrl(url: string | null | undefined): void {
  if (url) URL.revokeObjectURL(url)
}

/**
 * 回收一张 `{ 键: URL }` 表里的所有 URL，并把表清空。
 *
 * 用于「按文件缓存缩略图」的组件（`EntryForm`、`SettingsView` 的回收站），
 * 卸载时整表回收一次即可。
 */
export function releaseBlobUrls(map: Record<string, string>): void {
  for (const url of Object.values(map)) releaseBlobUrl(url)
  for (const key of Object.keys(map)) delete map[key]
}
