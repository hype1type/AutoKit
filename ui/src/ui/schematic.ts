/**
 * 回路图（线维图）的布局：行 → 坐标，全是纯函数。
 *
 * 为什么坐标要单独拿出来：图上的错误**不会报错**，只表现为「看着差一点」——
 * 线压住了型号、孔号对不上护套、备用行挤进已用行里。这类毛病只能靠单测钉住。
 *
 * 三条约定：
 *
 * 1. **坐标只在这里算**，组件只画。和走向画布同一个口径（`docs/harness-model.md`
 *    §8 第 5 条「布局是纯函数」）。
 * 2. **图不存任何东西**：换一次接插件就重算一次，不存在「微调过的位置」。
 * 3. **画不出来就少画、不假装**：没有线径写 `?`，没有信号写 `—`，没接线的孔
 *    单独列在下面 —— 不拿孔号去凑一个像样的名字。
 */

import type { ConnectorOutlineRow, SchematicLine, SchematicPinRow } from '../api/harness'
import { mm2Text } from './electricForm'

/** 画布几何。改这些数字要同时看一眼 `SchematicView` 里的字号。 */
export const GEOM = {
  /** viewBox 宽度。中间线区是 224 → 756，540 宽，够放 `466-0.75` 加功能描述。 */
  width: 980,
  /** 上方留给接插件型号。 */
  top: 58,
  rowH: 30,
  nearX: 16,
  nearW: 208,
  farX: 756,
  farW: 208,
  /** 底部留白。 */
  bottom: 22
} as const

/**
 * 对端的一段：连着同一个接插件时画一个框，连着同一个**并接点**时画一枚圆点。
 *
 * 两者不能合成一种东西：框是「另一个接插件」，圆点是「这几根线在这里是通的」。
 */
export interface SchematicBlock {
  /** 对端接插件 id；对端是并接点时为空。 */
  connector: string
  code: string
  /** 这一段的上界 / 下界（含行高的一半）。 */
  y0: number
  y1: number
  /** 对端是并接点时非空：节点 id（画圆点用）。 */
  splice: string
  /** 这个并接点一共挂了几根线（图上标「还有 N 路」）。 */
  wires: number
}

export interface SchematicLayout {
  width: number
  height: number
  /** 每个连线的行中心 y（顺序与入参一致）。 */
  rowY: number[]
  /** 备用行（预留孔）的中心 y，排在连线行下面。 */
  spareY: number[]
  /** 按对端接插件分段。 */
  blocks: SchematicBlock[]
  /** 本端接插件框。 */
  nearBox: { x: number; y: number; w: number; h: number }
}

/**
 * 排一遍图。`spare` 只用来算高度 —— 备用行画在连线行下面。
 */
export function layoutSchematic(rows: SchematicLine[], spare: SchematicPinRow[] = []): SchematicLayout {
  const { width, top, rowH, nearX, nearW, bottom } = GEOM
  const rowY = rows.map((_, index) => top + index * rowH + rowH / 2)
  const spareY = spare.map((_, index) => top + (rows.length + index) * rowH + rowH / 2)
  const lines = rows.length + spare.length
  const innerH = Math.max(lines, 1) * rowH
  const height = top + innerH + bottom

  // 连续且对端是同一个接插件 → 一段；中间断了就另起一段（线表按孔号排，
  // 对端会来回跳，合成一个框会画出一条穿回来的线）
  const blocks: SchematicBlock[] = []
  // 对端是并接点的行，按节点 id 归段（同一个圆点只画一枚）
  const keyOf = (row: SchematicLine) => row.farNode?.id ?? row.farConnector
  rows.forEach((row, index) => {
    const last = blocks[blocks.length - 1]
    if (last && (last.splice || last.connector) === keyOf(row)) {
      last.y1 = rowY[index] + rowH / 2
      return
    }
    blocks.push({
      connector: row.farNode ? '' : row.farConnector,
      code: row.farCode,
      y0: rowY[index] - rowH / 2,
      y1: rowY[index] + rowH / 2,
      splice: row.farNode?.id ?? '',
      wires: row.farNode?.wires ?? 0
    })
  })

  return {
    width,
    height,
    rowY,
    spareY,
    blocks,
    nearBox: { x: nearX, y: top, w: nearW, h: innerH }
  }
}

