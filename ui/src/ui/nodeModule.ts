/**
 * 节点模块的纯函数：拓扑节点清单、父节点候选、可拆分的分支段。
 *
 * 节点模块只统一入口，不合并数据：
 * - 拓扑节点（分支点 / 过孔 / 固定点）仍存在走向树（`TreeDoc.nodes`）里；
 * - 并接点仍是 `WireDoc.splices`，由后端单独落盘；
 * - 接插件节点不在这里编辑，只作为走向树的上级候选和只读计数出现。
 */
import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../api/harness'
import { branchLabels, displayName, parentOf, segmentNumbers } from './harnessTree'
import type { TreeProblem } from './treeProblems'

/** 「拓扑节点」页签能新建 / 改类型的节点。接插件不搬进本模块，并接点另走页签。 */
export const TOPOLOGY_KINDS = ['分支点', '过孔', '固定点'] as const

export function isTopologyKind(kind: string): boolean {
  return (TOPOLOGY_KINDS as readonly string[]).includes(kind)
}

/** 走向树里的结构节点：排除并接点（不在树里）与接插件（不在本页编辑）。 */
export function isTopologyNode(node: TreeNodeRow): boolean {
  return isTopologyKind(node.kind)
}

export interface TopologyRow {
  id: string
  kind: string
  name: string
  parentId: string
  parentName: string
  childCount: number
  depth: number
}

function childrenMap(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[]
): Map<string, TreeNodeRow[]> {
  const byId = new Map(nodes.map((node) => [node.id, node]))
  const kids = new Map<string, TreeNodeRow[]>()
  for (const segment of segments) {
    if (segment.from === segment.to) continue
    const child = byId.get(segment.to)
    if (!child) continue
    const list = kids.get(segment.from) ?? []
    list.push(child)
    kids.set(segment.from, list)
  }
  return kids
}

export function topologyNodeLabel(
  node: TreeNodeRow,
  connectors: ConnectorRow[],
  labels: Map<string, string>
): string {
  const name = displayName(node, connectors, labels)
  if (node.kind === '接插件') return `接插件 · ${name}`
  if (node.kind === '分支点') return name
  return node.name.trim() === '' ? `${node.kind}（未命名）` : `${node.kind} · ${name}`
}

/** 按走向树深度优先排好的拓扑节点清单（只含分支点 / 过孔 / 固定点）。 */
export function topologyRows(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  connectors: ConnectorRow[]
): TopologyRow[] {
  const labels = branchLabels(nodes, segments)
  const kids = childrenMap(nodes, segments)
  const visited = new Set<string>()
  const rows: TopologyRow[] = []

  const visit = (node: TreeNodeRow, depth: number): void => {
    if (visited.has(node.id)) return
    visited.add(node.id)
    if (isTopologyNode(node)) {
      const parentId = parentOf(segments, node.id) ?? ''
      const parent = parentId ? nodes.find((item) => item.id === parentId) : undefined
      rows.push({
        id: node.id,
        kind: node.kind,
        name: topologyNodeLabel(node, connectors, labels),
        parentId,
        parentName: parent ? topologyNodeLabel(parent, connectors, labels) : '（起点）',
        childCount: (kids.get(node.id) ?? []).length,
        depth
      })
    }
    for (const child of kids.get(node.id) ?? []) visit(child, depth + 1)
  }

  for (const node of nodes) {
    if (parentOf(segments, node.id) === null) visit(node, 0)
  }
  for (const node of nodes) {
    if (!visited.has(node.id)) visit(node, 0)
  }
  return rows
}

export interface NodeChoice {
  value: string
  label: string
}

/** 新建拓扑节点时可选的上级：所有走向节点（含接插件）都能当上级。 */
export function topologyParentChoices(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  connectors: ConnectorRow[]
): NodeChoice[] {
  const labels = branchLabels(nodes, segments)
  const byId = new Map(nodes.map((node) => [node.id, node]))
  return nodes.map((node) => {
    const parent = parentOf(segments, node.id)
    const parentNode = parent ? byId.get(parent) : undefined
    const suffix = parentNode
      ? `（上级：${topologyNodeLabel(parentNode, connectors, labels)}）`
      : '（起点）'
    return { value: node.id, label: `${topologyNodeLabel(node, connectors, labels)}${suffix}` }
  })
}

export interface SegmentChoice {
  value: string
  label: string
  lengthMm: number
}

/** 可做「段中插入分支点」的分支段：必须已经填了正长度，才知道拆在哪。 */
export function topologySegmentChoices(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  connectors: ConnectorRow[]
): SegmentChoice[] {
  const labels = branchLabels(nodes, segments)
  const numbers = segmentNumbers(nodes, segments)
  const byId = new Map(nodes.map((node) => [node.id, node]))
  const out: SegmentChoice[] = []
  for (const segment of segments) {
    const total = segment.lengthMm
    if (total === null || total === undefined || total <= 0) continue
    const from = byId.get(segment.from)
    const to = byId.get(segment.to)
    const fromName = from ? displayName(from, connectors, labels) : segment.from
    const toName = to ? displayName(to, connectors, labels) : segment.to
    out.push({
      value: segment.id,
      label: `${numbers.get(segment.id) ?? '分支段'}：${fromName} → ${toName}（${total} mm）`,
      lengthMm: total
    })
  }
  return out
}


/** 走向树里某个节点的直接下级数量（按有效边、忽略自环与坏边）。 */
export function childCountOf(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  id: string
): number {
  const ids = new Set(nodes.map((node) => node.id))
  if (!ids.has(id)) return 0
  const seen = new Set<string>()
  for (const segment of segments) {
    if (segment.from !== id || segment.from === segment.to || !ids.has(segment.to)) continue
    seen.add(segment.to)
  }
  return seen.size
}

/**
 * 分支点的非阻塞结构警告。
 *
 * 分支点可以下挂分支点（主干继续前行后再次分叉），但一个分支点必须至少有两条
 * 直接下级去向；只有“上级 + 一个下级”的一进一出节点只是过道，不是分支点。
 * 这里只报给人看，不挡保存：建树过程中允许先留中间状态，但不能悄悄通过。
 */
export function branchPointProblemItems(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  connectors: ConnectorRow[] = []
): TreeProblem[] {
  const labels = branchLabels(nodes, segments)
  const out: TreeProblem[] = []
  for (const node of nodes) {
    if (!node.id.trim() || node.kind !== '分支点') continue
    const kids = childCountOf(nodes, segments, node.id)
    if (kids >= 2) continue
    const name = topologyNodeLabel(node, connectors, labels)
    out.push({
      text:
        kids === 0
          ? `分支点 ${name} 还没有下级去向：分支点至少要分出两条下级，否则只是一个空点`
          : `分支点 ${name} 只有 1 条下级去向：一进一出不是分支点，请再挂一条去向或合并这个点`,
      target: { kind: 'node', id: node.id }
    })
  }
  return out
}

export function branchPointWarnings(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  connectors: ConnectorRow[] = []
): string[] {
  return branchPointProblemItems(nodes, segments, connectors).map((item) => item.text)
}
