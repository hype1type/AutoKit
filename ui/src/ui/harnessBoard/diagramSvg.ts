/**
 * 线束图 SVG 绘制用纯函数：聚焦裁切、护套路径、标题文字排布。
 *
 * 只吃 Board 模型与调色板，不碰 DOM / Canvas / 状态 —— 新画板引擎的
 * `HarnessDiagramLayer.vue` 用这一份画端子线模式，和旧 Canvas 渲染彻底解耦。
 */
import type { Board, BoardHouse } from './boardModel'
import { pillRadius } from './boardCell'
import type { BoardPalette } from './boardPalette'
import type { PinFocus } from './issueFocus'

export interface DiagramFocusCuts {
  /** 只剩护套轮廓的台（台里的线一根不画）。 */
  dimHouses: Set<string>
  /** 要画的主干段 id；`null` = 不裁。 */
  runs: Set<string> | null
  /** 出口竖段、分支环 / 并接点 / 断口、段长数字这些「别人的几何」画不画。 */
  others: boolean
}

export interface DiagramPinLineLook {
  width: number
  opacity: number
  halo: boolean
  draw: boolean
}

export function diagramFocusCuts(board: Board, focus: PinFocus | undefined): DiagramFocusCuts {
  if (focus === undefined) return { dimHouses: new Set(), runs: null, others: true }
  const dimHouses = new Set<string>()
  for (const house of board.houses) if (!focus.pins.has(house.id)) dimHouses.add(house.id)
  let runs: Set<string> | null = null
  if (focus.segments.size > 0) {
    const matched = new Set<string>()
    for (const run of board.runs) if (focus.segments.has(run.id)) matched.add(run.id)
    if (matched.size > 0) runs = matched
  }
  return { dimHouses, runs, others: false }
}

export function traceStrokeOf(pal: BoardPalette, color: string): string {
  if (color === '') return pal.accent
  if (pal.halo !== null && color === pal.halo.color) return pal.halo.edge
  return pal.wire[color] ?? pal.accent
}

export function diagramPinLineLook(hot: boolean, off: 'none' | 'feature' | 'focus'): DiagramPinLineLook {
  if (hot) return { width: 2.4, opacity: 1, halo: true, draw: true }
  if (off === 'focus') return { width: 1.2, opacity: 0, halo: false, draw: false }
  if (off === 'feature') return { width: 1.2, opacity: 0.16, halo: false, draw: true }
  return { width: 1.2, opacity: 1, halo: false, draw: true }
}

export function diagramPinLineHidden(house: BoardHouse, index: number): boolean {
  return house.only && house.hit !== null && house.hit[index] === false
}

/** 护套跑道形路径（含公头舌 / 母头凹），默认舌朝下；上挂件由 g 翻转。 */
export function housePillPath(house: BoardHouse): string {
  const { x, y, w, h } = house
  const r = pillRadius(house)
  const cx = x + w / 2
  const m = Math.max(6, Math.min(20, w / 2 - r - 4))
  const d = 8
  const k = 4
  let p = `M ${x + r} ${y} H ${x + w - r} A ${r} ${r} 0 0 1 ${x + w} ${y + r} V ${y + h - r} A ${r} ${r} 0 0 1 ${x + w - r} ${y + h}`
  if (house.gender === 'male') {
    p += ` L ${cx + m} ${y + h} V ${y + h + d - k} Q ${cx + m} ${y + h + d} ${cx + m - k} ${y + h + d} H ${cx - m + k} Q ${cx - m} ${y + h + d} ${cx - m} ${y + h + d - k} V ${y + h}`
  } else if (house.gender === 'female') {
    p += ` L ${cx + m} ${y + h} V ${y + h - d + k} Q ${cx + m} ${y + h - d} ${cx + m - k} ${y + h - d} H ${cx - m + k} Q ${cx - m} ${y + h - d} ${cx - m} ${y + h - d + k} V ${y + h}`
  }
  p += ` H ${x + r} A ${r} ${r} 0 0 1 ${x} ${y + h - r} V ${y + r} A ${r} ${r} 0 0 1 ${x + r} ${y} Z`
  return p
}

export interface DiagramTitleLine {
  text: string
  x: number
  y: number
  anchor: 'start' | 'middle' | 'end'
  size: number
  fill: string
  weight: number
}

/** 编号 / 名称 / 型号：写在护套外、插合面一侧（背离端子线）。 */
export function houseTitleLines(house: BoardHouse, pal: BoardPalette): DiagramTitleLine[] {
  const cx = house.x + house.w / 2
  const cy = house.y + house.h / 2
  const name = house.name.trim()
  const model = house.model.trim()
  const sub = [name !== '' ? name : '（未填名称）', model === '' ? '—' : model]
  const lines = [house.code, ...sub]
  const LINE_H = 11
  const out: DiagramTitleLine[] = []
  if (house.side === 'down') {
    lines.forEach((text, i) => {
      out.push({
        text,
        x: cx,
        // 与旧画法同一组基线：编号顶格在 h+12，名称 / 型号从 h+23 起每行 11。
        y: i === 0 ? house.y + house.h + 21 : house.y + house.h + 30 + (i - 1) * LINE_H,
        anchor: 'middle',
        size: i === 0 ? 9.5 : 8,
        fill: i === 0 ? pal.ink : pal.muted,
        weight: i === 0 ? 600 : 400
      })
    })
  } else if (house.side === 'left' || house.side === 'right') {
    const tx = house.side === 'left' ? house.x - 7 : house.x + house.w + 7
    const top = cy - (lines.length * LINE_H) / 2
    lines.forEach((text, i) => {
      out.push({
        text,
        x: tx,
        y: top + 9 + i * LINE_H,
        anchor: house.side === 'left' ? 'end' : 'start',
        size: i === 0 ? 9.5 : 8,
        fill: i === 0 ? pal.ink : pal.muted,
        weight: i === 0 ? 600 : 400
      })
    })
  } else {
    const bottom = house.y - 14
    lines.forEach((text, i) => {
      out.push({
        text,
        x: cx,
        y: bottom - (lines.length - 1 - i) * LINE_H,
        anchor: 'middle',
        size: i === 0 ? 9.5 : 8,
        fill: i === 0 ? pal.ink : pal.muted,
        weight: i === 0 ? 600 : 400
      })
    })
  }
  return out
}