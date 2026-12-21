/** 整束原理图的网络（连通分量）计算，从 `schematicBoard.ts` 拆出来守住行数上限。 */

import type { BoardEnd, BoardLink, BoardNode, BoardWire } from './schematicBoard'

export interface BoardNetRow {
  id: string
  label: string
  wires: string[]
  nodes: string[]
  signals: string[]
}

export interface WireChain {
  /** 从起点导线出发，沿并接点能走到的全部导线 id（包含起点本身）。 */
  wireIds: string[]
  /** 通路中途经过的并接点节点 key（`node:xxx`）。 */
  spliceKeys: string[]
  /** 最终落在接插件孔位上的端点（不含并接点）。 */
  terminals: BoardEnd[]
}

/**
 * 线号通路追踪：从一根导线出发，遇到并接点就把并接点上其它导线继续展开，
 * 一直查到两端的最终孔位（孔 → 并接点 → 孔），不会停在并接点。
 */
export function traceWireChain(wires: BoardWire[], startId: string): WireChain {
  const wireMap = new Map(wires.map((wire) => [wire.id, wire]))
  const start = wireMap.get(startId)
  if (!start) return { wireIds: [], spliceKeys: [], terminals: [] }
  const bySplice = new Map<string, BoardWire[]>()
  for (const wire of wires) {
    for (const end of [wire.from, wire.to]) {
      if (end.pin) continue
      const list = bySplice.get(end.nodeKey) ?? []
      list.push(wire)
      bySplice.set(end.nodeKey, list)
    }
  }
  const visited = new Set<string>()
  const spliceKeys: string[] = []
  const queue: BoardWire[] = [start]
  while (queue.length > 0) {
    const wire = queue.shift() as BoardWire
    if (visited.has(wire.id)) continue
    visited.add(wire.id)
    for (const end of [wire.from, wire.to]) {
      if (end.pin) continue
      if (!spliceKeys.includes(end.nodeKey)) spliceKeys.push(end.nodeKey)
      for (const next of bySplice.get(end.nodeKey) ?? []) {
        if (!visited.has(next.id)) queue.push(next)
      }
    }
  }
  const wireIds = wires.filter((wire) => visited.has(wire.id)).map((wire) => wire.id)
  const terminals: BoardEnd[] = []
  const seen = new Set<string>()
  for (const wire of wires) {
    if (!visited.has(wire.id)) continue
    for (const end of [wire.from, wire.to]) {
      if (!end.pin) continue
      const key = `${end.nodeKey}#${end.pin}`
      if (seen.has(key)) continue
      seen.add(key)
      terminals.push({ nodeKey: end.nodeKey, pin: end.pin })
    }
  }
  return { wireIds, spliceKeys, terminals }
}

export function endEntity(end: BoardEnd): string {
  return end.pin ? `${end.nodeKey}#${end.pin}` : end.nodeKey
}

export function buildBoardNets(
  wires: BoardWire[],
  links: BoardLink[],
  nodes: BoardNode[],
  pinSignals: Record<string, string>
): BoardNetRow[] {
  const parent = new Map<string, string>()
  const find = (key: string): string => {
    let root = key
    while (parent.get(root) && parent.get(root) !== root) root = parent.get(root)!
    let cur = key
    while (cur !== root) {
      const next = parent.get(cur) ?? root
      parent.set(cur, root)
      cur = next
    }
    return root
  }
  const union = (a: string, b: string) => {
    if (!parent.has(a)) parent.set(a, a)
    if (!parent.has(b)) parent.set(b, b)
    const ra = find(a)
    const rb = find(b)
    if (ra !== rb) parent.set(ra, rb)
  }
  for (const wire of wires) union(endEntity(wire.from), endEntity(wire.to))
  for (const link of links) union(endEntity(link.from), endEntity(link.to))

  const nodeMap = new Map(nodes.map((node) => [node.key, node]))
  const groups = new Map<string, BoardWire[]>()
  for (const wire of wires) {
    const root = find(endEntity(wire.from))
    const list = groups.get(root) ?? []
    list.push(wire)
    groups.set(root, list)
  }
  const nets: BoardNetRow[] = []
  let netNo = 0
  for (const list of groups.values()) {
    netNo++
    const keys: string[] = []
    const signals: string[] = []
    const addKey = (key: string) => {
      if (!keys.includes(key)) keys.push(key)
    }
    const addSignal = (signal: string) => {
      if (signal && !signals.includes(signal)) signals.push(signal)
    }
    for (const wire of list) {
      for (const end of [wire.from, wire.to]) {
        addKey(end.nodeKey)
        addSignal(pinSignals[endEntity(end)] ?? '')
      }
    }
    const spliceNames = keys
      .map((key) => nodeMap.get(key))
      .filter((node): node is BoardNode => Boolean(node) && node!.kind === 'splice')
      .map((node) => node.code)
    const label =
      spliceNames.length > 0
        ? spliceNames.slice(0, 2).join(' / ')
        : signals.slice(0, 2).join(' / ') || `网络 ${netNo}`
    nets.push({
      id: `net:${netNo}`,
      label,
      wires: list.map((wire) => wire.id),
      nodes: keys,
      signals
    })
  }
  return nets
}