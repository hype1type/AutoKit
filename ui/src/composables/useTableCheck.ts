/**
 * 保存前的表格校验（行键空 / 行键重复 / 数值列写了非数字）。
 *
 * 从 `PageView.vue` 提出来：那段是「算完要弹框、弹完要拦住保存」，和页面怎么画无关；
 * 而 `PageView.vue` 已经压在 900 行的线上（§1.2）。
 *
 * 规则本身在 core（`carre_core::table_check`），这里只负责调用 + 报错文案。
 */
import { alertText } from '../ui/feedback'
import { tableCheck, type Entry, type ColumnDef, type RowProblem } from '../api/pages'

export interface TableCheckOptions {
  draft: () => Entry | null
  columns: () => ColumnDef[]
  keyColumn: () => string
  /** 状态栏提示（校验不过时点亮红色）。 */
  status: (text: string) => void
}

export function useTableCheck(options: TableCheckOptions) {
  /**
   * 有问题就弹框列出来并**拦住保存**（返回 false）。
   *
   * 只在「这条真的有表」时查；校验命令本身失败时不拦保存 ——
   * 校验是帮忙的，不该因为校验挂了让用户存不了东西。
   */
  async function tableProblemsOk(): Promise<boolean> {
    const entry = options.draft()
    const table = entry?.表
    const columns = options.columns()
    if (!entry || !table || columns.length === 0) return true

    let problems: RowProblem[] = []
    try {
      problems = await tableCheck(options.keyColumn(), columns, table)
    } catch {
      return true
    }
    if (problems.length === 0) return true

    const lines = problems
      .slice(0, 8)
      .map((item) => `第 ${item.row + 1} 行 · ${item.column}：${item.message}`)
    const more = problems.length > lines.length ? `\n…还有 ${problems.length - lines.length} 处` : ''
    options.status(`表格有 ${problems.length} 处问题，没保存`)
    await alertText(
      `表格里有 ${problems.length} 处问题，先改掉再保存：\n\n${lines.join('\n')}${more}`,
      '保存前校验'
    )
    return false
  }

  return { tableProblemsOk }
}
