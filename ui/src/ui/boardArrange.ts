/**
 * 原理图画板的纯几何交互：框选命中、对齐 / 等距、拖动参考线吸附与标尺刻度。
 * 不碰 DOM / Vue，坐标都是画布世界坐标。
 */

export interface BoardRect {
  key: string
  x: number
  y: number
  width: number
  height: number
}

export interface BoardBox {
  x1: number
  y1: number
  x2: number
  y2: number
}

export interface BoardGuides {
  x: number[]
  y: number[]
}

export type AlignMode = 'left' | 'hcenter' | 'right' | 'top' | 'vcenter' | 'bottom'
export type DistributeAxis = 'h' | 'v'

/** 松手吸附的网格步长（Alt 拖动可以绕过）。 */
export const BOARD_GRID_STEP = 5

export function emptyGuides(): BoardGuides {
  return { x: [], y: [] }
}

export function boundingBox(rects: BoardRect[]): BoardBox | null {
  if (rects.length === 0) return null
  let x1 = Number.POSITIVE_INFINITY
  let y1 = Number.POSITIVE_INFINITY
  let x2 = Number.NEGATIVE_INFINITY
  let y2 = Number.NEGATIVE_INFINITY
  for (const rect of rects) {
    x1 = Math.min(x1, rect.x)
    y1 = Math.min(y1, rect.y)
    x2 = Math.max(x2, rect.x + rect.width)
    y2 = Math.max(y2, rect.y + rect.height)
  }
  return { x1, y1, x2, y2 }
}

/** 与选框有交集的元件都算选中（碰到边就算，不必整个包进去）。 */
export function nodesInMarquee(rects: BoardRect[], box: BoardBox): string[] {
  const x1 = Math.min(box.x1, box.x2)
  const x2 = Math.max(box.x1, box.x2)
  const y1 = Math.min(box.y1, box.y2)
  const y2 = Math.max(box.y1, box.y2)
  if (x2 - x1 < 1 || y2 - y1 < 1) return []
  return rects
    .filter((rect) => rect.x < x2 && rect.x + rect.width > x1 && rect.y < y2 && rect.y + rect.height > y1)
    .map((rect) => rect.key)
}

function uniqueSorted(values: number[]): number[] {
  const out: number[] = []
  for (const value of values.slice().sort((a, b) => a - b)) {
    if (out.length === 0 || Math.abs(out[out.length - 1] - value) > 0.01) out.push(value)
  }
  return out
}

/**
 * 拖动中吸附到其它元件的左 / 中 / 右、顶 / 中 / 底。
 * 返回的 dx / dy 是相对原始拖动位置的修正量，guides 是要画出来的参考线坐标。
 */
export function computeGuideSnap(
  moving: BoardRect[],
  stationary: BoardRect[],
  threshold: number
): { dx: number; dy: number; guides: BoardGuides } {
  const box = boundingBox(moving)
  if (!box || stationary.length === 0 || threshold <= 0) return { dx: 0, dy: 0, guides: emptyGuides() }
  const movingX = [box.x1, (box.x1 + box.x2) / 2, box.x2]
  const movingY = [box.y1, (box.y1 + box.y2) / 2, box.y2]
  const stationaryX: number[] = []
  const stationaryY: number[] = []
  for (const rect of stationary) {
    stationaryX.push(rect.x, rect.x + rect.width / 2, rect.x + rect.width)
    stationaryY.push(rect.y, rect.y + rect.height / 2, rect.y + rect.height)
  }

  const snapAxis = (
    movingLines: number[],
    stationaryLines: number[]
  ): { delta: number; lines: number[] } => {
    let best = Number.POSITIVE_INFINITY
    for (const m of movingLines) {
      for (const s of stationaryLines) {
        const diff = s - m
        if (Math.abs(diff) <= threshold && Math.abs(diff) < Math.abs(best)) best = diff
      }
    }
    if (!Number.isFinite(best)) return { delta: 0, lines: [] }
    const aligned: number[] = []
    for (const m of movingLines) {
      for (const s of stationaryLines) {
        if (Math.abs(m + best - s) < 0.01) aligned.push(s)
      }
    }
    return { delta: best, lines: uniqueSorted(aligned) }
  }

  const x = snapAxis(movingX, stationaryX)
  const y = snapAxis(movingY, stationaryY)
  return { dx: x.delta, dy: y.delta, guides: { x: x.lines, y: y.lines } }
}

