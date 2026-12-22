/**
 * 回收站当前分类的本地筛选（纯函数）。
 *
 * 支持多个关键词（空格分隔）同时命中；大小写不敏感，`null` / `undefined` 参与拼接时不报错。
 * 真实数据只在内存里筛，不额外请求后端。
 */
export function trashMatch(
  query: string,
  ...parts: (string | number | null | undefined)[]
): boolean {
  const needle = query.trim().toLowerCase()
  if (!needle) return true
  const haystack = parts
    .map((part) => part ?? '')
    .join(' ')
    .toLowerCase()
  return needle.split(/\s+/).every((token) => haystack.includes(token))
}