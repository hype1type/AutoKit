/**
 * 走向树「上下级思维导图」的纯函数数据构造。
 *
 * 只围绕当前选中的节点取两条线：
 * - 上级：从最顶层根节点一路到直接上级；直接上级下面把当前节点的同级也列出来；
 * - 下级：当前节点以下的完整子树。
 * 渲染交给 `components/harness/HarnessMindmapNode.vue`，这里不碰 DOM，方便单测。
 */
import type { TreeNodeRow, TreeSegmentRow } from '../api/harness'

export type MindmapRelation = 'ancestor' | 'current' | 'descendant' | 'sibling'

export interface MindmapNode {
  id: string
  label: string
  kind: string
  relation: MindmapRelation
  children: MindmapNode[]
}

export function buildTreeMindmap(
  selectedId: string,
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  labelOf?: (node: TreeNodeRow) => string
): MindmapNode | null {
  const byId = new Map<string, TreeNodeRow>()
  for (const node of nodes) {
    if (node.id) byId.set(node.id, node)
  }
  const selected = byId.get(selectedId)
  if (!selected) return null

  // 与布局同一口径：每个节点只认第一条入边；自环 / 悬空边直接忽略。
  const parent = new Map<string, string>()
  const children = new Map<string, string[]>()
  for (const segment of segments) {
    const { from, to } = segment
    if (from === to || !byId.has(from) || !byId.has(to) || parent.has(to)) continue
    parent.set(to, from)
    const list = children.get(from)
    if (list) list.push(to)
    else children.set(from, [to])
  }

  const labelOfNode = (node: TreeNodeRow): string =>
    labelOf?.(node) || node.name || node.id

  const ancestors: TreeNodeRow[] = []
  const seen = new Set<string>([selectedId])
  let cursor = parent.get(selectedId) ?? null
  while (cursor !== null && !seen.has(cursor)) {
    const node = byId.get(cursor)
    if (!node) break
    seen.add(cursor)
    ancestors.unshift(node)
    cursor = parent.get(node.id) ?? null
  }

  const build = (id: string, relation: MindmapRelation, path: Set<string>): MindmapNode => {
    const node = byId.get(id) as TreeNodeRow
    const kids = (children.get(id) ?? []).filter((kid) => !path.has(kid))
    const nextPath = new Set(path)
    nextPath.add(id)
    return {
      id: node.id,
      label: labelOfNode(node),
      kind: node.kind,
      relation,
      children: kids.map((kid) => build(kid, 'descendant', nextPath))
    }
  }

  let root = build(selectedId, 'current', new Set(seen))

  // 直接上级下面按原始顺序列出所有同级：当前节点保留完整子树，同级只画自己这一行。
  const directParentId = parent.get(selectedId) ?? null
  if (directParentId !== null) {
    const directParent = byId.get(directParentId)
    if (directParent) {
      const siblingIds = (children.get(directParentId) ?? []).filter(
        (kid) => kid !== selectedId && !seen.has(kid) && byId.has(kid)
      )
      const siblingSet = new Set(siblingIds)
      const ordered: MindmapNode[] = []
      let placedCurrent = false
      for (const kid of children.get(directParentId) ?? []) {
        if (kid === selectedId) {
          ordered.push(root)
          placedCurrent = true
        } else if (siblingSet.has(kid)) {
          const node = byId.get(kid) as TreeNodeRow
          ordered.push({
            id: node.id,
            label: labelOfNode(node),
            kind: node.kind,
            relation: 'sibling',
            children: []
          })
        }
      }
      if (!placedCurrent) ordered.unshift(root)
      root = {
        id: directParent.id,
        label: labelOfNode(directParent),
        kind: directParent.kind,
        relation: 'ancestor',
        children: ordered
      }
    }
  }

  for (let i = ancestors.length - 1; i >= 0; i -= 1) {
    const node = ancestors[i]
    if (node.id === directParentId) continue
    root = {
      id: node.id,
      label: labelOfNode(node),
      kind: node.kind,
      relation: 'ancestor',
      children: [root]
    }
  }
  return root
}