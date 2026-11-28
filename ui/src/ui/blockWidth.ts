/**
 * 块的占宽：**12 栏逻辑栅格**。
 *
 * 12 栏是逻辑栅格，与设备无关 —— 屏幕上 12 等分、纸上（A4）也 12 等分，
 * 「所见即所得」才成立。基准是从老布局反推的：老 `EntryForm` 是
 * `minmax(230px, 1fr)` 两列，一列 ≈ 228px；12 栏时半栏 = 6 栏 ≈ 228px，
 * 整栏 = 12 栏 = 整行。**所以老模板升级后排版一个像素都不变。**
 *
 * 磁盘上的写法（`"半栏"` / `"整栏"` / `"7栏"`）由 `core` 的
 * `BlockWidth::parse` / `to_text` 决定，这里的 `widthOf` / `widthText`
 * 必须和它保持一致（core 那边有测试守着，两边改一边就会对不上）。
 */

/** 栅格总栏数。改这个数等于改所有已存模板的排版，别动。 */
export const COLUMNS = 12

/**
 * 最窄一档：2 栏（12 栏制下约 68px），够放一个纯数字输入框。
 *
 * 1 栏约 27px，连三位数都显示不下、步进器箭头也摆不开，所以不放开。
 * 和 core 的 `BlockWidth::MIN` 必须一致 —— 不一致的话前端能填 2 栏、
 * 存进模板再读回来被 core 夹成别的值，改一次跳一次。
 */
export const MIN_COLS = 2

/** 老名字的档位：半栏 / 整栏。 */
export const HALF = 6
export const FULL = 12

/** 能带 `占宽` 的东西：块、组里的子字段。 */
export type WidthCarrier = { 占宽?: string | number }

/**
 * 读一个块占几栏。认这几种写法，认不出退回半栏（和 core 的兜底一致）：
 *
 * - `"半栏"` → 6，`"整栏"` / `"全宽"` / `"整行"` → 12（老模板全是这个）
 * - `"7栏"` / `"7"` / `7` → 7（新写法）
 * - 空 / 缺失 / `"奇宽"` → 6
 */
export function widthOf(block: WidthCarrier | null | undefined): number {
  return colsOf(block?.占宽)
}

/** `widthOf` 的裸值版本（从 `占宽` 字段直接算）。 */
export function colsOf(raw: string | number | null | undefined): number {
  if (typeof raw === 'number') return clampCols(raw)
  const text = String(raw ?? '').trim()
  if (text === '半栏') return HALF
  if (text === '整栏' || text === '全宽' || text === '整行') return FULL
  const digits = text.replace(/栏$/, '').trim()
  if (digits === '') return HALF
  const value = Number(digits)
  return Number.isFinite(value) ? clampCols(value) : HALF
}

/** 夹到 2..=12：手改文件写 0 或 40 也不许把栅格撑破。 */
export function clampCols(cols: number): number {
  if (!Number.isFinite(cols)) return HALF
  return Math.min(COLUMNS, Math.max(MIN_COLS, Math.round(cols)))
}

/**
 * 栏数 → 存进模板的样子。
 *
 * 6 / 12 **故意写老词**：绝大多数模板只用到半栏 / 整栏，这样序列化后与升级前
 * 一模一样，用户回滚到老版本也能正常打开。只有真拖成 5 / 7 / 9 这类值才写
 * `"7栏"` —— 老版本认不出会退回半栏，是降级而不是报错。
 */
export function widthText(cols: number): string {
  const value = clampCols(cols)
  if (value === HALF) return '半栏'
  if (value === FULL) return '整栏'
  return `${value}栏`
}

/** 写回块的 `占宽`（就地改，外面负责标脏 / 存盘）。 */
export function setWidth(block: WidthCarrier, cols: number): void {
  block.占宽 = widthText(cols)
}

/**
 * **渲染**时实际占几栏（和 `widthOf` 读数据不同）。
 *
 * 唯一的特例是图片：core 的 `with_layout_defaults` 给它的默认就是整栏，但老模板里
 * 可能写着「半栏」（那时候 `.field.wide` 把所有图片都拉成整行）。渲染时跟着拉满，
 * 免得存量条目的图片从整行缩成半行。
 *
 * 排版算行首（`EntryForm` 里判断哪里换行）必须用这个，不能用 `widthOf` ——
 * 两边规则不一致，行首就会算错。
 */
export function layoutCols(block: WidthCarrier & { 类型?: string }): number {
  return block.类型 === '图片' ? FULL : widthOf(block)
}

export interface RowLayout {
  /** 换行到行首的块键：左边没有同一行的邻块。 */
  starts: Set<string>
  /**
   * 这一行**最后一个**块：右边没有同一行的邻块。
   *
   * 注意别用反：可拖的是「**不在** `ends 里、且后面还有块」的那些 —— 行尾块
   * 右边是换行的空白，拖它会牵动下一行的块，那不叫分配宽度。
   */
  ends: Set<string>
}

/**
 * 一组块在 12 栏里怎么分行。
 *
 * 界面靠它决定两件事：
 *
 * - 块左边那条竖线画不画 —— 换行后的第一个块左边是一片留白，线画在那儿就悬空；
 * - 哪几块右边能拖 —— 只有「右边紧挨着下一块」的那些，见上面 `ends` 的说明。
 *
 * 判定必须用 `layoutCols`（图片强制整栏），和渲染用同一个跨度 —— 两边不一致
 * 行首/行尾就会算错。
 */
export function rowLayoutOf(
  blocks: readonly (WidthCarrier & { 键: string; 类型?: string })[]
): RowLayout {
  const starts = new Set<string>()
  const ends = new Set<string>()
  let used = 0
  for (let index = 0; index < blocks.length; index += 1) {
    const block = blocks[index]
    const cols = layoutCols(block)
    if (used + cols > COLUMNS) used = 0
    if (used === 0) starts.add(block.键)
    used += cols

    // 这一行铺满了，或者已经是最后一个 —— 它是行尾
    const next = blocks[index + 1]
    if (!next || used + layoutCols(next) > COLUMNS) {
      ends.add(block.键)
      used = 0
    }
  }
  return { starts, ends }
}

/**
 * 拖动分隔条时，把「两块宽之和」在两者之间重新分配。
 *
 * `ratio` 是拖动位置在 A 左边缘到 B 右边缘之间的占比（0..1）。
 * 总栏数**不变**（拖动是此消彼长，不是整体加宽），两边各留 `MIN_COLS`。
 *
 * 返回 `null` 表示这次拖动无效：总栏数连两个最小档都放不下（比如 2+2）。
 */
export function splitByDrag(total: number, ratio: number): [number, number] | null {
  const sum = clampCols(total)
  if (sum < MIN_COLS * 2) return null
  const safeRatio = Math.min(1, Math.max(0, ratio))
  const left = Math.min(sum - MIN_COLS, Math.max(MIN_COLS, Math.round(sum * safeRatio)))
  return [left, sum - left]
}

/**
 * 同一行里紧挨着的两块才能拖：前一块的右边缘正好接上后一块的左边缘。
 *
 * 判断靠 DOM 位置而不是栏数相加 —— 栏数相加在「上一行没铺满 + 下一行首块」
 * 时会误判（12 栏里 7+5 铺满，但 7 后面接的可能是下一行的块）。
 */
export function isSameRow(
  before: { right: number; top: number; bottom: number },
  after: { left: number; top: number; bottom: number }
): boolean {
  const sameLine = before.top < after.bottom - 2 && after.top < before.bottom - 2
  return sameLine && Math.abs(after.left - before.right) < 16
}
