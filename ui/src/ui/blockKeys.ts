/**
 * 新块的**键**（数据落点）怎么起名。
 *
 * ## 为什么要规则，而不是「拿显示名当键」
 *
 * 键是数据落点，**定了就不能改**（改键 = 迁移存量数据，见 `AGENTS.md`）。以前新块的键
 * 默认叫「新块」，跟着用户改的显示名走，于是同一块在「件号」和「新块」之间反复横跳；
 * 而显示名是随时会改的（「线束」改成「前门线束」），拿它当键，改一次名字就得迁一次数据。
 *
 * 所以：**键只看类型，显示名随便改**。
 *
 * ## 规则
 *
 * `类型代号 + 两位序号`：`txt01` / `sel02` / `tbl01` / `ref03`。
 *
 * - 类型代号取自英文缩写，一眼能看出这块是什么（`img` 是图片，`ref` 是引用）；
 * - 序号**同类型内递增，且不复用空号**（删掉 `sel02` 后下一块仍是 `sel03`）——
 *   复用会让「指向已删块的引用」悄悄指到新块上；
 * - 全 ASCII：脚本 / CATIA 宏里能直接当变量名，CSV、Markdown 导出里也不会有编码麻烦。
 *
 * 键在弹窗里**仍然可以手改**（有人就喜欢 `件号` 这种键），改动不受这套规则约束。
 */
import type { BlockDef } from '../api/pages'

/** 类型 → 键前缀。加新块类型时**这里必须补一行**（漏了会落到 `blk`，两种块抢一个号段）。 */
export const KEY_PREFIX: Record<string, string> = {
  文字: 'txt',
  长文本: 'mem',
  数值: 'num',
  日期: 'dat',
  下拉: 'opt',
  链接: 'lnk',
  图片: 'img',
  附件: 'att',
  标准件: 'std',
  标签: 'tag',
  选型: 'sel',
  原理图: 'sch',
  线束: 'hrn',
  分组: 'grp',
  表格: 'tbl',
  判断: 'jud',
  复制: 'cpy',
  脚本: 'scr',
  CATIA宏: 'mac',
  知识工程: 'kb',
  BOM清单: 'bom',
  交叉引用: 'ref',
  小标题: 'hd',
  分隔线: 'hr'
}

/** 认不出的类型用 `blk`，别让它没键可用。 */
export function prefixOf(kind: string): string {
  return KEY_PREFIX[kind] ?? 'blk'
}

/** 这个键是不是「自动起的」（类型代号 + 数字，或老版本的「新块」「新块2」）。 */
export function isAutoKey(key: string, kind?: string): boolean {
  const text = key.trim()
  if (!text) return true
  if (/^新块\d*$/.test(text)) return true
  const prefix = kind ? prefixOf(kind) : '[a-z]{2,3}'
  return new RegExp(`^${prefix}\\d{2,}$`).test(text)
}

/**
 * 下一个可用键：同前缀里**已用到的最大号 + 1**（不是「第一个空号」，见文件头）。
 *
 * 两位起、超过 99 自然变成三位（`txt100`），不截断 —— 截断会撞号。
 */
export function nextKey(kind: string, taken: readonly string[]): string {
  const prefix = prefixOf(kind)
  let max = 0
  for (const key of taken) {
    const match = new RegExp(`^${prefix}(\\d+)$`).exec(key.trim())
    if (match) max = Math.max(max, Number(match[1]))
  }
  return `${prefix}${String(max + 1).padStart(2, '0')}`
}

/** 模板里所有块的键（含组子块？不含 —— 子键是另一个命名空间）。 */
export function keysOf(blocks: readonly BlockDef[]): string[] {
  return blocks.map((block) => block.键)
}
