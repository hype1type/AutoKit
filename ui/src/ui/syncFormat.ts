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

export function syncModeLabel(mode: SyncMode, includeLibrary?: boolean): string {
  const base = mode === 'incremental' ? '增量同步' : '覆盖同步'
  if (includeLibrary === undefined) return base
  return `${base}（${includeLibrary ? '含 library' : '不含 library'}）`
}

/** 从二维码文本里解析共享端地址；认不出返回空串。
 *
 * 接受 `192.168.1.8:47821`、`192.168.1.8`（省略端口用默认 47821）、
 * `autokit-sync://192.168.1.8:47821`、`http://192.168.1.8:47821/`。
 * 和 core 的 `sync::parse_address` 一样只支持 IPv4，避免扫到无关二维码也去发请求。
 */
export function parseQrAddress(raw: string): string {
  let text = (raw || '').trim()
  if (!text) return ''
  text = text.replace(/^autokit-sync:\/\//i, '').replace(/^http:\/\//i, '')
  text = text.replace(/\/+$/, '')
  const match = /^(\d{1,3}(?:\.\d{1,3}){3})(?::(\d{1,5}))?$/.exec(text)
  if (!match) return ''
  const octets = match[1].split('.').map(Number)
  if (octets.some((n) => n < 0 || n > 255)) return ''
  const port = match[2] ? Number(match[2]) : 47821
  if (!Number.isInteger(port) || port < 1 || port > 65535) return ''
  return `${match[1]}:${port}`
}