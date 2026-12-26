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
  return String(input ?? '')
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
  if (regexMode) return matchesRegex(String(text ?? ''), groups.flat().join(' '))
  if (groups.length === 0) return true
  const hay = String(text ?? '').toLowerCase()
  return groups.some((group) => group.every((term) => hay.includes(term)))
}

/** 搜索框提示里统一用这一句（按当前模式切换说法）。 */
export function searchHint(): string {
  return regexMode ? '正则表达式（忽略大小写）' : '空格=且，中文逗号=或'
}

/** 兼容老的常量引用。 */
export const SEARCH_HINT = '空格=且，中文逗号=或'

// ---------------------------------------------------------------------------
// 正则开关（设置里勾「搜索按正则解析」）
// ---------------------------------------------------------------------------
//
// 不开时规则照旧（空格=且、中文逗号=或）；开了就整串当一个 JavaScript 正则，
// **忽略大小写**地匹配。写成模块级开关而不是参数：用它的地方有七八处，
// 逐个传参改动面太大。

let regexMode = false

/** 设置里开关变化时调它。 */
export function setRegexSearch(on: boolean) {
  regexMode = on
}

/** 现在是不是正则模式（界面上显示提示用）。 */
export function isRegexSearch(): boolean {
  return regexMode
}

/** 用户写错正则（比如 `[` 没闭合）时按「不命中」处理，别把页面炸了。 */
function regexMatches(text: string, pattern: string): boolean {
  try {
    return new RegExp(pattern, 'i').test(text)
  } catch {
    return false
  }
}

/** 正则模式下的匹配：整串一个正则。 */
export function matchesRegex(text: string, pattern: string): boolean {
  if (!pattern.trim()) return true
  return regexMatches(text, pattern.trim())
}