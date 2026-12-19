/**
 * 把一条校验结论翻译成图上要挑出来的东西。
 *
 * 校验结果里的 `pins` 是 `接插件编号-孔号` 这种**字面量**（`CN3-4`、`HX-0101.CN1-4`），
 * 拿它反解是会切错位的 —— 编号本身常带 `-`。所以方向反过来：拿图上每台已知的
 * `code` 和孔号拼出来去比对，永远不需要拆字符串。
 *
 * 「经过的线」取导线 `经过分支`（`segments`）里记的分支点节点，再照走向树把路径上的
 * **分支段 id**（`s-0001`）还原出来：图上的主干段（`BoardRun`）是按分支段 id 画的，
 * 两边 id 不是一套（导线里记的是 `n-0002` 这类节点），直接拿来比会一段也对不上，
 * 聚焦时主干整条消失。给得出树就按树算；给不出树时退回旧做法（直用 `segments`）。
 */

/** 图上要挑出来的东西：哪几台的哪几个孔、哪几段束。 */
export interface PinFocus {
  /** 接插件 id → 要挑出来的孔号。 */
  pins: Map<string, Set<string>>
  /** 这些孔的导线经过的分支段 id。 */
  segments: Set<string>
}

/** 只看这三样字段，不绑 `BoardHouse` / `CheckIssue` 的具体类型。 */
export interface FocusIssue {
  connectors: string[]
  pins: string[]
  /** 结论本身已经指名道姓的段（分支点的空支 / 单支）：直接算进来。 */
  segments?: string[]
}

export interface FocusHouse {
  id: string
  code: string
  pins: { no: string; state: string }[]
}

export interface FocusWire {
  fromConnector: string
  fromPin: string
  toConnector: string
  toPin: string
  /** 端点是并接点时的节点 id（接插件端为空串）。 */
  fromNode?: string
  toNode?: string
  /** 导线记的「经过分支」：老数据里是分支点节点 id（`n-0002`）。 */
  segments: string[]
}

/** 走向树里判定路径要读的字段。 */
export interface FocusTree {
  nodes: { id: string; connector: string }[]
  segments: { id: string; from: string; to: string }[]
}

export function pinFocusOf(
  issue: FocusIssue,
  houses: FocusHouse[],
  wires: FocusWire[],
  tree?: FocusTree | null
): PinFocus {
  const pins = new Map<string, Set<string>>()
  for (const house of houses) {
    const set = new Set<string>()
    for (const pin of house.pins) {
      if (pin.no !== '' && issue.pins.includes(`${house.code}-${pin.no}`)) set.add(pin.no)
    }
    if (set.size > 0) {
      pins.set(house.id, set)
      continue
    }
    /*
     * 没有孔信息的提醒（缺配对件、线组为空这类）：把这台**已用**孔全挑出来。
     * 空置孔不挑 —— 它们本来就没线，框住反而像「这里是问题孔」。
     */
    if (issue.pins.length === 0 && issue.connectors.includes(house.id)) {
      for (const pin of house.pins) if (pin.state === '已用' && pin.no !== '') set.add(pin.no)
      if (set.size > 0) pins.set(house.id, set)
    }
  }

  const segments = new Set<string>(issue.segments ?? [])
  const treeIndex = tree == null ? null : indexTree(tree)
  for (const wire of wires) {
    const from = pins.get(wire.fromConnector)
    const to = pins.get(wire.toConnector)
    if (!((from?.has(wire.fromPin) ?? false) || (to?.has(wire.toPin) ?? false))) continue
    if (treeIndex === null) {
      for (const id of wire.segments) segments.add(id)
      continue
    }
    collectWireSegments(wire, treeIndex, segments)
  }
  return { pins, segments }
}

/**
 * 一根导线经过的分支段集合（走线追踪复用）。
 *
 * 没给树时退回导线自己的 `经过分支`；给了树就按树还原路径 —— 和校验聚焦同一套口径，
 * 两边算出来才不会一根线在图上是两段路。
 */
