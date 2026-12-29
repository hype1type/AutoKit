/**
 * 整束原理图的几何：自动布局（转出）与正交走线 / 标签避让。
 *
 * 纯函数：输入模型 + 坐标表，输出画布几何（路径、标签点、图幅边界、泳道带 / 模块分区）。
 * 版面位置由调用方持久化；自动布局只在「没有保存过」或「新增元件」时补位。
 *
 * 排线分成两段：
 * 1. 布线：所有边先各自算一条正交「通道」，同一通道上的边按 8px 分轨，避免完全重合；
 *    回头线 / 同列线走画布外圈通道，不穿节点。
 * 2. 标注：线号沿折线挑一个不压节点、不压其它线号的候选点，而不是固定放 50%。
 */

import type { BoardModel, BoardView } from './schematicBoard'
import { BLOCK_ZONE_W, BLOCK_ZONE_X } from './schematicBoardAuto'
import { routeEdges, type EdgeInput } from './schematicBoardRouter'
import { planSplicePorts, type SpliceNodePlan } from './schematicBoardSplice'
import { buildWireAnnotation } from './wireAnnotation'

export { autoBoardLayout, mergeBoardLayout } from './schematicBoardAuto'

export interface BoardPoint {
  x: number
  y: number
}
export type BoardPositions = Record<string, BoardPoint>

export interface BoardZone {
  key: string
  no: string
  label: string
  sub: string
  x: number
  y: number
  width: number
  height: number
}

export interface BoardGeometry {
  bounds: { width: number; height: number }
  wires: RenderedBoardEdge[]
  lanes: { key: string; label: string; y: number; height: number }[]
  blocks: BoardZone[]
  positions: BoardPositions
  /** 每个并接点当前的母线朝向与四侧端口数（与路由器共用同一份计划）。 */
  splicePlans: Record<string, SpliceNodePlan>
}

export interface RenderedBoardEdge {
  key: string
  kind: 'wire' | 'supply' | 'ground' | 'logical'
  wireId: string
  fromKey: string
  toKey: string
  pinFrom: string
  pinTo: string
  points: BoardPoint[]
  d: string
  labelPoint: BoardPoint
  no: string
  label: string
  color: string
}

function blockZones(model: BoardModel, width: number, height: number): BoardZone[] {
  const codes = (kind: string) =>
    model.nodes
      .filter((node) => node.kind === kind)
      .map((node) => node.code)
      .sort()
  const power = [...codes('fuse'), ...codes('ground')]
  const connectors = codes('connector')
  const devices = codes('device')
  const splices = codes('splice')
  const linked = new Set<string>()
  for (const item of model.links) {
    for (const end of [item.from, item.to]) {
      if (end.nodeKey.startsWith('conn:')) linked.add(end.nodeKey)
    }
  }
  const mainCount = linked.size > 0 ? linked.size : connectors.length > 0 ? 1 : 0
  const loadCount = Math.max(0, connectors.length - mainCount)
  return [
    {
      key: 'power',
      no: '01',
      label: '电源与保护',
      sub: power.slice(0, 3).join(' · ') || '无保护器件',
      x: BLOCK_ZONE_X.power,
      y: 40,
      width: BLOCK_ZONE_W.power,
      height: height - 64
    },
    {
      key: 'main',
      no: '02',
      label: '主接插件',
      sub: `${mainCount} 个主插件 · ${connectors.length} 个接插件`,
      x: BLOCK_ZONE_X.main,
      y: 40,
      width: BLOCK_ZONE_W.main,
      height: height - 64
    },
    {
      key: 'splice',
      no: '03',
      label: '并接分配',
      sub: splices.slice(0, 4).join(' · ') || '无并接点',
      x: BLOCK_ZONE_X.splice,
      y: 40,
      width: BLOCK_ZONE_W.splice,
      height: height - 64
    },
    {
      key: 'load',
      no: '04',
      label: '负载接插件',
      sub: `${loadCount} 个负载插件${devices.length ? ` · ${devices.length} 个独立器件` : ''} · 按孔位核对`,
      x: BLOCK_ZONE_X.load,
      y: 40,
      width: Math.max(300, width - BLOCK_ZONE_X.load - 24),
      height: height - 64
    }
  ]
}

