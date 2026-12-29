/**
 * 拓扑节点页签的多视图纯函数：走向树图模型、树形布局、路径链、分组卡片。
 *
 * 所有视图都从同一份走向树（nodes + segments）推导，不存坐标、不改数据；
 * 接插件只作为只读上下文节点参与图形与路径，列表 / 表格 / 卡片只列拓扑节点。
 */
import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../api/harness'
import { branchLabels, displayName } from './harnessTree'

export type TopologyViewMode = 'list' | 'tree' | 'ortho' | 'table' | 'paths' | 'cards' | 'route'

export const TOPOLOGY_VIEW_OPTIONS: { id: TopologyViewMode; label: string }[] = [
  { id: 'list', label: '清单' },
  { id: 'tree', label: '树形图' },
  { id: 'ortho', label: '正交拓扑' },
  { id: 'table', label: '表格' },
  { id: 'paths', label: '路径链' },
  { id: 'cards', label: '分组卡片' },
  { id: 'route', label: '走向' }
]

export const CARD_KINDS = ['分支点', '过孔', '固定点'] as const

export interface TopologyGraphNode {
  id: string
  kind: string
  label: string
  parentId: string
  parentLabel: string
  depth: number
  childCount: number
  childIds: string[]
  segmentId: string
  lengthMm: number | null
  lengthSrc: string
  isConnector: boolean
  isTopology: boolean
}

export interface TopologyGraph {
  rootIds: string[]
  nodes: TopologyGraphNode[]
  byId: Map<string, TopologyGraphNode>
  children: Map<string, string[]>
  childEdges: Map<string, TreeSegmentRow[]>
  leaves: string[]
}

export interface TopologyPath {
  id: string
  leafId: string
  nodes: TopologyGraphNode[]
  edges: TreeSegmentRow[]
  totalMm: number
  missingLength: boolean
}

export interface TopologyTreeLayoutOptions {
  nodeWidth?: number
  nodeHeight?: number
  gapX?: number
  rowHeight?: number
  paddingX?: number
  paddingY?: number
}

export interface TopologyLayoutNode {
  id: string
  x: number
  y: number
  depth: number
  parentId: string
}

export interface TopologyTreeLayout {
  nodes: TopologyLayoutNode[]
  width: number
  height: number
  nodeWidth: number
  nodeHeight: number
}

export function topologyKindClass(kind: string): string {
  if (kind === '分支点') return 'branch'
  if (kind === '过孔') return 'grommet'
  if (kind === '固定点') return 'fixed'
  return 'connector'
}

/** 视图里带类型角标的短名称：分支点显示字母/自定义名，过孔与固定点显示名称。 */
export function topologyViewLabel(node: TreeNodeRow, connectors: ConnectorRow[], labels: Map<string, string>): string {
  if (node.kind === '接插件') return displayName(node, connectors, labels) || '接插件'
  if (node.name.trim() !== '') return node.name.trim()
  if (node.kind === '分支点') {
    const letter = labels.get(node.id)
    if (letter) return letter
    return displayName(node, connectors, labels).replace(/^分支点\s*/, '') || '未命名'
  }
  return '未命名'
}