/**
 * 松手后的网格吸附：以选区包围盒的左上角为准，整体平移同一修正量，
 * 保证多选拖动的相对间距不被逐个小幅改动。已有参考线吸附的轴跳过。
 */
export function gridSnapDelta(
  rects: BoardRect[],
  step: number,
  skipX = false,
  skipY = false
): { dx: number; dy: number } {
  const box = boundingBox(rects)
  if (!box || step <= 0) return { dx: 0, dy: 0 }
  const dx = skipX ? 0 : Math.round(box.x1 / step) * step - box.x1
  const dy = skipY ? 0 : Math.round(box.y1 / step) * step - box.y1
  return { dx, dy }
}

export function alignRects(rects: BoardRect[], mode: AlignMode): Record<string, { x: number; y: number }> {
  const box = boundingBox(rects)
  if (!box || rects.length < 2) return {}
  const out: Record<string, { x: number; y: number }> = {}
  const cx = (box.x1 + box.x2) / 2
  const cy = (box.y1 + box.y2) / 2
  for (const rect of rects) {
    const x =
      mode === 'left'
        ? box.x1
        : mode === 'right'
          ? box.x2 - rect.width
          : mode === 'hcenter'
            ? cx - rect.width / 2
            : rect.x
    const y =
      mode === 'top'
        ? box.y1
        : mode === 'bottom'
          ? box.y2 - rect.height
          : mode === 'vcenter'
            ? cy - rect.height / 2
            : rect.y
    if (x !== rect.x || y !== rect.y) out[rect.key] = { x, y }
  }
  return out
}

/** 等距分布：首尾两个保持不动，中间的按相等间隙重新排。 */
export function distributeRects(
  rects: BoardRect[],
  axis: DistributeAxis
): Record<string, { x: number; y: number }> {
  if (rects.length < 3) return {}
  const horizontal = axis === 'h'
  const sorted = [...rects].sort((a, b) => {
    const pa = horizontal ? a.x : a.y
    const pb = horizontal ? b.x : b.y
    return pa - pb || a.key.localeCompare(b.key)
  })
  const first = sorted[0]
  const last = sorted[sorted.length - 1]
  const total = horizontal
    ? last.x + last.width - first.x
    : last.y + last.height - first.y
  const used = sorted.reduce((sum, rect) => sum + (horizontal ? rect.width : rect.height), 0)
  const gap = (total - used) / (sorted.length - 1)
  const out: Record<string, { x: number; y: number }> = {}
  let cursor = horizontal ? first.x + first.width + gap : first.y + first.height + gap
  for (let i = 1; i < sorted.length - 1; i++) {
    const rect = sorted[i]
    if (horizontal) {
      out[rect.key] = { x: cursor, y: rect.y }
      cursor += rect.width + gap
    } else {
      out[rect.key] = { x: rect.x, y: cursor }
      cursor += rect.height + gap
    }
  }
  return out
}

const RULER_STEPS = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10000]

/** 标尺主刻度步长：按缩放挑一个让屏幕间距不小于 targetPx 的「整」数。 */
export function rulerStep(zoom: number, targetPx = 56): number {
  const z = Math.max(0.001, zoom)
  for (const step of RULER_STEPS) {
    if (step * z >= targetPx) return step
  }
  return RULER_STEPS[RULER_STEPS.length - 1]
}

export interface RulerTick {
  value: number
  pos: number
}

/** 给定屏幕轴上的 pan / 长度 / 缩放，算落在可见范围内的主刻度。 */
export function rulerTicks(pan: number, length: number, zoom: number, step: number): RulerTick[] {
  if (length <= 0 || zoom <= 0 || step <= 0) return []
  const i0 = Math.floor((0 - pan) / zoom / step)
  const i1 = Math.ceil((length - pan) / zoom / step)
  const out: RulerTick[] = []
  for (let i = i0; i <= i1; i++) {
    const value = i * step
    const pos = value * zoom + pan
    if (pos >= -0.5 && pos <= length + 0.5) out.push({ value, pos })
  }
  return out
}