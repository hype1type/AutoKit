/** 整束原理图的导线通路追踪；网络归属由 `electricalModel.ts` 统一计算。 */

import type { BoardEnd, BoardWire } from './schematicBoard'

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