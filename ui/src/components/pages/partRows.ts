/**
 * 「标准件」块里一行的形状：`型号` + 自己起的名字（可为空）。
 *
 * 存法（core 约定）：一行 `型号` 或 `型号<Tab>名称`。Tab 是分隔符，所以这里
 * 只按下标切第一处，名称里再有 Tab 也原样留在 `own` 里。
 *
 * 单独一个文件是因为左右两栏现在拆成了两个组件（`PartsField` 管状态、
 * `PartsPicker` 管左栏排版），两边都得认识同一个 `PartRow`；放在任一边的
 * `<script setup>` 里另一侧就 import 不到（SFC 的 setup 块不导出类型）。
 */
export interface PartRow {
  /** 型号 / 完整件号。 */
  model: string
  /** 这一条自己起的名字，空串表示「用目录里的名称」。 */
  own: string
}

/** 把存盘用的行数组拆成 `PartRow[]`。 */
export function splitRows(lines: string[]): PartRow[] {
  return (lines ?? []).map((line) => {
    const at = line.indexOf('\t')
    if (at < 0) return { model: line.trim(), own: '' }
    return { model: line.slice(0, at).trim(), own: line.slice(at + 1).trim() }
  })
}