export function buildBoardGeometry(
  model: BoardModel,
  positions: BoardPositions,
  view: BoardView
): BoardGeometry {
  const byKey = new Map(model.nodes.map((node) => [node.key, node]))
  const inputs: EdgeInput[] = []
  let row = 0
  for (const wire of model.wires) {
    row += 1
    const signal =
      (wire.from.pin ? model.pinIndex[`${wire.from.nodeKey}#${wire.from.pin}`]?.signal : '') ||
      (wire.to.pin ? model.pinIndex[`${wire.to.nodeKey}#${wire.to.pin}`]?.signal : '') ||
      ''
    inputs.push({
      key: `wire:${wire.id}`,
      kind: 'wire',
      wireId: wire.id,
      from: wire.from,
      to: wire.to,
      no: wire.no,
      label: wire.no,
      levels: buildWireAnnotation({
        no: wire.no,
        size: wire.size,
        color: wire.color,
        color2: wire.color2,
        signal,
        tableRow: row
      }),
      color: ''
    })
  }
  for (const item of model.links) {
    inputs.push({
      key: `link:${item.id}`,
      kind: item.kind,
      // 逻辑导线把 link id 放进 wireId，画布点选 / 追踪沿用同一套边标识；电源/搭铁边不带。
      wireId: item.kind === 'logical' ? item.id : '',
      from: item.from,
      to: item.to,
      no: '',
      label: item.label,
      color: ''
    })
  }
  const portPlan = planSplicePorts(
    inputs.map((input) => ({ key: input.key, from: input.from, to: input.to })),
    byKey,
    positions
  )
  const edges = routeEdges(inputs, positions, byKey, portPlan)
  const splicePlans = Object.fromEntries(portPlan.nodes)

  let maxX = 0
  let maxY = 0
  for (const node of model.nodes) {
    const pos = positions[node.key]
    if (!pos) continue
    maxX = Math.max(maxX, pos.x + node.width)
    maxY = Math.max(maxY, pos.y + node.height)
  }
  for (const edge of edges) {
    for (const pt of edge.points) {
      maxX = Math.max(maxX, pt.x)
      maxY = Math.max(maxY, pt.y)
    }
  }
  if (view === 'sheet') {
    return {
      bounds: { width: Math.max(1680, maxX + 440), height: Math.max(1150, maxY + 200) },
      wires: edges,
      lanes: [],
      blocks: [],
      positions,
      splicePlans
    }
  }
  if (view === 'blocks') {
    const width = Math.max(1280, maxX + 60)
    const height = Math.max(860, maxY + 90)
    return {
      bounds: { width, height },
      wires: edges,
      lanes: [],
      blocks: blockZones(model, width, height),
      positions,
      splicePlans
    }
  }
  const lanes: BoardGeometry['lanes'] = []
  const middle = model.nodes.filter((node) => node.kind === 'connector' || node.kind === 'device' || node.kind === 'splice')
  const middleBottom = Math.max(320, ...middle.map((node) => (positions[node.key]?.y ?? 0) + node.height))
  lanes.push(
    { key: 'power', label: '01 电源 · 保护', y: 48, height: 128 },
    { key: 'net', label: '02 接插件 · 并接分配', y: 176, height: middleBottom - 150 },
    { key: 'ground', label: '03 搭铁', y: middleBottom + 56, height: Math.max(150, maxY - middleBottom - 40) }
  )
  return {
    bounds: { width: Math.max(1280, maxX + 90), height: Math.max(640, maxY + 110) },
    wires: edges,
    lanes,
    blocks: [],
    positions,
    splicePlans
  }
}

export function isConnectorKey(key: string): boolean {
  return key.startsWith('conn:')
}
export function connectorIdOf(key: string): string {
  return key.startsWith('conn:') ? key.slice(5) : ''
}
