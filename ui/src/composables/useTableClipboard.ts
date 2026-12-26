/**
 * 表格的剪贴板与填充动作（Ctrl+V / 右键「粘贴」「向下填充」）。
 *
 * 从 `EntryTable.vue` 里提出来：那块组件只该管「画和接线」，而这里每一段都要
 * 读剪贴板、算新行、报错收场 —— 全是会失败的事，集中一处更好维护，也让
 * EntryTable 守住 §1.2 的 600 行线。
 *
 * 入参一律 getter：草稿、可见列、表格实例都会随条目切换整个换掉。
 */
import { promptText, toastError, toastOk } from '../ui/feedback'
import { fillDown, parseMatrix, pasteMatrix } from '../ui/tableClip'
import { readClipboardText } from '../api/clipboard'

import type { TableRow } from '../api/pages'

/** 表格实例上我们要用的那几个方法（DataTable 的 expose）。 */
export interface TableHandle {
  selectionRange(): { startRow: number; endRow: number; startCol: number; endCol: number } | null
  realRowIndex(displayIndex: number): number
  activeCell(): { row: number; colKey: string } | null
}

export interface TableClipboardOptions {
  editable: () => boolean
  /** 当前要画的（可能是排序后的）行 —— 这里只用真实顺序的行。 */
  rows: () => TableRow[]
  /** 直接改草稿的那个数组。 */
  draftRows: () => TableRow[]
  table: () => TableHandle | null
  /** 显示着的列键（按显示顺序）。 */
  shownKeys: () => string[]
  /** 右键点过的那一格（没有框选时当起点）。 */
  contextCell: () => { row: number; colKey: string }
  /** 提示语（状态栏）。 */
  status: (text: string) => void
  /** 内容改了：父组件标脏。 */
  onDirty: () => void
  /** 行数变了：父组件要重算列宽。 */
  onWidths: () => void
}

export function useTableClipboard(options: TableClipboardOptions) {
  /** 当前要落的起点：框选的左上角；没有框选就用右键点过的那一格；再没有就从第一格开始。 */
  function anchor(): { row: number; col: number } {
    const range = options.table()?.selectionRange() ?? null
    if (range) return { row: range.startRow, col: range.startCol }
    // 没有框选就以「最后点中的那一格」为准（框选插件在固定列上不一定更新）
    const active = options.table()?.activeCell() ?? null
    const keys0 = options.shownKeys()
    if (active) return { row: active.row, col: Math.max(0, keys0.indexOf(active.colKey)) }
    const cell = options.contextCell()
    const keys = options.shownKeys()
    const col = cell.colKey ? keys.indexOf(cell.colKey) : 0
    const real = cell.row >= 0 ? (options.table()?.realRowIndex(cell.row) ?? cell.row) : 0
    return { row: Math.max(0, real), col: Math.max(0, col) }
  }

  /** 把一片文本盖进表里（`matrix` 已经拆好）。 */
  function pasteText(text: string): boolean {
    if (!options.editable()) {
      options.status('先切到编辑态再粘贴')
      return false
    }
    const matrix = parseMatrix(text)
    if (matrix.length === 0) {
      options.status('剪贴板里没有可粘贴的文本')
      return false
    }
    const keys = options.shownKeys()
    if (keys.length === 0) {
      options.status('这一条还没有表列，先在模板里定义列')
      return false
    }
    const start = anchor()
    const result = pasteMatrix(options.rows(), keys, start.row, start.col, matrix)
    options.draftRows().splice(0, options.draftRows().length, ...result.rows)
    options.onDirty()
    if (result.addedRows > 0) options.onWidths()
    const tail = result.skipped > 0 ? ` · ${result.skipped} 格超出列数，已忽略` : ''
    const added = result.addedRows > 0 ? ` · 补了 ${result.addedRows} 行` : ''
    toastOk(`已粘贴 ${result.pasted} 格${added}${tail}`)
    return true
  }

  /** 从系统剪贴板读文本再粘。 */
  async function pasteFromClipboard() {
    try {
      const text = await readClipboardText()
      pasteText(text ?? '')
    } catch (err) {
      toastError(err, '读剪贴板失败')
    }
  }

  /**
   * 向下填充。
   *
   * 目标区域：有框选就填到框选底边，没有就弹框问行数。
   * 种子行 = 起点那一行（框选的第一行若是已有数据，它就是种子）。
   */
  async function fillDownAction(mode: 'copy' | 'series') {
    if (!options.editable()) return
    const keys = options.shownKeys()
    if (keys.length === 0) return
    const range = options.table()?.selectionRange() ?? null
    const startDisplay = range ? range.startRow : options.contextCell().row
    if (startDisplay < 0) {
      options.status('先点一格（或框选一片）再填充')
      return
    }
    const seedRow = options.table()?.realRowIndex(startDisplay) ?? startDisplay
    let endRow = range ? (options.table()?.realRowIndex(range.endRow) ?? range.endRow) : -1
    if (endRow <= seedRow) {
      const answer = await promptText('向下填充几行？', '5', { title: '向下填充' })
      const count = Number((answer ?? '').trim())
      if (!Number.isFinite(count) || count <= 0) return
      endRow = seedRow + count
    }
    const fromCol = range ? range.startCol : 0
    const toCol = range ? range.endCol : keys.length - 1
    const columnKeys = keys.slice(fromCol, toCol + 1)
    const result = fillDown(options.rows(), columnKeys, seedRow, seedRow + 1, endRow, mode)
    options.draftRows().splice(0, options.draftRows().length, ...result.rows)
    options.onDirty()
    if (result.addedRows > 0) options.onWidths()
    toastOk(`已填充 ${result.filled} 格${result.addedRows > 0 ? ` · 补了 ${result.addedRows} 行` : ''}`)
  }

  /** Ctrl+V：焦点不在输入框里就把剪贴板文本盖进表格。 */
  function onKeydown(event: KeyboardEvent) {
    if (!options.editable()) return
    if (!(event.ctrlKey || event.metaKey) || String(event.key ?? '').toLowerCase() !== 'v') return
    const active = document.activeElement as HTMLElement | null
    const typing =
      active?.tagName === 'INPUT' || active?.tagName === 'TEXTAREA' || active?.isContentEditable
    if (typing) return // 在格子编辑器里：留给浏览器正常粘贴
    event.preventDefault()
    void pasteFromClipboard()
  }

  return { pasteText, pasteFromClipboard, fillDownAction, onKeydown }
}