/** 把走向树整理成以有效边为准的只读图模型（忽略并接点、自环与坏边）。 */
export function buildTopologyGraph(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  connectors: ConnectorRow[]
): TopologyGraph {
  const live = nodes.filter((node) => node.id.trim() !== '' && node.kind !== '并接点')
  const rawById = new Map(live.map((node) => [node.id, node]))
  const liveIds = new Set(live.map((node) => node.id))
  const edges = segments.filter(
    (segment) =>
      segment.from !== segment.to &&
      liveIds.has(segment.from) &&
      liveIds.has(segment.to)
  )
  const incoming = new Map<string, TreeSegmentRow>()
  const rawChildren = new Map<string, TreeSegmentRow[]>()
  for (const segment of edges) {
    if (!incoming.has(segment.to)) incoming.set(segment.to, segment)
    const list = rawChildren.get(segment.from) ?? []
    list.push(segment)
    rawChildren.set(segment.from, list)
  }
  const labels = branchLabels(live, edges)
  const ordered: TopologyGraphNode[] = []
  const visited = new Set<string>()
  const rootIds: string[] = []

  const visit = (id: string, depth: number, forcedRoot = false): void => {
    if (visited.has(id) || !rawById.has(id)) return
    visited.add(id)
    const raw = rawById.get(id)!
    // 成环 / 坏数据回退出来的起点要断开它那条入边，否则路径链会整条断在环上。
    const parentSeg = forcedRoot ? undefined : incoming.get(id)
    const parentRaw = parentSeg ? rawById.get(parentSeg.from) : undefined
    ordered.push({
      id: raw.id,
      kind: raw.kind,
      label: topologyViewLabel(raw, connectors, labels),
      parentId: parentSeg && rawById.has(parentSeg.from) ? parentSeg.from : '',
      parentLabel: parentRaw ? topologyViewLabel(parentRaw, connectors, labels) : '',
      depth,
      childCount: 0,
      childIds: [],
      segmentId: parentSeg?.id ?? '',
      lengthMm: parentSeg?.lengthMm ?? null,
      lengthSrc: parentSeg?.lengthSrc ?? '',
      isConnector: raw.kind === '接插件',
      isTopology: raw.kind !== '接插件'
    })
    for (const seg of rawChildren.get(id) ?? []) visit(seg.to, depth + 1)
  }

  for (const node of live) {
    if (!incoming.has(node.id)) {
      rootIds.push(node.id)
      visit(node.id, 0)
    }
  }
  // 坏数据（成环 / 全被指向上级）时也把剩余节点挂进图里，避免视图空白。
  for (const node of live) {
    if (!visited.has(node.id)) {
      rootIds.push(node.id)
      visit(node.id, 0, true)
    }
  }

  const byId = new Map(ordered.map((node) => [node.id, node]))
  const children = new Map<string, string[]>()
  const childEdges = new Map<string, TreeSegmentRow[]>()
  const edgeByChild = new Map<string, TreeSegmentRow>()
  for (const segment of edges) {
    if (incoming.get(segment.to)?.id === segment.id) edgeByChild.set(segment.to, segment)
  }
  for (const node of ordered) {
    if (!node.parentId || !byId.has(node.parentId)) continue
    const kids = children.get(node.parentId) ?? []
    kids.push(node.id)
    children.set(node.parentId, kids)
    const segment = edgeByChild.get(node.id)
    if (segment) {
      const list = childEdges.get(node.parentId) ?? []
      list.push(segment)
      childEdges.set(node.parentId, list)
    }
  }
  for (const node of ordered) {
    node.childIds = children.get(node.id) ?? []
    node.childCount = node.childIds.length
  }
  const leaves = ordered.filter((node) => node.childCount === 0).map((node) => node.id)
  return { rootIds, nodes: ordered, byId, children, childEdges, leaves }
}

/** 每条「起点 → 末端」路径，含沿途分支段与累计长度。 */
export function buildTopologyPaths(graph: TopologyGraph): TopologyPath[] {
  const paths: TopologyPath[] = []
  const walk = (id: string, nodeIds: string[], onPath: Set<string>): void => {
    if (onPath.has(id)) return
    const node = graph.byId.get(id)
    if (!node) return
    const nextIds = [...nodeIds, id]
    const nextOnPath = new Set(onPath)
    nextOnPath.add(id)
    const kids = graph.children.get(id) ?? []
    if (!kids.length) {
      const pathNodes = nextIds
        .map((item) => graph.byId.get(item))
        .filter((item): item is TopologyGraphNode => Boolean(item))
      const edges = pathNodes
        .slice(1)
        .map((item) => {
          const list = graph.childEdges.get(item.parentId) ?? []
          return list.find((edge) => edge.to === item.id)
        })
        .filter((item): item is TreeSegmentRow => Boolean(item))
      const missingLength = pathNodes
        .slice(1)
        .some((item) => item.lengthMm === null || item.lengthMm === undefined)
      const totalMm = pathNodes
        .slice(1)
        .reduce((sum, item) => sum + (item.lengthMm ?? 0), 0)
      paths.push({
        id: `path-${paths.length + 1}`,
        leafId: id,
        nodes: pathNodes,
        edges,
        totalMm,
        missingLength
      })
      return
    }
    for (const kid of kids) walk(kid, nextIds, nextOnPath)
  }
  for (const root of graph.rootIds) walk(root, [], new Set())
  return paths
}

