/**
 * 按走向树给导线算「路径长度 + 余量」的建议值。
 *
 * 口径（和 `docs/harness-drawing-legend.md` AN-07 一致）：
 * - 路径理论长 = 这根线两端在走向树上唯一路径沿途分支段的长度之和；
 * - 导线下料长 = 路径理论长 + 余量（两端压接、剥线、弯曲、包扎、维修预留都算在余量里）；
 * - 任一段没填长度、端点没挂到树上、两端落在同一个节点，都不拿 0 硬算；
 * - 建议值只是「计算」来源，**不覆盖实测 / 估算**，手填但没标来源的长度也不动。
 *
 * 这里是纯函数，不碰 Vue / store；并接点锚点的求法和 `boardFlow.readSplices` 保持一致：
 * 并接点压接在它所有出线端点在走向树上的共同祖先上（没有出线时才退回进线找）。
 */
import type { SpliceRow, TreeDoc, WireRow } from '../api/harness'

/** 每根线的两端总余量（mm）。默认 0：不猜工艺值，由用户在导线表工具条里填。 */
export const DEFAULT_WIRE_LENGTH_ALLOWANCE_MM = 0

/** 走向长度计算不出来的原因。 */
export type WireLengthStatus = 'ok' | 'missing-tree' | 'unmapped' | 'no-route' | 'same-node' | 'incomplete'

export interface WireLengthEstimate {
  status: WireLengthStatus
  /** 走向路径理论长度（mm）；路径不完整 / 无法算时为 null。 */
  pathMm: number | null
  /** 本次计算采用的每根余量（mm）。 */
  allowanceMm: number
  /** 建议下料长度 = pathMm + allowanceMm；算不出来时为 null。 */
  suggestedMm: number | null
  /** 实际走过的分支段 id（从起点到终点）。 */
  segIds: string[]
  /** 其中没填长度的段 id；路径不完整时供界面说明缺哪几段。 */
  missingSegIds: string[]
}

export interface WireLengthContext {
  tree: TreeDoc
  connectorNode: Map<string, string>
  spliceAnchor: Map<string, string>
  nodeIds: Set<string>
  parentOf: Map<string, { seg: string; from: string; mm: number | null }>
  guard: number
}

const EXTERNAL_PREFIXES = ['gnd:', 'port:', 'fuse:']
function emptyEstimate(status: WireLengthStatus, allowanceMm: number): WireLengthEstimate {
  return { status, allowanceMm, pathMm: null, suggestedMm: null, segIds: [], missingSegIds: [] }
}

function isExternalEndpoint(value: string): boolean {
  const text = (value ?? '').trim()
  return EXTERNAL_PREFIXES.some((prefix) => text.startsWith(prefix))
}

function isMissingLength(mm: number | null | undefined): boolean {
  return typeof mm !== 'number' || !Number.isFinite(mm) || mm < 0
}

/** 把输入框里的余量归成非负整数毫米；非法值按 0 处理。 */
export function normalizeAllowanceMm(value: unknown): number {
  const num = typeof value === 'number' ? value : Number(String(value ?? '').trim())
  if (!Number.isFinite(num) || num <= 0) return 0
  return Math.round(num)
}

function endpointRawNode(wire: WireRow, side: 'from' | 'to'): string {
  return ((side === 'from' ? wire.fromNode : wire.toNode) ?? '').trim()
}

function endpointConnector(wire: WireRow, side: 'from' | 'to'): string {
  return ((side === 'from' ? wire.fromConnector : wire.toConnector) ?? '').trim()
}

/**
 * 并接点 → 压接锚点节点。
 *
 * 传入 `splices` 时只认本束登记的并接点；没传（例如长度校验的旧调用）时把
 * 「不是树节点、也不是外部端点」的端点值都当成并接点 id，够用来找锚点。
 */
