/**
 * 整束原理图的自动布局（图纸 / 模块化图纸 / 泳道）。
 *
 * 纯函数：输入模型与视图，输出每个元件的初始坐标。用户保存过的坐标永远优先；
 * 自动布局只在「没有保存过」或「新增元件」时补位。
 */

import type { BoardModel, BoardNode, BoardView } from './schematicBoard'
import type { BoardPositions } from './schematicBoardLayout'

/** 模块化图纸四个分区的横向常量（与几何背景共用）。 */
export const BLOCK_ZONE_X = { power: 24, main: 334, splice: 650, load: 930 } as const
export const BLOCK_ZONE_W = { power: 294, main: 300, splice: 264 } as const
export const BLOCK_NODE_X = { power: 68, main: 366, splice: 724, load: 966 } as const

const KIND_ORDER: Record<string, number> = { fuse: 0, connector: 1, splice: 2, ground: 3 }

function buildAdjacency(model: BoardModel): Map<string, Set<string>> {
  const adj = new Map<string, Set<string>>()
  const link = (a: string, b: string) => {
    if (!adj.has(a)) adj.set(a, new Set())
    if (!adj.has(b)) adj.set(b, new Set())
    adj.get(a)!.add(b)
    adj.get(b)!.add(a)
  }
  for (const wire of model.wires) link(wire.from.nodeKey, wire.to.nodeKey)
  for (const item of model.links) link(item.from.nodeKey, item.to.nodeKey)
  return adj
}

function placeColumn(
  list: BoardNode[],
  x: number,
  top: number,
  gap: number,
  out: BoardPositions
): number {
  let y = top
  let maxY = top
  for (const node of list) {
    out[node.key] = { x, y }
    y += node.height + gap
    maxY = Math.max(maxY, y - gap)
  }
  return maxY
}

interface Classified {
  fuses: BoardNode[]
  grounds: BoardNode[]
  mains: BoardNode[]
  loads: BoardNode[]
  splices: BoardNode[]
}

/** 主接插件优先认「有供电 / 搭铁归属线」的；没有归属线时取连接最多的那只。 */
function classifyNodes(model: BoardModel, adj: Map<string, Set<string>>): Classified {
  const fuses = model.nodes.filter((node) => node.kind === 'fuse')
  const grounds = model.nodes.filter((node) => node.kind === 'ground')
  const splices = model.nodes.filter((node) => node.kind === 'splice').sort((a, b) => a.code.localeCompare(b.code))
  const connectors = model.nodes
    .filter((node) => node.kind === 'connector')
    .sort((a, b) => a.code.localeCompare(b.code))

  const linked = new Set<string>()
  for (const item of model.links) {
    for (const end of [item.from, item.to]) {
      if (end.nodeKey.startsWith('conn:')) linked.add(end.nodeKey)
    }
  }
  let mains = connectors.filter((node) => linked.has(node.key))
  if (mains.length === 0 && connectors.length > 0) {
    const degree = (node: BoardNode) => adj.get(node.key)?.size ?? 0
    const best = [...connectors].sort((a, b) => degree(b) - degree(a) || a.code.localeCompare(b.code))[0]
    mains = [best]
  }
  const mainKeys = new Set(mains.map((node) => node.key))
  const loads = connectors.filter((node) => !mainKeys.has(node.key))

  return { fuses, grounds, mains, loads, splices }
}

function sheetLayout(model: BoardModel, adj: Map<string, Set<string>>): BoardPositions {
  const out: BoardPositions = {}
  const { fuses, grounds, mains, loads, splices } = classifyNodes(model, adj)
  const columns: { list: BoardNode[]; gap: number }[] = [
    { list: [...fuses, ...grounds], gap: 26 },
    { list: mains, gap: 34 },
    { list: splices, gap: 34 },
    { list: loads, gap: 28 }
  ].filter((col) => col.list.length > 0)
  let x = 64
  for (const col of columns) {
    const width = Math.max(...col.list.map((node) => node.width))
    placeColumn(col.list, x, 112, col.gap, out)
    x += width + 86
  }
  for (const node of model.nodes) if (!out[node.key]) out[node.key] = { x: 64, y: 112 }
  return out
}