/** 线径的文字形态：`0.75` / `1.5`，没填是 `?`（**不是 0**）。 */
export function sizeText(size: number | null | undefined): string {
  return size === null || size === undefined ? '?' : mm2Text(size)
}

/** 线上的标注：`466-0.75`。图纸上就是这么写的，线号与线径连在一起。 */
export function wireLabel(row: SchematicLine): string {
  return `${row.wire.no}-${sizeText(row.wire.size)}`
}

/** 孔的标注：`CN1.3`（接插件编号.孔号）。 */
export function pinText(code: string, no: string): string {
  return `${code}.${no}`
}

/**
 * 对端那格该写的字：接插件写 `CN1.3`，并接点只写名字（圆点没有孔）。
 *
 * 并接点写成 `466.` 会把「没有孔」说成「孔号是空的」。
 */
export function farText(row: SchematicLine): string {
  return row.farNode ? row.farNode.label : pinText(row.farCode, row.far.no)
}

/** 并接点圆点旁边那行小字：`466 · 3 路`。 */
export function spliceText(block: SchematicBlock): string {
  return block.wires > 1 ? `${block.code} · ${block.wires} 路` : block.code
}

/** 一行该写的那句人话：优先功能描述，其次信号名，都没有就不编。 */
export function signalText(pin: SchematicPinRow): string {
  return pin.desc.trim() || pin.signal.trim() || '—'
}

/** 颜色：单色是 `蓝`，双色是 `白/蓝`。 */
export function colorText(row: SchematicLine): string {
  const main = row.wire.color.trim()
  const second = row.wire.color2.trim()
  if (main && second) return `${main}/${second}`
  return main
}

/**
 * 搜索命中：线号、信号名、功能描述、对端接插件编号+孔号。
 *
 * 不区分大小写，也认「CN1.3」这种连写的孔位 —— 人在图上看到的就是这个写法。
 */
export function matches(row: SchematicLine, query: string): boolean {
  const word = query.trim().toLowerCase()
  if (!word) return true
  const far = farText(row).toLowerCase()
  const near = pinText(row.farCode, row.near.no).toLowerCase()
  return (
    row.wire.no.toLowerCase().includes(word) ||
    row.near.signal.toLowerCase().includes(word) ||
    row.near.desc.toLowerCase().includes(word) ||
    row.far.signal.toLowerCase().includes(word) ||
    row.far.desc.toLowerCase().includes(word) ||
    far.includes(word) ||
    near.includes(word)
  )
}

/** 过滤：只留命中的行（备用行不参与过滤，它没有线号）。 */
export function filterRows(rows: SchematicLine[], query: string): SchematicLine[] {
  if (!query.trim()) return rows
  return rows.filter((row) => matches(row, query))
}

/** 清单上的那行字：`CN1  8 孔 / 7 根线`。差出来的孔就是数据缺的线。 */
export function outlineText(item: ConnectorOutlineRow): string {
  const gap = item.used - item.wired
  if (gap > 0) return `${item.cavities} 孔 · ${item.wired} 根线 · 缺 ${gap}`
  return `${item.cavities} 孔 · ${item.wired} 根线`
}

/**
 * 线上那枚标签（`466-0.75`）的底宽：12px 字号，拉丁字符按 7.2 估。
 *
 * 估宽而不是量宽：SVG 里量文本要等浏览器排版，图会先抖一下；线号和线径都是
 * ASCII，这个估值误差在一两个像素内，够用。
 */
export function pillWidth(label: string): number {
  return Math.round(label.length * 7.2) + 14
}