export function buildSpliceAnchors(
  tree: TreeDoc,
  wires: WireRow[],
  splices?: SpliceRow[]
): Map<string, string> {
  const nodeIds = new Set(tree.nodes.map((node) => node.id))
  const ids = new Set<string>()
  if (splices) {
    for (const splice of splices) {
      const id = (splice.id ?? '').trim()
      if (id) ids.add(id)
    }
  } else {
    for (const wire of wires) {
      for (const side of ['from', 'to'] as const) {
        if (endpointConnector(wire, side) !== '') continue
        const raw = endpointRawNode(wire, side)
        if (!raw || isExternalEndpoint(raw) || nodeIds.has(raw)) continue
        ids.add(raw)
      }
    }
  }
  const result = new Map<string, string>()
  if (ids.size === 0) return result
  for (const id of ids) result.set(id, '')
  const connectorNode = new Map<string, string>()
  for (const node of tree.nodes) {
    if (node.kind !== '接插件' || node.connector === '') continue
    if (!connectorNode.has(node.connector)) connectorNode.set(node.connector, node.id)
  }

  const parentOf = new Map<string, string>()
  for (const segment of tree.segments) {
    if (segment.to !== segment.from) parentOf.set(segment.to, segment.from)
  }
  const chainCache = new Map<string, string[]>()
  const chainOf = (node: string): string[] => {
    const hit = chainCache.get(node)
    if (hit !== undefined) return hit
    const list: string[] = []
    let cur: string | null = node
    const guard = tree.nodes.length + 2
    for (let i = 0; cur !== null && i < guard; i += 1) {
      list.push(cur)
      cur = parentOf.get(cur) ?? null
    }
    chainCache.set(node, list)
    return list
  }
  const lca = (nodes: string[]): string => {
    if (nodes.length === 0) return ''
    const sets = nodes.map((id) => new Set(chainOf(id)))
    for (const candidate of chainOf(nodes[0])) {
      if (sets.every((set) => set.has(candidate))) return candidate
    }
    return ''
  }

  const outs = new Map<string, string[]>()
  const ins = new Map<string, string[]>()
  const push = (target: Map<string, string[]>, splice: string, other: string): void => {
    if (!other) return
    const list = target.get(splice) ?? []
    list.push(other)
    target.set(splice, list)
  }
  for (const wire of wires) {
    const fromConnector = endpointConnector(wire, 'from')
    const toConnector = endpointConnector(wire, 'to')
    const fromNode = fromConnector !== '' ? connectorNode.get(fromConnector) ?? '' : ''
    const toNode = toConnector !== '' ? connectorNode.get(toConnector) ?? '' : ''
    const fromRaw = endpointRawNode(wire, 'from')
    const toRaw = endpointRawNode(wire, 'to')
    if (fromConnector === '' && fromRaw && ids.has(fromRaw)) push(outs, fromRaw, toNode)
    if (toConnector === '' && toRaw && ids.has(toRaw)) push(ins, toRaw, fromNode)
  }
  for (const id of ids) {
    const anchor = lca(outs.get(id) ?? []) || lca(ins.get(id) ?? [])
    result.set(id, anchor)
  }
  return result
}

/** 一次建索引，整张导线表共用；`tree` 为空时返回 null。 */
export function buildWireLengthContext(
  tree: TreeDoc | null,
  wires: WireRow[],
  splices?: SpliceRow[]
): WireLengthContext | null {
  if (tree === null) return null
  const connectorNode = new Map<string, string>()
  for (const node of tree.nodes) {
    if (node.kind !== '接插件' || node.connector === '') continue
    if (!connectorNode.has(node.connector)) connectorNode.set(node.connector, node.id)
  }
  const parentOf = new Map<string, { seg: string; from: string; mm: number | null }>()
  for (const segment of tree.segments) {
    if (segment.to !== segment.from) {
      parentOf.set(segment.to, { seg: segment.id, from: segment.from, mm: segment.lengthMm })
    }
  }
  return {
    tree,
    connectorNode,
    spliceAnchor: buildSpliceAnchors(tree, wires, splices),
    nodeIds: new Set(tree.nodes.map((node) => node.id)),
    parentOf,
    guard: tree.nodes.length + 2
  }
}

/** 导线某一端落到走向树上的哪个节点；落不到（外部端点 / 并接点没有锚点）返回空串。 */
export function wireEndpointNode(
  wire: WireRow,
  side: 'from' | 'to',
  ctx: WireLengthContext
): string {
  const connector = endpointConnector(wire, side)
  if (connector !== '') return ctx.connectorNode.get(connector) ?? ''
  const raw = endpointRawNode(wire, side)
  if (!raw || isExternalEndpoint(raw)) return ''
  if (ctx.spliceAnchor.has(raw)) return ctx.spliceAnchor.get(raw) ?? ''
  return ctx.nodeIds.has(raw) ? raw : ''
}

interface RouteSteps {
  segIds: string[]
  missingSegIds: string[]
  pathMm: number | null
}

