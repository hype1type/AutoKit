/**
 * 线束图的流向 / 断面 / 并接点计算：每段经过几根线、分支点进多少出多少。
 */

import type { TreeSegmentRow } from '../../api/harness'
import { routeIndex, routeWithIndex } from '../harnessWire'
import { COL_GAP, MAX_PER_COL, PIN_STEP, wireOd, bundleDia } from './boardMetrics'
import type { BoardBranch, BoardSource, BranchSpot, Placement } from './boardModel'

/**
 * 端子线的位置：每根线在帘子上的偏移，以及整幅帘子多长。
 *
 * 一列最多 `MAX_PER_COL` 根，多出来的另起一列、列间空 `COL_GAP`。列数按「刚好够放」
 * 算，每列再**均分**（21 根 → 7/7/7，不是 8/8/5），末列不会只剩一两根吊在外面。
 * 线不到一列时行为与以前完全一致。
 */
export function pinOffsets(count: number): { offsets: number[]; span: number } {
  if (count <= 0) return { offsets: [], span: 0 }
  const cols = Math.ceil(count / MAX_PER_COL)
  const per = Math.ceil(count / cols)
  const offsets: number[] = []
  let cursor = 0
  for (let col = 0; col < cols; col += 1) {
    const size = Math.min(per, count - col * per)
    if (size <= 0) break
    for (let i = 0; i < size; i += 1) offsets.push(cursor + i * PIN_STEP)
    cursor += (size - 1) * PIN_STEP + COL_GAP
  }
  const span = offsets.length > 0 ? offsets[offsets.length - 1] : 0
  return { offsets, span }
}

/**
 * 每根导线在这棵树上走了哪几段，每条段上因此有几根线经过。
 *
 * 树是连通无环的，两台设备之间只有一条路径：各自往上溯到分岔点（LCA），两边跨过的
 * 段合起来就是这根线经过的分支。**「经过分支」不用人去填**，它是算出来的 —— 这也是
 * 分支点断面能对上账的前提：段上的线数是数出来的，不是猜的。
 */
/** 一个并接点在树上对应的信息：压接点落在哪个节点、进几根、出几根。 */
export interface SpliceInfo {
  id: string
  name: string
  /** 压接点（两边的共同祖先）。空 = 定位不到。 */
  anchor: string
  /** 进到这里的线根数（终点落在它）。 */
  incoming: number
  /** 从这里引出去的线根数（起点是它）。 */
  outgoing: number
}

/**
 * 并接点定位：进线与出线两头都落到树上，**共同祖先**就是压接发生的位置。
 *
 * 一根 B+ 主线从 CN1 出来、在 A 处压成三根给三个顶灯：进线那头是 CN1、出线那头是三台灯，
 * 四台的共同祖先正是分支点 A —— 也就是图纸上那个「一个孔一根粗线、到 A 压接分三根」的位置。
 * 两端有任何一个不在树上（端点被删、导线只填了一端），这个并接点就定位不到，图上不画。
 */