function blocksLayout(model: BoardModel, adj: Map<string, Set<string>>): BoardPositions {
  const out: BoardPositions = {}
  const { fuses, grounds, mains, loads, splices } = classifyNodes(model, adj)
  placeColumn([...fuses, ...grounds], BLOCK_NODE_X.power, 112, 28, out)
  placeColumn(mains, BLOCK_NODE_X.main, 112, 30, out)
  placeColumn(splices, BLOCK_NODE_X.splice, 186, 44, out)
  placeColumn(loads, BLOCK_NODE_X.load, 112, 20, out)
  for (const node of model.nodes) if (!out[node.key]) out[node.key] = { x: BLOCK_NODE_X.power, y: 112 }
  return out
}

function lanesLayout(model: BoardModel, adj: Map<string, Set<string>>): BoardPositions {
  const out: BoardPositions = {}
  const nodes = [...model.nodes].sort(
    (a, b) => KIND_ORDER[a.kind] - KIND_ORDER[b.kind] || a.code.localeCompare(b.code)
  )
  const networkNodes = nodes.filter((node) => node.kind === 'connector' || node.kind === 'splice')
  const fuses = nodes.filter((node) => node.kind === 'fuse')
  const grounds = nodes.filter((node) => node.kind === 'ground')

  const level = new Map<string, number>()
  const bfs = (startKeys: string[]) => {
    const queue: string[] = []
    for (const key of startKeys) {
      if (level.has(key)) continue
      level.set(key, 0)
      queue.push(key)
    }
    for (let head = 0; head < queue.length; head++) {
      const cur = queue[head]
      const next = (level.get(cur) ?? 0) + 1
      for (const nb of adj.get(cur) ?? []) {
        if (level.has(nb)) continue
        level.set(nb, next)
        queue.push(nb)
      }
    }
  }

  const degree = (node: BoardNode) => adj.get(node.key)?.size ?? 0
  const seeds = networkNodes
    .filter((node) => node.kind === 'connector')
    .sort((a, b) => degree(b) - degree(a) || a.code.localeCompare(b.code))
    .map((node) => node.key)
  for (const seed of seeds) if (!level.has(seed)) bfs([seed])
  for (const node of networkNodes) if (!level.has(node.key)) bfs([node.key])

  fuses.forEach((node, i) => {
    out[node.key] = { x: 164 + i * 236, y: 84 }
  })
  const laneTop = 188
  const columns = new Map<number, BoardNode[]>()
  for (const node of networkNodes) {
    const lv = level.get(node.key) ?? 0
    if (!columns.has(lv)) columns.set(lv, [])
    columns.get(lv)!.push(node)
  }
  const gapY = 28
  let laneHeight = 0
  let x = 164
  const colList = [...columns.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([, list]) => {
      list.sort((a, b) => KIND_ORDER[a.kind] - KIND_ORDER[b.kind] || a.code.localeCompare(b.code))
      const width = Math.max(...list.map((node) => node.width))
      const height = list.reduce((sum, node) => sum + node.height, 0) + gapY * Math.max(0, list.length - 1)
      laneHeight = Math.max(laneHeight, height)
      return { list, width }
    })
  for (const col of colList) {
    placeColumn(col.list, x, laneTop + 16, gapY, out)
    x += col.width + 86
  }
  const groundTop = laneTop + Math.max(laneHeight + 32, 160) + 72
  grounds.forEach((node, i) => {
    out[node.key] = { x: 164 + i * 190, y: groundTop }
  })
  for (const node of nodes) if (!out[node.key]) out[node.key] = { x: 164, y: laneTop + 16 }
  return out
}

export function autoBoardLayout(model: BoardModel, view: BoardView): BoardPositions {
  if (model.nodes.length === 0) return {}
  const adj = buildAdjacency(model)
  if (view === 'sheet') return sheetLayout(model, adj)
  if (view === 'blocks') return blocksLayout(model, adj)
  return lanesLayout(model, adj)
}

/** 保存过的坐标优先，新增 / 缺坐标的元件用自动布局补位。 */
export function mergeBoardLayout(model: BoardModel, view: BoardView, saved: BoardPositions): BoardPositions {
  const auto = autoBoardLayout(model, view)
  const out: BoardPositions = {}
  for (const node of model.nodes) {
    const pos = saved[node.key]
    out[node.key] = pos && Number.isFinite(pos.x) && Number.isFinite(pos.y) ? { x: pos.x, y: pos.y } : auto[node.key]
  }
  return out
}