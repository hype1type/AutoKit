/**
 * 走向树：布局与标签（纯函数，可单测；组件只负责画）。
 *
 * 为什么布局在这里而不在 `carre_core`：同一条线束要在界面上、将来的 PDF 上、
 * 导出图上各画一遍，布局参数一旦落进 `meta.json`，换个画布就得改数据
 * （`docs/harness-model.md` §8 第 3、5 条）。所以领域数据里**只有节点和边**。
 *
 * 算法是「先序遍历 + 叶子占行」的简化 tidy tree：
 * - 根的 x 定在第 0 层，子节点依次往右排一层；
 * - 没有子节点的节点占一行（`STEP_Y` 递增），有子节点的取「首尾子节点的中值」。
 *
 * 这足以让一棵树不重叠、不交叉，也不需要把整棵树重排一遍（O(n)）。
 * 不追求「最紧凑」：走向图的读法是「从左往右走」，叶子对齐比省空间重要。
 *
 * **不在这里生成 id**：那是后端的事（`n-0001` / `s-0001`）。前端自己排一套，
 * 换个入口（批量导入）就会撞号。
 */

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../api/harness'

/** 节点框尺寸（画布与布局共用，改一处就够）。 */
export const NODE_W = 132
export const NODE_H = 40
/** 层与层的水平间距 / 兄弟之间的竖直间距。 */
const LEVEL_GAP = 64
const ROW_GAP = 16
export const STEP_X = NODE_W + LEVEL_GAP
export const STEP_Y = NODE_H + ROW_GAP

export interface Point {
  x: number
  y: number
}

/** 摆好的节点：`x` / `y` 是**框的中心**（画的时候减半个框就行）。 */
export interface PlacedNode {
  id: string
  x: number
  y: number
  depth: number
}

/** 一条要画的边（两端都摆好了才画）。 */
export interface PlacedEdge {
  id: string
  from: string
  to: string
  lengthMm: number | null
  lengthSrc: string
}

export interface TreeLayout {
  nodes: PlacedNode[]
  edges: PlacedEdge[]
  /** 内容的外接尺寸（左上角是 0,0；留白交给画布）。 */
  width: number
  height: number
}

/**
 * 树 → 坐标（**框中心**，整体平移到左上角不从负数开始：第 0 层的框左边正好在 0）。
 *
 * 三条防御（数据本该由后端挡住，但视图不许因为一份坏数据白屏）：
 * 1. 两个上级的节点只认第一个上级（否则同一节点会被摆两次）；
 * 2. 环里的节点当叶子处理（递归会兜圈子，直接断在环上）；
 * 3. 找不到根（整份数据成环）时逐个体面地当根摆，**一个节点都不许丢**。
 */
export function layoutTree(nodes: TreeNodeRow[], segments: TreeSegmentRow[]): TreeLayout {
  const known = new Set(nodes.map((node) => node.id).filter(Boolean))
  const children = new Map<string, string[]>()
  const parent = new Map<string, string>()

  for (const segment of segments) {
    const { from, to } = segment
    if (!known.has(from) || !known.has(to) || from === to) continue
    if (parent.has(to)) continue
    parent.set(to, from)
    const list = children.get(from)
    if (list) list.push(to)
    else children.set(from, [to])
  }

  const placed = new Map<string, Point>()
  const placing = new Set<string>()
  let row = 0

  function place(id: string, depth: number): number {
    const done = placed.get(id)
    if (done) return done.y
    placing.add(id)
    const kids = (children.get(id) ?? []).filter((kid) => !placing.has(kid) && !placed.has(kid))
    let y: number
    if (!kids.length) {
      y = row * STEP_Y
      row += 1
    } else {
      const ys = kids.map((kid) => place(kid, depth + 1))
      y = (ys[0] + ys[ys.length - 1]) / 2
    }
    placing.delete(id)
    placed.set(id, { x: depth * STEP_X, y })
    return y
  }

  for (const node of nodes) {
    if (node.id && !parent.has(node.id)) place(node.id, 0)
  }
  // 成环的数据没有根：剩下的当根摆，宁可画得难看也不能少一个节点
  for (const node of nodes) {
    if (node.id && !placed.has(node.id)) place(node.id, 0)
  }

  // 半框的偏移：坐标是**框中心**，不平移的话第 0 层 / 第 0 行的框会伸到负坐标，
  // 画布不留神就裁掉一条边。
  const halfX = NODE_W / 2
  const halfY = NODE_H / 2
  const out: PlacedNode[] = nodes
    .filter((node) => placed.has(node.id))
    .map((node) => {
      const point = placed.get(node.id) as Point
      const depth = Math.round(point.x / STEP_X)
      return { id: node.id, x: point.x + halfX, y: point.y + halfY, depth }
    })

  const edges: PlacedEdge[] = segments
    .filter(
      (segment) =>
        segment.from !== segment.to &&
        placed.has(segment.from) &&
        placed.has(segment.to)
    )
    .map((segment) => ({
      id: segment.id,
      from: segment.from,
      to: segment.to,
      lengthMm: segment.lengthMm,
      lengthSrc: segment.lengthSrc
    }))

  const maxX = out.reduce((max, node) => Math.max(max, node.x), 0)
  const maxY = out.reduce((max, node) => Math.max(max, node.y), 0)
  return {
    nodes: out,
    edges,
    width: out.length ? maxX + halfX : 0,
    height: out.length ? maxY + halfY : 0
  }
}

/** 一个半小时宽的字符算 1，全角（中文）算 2 —— 截断按「看得见的宽度」算。 */
function visualWidth(text: string): number {
  let width = 0
  for (const char of text) {
    width += char.charCodeAt(0) > 0x2e80 ? 2 : 1
  }
  return width
}

/** 截到预算宽度以内，多出来的用省略号（SVG 的 `text` 不会自己折行）。 */
export function clipText(text: string, budget: number): string {
  const raw = String(text ?? '').trim()
  if (visualWidth(raw) <= budget) return raw
  let out = ''
  let width = 0
  for (const char of raw) {
    const step = char.charCodeAt(0) > 0x2e80 ? 2 : 1
    if (width + step > budget - 1) break
    out += char
    width += step
  }
  return `${out}…`
}

/**
 * 节点上下的两行字。
 *
 * 接插件节点以**编号**为主（图上认的是 `HX-0101.C03`，不是「3 号插头」），
 * 型号放第二行 —— 人对图纸的时候手里拿的是型号。其它节点反过来：名称在上。
 */
export function nodeLines(
  node: TreeNodeRow,
  connectors: ConnectorRow[]
): { title: string; sub: string } {
  const connector = connectors.find((item) => item.id === node.connector)
  if (node.kind === '接插件' && connector) {
    return { title: connector.code || '（未编号）', sub: connector.model }
  }
  return { title: node.name || node.kind || '（未命名）', sub: node.kind }
}

/** 分支段上标的长度：**没填就写「未填」**，不能空着让人以为是 0。 */
export function segmentLabel(segment: PlacedEdge): string {
  if (segment.lengthMm === null || segment.lengthMm === undefined) return '长度未填'
  const meters = (segment.lengthMm / 1000).toFixed(2)
  return segment.lengthSrc ? `${meters} m · ${segment.lengthSrc}` : `${meters} m`
}
