/**
 * 分支点 / 段长标签的碰撞避让：纯几何计算，模型先算好位置，绘制与导出直接用。
 */

import { TRUNK_Y, TRUNK_W_MAX } from './boardMetrics'
import type { Board, BoardBranch, BoardFork, BoardHouse, BoardSegmentLabel, BoardSideBranch, BoardSplice } from './boardModel'

interface LabelBox {
  x1: number
  y1: number
  x2: number
  y2: number
}

interface LabelLine {
  x1: number
  y1: number
  x2: number
  y2: number
  /** 线半宽（世界单位），障碍判定时把字框再往外让这么多。 */
  r: number
}

/** 字宽估算：拉丁字符按等宽 5.4，中文按 9（`DIM_FONT` 是 9px）。 */
export function textW(text: string): number {
  let w = 0
  for (const ch of text) w += ch.charCodeAt(0) > 255 ? 9 : 5.4
  return w
}

/** 分支记录上的备注：模型里存一份算好的标签/备注位置，画板与 SVG 直接用。 */
interface BranchLabelPos {
  labelX: number
  labelY: number
  remarkX: number
  remarkY: number
}

function segmentHitsBox(seg: LabelLine, box: LabelBox, pad: number): boolean {
  const minX = box.x1 - pad - seg.r
  const maxX = box.x2 + pad + seg.r
  const minY = box.y1 - pad - seg.r
  const maxY = box.y2 + pad + seg.r
  const dx = seg.x2 - seg.x1
  const dy = seg.y2 - seg.y1
  let t0 = 0
  let t1 = 1
  const clip = (p: number, q: number): boolean => {
    if (Math.abs(p) < 1e-9) return q >= 0
    const t = q / p
    if (p < 0) {
      if (t > t1) return false
      if (t > t0) t0 = t
    } else {
      if (t < t0) return false
      if (t < t1) t1 = t
    }
    return true
  }
  return (
    clip(-dx, seg.x1 - minX) &&
    clip(dx, maxX - seg.x1) &&
    clip(-dy, seg.y1 - minY) &&
    clip(dy, maxY - seg.y1)
  )
}

function boxesOverlap(a: LabelBox, b: LabelBox, pad: number): boolean {
  return a.x1 < b.x2 + pad && a.x2 > b.x1 - pad && a.y1 < b.y2 + pad && a.y2 > b.y1 - pad
}

/**
 * 分支点标签的落位：空心环旁边四个候选位（右下 / 左下 / 右上 / 左上），挑第一个
 * 不与线条、别的文字相撞的。默认右下，但分支点那条出口竖线就在环正下方、
 * 折线/斜线又往两侧铺开，贴着线写会压到线上（用户反馈的 `B 4·30` 就是贴着竖线）。
 *
 * 碰撞只看几何，和 `view` 无关：所以位置在模型里算一次，画的时候直接用 `labelX/labelY`，
 * SVG 导出和截图画面能对上。
 */
