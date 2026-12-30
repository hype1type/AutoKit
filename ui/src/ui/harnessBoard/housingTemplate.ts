/**
 * 护套孔位模板：孔数 → 网格排布。
 *
 * 为什么在界面层、不进电气库：电气库只回答「这个厂家件几个孔」，孔位定义的行数由它生成，
 * **不给自由填孔号**（`carre_core::connector_library`）。孔怎么摆是画板的事，且这一版定的是
 * 「排布固定、由界面一套规则统一算，后面要改也只改这里」—— 所以是一条纯函数，
 * 不是每条厂家件都要补一份的数据。
 */

export interface Grid {
  cols: number
  rows: number
}

/**
 * 找最接近「横躺」的网格。
 *
 * 两个罚项：形状太瘦长（`cols/rows` 离 3.0 太远）、格子里留空（`cols*rows > n`）。
 * 空格权重大一些 —— 一个空位比形状差一点更难看。
 *
 * 目标比例从 1.4 改成 3.0 是跟着护套图形一起定的：护套画成**横向跑道**
 * （圆角胶囊 + 圆孔）之后，2×2 那种近方的排布塞进胶囊里就是一块方疙瘩，
 * 跑道感全无；排成一排才立得住。这组权重下 2 孔 2×1、3 孔 3×1、4 孔 4×1、
 * 6 孔 3×2、8 孔 4×2、21 孔 7×3 —— 8 孔以上仍是双排，再往宽就不再像护套了。
 */
export function cavityGrid(count: number): Grid {
  const n = Math.max(1, Math.floor(count))
  let bestCols = n
  let bestScore = Number.POSITIVE_INFINITY
  for (let cols = 1; cols <= n; cols += 1) {
    const rows = Math.ceil(n / cols)
    const empty = cols * rows - n
    const score = Math.abs(cols / rows - 3) + empty * 0.5
    if (score < bestScore - 1e-9) {
      bestScore = score
      bestCols = cols
    }
  }
  return { cols: bestCols, rows: Math.ceil(n / bestCols) }
}

/**
 * 第几个孔（0 起）落在哪一格。
 *
 * **按列从上往下编号，再换下一列**：21 孔护套第 1 列是 1/2/3，这是国内线束图的习惯，
 * 也和第 1 号孔永远在左上角对得上。
 */
export function cavityCell(grid: Grid, index: number): { col: number; row: number } {
  return { col: Math.floor(index / grid.rows), row: index % grid.rows }
}

/**
 * 按走线方向把网格转一下：横着走线的护套行多（高一点，端子线叠得下），
 * 竖着走线的列多（宽一点）。`swap` 不改孔数，只改画出来的样子。
 */
export function orientGrid(grid: Grid, vertical: boolean): Grid {
  const wide = grid.cols >= grid.rows
  if (vertical) return wide ? { cols: grid.cols, rows: grid.rows } : { cols: grid.rows, rows: grid.cols }
  return wide ? { cols: grid.rows, rows: grid.cols } : { cols: grid.cols, rows: grid.rows }
}