/** 按分支点 / 过孔 / 固定点分组（保持节点在两端的 DFS 顺序）。 */
export function groupTopologyNodes(
  graph: TopologyGraph
): { kind: string; nodes: TopologyGraphNode[] }[] {
  return CARD_KINDS.map((kind) => ({
    kind,
    nodes: graph.nodes.filter((node) => node.kind === kind)
  }))
}

/** 树形 / 正交拓扑共用的横向布局：深度决定列，叶子平均决定行。 */
export function layoutTopologyTree(
  graph: TopologyGraph,
  options: TopologyTreeLayoutOptions = {}
): TopologyTreeLayout {
  const nodeWidth = options.nodeWidth ?? 136
  const nodeHeight = options.nodeHeight ?? 46
  const gapX = options.gapX ?? 44
  const rowHeight = options.rowHeight ?? 68
  const paddingX = options.paddingX ?? 28
  const paddingY = options.paddingY ?? 28
  const positions = new Map<string, TopologyLayoutNode>()
  const visited = new Set<string>()
  let leaf = 0
  let maxDepth = 0

  const place = (id: string, depth: number): number => {
    if (visited.has(id)) return paddingY
    visited.add(id)
    maxDepth = Math.max(maxDepth, depth)
    const kids = (graph.children.get(id) ?? []).filter((kid) => !visited.has(kid))
    let y = paddingY
    if (!kids.length) {
      y = paddingY + leaf * rowHeight
      leaf += 1
    } else {
      const ys = kids.map((kid) => place(kid, depth + 1))
      y = (ys[0] + ys[ys.length - 1]) / 2
    }
    positions.set(id, {
      id,
      x: paddingX + depth * (nodeWidth + gapX),
      y,
      depth,
      parentId: graph.byId.get(id)?.parentId ?? ''
    })
    return y
  }

  for (const root of graph.rootIds) place(root, 0)
  for (const node of graph.nodes) place(node.id, 0)

  const width = paddingX * 2 + (maxDepth + 1) * nodeWidth + maxDepth * gapX
  const height = paddingY * 2 + Math.max(1, leaf) * rowHeight - (rowHeight - nodeHeight)
  const nodes = graph.nodes
    .map((node) => positions.get(node.id))
    .filter((node): node is TopologyLayoutNode => Boolean(node))
  return { nodes, width, height, nodeWidth, nodeHeight }
}

/** 某节点的祖先路径 id 集合（含自己），用于图形视图高亮。 */
export function topologyPathIds(graph: TopologyGraph, id: string): Set<string> {
  const ids = new Set<string>()
  let current = graph.byId.get(id)
  while (current && !ids.has(current.id)) {
    ids.add(current.id)
    current = current.parentId ? graph.byId.get(current.parentId) : undefined
  }
  return ids
}

export function formatTopologyLength(mm: number | null | undefined): string {
  if (mm === null || mm === undefined) return '未填'
  return `${Math.round(mm).toLocaleString('zh-CN')} mm`
}

/** 图形连线旁的紧凑长度：单位在画布提示里说明，避免字压到节点卡片。 */
export function formatTopologyLengthCompact(mm: number | null | undefined): string {
  if (mm === null || mm === undefined) return '未填'
  return Math.round(mm).toLocaleString('zh-CN')
}

export function pathTotalText(path: TopologyPath): string {
  const total = `${Math.round(path.totalMm).toLocaleString('zh-CN')} mm`
  return path.missingLength ? `${total}（部分未填）` : total
}

export function truncateLabel(text: string, max = 11): string {
  const chars = [...text]
  return chars.length <= max ? text : `${chars.slice(0, max - 1).join('')}…`
}
