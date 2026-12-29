/**
 * 整束原理图的自动布局（图纸 / 模块化图纸 / 泳道）。
 *
 * 纯函数：输入模型与视图，输出每个元件的初始坐标。用户保存过的坐标永远优先；
 * 自动布局只在「没有保存过」或「新增元件」时补位。
 *
 * 三个视图共享同一套分层排序：先按电气角色分列，再按相邻列的连接关系做
 * barycenter 扫描，把连线交叉尽量压下来。分列只决定「大致区域」，列内顺序
 * 才由拓扑决定，不再单靠编号排。
 */

import type { BoardModel, BoardNode, BoardView } from './schematicBoard'
import type { BoardPositions } from './schematicBoardLayout'

/** 模块化图纸四个分区的横向常量（与几何背景共用）。 */
export const BLOCK_ZONE_X = { power: 24, main: 334, splice: 650, load: 930 } as const
export const BLOCK_ZONE_W = { power: 294, main: 300, splice: 264 } as const
export const BLOCK_NODE_X = { power: 68, main: 366, splice: 724, load: 966 } as const

const KIND_ORDER: Record<string, number> = { fuse: 0, connector: 1, device: 2, splice: 3, ground: 4 }

function buildAdjacency(model: BoardModel): Map<string, Set<string>> {
  const adj = new Map<string, Set<string>>()
  for (const node of model.nodes) adj.set(node.key, new Set())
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

/**
 * 列内按邻居的重心排序。列分得再对，只要列内顺序靠编号，长线就会到处交叉；
 * 这里做几次左右扫描：每个节点的「重心」是相邻列里所有已排邻居 y 的平均值，
 * 按重心从小到大排，没有邻居的保持原顺序。
 */
function sortLayersByBarycenter(layers: BoardNode[][], adj: Map<string, Set<string>>): void {
  if (layers.length <= 1) return
  const rank = new Map<string, number>()
  const buildRank = (): void => {
    for (const layer of layers) {
      layer.forEach((node, index) => rank.set(node.key, index + 1))
    }
  }
  buildRank()
  for (let pass = 0; pass < 4; pass++) {
    const ltr = pass % 2 === 0
    const order = ltr
      ? layers.map((_, i) => i)
      : layers.map((_, i) => layers.length - 1 - i)
    for (const li of order) {
      const side = ltr ? li - 1 : li + 1
      if (side < 0 || side >= layers.length) continue
      const layer = layers[li]
      const weighted = layer.map((node, index) => {
        const nbs = [...(adj.get(node.key) ?? [])]
          .map((key) => rank.get(key))
          .filter((value): value is number => value !== undefined)
        const bary = nbs.length === 0 ? index + 1 : nbs.reduce((sum, value) => sum + value, 0) / nbs.length
        return { node, index, bary }
      })
      weighted.sort((a, b) => a.bary - b.bary || a.index - b.index)
      layers[li] = weighted.map((item) => item.node)
      layer.forEach((node, index) => rank.set(node.key, index + 1))
    }
    buildRank()
  }
}

interface Classified {
  fuses: BoardNode[]
  grounds: BoardNode[]
  mains: BoardNode[]
  loads: BoardNode[]
  devices: BoardNode[]
  splices: BoardNode[]
}

/** 主接插件优先认「有供电 / 搭铁归属线」的；没有归属线时取连接最多的那只。 */
function classifyNodes(model: BoardModel, adj: Map<string, Set<string>>): Classified {
  const fuses = model.nodes.filter((node) => node.kind === 'fuse')
  const grounds = model.nodes.filter((node) => node.kind === 'ground')
  const splices = model.nodes.filter((node) => node.kind === 'splice').sort((a, b) => a.code.localeCompare(b.code))
  const devices = model.nodes.filter((node) => node.kind === 'device').sort((a, b) => a.code.localeCompare(b.code))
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

  return { fuses, grounds, mains, loads, devices, splices }
}

function sheetColumns(model: BoardModel, adj: Map<string, Set<string>>): { list: BoardNode[]; gap: number }[] {
  const { fuses, grounds, mains, loads, devices, splices } = classifyNodes(model, adj)
  const columns = [
    { list: [...fuses, ...grounds], gap: 26 },
    { list: mains, gap: 34 },
    { list: splices, gap: 34 },
    { list: devices, gap: 28 },
    { list: loads, gap: 28 }
  ].filter((col) => col.list.length > 0)
  sortLayersByBarycenter(columns.map((col) => col.list), adj)
  return columns
}

function sheetLayout(model: BoardModel, adj: Map<string, Set<string>>): BoardPositions {
  const out: BoardPositions = {}
  let x = 64
  for (const col of sheetColumns(model, adj)) {
    const width = Math.max(...col.list.map((node) => node.width))
    placeColumn(col.list, x, 112, col.gap, out)
    x += width + 86
  }
  for (const node of model.nodes) if (!out[node.key]) out[node.key] = { x: 64, y: 112 }
  return out
}

function blocksLayout(model: BoardModel, adj: Map<string, Set<string>>): BoardPositions {
  const out: BoardPositions = {}
  const { fuses, grounds, mains, loads, devices, splices } = classifyNodes(model, adj)
  const layers = [[...fuses, ...grounds], mains, splices, [...loads, ...devices]]
  sortLayersByBarycenter(layers, adj)
  const [power, main, splice, load] = layers
  placeColumn(power, BLOCK_NODE_X.power, 112, 28, out)
  placeColumn(main, BLOCK_NODE_X.main, 112, 30, out)
  placeColumn(splice, BLOCK_NODE_X.splice, 186, 44, out)
  placeColumn(load, BLOCK_NODE_X.load, 112, 20, out)
  for (const node of model.nodes) if (!out[node.key]) out[node.key] = { x: BLOCK_NODE_X.power, y: 112 }
  return out
}

function lanesLayout(model: BoardModel, adj: Map<string, Set<string>>): BoardPositions {
  const out: BoardPositions = {}
  const nodes = [...model.nodes].sort(
    (a, b) => KIND_ORDER[a.kind] - KIND_ORDER[b.kind] || a.code.localeCompare(b.code)
  )
  const networkNodes = nodes.filter((node) => node.kind === 'connector' || node.kind === 'device' || node.kind === 'splice')
  const fuses = nodes.filter((node) => node.kind === 'fuse')
  const grounds = nodes.filter((node) => node.kind === 'ground')

  /*
   * 泳道层级：先从电源 / 搭铁出发做 BFS（真实电气流向），没有电源元件时
   * 再从连接最多的接插件出发；剩下的孤立连通块单独补给下一列，不硬塞进第 0 层。
   */
  const level = new Map<string, number>()
  const bfs = (startKeys: string[], base: number): number => {
    const queue: string[] = []
    for (const key of startKeys) {
      if (level.has(key)) continue
      level.set(key, base)
      queue.push(key)
    }
    let max = base
    for (let head = 0; head < queue.length; head++) {
      const cur = queue[head]
      const curLevel = level.get(cur) ?? base
      max = Math.max(max, curLevel)
      for (const nb of adj.get(cur) ?? []) {
        if (level.has(nb)) continue
        level.set(nb, curLevel + 1)
        queue.push(nb)
      }
    }
    return max
  }

  const degree = (node: BoardNode) => adj.get(node.key)?.size ?? 0
  const powerSeeds = [...fuses, ...grounds].map((node) => node.key)
  let maxLevel = powerSeeds.length > 0 ? bfs(powerSeeds, 0) : -1
  const seeds = networkNodes
    .filter((node) => node.kind === 'connector' || node.kind === 'device')
    .sort((a, b) => degree(b) - degree(a) || a.code.localeCompare(b.code))
    .map((node) => node.key)
  for (const seed of seeds) if (!level.has(seed)) maxLevel = Math.max(maxLevel, bfs([seed], Math.max(0, maxLevel)))
  for (const node of networkNodes) {
    if (!level.has(node.key)) {
      maxLevel += 1
      level.set(node.key, maxLevel)
    }
  }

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
  const colList = [...columns.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([, list]) => list)
  sortLayersByBarycenter(colList, adj)
  let laneHeight = 0
  let x = 164
  for (const list of colList) {
    const width = Math.max(...list.map((node) => node.width))
    const height = list.reduce((sum, node) => sum + node.height, 0) + gapY * Math.max(0, list.length - 1)
    laneHeight = Math.max(laneHeight, height)
    placeColumn(list, x, laneTop + 16, gapY, out)
    x += width + 86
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

/**
 * 保存过的坐标优先，新增 / 缺坐标的元件用自动布局补位。
 *
 * 补位时不是直接覆盖：先登记所有人工坐标，再把新元件从自动位置往右推，
 * 直到不压住已有人工元件。否则用户刚把一台拖开，下一次新增元件又把它盖住。
 * 并且按 y 顺序检查已保存坐标自身：并接点改总线柱后变高，旧版面里下面的元件
 * 如果被压住，会原地往下让出 16px 间距，避免打开就看到两个符号叠在一起。
 */
export function mergeBoardLayout(model: BoardModel, view: BoardView, saved: BoardPositions): BoardPositions {
  const auto = autoBoardLayout(model, view)
  const out: BoardPositions = {}
  const occupied: { x1: number; y1: number; x2: number; y2: number }[] = []
  const boxOf = (node: BoardNode, pos: { x: number; y: number }) => ({
    x1: pos.x,
    y1: pos.y,
    x2: pos.x + node.width,
    y2: pos.y + node.height
  })
  const overlap = (a: { x1: number; y1: number; x2: number; y2: number }, b: typeof a) =>
    a.x1 < b.x2 + 16 && a.x2 + 16 > b.x1 && a.y1 < b.y2 + 16 && a.y2 + 16 > b.y1

  const savedNodes = model.nodes
    .filter((node) => {
      const pos = saved[node.key]
      return pos && Number.isFinite(pos.x) && Number.isFinite(pos.y)
    })
    .sort((a, b) => {
      const pa = saved[a.key]
      const pb = saved[b.key]
      return pa.y - pb.y || pa.x - pb.x || a.key.localeCompare(b.key)
    })
  for (const node of savedNodes) {
    const source = saved[node.key]
    let candidate = { x: source.x, y: source.y }
    for (let guard = 0; guard < 64; guard++) {
      const box = boxOf(node, candidate)
      const hit = occupied.find((other) => overlap(box, other))
      if (!hit) break
      candidate = { x: candidate.x, y: hit.y2 + 16 }
    }
    out[node.key] = candidate
    occupied.push(boxOf(node, candidate))
  }
  for (const node of model.nodes) {
    if (out[node.key]) continue
    const base = auto[node.key] ?? { x: 64, y: 112 }
    let candidate = { ...base }
    for (let guard = 0; guard < 64; guard++) {
      const box = boxOf(node, candidate)
      const hit = occupied.find((other) => overlap(box, other))
      if (!hit) break
      candidate = { x: hit.x2 + 32, y: candidate.y }
    }
    out[node.key] = candidate
    occupied.push(boxOf(node, candidate))
  }
  return out
}