export function wireSegmentsOf(wire: FocusWire, tree?: FocusTree | null): Set<string> {
  const out = new Set<string>()
  if (tree == null) {
    for (const id of wire.segments) out.add(id)
    return out
  }
  collectWireSegments(wire, indexTree(tree), out)
  return out
}

interface TreeIndex {
  nodeIds: Set<string>
  /** 接插件 id → 树上的接插件节点。 */
  connNode: Map<string, string>
  /** 子节点 → 父节点（按段方向，`to` 为子）。 */
  parent: Map<string, string>
  /** 子节点 → 连到父节点的那一段 id。 */
  parentSeg: Map<string, string>
  segIds: Set<string>
}

function indexTree(tree: FocusTree): TreeIndex {
  const nodeIds = new Set<string>()
  for (const node of tree.nodes) nodeIds.add(node.id)
  const connNode = new Map<string, string>()
  for (const node of tree.nodes) {
    if (node.connector !== '' && !connNode.has(node.connector)) connNode.set(node.connector, node.id)
  }
  const parent = new Map<string, string>()
  const parentSeg = new Map<string, string>()
  const segIds = new Set<string>()
  for (const segment of tree.segments) {
    segIds.add(segment.id)
    if (segment.to !== segment.from) {
      parent.set(segment.to, segment.from)
      parentSeg.set(segment.to, segment.id)
    }
  }
  return { nodeIds, connNode, parent, parentSeg, segIds }
}

/**
 * 把一根导线经过的分支段算出来。
 *
 * 锚点有三类：两端的接插件节点；端点在并接点时记的节点（若树上有）；导线
 * `经过分支` 里记的分支点（老数据是节点 id，直接当锚点；万一已经是段 id 就直接收下）。
 * 树上两点之间只有一条路 —— 把所有锚点两两连起来取并集，就是这根线走过的束段。
 * 并接点节点（`n-0030` 之类）往往不在树上，这时靠 `经过分支` 里那个分支点锚住，
 * 一样能连到路径上。
 */
function collectWireSegments(wire: FocusWire, idx: TreeIndex, out: Set<string>): void {
  const anchors: string[] = []
  const addAnchor = (id: string): void => {
    if (id !== '' && idx.nodeIds.has(id) && !anchors.includes(id)) anchors.push(id)
  }
  const fromConn = wire.fromConnector === '' ? '' : idx.connNode.get(wire.fromConnector) ?? ''
  const toConn = wire.toConnector === '' ? '' : idx.connNode.get(wire.toConnector) ?? ''
  addAnchor(fromConn !== '' ? fromConn : wire.fromNode ?? '')
  addAnchor(toConn !== '' ? toConn : wire.toNode ?? '')
  for (const id of wire.segments) {
    if (idx.segIds.has(id)) out.add(id)
    else addAnchor(id)
  }
  if (anchors.length < 2) return
  const base = anchors[0]!
  for (const other of anchors.slice(1)) addPath(base, other, idx, out)
}

function ancestorsOf(node: string, idx: TreeIndex): string[] {
  const chain: string[] = []
  let cur: string | null = node
  const guard = idx.nodeIds.size + idx.parent.size + 2
  for (let i = 0; cur !== null && i < guard; i += 1) {
    chain.push(cur)
    cur = idx.parent.get(cur) ?? null
  }
  return chain
}

function addPath(a: string, b: string, idx: TreeIndex, out: Set<string>): void {
  const chainA = ancestorsOf(a, idx)
  const chainB = new Set(ancestorsOf(b, idx))
  const lca = chainA.find((node) => chainB.has(node))
  if (lca === undefined) return
  for (const start of [a, b]) {
    let cur = start
    const guard = idx.nodeIds.size + idx.parent.size + 2
    for (let i = 0; cur !== lca && i < guard; i += 1) {
      const seg = idx.parentSeg.get(cur)
      if (seg !== undefined) out.add(seg)
      const next = idx.parent.get(cur)
      if (next === undefined) break
      cur = next
    }
  }
}