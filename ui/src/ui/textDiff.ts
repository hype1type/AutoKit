/**
 * 两段文本的差异（条目历史用）。
 *
 * 口径：只做「公共前缀 / 公共后缀」+ 逐行，不做完整 LCS —— 填表场景里改的
 * 通常是一行里的一小段（`M10` → `M12`、`45#` → `40Cr`），剥掉前后缀之后
 * 中间那一截就是改动，读起来最直观；真做 LCS 反而会把「改了一个词」拆成
 * 一堆碎字符。复杂度 O(n)，几万字的块也不会卡。
 *
 * 行数**相同**时逐行比（每行各自找前后缀）——多行的块只动其中一行时，
 * 只高亮那一行里的几个字，不会整块变成「删一段 + 加一段」。
 */

export interface DiffSeg {
  /** `=` 没变、`-` 删掉的、`+` 新增的 */
  kind: '=' | '-' | '+'
  text: string
}

/** 一段文字的差异：公共前后缀剥掉，中间按「删 / 增」标出来。 */
export function diffChars(before: string, after: string): DiffSeg[] {
  if (before === after) return before ? [{ kind: '=', text: before }] : []
  // 按码点切，中文 / emoji 都不会被劈成半个
  const b = Array.from(before)
  const a = Array.from(after)
  let start = 0
  while (start < b.length && start < a.length && b[start] === a[start]) start += 1
  let endB = b.length
  let endA = a.length
  while (endB > start && endA > start && b[endB - 1] === a[endA - 1]) {
    endB -= 1
    endA -= 1
  }
  const out: DiffSeg[] = []
  const head = b.slice(0, start).join('')
  if (head) out.push({ kind: '=', text: head })
  const cut = b.slice(start, endB).join('')
  if (cut) out.push({ kind: '-', text: cut })
  const add = a.slice(start, endA).join('')
  if (add) out.push({ kind: '+', text: add })
  const tail = b.slice(endB).join('')
  if (tail) out.push({ kind: '=', text: tail })
  return out
}

/** 两段多行文本的差异（行数相同时逐行比，否则整段比）。 */
export function diffText(before: string, after: string): DiffSeg[] {
  if (before === after) return before ? [{ kind: '=', text: before }] : []
  const bLines = before.split('\n')
  const aLines = after.split('\n')
  if (bLines.length > 1 && bLines.length === aLines.length) {
    const out: DiffSeg[] = []
    bLines.forEach((line, index) => {
      if (index > 0) out.push({ kind: '=', text: '\n' })
      out.push(...diffChars(line, aLines[index] ?? ''))
    })
    return out
  }
  // 行数不同（加了一行 / 删了一行）：整段剥前后缀，改动通常就是中间那几行
  return diffChars(before, after)
}

/**
 * 长段的「删 / 增」分成两行（多行块用）。
 *
 * 短的就地换字（`M10` → `M12`）；整句被替换时一行里红划线和绿字叠在一起，
 * 读起来是「两句话糊成一团」，所以超过几个字就断行。
 */
function layoutLines(segs: DiffSeg[]): DiffSeg[] {
  const out: DiffSeg[] = []
  segs.forEach((seg, index) => {
    const prev = segs[index - 1]
    if (seg.kind === '+' && prev?.kind === '-' && (prev.text.length > 8 || seg.text.length > 8)) {
      out.push({ kind: '=', text: '\n' })
    }
    out.push(seg)
  })
  return out
}

/**
 * 单行值（名称 / 材料 / 标题）怎么排：
 *
 * - 只动一两个字（`M10` → `M12`）→ 就地标字，看得出动的是哪个；
 * - 整段换掉（`六角头自攻锁紧螺钉` → `内六角花形半沉头螺钉`）→ 旧的整行划掉、
 *   新的整行另起：中文没有词边界，红一块绿一块混在一行里根本读不出来。
 */
function inlineDiff(before: string, after: string): DiffSeg[] {
  const segs = diffText(before, after)
  const changed = segs
    .filter((seg) => seg.kind !== '=')
    .reduce((sum, seg) => sum + seg.text.length, 0)
  if (changed <= 6) return segs
  const out: DiffSeg[] = []
  if (before) out.push({ kind: '-', text: before })
  if (before && after) out.push({ kind: '=', text: '\n' })
  if (after) out.push({ kind: '+', text: after })
  return out
}

/**
 * 一个块值的差异（界面直接用这个）。
 *
 * 多行值（标准件清单、表格样的块）按行比，单行值按「改了几个字」分两种情况排。
 */
export function diffValue(before: string, after: string): DiffSeg[] {
  if (before.includes('\n') || after.includes('\n')) return layoutLines(diffText(before, after))
  return inlineDiff(before, after)
}