export function readSplices(source: BoardSource): Map<string, SpliceInfo> {
  const out = new Map<string, SpliceInfo>()
  for (const row of source.splices ?? []) {
    out.set(row.id, { id: row.id, name: row.name, anchor: '', incoming: 0, outgoing: 0 })
  }
  if (out.size === 0) return out

  const nodeOfConnector = new Map<string, string>()
  for (const node of source.tree.nodes) {
    if (node.kind !== '接插件' || node.connector === '') continue
    if (!nodeOfConnector.has(node.connector)) nodeOfConnector.set(node.connector, node.id)
  }

  const parentOf = new Map<string, string>()
  for (const segment of source.tree.segments) {
    if (segment.to !== segment.from) parentOf.set(segment.to, segment.from)
  }
  const chainCache = new Map<string, string[]>()
  const chainOf = (node: string): string[] => {
    const hit = chainCache.get(node)
    if (hit !== undefined) return hit
    const list: string[] = []
    let cur: string | null = node
    const guard = source.tree.nodes.length + 2
    for (let i = 0; cur !== null && i < guard; i += 1) {
      list.push(cur)
      cur = parentOf.get(cur) ?? null
    }
    chainCache.set(node, list)
    return list
  }
  const lca = (nodes: string[]): string => {
    if (nodes.length === 0) return ''
    const first = chainOf(nodes[0])
    // 每条链建一次 Set：`includes` 在每个候选上都是线性的，深度一上来就成倍放大
    const sets = nodes.map((id) => new Set(chainOf(id)))
    for (const candidate of first) {
      if (sets.every((set) => set.has(candidate))) return candidate
    }
    return ''
  }

  /*
   * 锚点只用**出线**那一头的共同祖先。
   *
   * 进线那头通常是 CN1（树的根），把根也算进 LCA 的话，任何并接点都会被算到根上 ——
   * 压接明明发生在 A，图上却画到 CN1 旁边。出线那头是三台灯，它们的共同祖先才是 A。
   * 一根出线都没有的并接点（只进了不出去）才退回到进线那一头。
   */
  const outs = new Map<string, string[]>()
  const ins = new Map<string, string[]>()
  const push = (target: Map<string, string[]>, splice: string, other: string): void => {
    if (other === '') return
    const list = target.get(splice) ?? []
    list.push(other)
    target.set(splice, list)
  }

  for (const wire of source.wires) {
    const fromNode = wire.fromConnector !== '' ? nodeOfConnector.get(wire.fromConnector) ?? '' : ''
    const toNode = wire.toConnector !== '' ? nodeOfConnector.get(wire.toConnector) ?? '' : ''
    // 起点落在并接点 = 这根线从这里引出去；终点落在并接点 = 这根线进到这里
    if (wire.fromConnector === '' && wire.fromNode !== '' && out.has(wire.fromNode)) {
      out.get(wire.fromNode)!.outgoing += 1
      push(outs, wire.fromNode, toNode)
    }
    if (wire.toConnector === '' && wire.toNode !== '' && out.has(wire.toNode)) {
      out.get(wire.toNode)!.incoming += 1
      push(ins, wire.toNode, fromNode)
    }
  }

  for (const info of out.values()) {
    info.anchor = lca(outs.get(info.id) ?? []) || lca(ins.get(info.id) ?? [])
  }
  return out
}

export function readFlow(source: BoardSource): {
  segFlow: Map<string, number>
  /** 每段里所有线的 Σd²（外径的平方和）与「截面没填、按 0.75 估」的根数。 */
  segArea: Map<string, { sumD2: number; unknown: number }>
  /** 并接点（含锚点）。断面要靠它算「这里多出来的几根是压接，不是错」。 */
  splices: Map<string, SpliceInfo>
} {
  const nodeOfConnector = new Map<string, string>()
  for (const node of source.tree.nodes) {
    if (node.kind !== '接插件' || node.connector === '') continue
    /*
     * **先到先得**，不覆盖。
     *
     * 一台接插件被两个节点占用时（属性面板会置灰、后端会拦，但历史上存过的数据还在），
     * 以前这里是 `set` —— 后者盖掉前者，这根线路上所有导线都算到后一个节点，
     * 前一个节点的断面变成「0 进 0 出」。一个数字错、一个数字对，人只会觉得断面算错了。
     * 只认第一个，至少两台设备的位置和断面都还是各自的（问题清单会说清楚重复占用）。
     */
    if (!nodeOfConnector.has(node.connector)) nodeOfConnector.set(node.connector, node.id)
  }

  // 孔上才有截面（`wire` 是 mm² × 100 的整数）：一根线两端各一个孔，优先取起点那端
  const gauge = new Map<string, number>()
  for (const set of source.pins) {
    for (const row of set.configs['标准'] ?? []) {
      if (row.wire !== null && row.wire !== undefined && row.wire > 0) {
        gauge.set(`${set.connector}|${row.no}`, row.wire)
      }
    }
  }

  const segFlow = new Map<string, number>()
  const segArea = new Map<string, { sumD2: number; unknown: number }>()
  const splices = readSplices(source)
  // 走向树的父指针只建一次：以前每根线 `routeBetween` 都重建一遍 Map（O(线 × 段)）
  const index = routeIndex(source.tree)

  for (const wire of source.wires) {
    /*
     * 端点三种：接插件孔、并接点、空。
     *
     * 并接点在树上没有节点（`tree.rs` 跳过它），所以这里把它换成**压接点**：进线算到压接点
     * 为止，出线从压接点算起。这样「一根主线 → 在 A 处压接 → 三根到三个灯」在流量上就是
     * A 之前 1 根、A 之后 3 根，正好是图上的样子。
     */
    const from =
      wire.fromConnector !== '' ? nodeOfConnector.get(wire.fromConnector) ?? '' : splices.get(wire.fromNode)?.anchor ?? ''
    const to =
      wire.toConnector !== '' ? nodeOfConnector.get(wire.toConnector) ?? '' : splices.get(wire.toNode)?.anchor ?? ''
    if (from === '' || to === '') continue
    const route = routeWithIndex(index, from, to)
    if (route === null) continue

    const mm2 =
      gauge.get(`${wire.fromConnector}|${wire.fromPin}`) ??
      gauge.get(`${wire.toConnector}|${wire.toPin}`) ??
      0
    // 截面没填不能假装知道：按 0.75 估一条，但记下来，卡片上要说「是估的」
    const d = mm2 > 0 ? wireOd(mm2 / 100) : wireOd(0.75)

    for (const seg of route.segs) {
      segFlow.set(seg, (segFlow.get(seg) ?? 0) + 1)
      const area = segArea.get(seg) ?? { sumD2: 0, unknown: 0 }
      area.sumD2 += d * d
      if (mm2 <= 0) area.unknown += 1
      segArea.set(seg, area)
    }
  }

  return { segFlow, segArea, splices }
}

