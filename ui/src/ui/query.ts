/**
 * 搜索词解析：**空格 = 且，中文逗号 = 或**。
 *
 * 例：`Q1 螺柱，Q2 螺钉` → （含 Q1 且含螺柱）或（含 Q2 且含螺钉）。
 *
 * 只有「纯界面内过滤」的几个框用这个（历史库、挂图进度看板）；
 * 走命令的搜索（目录、全库搜索、解析结果筛选）由后端解析，
 * 规则与 `crates/carre-tauri/src/query.rs` 完全一致 —— 改规则时两边一起改。
 */

/** 逗号：中文逗号为主，顺手也认半角逗号和顿号。 */
const OR_SEPARATORS = /[，,、]/

/** 解析成「或的组」×「且的词」（词已转小写）。 */
export function parseQuery(input: string): string[][] {
  return input
    .split(OR_SEPARATORS)
    .map((part) =>
      part
        .trim()
        .toLowerCase()
        .split(/\s+/)
        .filter((term) => term.length > 0)
    )
    .filter((group) => group.length > 0)
}

/** 一段文本是否命中：任意一组里的词全都出现。 */
export function matchesQuery(text: string, groups: string[][]): boolean {
  if (groups.length === 0) return true
  const hay = text.toLowerCase()
  return groups.some((group) => group.every((term) => hay.includes(term)))
}

/** 搜索框提示里统一用这一句。 */
export const SEARCH_HINT = '空格=且，中文逗号=或'
