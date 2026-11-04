/**
 * 搜索词解析：**空格 = 且，中文逗号 = 或**；再加一条 **`^词` = 排除**。
 *
 * 例：`Q1 螺柱` → 含 Q1 且含螺柱；`Q120，Q121` → 含其一；
 * `Q1 螺柱，^锈` → （含 Q1 且含螺柱）或（不含锈）。
 *
 * 排除项在内部编码成 `-词`（组里以 `-` 开头的词 = 必须不出现），
 * 这样 `parseQuery` / `matchesQuery` 的签名不变，调用方一个都不用改。
 *
 * 只有「纯界面内过滤」的几个框用这个（历史库、资料进度看板）；
 * 走命令的搜索（目录、全库搜索、解析结果筛选）由后端解析，
 * 规则与 `crates/carre-tauri/src/query.rs` 一致 —— 改规则时两边一起改。
 */

/** 逗号：中文逗号为主，顺手也认半角逗号和顿号。 */
const OR_SEPARATORS = /[，,、]/

/** 解析成「或的组」×「且的词」（词已转小写；`-词` 表示排除）。 */
export function parseQuery(input: string): string[][] {
  return input
    .split(OR_SEPARATORS)
    .map((part) => {
      const terms: string[] = []
      for (const raw of part.trim().toLowerCase().split(/\s+/)) {
        if (!raw) continue
        // `^词` = 排除；单独一个 `^` 当普通字符
        if (raw.startsWith('^') && raw.length > 1) terms.push(`-${raw.slice(1)}`)
        else terms.push(raw)
      }
      return terms
    })
    .filter((group) => group.length > 0)
}

/**
 * 一段文本是否命中：任意一组里「必须出现的都出现」且「不能出现的一个都没出现」。
 *
 * 一组里只有排除词时（例：只输入 `^锈`），按「不含锈」算命中。
 */
export function matchesQuery(text: string, groups: string[][]): boolean {
  if (groups.length === 0) return true
  if (regexMode) return matchesRegex(text, groups.flat().join(' '))
  const hay = text.toLowerCase()
  return groups.some((group) => {
    const need = group.filter((term) => !term.startsWith('-'))
    const avoid = group.filter((term) => term.startsWith('-')).map((term) => term.slice(1))
    return need.every((term) => hay.includes(term)) && avoid.every((term) => !hay.includes(term))
  })
}

// ---------------------------------------------------------------------------
// 正则开关（设置里勾「搜索按正则解析」）
// ---------------------------------------------------------------------------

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
export function matchesRegex(text: string, pattern: string): boolean {
  if (!pattern.trim()) return true
  try {
    return new RegExp(pattern.trim(), 'i').test(text)
  } catch {
    return false
  }
}

/** 搜索框提示里统一用这一句（按当前模式切换说法）。 */
export function searchHint(): string {
  return regexMode ? '正则表达式（忽略大小写）' : '空格=且，中文逗号=或，^词=排除'
}

/** 兼容老的常量引用。 */
export const SEARCH_HINT = '空格=且，中文逗号=或，^词=排除'