function routeSteps(ctx: WireLengthContext, from: string, to: string): RouteSteps | null {
  const ascend = (node: string): { nodes: string[]; steps: Array<{ seg: string; mm: number | null }> } => {
    const nodes: string[] = []
    const steps: Array<{ seg: string; mm: number | null }> = []
    let cur: string | null = node
    for (let i = 0; cur !== null && i < ctx.guard; i += 1) {
      nodes.push(cur)
      const up = ctx.parentOf.get(cur)
      if (up === undefined) break
      steps.push({ seg: up.seg, mm: up.mm })
      cur = up.from
    }
    return { nodes, steps }
  }
  const a = ascend(from)
  const b = ascend(to)
  const at = new Map(a.nodes.map((id, index) => [id, index]))
  const joint = b.nodes.find((id) => at.has(id))
  if (joint === undefined) return null
  const ia = at.get(joint) as number
  const ib = b.nodes.indexOf(joint)
  const used = [...a.steps.slice(0, ia), ...b.steps.slice(0, ib)]
  const segIds = [
    ...a.steps.slice(0, ia).map((step) => step.seg),
    ...b.steps.slice(0, ib).map((step) => step.seg).reverse()
  ]
  const missingSegIds = used.filter((step) => isMissingLength(step.mm)).map((step) => step.seg)
  return {
    segIds,
    missingSegIds,
    pathMm: missingSegIds.length > 0
      ? null
      : used.reduce((sum, step) => sum + (step.mm as number), 0)
  }
}

/** 算一根导线的走向路径与建议长度。算不出来时把原因放在 `status` 里，不猜数。 */
export function estimateWireLength(
  wire: WireRow,
  ctx: WireLengthContext | null,
  allowanceMm: unknown = DEFAULT_WIRE_LENGTH_ALLOWANCE_MM
): WireLengthEstimate {
  const allowance = normalizeAllowanceMm(allowanceMm)
  if (ctx === null) return emptyEstimate('missing-tree', allowance)
  const from = wireEndpointNode(wire, 'from', ctx)
  const to = wireEndpointNode(wire, 'to', ctx)
  if (!from || !to) return emptyEstimate('unmapped', allowance)
  if (from === to) return emptyEstimate('same-node', allowance)
  const steps = routeSteps(ctx, from, to)
  if (steps === null) return emptyEstimate('no-route', allowance)
  if (steps.missingSegIds.length > 0 || steps.pathMm === null) {
    return {
      status: 'incomplete',
      allowanceMm: allowance,
      pathMm: null,
      suggestedMm: null,
      segIds: steps.segIds,
      missingSegIds: steps.missingSegIds
    }
  }
  return {
    status: 'ok',
    allowanceMm: allowance,
    pathMm: steps.pathMm,
    suggestedMm: Math.round(steps.pathMm + allowance),
    segIds: steps.segIds,
    missingSegIds: []
  }
}

const LOCKED_SOURCES = new Set(['实测', '估算'])

/**
 * 这根线现在能不能被建议长度覆盖。
 *
 * - 建议值算不出来：不能；
 * - 长度来源是实测 / 估算：锁定，不覆盖；
 * - 长度已填但来源空着：源数据不完整，不替人猜；
 * - 已经与建议值一致：无需再写（返回 false，界面显示「已一致」）。
 */
export function canApplyWireLength(wire: WireRow, estimate: WireLengthEstimate): boolean {
  if (estimate.suggestedMm === null) return false
  const src = (wire.lengthSrc ?? '').trim()
  if (LOCKED_SOURCES.has(src)) return false
  if (src !== '' && src !== '计算') return false
  if (src === '' && wire.lengthMm !== null && wire.lengthMm !== undefined) return false
  const current = wire.lengthMm
  return current !== estimate.suggestedMm || src !== '计算'
}

/** 来源是「计算」且已填长度，但和当前走向算出的建议值不一致 = 已过期。 */
export function isWireLengthStale(wire: WireRow, estimate: WireLengthEstimate): boolean {
  if ((wire.lengthSrc ?? '').trim() !== '计算') return false
  if (wire.lengthMm === null || wire.lengthMm === undefined) return false
  if (estimate.suggestedMm === null) return false
  return wire.lengthMm !== estimate.suggestedMm
}

/** 写入建议长度（来源记「计算」）；不允许覆盖时不动并返回 false。 */
export function applyWireLength(wire: WireRow, estimate: WireLengthEstimate): boolean {
  if (!canApplyWireLength(wire, estimate)) return false
  wire.lengthMm = estimate.suggestedMm
  wire.lengthSrc = '计算'
  return true
}
