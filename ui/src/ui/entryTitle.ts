/**
 * 条目标题怎么从「标题来源块」算出来（纯函数）。
 *
 * 块的值有三种形态，都要能读成一行字：
 * - 普通字段 / 下拉 / 日期 → 字符串；
 * - 多值（标准件、多选）→ 空格拼接；
 * - 对象（知识工程那类）→ 优先零件编号，其次文件名。
 *
 * 以前这段嵌在 `PageView.vue` 的 `titleFrom` 里，形状一变就得手动打开页面看点出来
 * 对不对；现在能直接对着三种值类型断言。
 */
import type { Entry } from '../api/pages'

export function titleFromBlock(entry: Entry, key: string): string {
  if (!key) return ''
  const value = entry.块?.[key]
  if (value == null) return ''
  if (Array.isArray(value)) return value.map((item) => String(item)).join(' ').trim()
  if (typeof value === 'object') {
    const record = value as Record<string, unknown>
    return String(record.零件编号 ?? record.文件名 ?? '').trim()
  }
  return String(value).trim()
}