/**
 * 分支点的断面：进多少、分出去多少、主干还带多少。
 *
 * `own` 是直接挂在这个点下的设备占用的线数，`along` 是继续沿主干走的线数，
 * 两者之和必须等于 `pass`。**不闭合就说明有导线落不到这棵树上**（漏节点、段断了、
 * 或者导线的终点其实是并接点）—— 这个错误以前是看不出来的。
 */
export function buildBranches(
  source: BoardSource,
  spots: BranchSpot[],
  segFlow: Map<string, number>,
  segArea: Map<string, { sumD2: number; unknown: number }>,
  splices: Map<string, SpliceInfo>,
  placements: Placement[]
): BoardBranch[] {
  const nodeById = new Map(source.tree.nodes.map((node) => [node.id, node]))
  const byConnector = new Map(source.connectors.map((connector) => [connector.id, connector]))
  /**
   * 主干末端那台（画在主干预走方向上、朝右的那台）不算「从这里分出去」——
   * 它和主干在同一条线上，只是主干到此为止。混进 `own` 会让最后一个分支点
   * 显示成「分出 8 根、继续 0 根」，看着像主干断了。
   */
  const tailSet = new Set(placements.filter((item) => item.side === 'right').map((item) => item.connector))

  /**
   * 无名分支点补字母：图上标的是「第几个分叉」，不是节点 id。
   *
   * 走一遍 spots 顺序发 A、B、C……，已经被占用的字母跳过 —— 加了新点之后，
   * 原来那些 A~F 不会因为多了一个点而改名（名字一变，人对账的记录就全乱）。
   */
  const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'
  const takenShort = new Set(spots.map((spot) => spot.short).filter((short) => short !== ''))
  let letterCursor = 0
  const nextShort = (): string => {
    while (letterCursor < LETTERS.length && takenShort.has(LETTERS[letterCursor])) letterCursor += 1
    if (letterCursor >= LETTERS.length) return `#${spots.length}`
    const letter = LETTERS[letterCursor]
    takenShort.add(letter)
    letterCursor += 1
    return letter
  }

  const signalsOf = (connector: string): string[] => {
    const set = source.pins.find((item) => item.connector === connector)
    return (set?.configs['标准'] ?? []).filter((row) => row.signal !== '').map((row) => row.signal)
  }

  /*
   * 并接点让「分出 + 继续」比「进入」多，这不是错。
   *
   * 一根 2.5 的 B+ 主线从 CN1 拉到 A，在 A 压接成三根 0.75 分别给三个顶灯：A 之前 1 根、
   * A 之后 3 根。图上一直是这么画的，断面上「多出 2 根」正是压接点。所以先把每个并接点
   * 记到它所在的那个分支点名下，判等式时把这个差值当成解释得通的部分。
   */
  const parentOf = new Map<string, string>()
  for (const segment of source.tree.segments) {
    if (segment.to !== segment.from) parentOf.set(segment.to, segment.from)
  }
  const branchOfAnchor = (anchor: string): string => {
    if (anchor === '') return ''
    let cur: string | null = anchor
    const guard = source.tree.nodes.length + 2
    for (let i = 0; cur !== null && i < guard; i += 1) {
      if (nodeById.get(cur)?.kind === '分支点') return cur
      cur = parentOf.get(cur) ?? null
    }
    return ''
  }
  const gainOf = new Map<string, { gain: number; names: string[] }>()
  for (const info of splices.values()) {
    const delta = info.outgoing - info.incoming
    if (delta <= 0) continue
    const host = branchOfAnchor(info.anchor)
    if (host === '') continue
    const prev = gainOf.get(host) ?? { gain: 0, names: [] }
    prev.gain += delta
    prev.names.push(info.name === '' ? info.id : info.name)
    gainOf.set(host, prev)
  }

  return spots.map((spot) => {
    const pass = spot.up === null ? 0 : (segFlow.get(spot.up.id) ?? 0)
    const area = spot.up === null ? undefined : segArea.get(spot.up.id)
    const diaMm = area === undefined ? null : bundleDia(area.sumD2, pass)
    const connKids = spot.kids.filter((segment) => nodeById.get(segment.to)?.kind === '接插件')
    const branchKids = spot.kids.filter((segment) => nodeById.get(segment.to)?.kind === '分支点')
    const isTail = (segment: TreeSegmentRow): boolean =>
      tailSet.has(nodeById.get(segment.to)?.connector ?? '')
    const ownKids = connKids.filter((segment) => !isTail(segment))
    const tailKids = connKids.filter(isTail)
    const own = ownKids.reduce((sum, segment) => sum + (segFlow.get(segment.id) ?? 0), 0)
    const along =
      tailKids.reduce((sum, segment) => sum + (segFlow.get(segment.id) ?? 0), 0) +
      branchKids.reduce((sum, segment) => sum + (segFlow.get(segment.id) ?? 0), 0)

    const devices: string[] = []
    const signals: string[] = []
    for (const segment of ownKids) {
      const connector = nodeById.get(segment.to)?.connector ?? ''
      if (connector === '') continue
      const code = byConnector.get(connector)?.code ?? ''
      if (code !== '' && !devices.includes(code)) devices.push(code)
      for (const signal of signalsOf(connector)) if (!signals.includes(signal)) signals.push(signal)
    }

    let level: BoardBranch['level'] = 'ok'
    let note = ''
    const short = spot.short === '' ? nextShort() : spot.short
    const gain = gainOf.get(spot.nodeId)
    const gainMm = gain?.gain ?? 0
    const diff = own + along - pass
    if (pass === 0 && own === 0 && along === 0) {
      level = 'warn'
      note = '没有任何导线经过这里'
    } else if (diff !== 0 && diff !== gainMm) {
      level = 'warn'
      note =
        gain === undefined
          ? `断面不闭合：分出 ${own} + 继续 ${along} ≠ 进入 ${pass}`
          : `断面不闭合：分出 ${own} + 继续 ${along} ≠ 进入 ${pass}（并接 ${gain.names.join('、')} 只解释得了 ${gainMm} 根）`
    } else if (gain !== undefined && diff > 0) {
      // 并接点在这里：进得少、出得多，正是「一根主线压接成几根」
      level = 'info'
      note = `并接 ${gain.names.join('、')}：进 ${pass} 根、出 ${own + along} 根，多的 ${diff} 根是同一根铜在这里压接分出去的`
    } else if (own === 0 && pass > 0) {
      level = 'info'
      /*
       * 分出去 0 根有两种完全不同的原因，**不能说成同一句**：
       *
       * - 这个点下面根本没挂设备（多半是多按了一下「加分叉点」）→ 该挂设备或删掉；
       * - 设备挂上了，但它们一台都没接线（孔位还没录、或者孔全是空置/预留）→
       *   这时说「要么把设备挂到它下面」等于让人做一件已经做完的事。
       */
      note =
        devices.length > 0
          ? `分出去 ${devices.length} 台（${devices.join('、')}），但一根线都没接到它们的孔上：先把孔位录好、把要接的孔设成「已用」，再在导线表里连过去`
          : `没有一根线在这里分开（进入 ${pass} 根、继续 ${along} 根）：要么把设备挂到它下面，要么删掉它`
    } else if (own <= 1 && pass <= 2) {
      level = 'info'
      note = '只有一进一出的小吊点，可考虑与相邻分支点合并'
    }

    return {
      id: spot.nodeId,
      name: spot.name,
      short,
      remark: spot.remark,
      x: spot.x,
      y: spot.y,
      labelX: spot.x + 7,
      labelY: spot.y + 6,
      remarkX: spot.x + 7,
      remarkY: spot.y + 17,
      mm: spot.mm,
      pass,
      own,
      along,
      devices,
      signals,
      up: spot.up,
      downs: spot.kids.map((segment) => ({ id: segment.id, mm: segment.lengthMm })),
      diaMm,
      level,
      note
    }
  })
}