export function placeBranchLabels(
  branches: BoardBranch[],
  houses: BoardHouse[],
  stems: Board['stems'],
  forks: BoardFork[],
  sides: BoardSideBranch[],
  splices: BoardSplice[],
  segments: BoardSegmentLabel[],
  left: number,
  right: number
): { branches: BoardBranch[]; sides: BoardSideBranch[] } {
  const lines: LabelLine[] = []
  const boxes: LabelBox[] = []
  // 多条主干车道各画一条横线作为障碍，避免标签压到别的车道的主干上
  const laneSet = new Set<number>([TRUNK_Y])
  for (const item of branches) laneSet.add(item.y)
  for (const y of laneSet) lines.push({ x1: left, y1: y, x2: right, y2: y, r: TRUNK_W_MAX / 2 + 1 })
  for (const stem of stems) lines.push({ ...stem, r: 1.8 })
  for (const side of sides) lines.push({ x1: side.x, y1: side.fromY, x2: side.x, y2: side.y, r: 1.5 })
  for (const house of houses) {
    boxes.push({ x1: house.x, y1: house.y, x2: house.x + house.w, y2: house.y + house.h })
    lines.push({ ...house.rail, r: 1.4 })
    if (house.drop !== null) {
      const drop = house.drop
      lines.push({ x1: drop.x, y1: drop.y1, x2: drop.x, y2: drop.y2, r: 1.8 })
      // 斜线画法：从基线直接斜插到吊件，折线避让也要算上这一刀
      const originX = house.feed === null ? drop.x : house.feed.x1
      if (house.feed !== null) {
        lines.push({
          x1: originX,
          y1: house.baseY,
          x2: drop.x,
          y2: drop.y1,
          r: 1.8
        })
      }
    }
    if (house.feed !== null) lines.push({ ...house.feed, r: 1.4 })
  }
  for (const seg of segments) {
    if (seg.text === '') continue
    const half = (seg.text.length * 5.4 + 4) / 2
    boxes.push({ x1: seg.x - half, y1: seg.y - 9, x2: seg.x + half, y2: seg.y + 2 })
  }
  for (const splice of splices) {
    if (!splice.placed) continue
    boxes.push({ x1: splice.x - 5, y1: splice.y - 5, x2: splice.x + 5, y2: splice.y + 5 })
    const head = splice.name === '' ? splice.id : splice.name
    const w = (head.length + 6) * 5.4
    boxes.push({ x1: splice.x + 4, y1: splice.labelY - 5, x2: splice.x + 4 + w, y2: splice.labelY + 5 })
  }
  for (const fork of forks) {
    const w = fork.label.length * 5.4 + 10
    boxes.push({ x1: fork.x - w, y1: fork.y - 9, x2: fork.x + w, y2: fork.y + 9 })
  }

  const placedBoxes: LabelBox[] = []
  const pickBox = (candidates: LabelBox[]): LabelBox => {
    const bad = (box: LabelBox): number => {
      let score = 0
      for (const line of lines) if (segmentHitsBox(line, box, 3)) score += 1
      for (const b of boxes) if (boxesOverlap(box, b, 3)) score += 1
      for (const b of placedBoxes) if (boxesOverlap(box, b, 4)) score += 1
      return score
    }
    let pick = candidates[0]
    let pickScore = Number.POSITIVE_INFINITY
    for (const box of candidates) {
      const score = bad(box)
      if (score < pickScore) {
        pick = box
        pickScore = score
      }
      if (score === 0) break
    }
    placedBoxes.push(pick)
    return pick
  }

  const out = branches.map((item) => {
    const text = `${item.short} ${item.own}\u00b7${item.along}`
    // 留一个勾位的宽：`view.checked` 命中时会多画一个 `✓`
    const labelW = textW(text) + 5.4 + 2
    const remark = item.remark.trim()
    const remarkW = remark === '' ? 0 : textW(remark) + 4
    // 有备注时把「标签 + 备注」当成一个两行块一起落位，两块之间不会自己叠上
    const w = Math.max(labelW, remarkW)
    const h = remark === '' ? 10 : 21
    const gapX = 12
    const gapY = 8
    const candidates: LabelBox[] = [
      { x1: item.x + gapX, y1: item.y + gapY, x2: item.x + gapX + w, y2: item.y + gapY + h },
      { x1: item.x - gapX - w, y1: item.y + gapY, x2: item.x - gapX, y2: item.y + gapY + h },
      { x1: item.x + gapX, y1: item.y - gapY - h, x2: item.x + gapX + w, y2: item.y - gapY },
      { x1: item.x - gapX - w, y1: item.y - gapY - h, x2: item.x - gapX, y2: item.y - gapY }
    ]
    const pick = pickBox(candidates)
    const pos: BranchLabelPos = {
      labelX: pick.x1,
      labelY: pick.y1,
      remarkX: pick.x1,
      remarkY: pick.y1 + 11
    }
    return { ...item, ...pos }
  })

  /*
   * 二级分支点（吊线脚下的 A1 / A1.1）：标签同样落位，备注另起一行。母件轮廓、
   * 吊线和旁边的接插件都算障碍，所以不会压到护套上。
   */
  const sideOut = sides.map((item) => {
    const text = item.mm === null ? item.label : `${item.label} ${item.mm}`
    const labelW = textW(text) + 2
    const remark = item.remark.trim()
    const remarkW = remark === '' ? 0 : textW(remark) + 4
    const w = Math.max(labelW, remarkW)
    const h = remark === '' ? 10 : 21
    const x = item.x
    const y = item.y
    const candidates: LabelBox[] = [
      { x1: x + 9, y1: y - 5, x2: x + 9 + w, y2: y - 5 + h },
      { x1: x - 9 - w, y1: y - 5, x2: x - 9, y2: y - 5 + h },
      { x1: x + 9, y1: y + 9, x2: x + 9 + w, y2: y + 9 + h },
      { x1: x - 9 - w, y1: y + 9, x2: x - 9, y2: y + 9 + h },
      { x1: x + 9, y1: y - 9 - h, x2: x + 9 + w, y2: y - 9 },
      { x1: x - 9 - w, y1: y - 9 - h, x2: x - 9, y2: y - 9 }
    ]
    const pick = pickBox(candidates)
    return {
      ...item,
      labelX: pick.x1,
      labelY: pick.y1,
      remarkX: pick.x1,
      remarkY: pick.y1 + 11
    }
  })
  return { branches: out, sides: sideOut }
}

/**
 * 主干上的段长字：两段靠得太近就上下错一层，不许叠成一团。
 *
 * 字是居中画的，宽按字数估（等宽数字约 5.4px/字）。只有两档：主线一档
 * （`TRUNK_Y - 12`）和往上让 11px 的备用档。以前所有字都挤在同一档上，
 * 只要相邻两段的中点近于字宽就会叠 —— 400 和 380 这种相邻段、或者短段
 * （50mm 只画 30px）连成串时，数字直接糊成一片。
 */
export function spreadSegmentLabels(rows: BoardSegmentLabel[]): BoardSegmentLabel[] {
  const widthOf = (text: string): number => text.length * 5.4 + 6
  // 每条主干车道各自排两档，互不干扰：不按 y 分组时，下面车道的数字会被上面车道的数字顶歪
  const rightAt = new Map<number, number[]>()
  for (const row of [...rows].sort((a, b) => a.x - b.x)) {
    const lane = Math.round(row.y)
    let right = rightAt.get(lane)
    if (right === undefined) {
      right = [Number.NEGATIVE_INFINITY, Number.NEGATIVE_INFINITY]
      rightAt.set(lane, right)
    }
    const half = widthOf(row.text) / 2
    let layer = row.x - half < right[0] + 4 ? 1 : 0
    // 两档都放不下（连着三段极短）：挪到右边界更小的那档，尽量少叠而不是叠在正中
    if (layer === 1 && row.x - half < right[1] + 4) layer = right[0] <= right[1] ? 0 : 1
    right[layer] = row.x + half
    row.y += layer === 1 ? -11 : 0
  }
  return rows
}

