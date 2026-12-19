/**
 * 线束图的模型层：把「接插件 + 孔位 + 导线 + 走向树」拼成一张能画的图。
 *
 * 四份数据本来就分开存（孔位按接插件分片、导线按线束分片、走向是一棵树），而画板要的
 * 只有一句话：**谁挂在主干的哪一头、每个孔上是什么线什么颜色**。这层聚合只做一次，
 * 绘制层因此不碰任何 api 类型。
 *
 * 坐标不进领域数据（`docs/harness-model.md` §8）：这里算出来的位置只是「这一版的布局」，
 * 将来存进 `ui_extra.json` 的也只有人摆过的那几个块，图的来源永远是树 + 孔位 + 导线。
 */
import type { ConnectorRow, PinSetRow, SpliceRow, TreeDoc, TreeSegmentRow, WireRow } from '../../api/harness'

import type { Grid } from './housingTemplate'
import { placeBranchLabels, spreadSegmentLabels, textW } from './boardLabels'
import { buildBranches, readFlow, type SpliceInfo } from './boardFlow'
import { placeHouse, trimHouse } from './boardHouses'
export { cellOf } from './boardHouses'

import { TRUNK_Y, bundleDia, trunkWidth } from './boardMetrics'

export * from './boardMetrics'


export type BoardSide = 'left' | 'right' | 'up' | 'down' | 'on'

/**
 * 画哪一块。
 *
 * 三档不是三张图，是同一条数据的三种取法（`docs/harness-board.md`）：总图整棵树，
 * 分支图切一个子树的切片，功能不是切结构而是标出「这个信号走到哪几根线」。
 * 坐标永远由树现算，所以「分支图」不需要单独一套布局，也就不存在拼接。
 */
export type BoardScope =
  | { kind: 'all' }
  | { kind: 'branch'; segment: string }
  /**
   * `only` = 只留这条回路走到的接插件，其余整台连护套、吊线、侧枝一起不画。
   *
   * 默认（`only` 不填）只把不相关的孔线淡下去、结构全留 —— 结构是读图的骨架，
   * 一台不命中就整台淡掉，人就看不出「这台挂在哪一支上」。但真要顺着一条信号
   * 走一遍时，那些整台都不沾边的接插件就是噪音，所以要这个开关。
   */
  | { kind: 'feature'; value: string; only?: boolean }

export interface BoardPin {
  no: string
  state: string
  /** 线径 `mm² × 100`；空 = 没填。 */
  wire: number | null
  /** 这个孔上导线的颜色（中文色名，空 = 没接线）。 */
  color: string
  color2: string
  /** 信号名（`CAN_H` / `SPD`）与功能描述，功能视图按这两个筛。 */
  signal: string
  feature: string
}

export interface BoardHouse {
  id: string
  code: string
  /** 名称：图纸上写在编号下面；空 = 退回型号。 */
  name: string
  model: string
  cavities: number
  grid: Grid
  pins: BoardPin[]
  /** 每个孔对应帘子上的第几根线；空置/预留孔是 -1。 */
  slotOf: number[]
  /** 功能视图下哪些孔命中（按孔索引）；空 = 不筛，全部正常画。 */
  hit: boolean[] | null
  /**
   * 「只看这条回路」生效时的这一台。
   *
   * 与 `hit` 的区别是**处置方式**：普通功能视图把没命中的孔线淡到 0.16（结构要留着，
   * 淡一点还是能看出这台有几根线），而只看回路时它们**一根都不画** —— 淡线叠在
   * 命中线上，人仍然会把那几根读成「这条回路在这儿也接了东西」。
   * 同一件事：汇总线也跟着收到命中孔那一段，两端不再各留一截空线。
   */
  only: boolean
  side: BoardSide
  /**
   * 公母。`male` = 插头（轮廓底部凸出一个圆角舌片），`female` = 插座（凹进一个口），
   * `null` = 角色没填。直接取 `Connector.role`，不另存一份：公母本来就是件自己的属性。
   */
  gender: 'male' | 'female' | null
  /** 护套左上角（世界坐标）。 */
  x: number
  y: number
  w: number
  h: number
  /** 每根端子线的圆点位置。 */
  dots: { x: number; y: number }[]
  /** 汇总线（两端点）。 */
  rail: { x1: number; y1: number; x2: number; y2: number }
  /** 汇总线到主干的那一截：只有上/下挂有；`text` 是段长。 */
  drop: { x: number; y1: number; y2: number; text: string } | null
  /**
   * 出口到本台落点的那一小段横线：**同一个分支点上挂了好几台时才有**。
   *
   * 分支点只有一个出口（`feed.x1` 就在那个环上），几台护套并排让开之后各自由
   * 一条横线接过去，竖线再从横线末端垂下。没有它，第二台起会把自己的竖线
   * 直接落到让开后的主干位置，看起来像「主干中间凭空长出一条线」。
   */
  feed: { x1: number; y1: number; x2: number; y2: number } | null
  /** 这一台挂在哪条基线上（主干 `TRUNK_Y`，二级分支是子分支点的 y）。 */
  baseY: number
  /** 落到主干的 x。 */
  trunkX: number
}

export interface BoardSegmentLabel {
  x: number
  y: number
  text: string
}

/**
 * 主干上的一段「束」：图上是一根线，物理上是一把扎起来的线。
 *
 * 笔宽由这段里经过的线**截面**算（`bundleDia` → `trunkWidth`），所以走到分叉点
 * 会明显变细 —— 这不是画法花样，它就是把断面数字画成了粗细。
 */
export interface BoardRun {
  /** 分支段 id。 */
  id: string
  x1: number
  x2: number
  /** 这段里经过的线数（= 断面的「进入」）。 */
  wires: number
  /** 束外径（mm）。一根线都没有时算不出来，给 null。 */
  diaMm: number | null
  /** 图上笔宽（世界单位）。 */
  width: number
  /** 这条束所在主干车道的基线 y（主轴 = TRUNK_Y，分出去的主干支在各自车道）。 */
  y: number
  /** 截面没填、按 0.75 mm² 估的根数。图上照画，但卡片要说明是估的。 */
  unknown: number
  /** 这段的实际长度（mm），双击插入分支点时按它换算位置。 */
  lenMm: number | null
}

/**
 * 一个分支点在图上占的位置 + 它的**断面**。
 *
 * 断面是这笔数据里唯一能拿来判断「这个分支点该不该存在」的东西：从这里分出去几根线、
 * 主干还要带几根走下去。只挂一根线的点、或者一根线都不经过的点，断面会自己露出来。
 * `pass` 必须等于 `own + along`，不等就说明有导线落不到这棵树上。
 */
export interface BoardBranch {
  id: string
  name: string
  /** 图上标的短名（`A`）：节点名可能就是「分支点 A」，取末字。 */
  short: string
  /** 备注（结构里填的节点备注）：有值就画在标签下一行，已经过碰撞避让。 */
  remark: string
  /** 主干上的 x。 */
  x: number
  /** 所在主干车道的基线 y（主轴 = TRUNK_Y）。 */
  y: number
  /** 标签左上角（画的时候 `textBaseline = 'top'`）：由 `placeBranchLabels` 选位，避开线条和其它文字。 */
  labelX: number
  labelY: number
  /** 备注左上角（和标签同一个块，下一行）。 */
  remarkX: number
  remarkY: number
  /** 距根的累计实际长度（mm）。 */
  mm: number
  /** 从上游进到这一点的线数。 */
  pass: number
  /** 从这一点分出去的线数。 */
  own: number
  /** 沿主干继续走的线数。 */
  along: number
  /** 直接挂在这里的接插件编号。 */
  devices: string[]
  /** 这些设备上的信号名（去重）。 */
  signals: string[]
  /** 主干末端那台不计入 `own`，所以 `own + along` 应与 `pass` 相等（`level` 说明这事）。 */
  up: { id: string; mm: number | null } | null
  /** 下游各段（含主干续段与吊线）。 */
  downs: { id: string; mm: number | null }[]
  /** 这一点上「进入」那一束的外径（mm）。 */
  diaMm: number | null
  /** ok 断面闭合；info 只提示；warn 数据不自洽。 */
  level: 'ok' | 'info' | 'warn'
  note: string
}

/**
 * 主干在一点分成两路（前后两段路都算主干，比如「前舱一路、后舱一路」）时，图上只画得下
 * 一条主轴，另一支没画 —— 以前它是**静默消失**的：那支里的接插件、段、导线全都不在图上，
 * 人只会觉得「我明明录了 CN7，怎么没了」。这里把它记下来，图上标一个断口，点它进分支图。
 *
 * 位置故意画在主轴的上方、用虚线断开：不是「那里真有一个岔口」，而是「这里的分叉还有
 * 一支没画」。
 */
export interface BoardFork {
  x: number
  y: number
  /** 图上那句话：`另 1 支 · 3 段 · 2 台`。 */
  label: string
  /** 没画的那几支的起点段 id：点它 = 切到这一支的分支图。 */
  segments: string[]
}

/**
 * 二级分支点：吊线接插件脚下再分一层。
 *
 * 主干只画一条横轴，所以一级吊线是「竖直一排」；再往下一层没有主干可挂，就在母件
 * 的外缘接一条短线，末端一个环（`A1` / `E1`），下面的接插件并排挂在环上。
 * 位置全由树现算，和主干同一套坐标系。
 */
export interface BoardSideBranch {
  /** 环的位置。 */
  x: number
  y: number
  /** 母件外缘（连线从这里长出去）。 */
  fromY: number
  /** 图上标的字：`A1`。 */
  label: string
  /** 备注（该分支点节点上填的）：有值就画在标签下一行。 */
  remark: string
  /** 标签 / 备注左上角：由 `placeBranchLabels` 在模型里算好（避让线条与护套）。 */
  labelX: number
  labelY: number
  remarkX: number
  remarkY: number
  /** 这一段的 mm。 */
  mm: number | null
  side: 'up' | 'down'
  /** 母件（接插件 id）。 */
  parent: string
  /** 下面那几台接插件的横向偏移：多于一台时环两侧要拉一条横线接过去。 */
  dxs: number[]
  /** 第几层侧枝（0 = 一级吊线脚下那一层，越深越往外）。 */
  depth: number
}

/**
 * 并接点（`§23`）：几根线在这里压在一起，是**电气**的连通，不是几何分束。
 *
 * 它不进走向树（`tree.rs` 跳过它），所以画板上没有它自己的位置 —— 位置由「接线的那几根线」
 * 反推：进线从哪儿来、出线到哪儿去，两边的**共同祖先**就是压接发生的那个分束点。
 * 断面在这里会让出比进多（一根主线压接成三根），图上的数字差多少由 `gain` 说清，
 * 不算错 —— 没有它，顶棚的 B+ 只能假装从 CN1 的三个孔各自出来。
 */
export interface BoardSplice {
  id: string
  /** 图上标的字（`J1`）。 */
  name: string
  /** 压接点落在主干线上的 x。同一锚点上有多个并接点时沿导线方向左右错开。 */
  x: number
  /** 压接点的 y —— 落在主干线（或接插件轮廓）上，不悬空。 */
  y: number
  /** 名字那一行字的 y：压在点上方，多个并接点时逐行抬高，避免文字互相压住。 */
  labelY: number
  /** 进到这里的线根数（这个并接点自己的）。 */
  incoming: number
  /** 从这里引出去的线根数（这个并接点自己的）。 */
  outgoing: number
  /** 断面在这里多出来的根数：`outgoing - incoming`（> 0 就是一根主线分出几根）。 */
  gain: number
  /** 压接点落在哪个分支点（图上标字母）；落在接插件上时为那台接插件的编号。 */
  at: string
  /** 定位不到（一根线都没接全、或端点不在树上）：图上不画，清单里说。 */
  placed: boolean
}

export interface Board {
  houses: BoardHouse[]
  branches: BoardBranch[]
  /** 主干按段画：笔宽 = 这一段束的粗细。 */
  runs: BoardRun[]
  /** 主干分叉里没画进总图的那几支（多主干合并后为空，保留字段兼容旧数据）。 */
  forks: BoardFork[]
  /** 分叉点到各条分主干车道的竖向连接线。 */
  bridges: { x: number; y1: number; y2: number }[]
  /** 二级分支点（吊线接插件脚下那一层）。 */
  sideBranches: BoardSideBranch[]
  /** 并接点（电气压接点，见 `BoardSplice`）。 */
  splices: BoardSplice[]
  trunk: { x1: number; x2: number; y: number }
  /**
   * 「分支点出口 → 各台横线」之间那几小段竖线（折线画法用）。
   *
   * 吊件都从基线外 `FEED_GAP` 处的横线分出去；分支点在基线上，中间这 30 得有人画。
   * 奇数台时有正中那台，它的竖线从基线直下，正好把这段补上；**偶数台没有正中**，
   * 横线就悬在离主干 30 的地方，谁也没画 —— 图上看着像「接插件跟分支点没连上」。
   */
  stems: { x1: number; y1: number; x2: number; y2: number }[]
  segments: BoardSegmentLabel[]
  /** 整张图的范围，视图 fit 用。 */
  bounds: { x1: number; y1: number; x2: number; y2: number }
}

export interface BoardSource {
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  tree: TreeDoc
  wires: WireRow[]
  /** 本束的并接点。没有就空着（不传等于没有）。 */
  splices?: SpliceRow[]
}

/** 孔号排序：`1` / `A1` 混着来的时候按「字母前缀 + 数字」比，纯字典序会把 10 排到 2 前面。 */
function pinNoKey(no: string): [string, number] {
  const m = /^([^\d]*)(\d+)$/.exec(no.trim())
  if (m === null) return [no, 0]
  return [m[1], Number(m[2])]
}

function sortPins<T extends { no: string }>(rows: T[]): T[] {
  return [...rows].sort((a, b) => {
    const ka = pinNoKey(a.no)
    const kb = pinNoKey(b.no)
    if (ka[0] !== kb[0]) return ka[0] < kb[0] ? -1 : 1
    return ka[1] - kb[1]
  })
}

/**
 * 每个孔上是什么线。
 *
 * 一根导线有两端，**任一端落在这个孔上就算这个孔有线**（起点孔和终点孔都要画出来，
 * 否则「对面那台插头看得见线、这台看不见」）。同孔多根线时取第一根 —— 图上只画一条，
 * 其余的细节留给导线表。
 */
function wireLookup(wires: WireRow[]): Map<string, { color: string; color2: string; wire: number | null }> {
  const found = new Map<string, { color: string; color2: string; wire: number | null }>()
  const key = (connector: string, pin: string) => `${connector}\u0001${pin}`
  for (const row of wires) {
    const entry = { color: row.color, color2: row.color2, wire: row.wire }
    if (row.fromConnector !== '') {
      const k = key(row.fromConnector, row.fromPin)
      if (!found.has(k)) found.set(k, entry)
    }
    if (row.toConnector !== '') {
      const k = key(row.toConnector, row.toPin)
      if (!found.has(k)) found.set(k, entry)
    }
  }
  return found
}

/**
 * 一台接插件的孔位（连带每个孔上那根线的颜色 / 线径）。
 *
 * 两份字典由 `buildBoard` 建一次传进来：以前这里每次调用都 `pins.find` + 重扫整张
 * 导线表建 `wireLookup`，N 台接插件就是 O(N × 导线数) —— 大线束里这是最大的一块。
 */
function pinsOf(
  pinSets: Map<string, PinSetRow>,
  found: ReturnType<typeof wireLookup>,
  connector: ConnectorRow
): BoardPin[] {
  const set = pinSets.get(connector.id)
  const rows = set?.configs['标准'] ?? []
  const key = (pin: string) => `${connector.id}\u0001${pin}`

  if (rows.length === 0) {
    // 孔位表还没录：按孔数给一排空孔，至少让护套的方框能画出来
    return Array.from({ length: Math.max(1, connector.cavities) }, (_, i) => ({
      no: String(i + 1),
      state: '空置',
      wire: null,
      color: '',
      color2: '',
      signal: '',
      feature: ''
    }))
  }

  return sortPins(
    rows.map((row) => {
      const wire = found.get(key(row.no))
      return {
        no: row.no,
        state: row.state,
        wire: row.wire,
        color: wire?.color ?? '',
        color2: wire?.color2 ?? '',
        signal: row.signal,
        feature: row.desc
      }
    })
  )
}

/** 一台接插件在主干上的挂法。 */
export interface Placement {
  connector: string
  side: BoardSide
  /** 落到哪条基线上：主干是 `TRUNK_Y`，二级分支是它上头那个子分支点的 y。 */
  at: number
  /** 这一段的实际长度（mm）。端点接插件没有。 */
  mm: number | null
  /** 挂靠的基线（默认主干）；子分支上的接插件从子分支点起算。 */
  baseY?: number
  /** 侧向最少要让开多少（默认 `DROP_MIN`）：二级分支下面还挂着环，要留得更宽。 */
  minDrop?: number
  /**
   * 这条吊件真正从哪个 x 分出去（缺省 = `at`）。
   *
   * 同一个分支点上挂好几台（都标「下」）时，几台要并排让开，否则护套叠成一条竖线；
   * 但**出口只有一个**：都在分支点那个点上。没有这个字段，第二台起就会把自己的竖线
   * 落到「让开以后」的主干位置上 —— 图上看起来像从主干中间长出一条线，
   * 和那个分支点毫无关系（HX-0101 的分支点 C 就是这样）。
   */
  feedX?: number
  /**
   * 这条吊件的竖线从哪条 y 开始（缺省 = 基线 `baseY`）。
   *
   * 同一个分支点上同侧挂了好几台时，第一台照旧直接从分支点垂下；后面几台在基线
   * 外 `FEED_GAP` 处拉一条横线过去再垂下 —— 分支点那儿本来就是捆扎的一段，
   * 几条线并行一小段再分开，正是现场的样子。
   */
  feedY?: number
}

/**
 * 二级分支：主干上那个分支点 → 吊线接插件之后，接插件身上还能再分出一条。
 *
 * 客车顶棚线束就是这样：主干分到顶灯，顶灯那台接插件再往后顶灯 / 阅读灯分。
 * 一级吊线只画成一排，**二级及以下以前是静默消失的**（那台完全不出现，图上什么都没有），
 * 所以这里给它一个环 + 一条短线，告诉人「这台下面还有一层」。
 */
export interface SideBranch {
  /** 环的位置。 */
  x: number
  y: number
  /** 母件外缘的 y（连线从这儿长出去）。 */
  fromY: number
  /** 母件（接插件）id。 */
  parent: string
  /** 这一段的 mm，标在环旁边。 */
  mm: number | null
  side: 'up' | 'down'
  label: string
  /** 备注（该分支点节点上填的）。 */
  remark: string
  /** 标签 / 备注左上角（buildBoard 收尾由 placeBranchLabels 算好）。 */
  labelX: number
  labelY: number
  remarkX: number
  remarkY: number
  /** 下面那几台接插件的横向位置（相对 `x`）：多于一台时环两侧要拉一条横线。 */
  dxs: number[]
  /** 第几层侧枝（0 = 一级吊线脚下那一层）。 */
  depth: number
}

/** 主干上一个分支点的位置骨架；断面数字由 `readFlow` 事后填。 */
export interface BranchSpot {
  nodeId: string
  name: string
  remark: string
  short: string
  x: number
  /** 这个分支点所在主干的 y（单主干是 TRUNK_Y，多主干分 Lane 后各有各的基线）。 */
  y: number
  /** 距根的累计长度。 */
  mm: number
  up: { id: string; mm: number | null } | null
  kids: TreeSegmentRow[]
}

/**
 * 从走向树读出「谁在主干上、谁挂在旁边」。
 *
 * 规则只有一条：**沿树往下走，遇到分支点就继续走主干，遇到接插件就挂在旁边**。
 * 主干上的接插件按上下交替挂，免得全挤在一侧；树干两端各自占一头（左端朝左、
 * 右端朝右），这样导线自然从端点往里汇。
 *
 * 没有走向树时不假装有图：把接插件按顺序摆成一条主干，宁可平铺也不画一棵假树。
 */

/** 主干上的一点分出了几条「主干分支」，其中哪几条没画。 */
export interface OffBranch {
  /** 分叉点（主轴上的那个分支点）id。 */
  from: string
  /** 没画的那一支的起点段。 */
  segment: string
  segs: number
  mm: number
  devices: number
  /** 分叉点在当前坐标系里的位置（合并布局时从这里接出去）。 */
  x: number
  y: number
}

import { readPlacements } from './boardLayout'
/**
 * 把「没画的那几支」折成图上的一条提示：同一个分叉点只标一次，写清有几支、多少段、几台。
 *
 * 只算**能看见的分叉点**：分支图里主轴可能就被切在中间，提「另一支没画」反而添乱。
 */
function forksOf(off: OffBranch[], spots: BranchSpot[], left: number, right: number): BoardFork[] {
  const byFrom = new Map<string, OffBranch[]>()
  for (const item of off) {
    const list = byFrom.get(item.from) ?? []
    list.push(item)
    byFrom.set(item.from, list)
  }
  const forks: BoardFork[] = []
  for (const [from, list] of byFrom) {
    const spot = spots.find((item) => item.nodeId === from)
    if (spot === undefined) continue
    if (spot.x < left - 1 || spot.x > right + 1) continue
    const segs = list.reduce((sum, item) => sum + item.segs, 0)
    const devices = list.reduce((sum, item) => sum + item.devices, 0)
    forks.push({
      x: spot.x,
      y: spot.y,
      label: `另 ${list.length} 支 · ${segs} 段 · ${devices} 台`,
      segments: list.map((item) => item.segment)
    })
  }
  return forks
}

export function buildBoard(source: BoardSource, scope: BoardScope = { kind: 'all' }): Board {
  const byId = new Map(source.connectors.map((connector) => [connector.id, connector]))
  // 孔位表 + 导线表各建一次索引，供下面每台接插件取自己的孔（以前在 pinsOf 里按台重建）
  const pinSets = new Map(source.pins.map((item) => [item.connector, item]))
  const wireAt = wireLookup(source.wires)
  const flow = readFlow(source)
  const { placements, trunkEnd, links, spots, offBranches, segX, segY, sideBranches, bridges } = readPlacements(source)

  /** 功能视图的筛子：信号名优先，没填才退到功能描述（两个都进下拉会出一堆重复项）。 */
  const hitOf = scope.kind === 'feature' ? scope.value : ''
  const matches = (pin: BoardPin): boolean =>
    hitOf !== '' && (pin.signal !== '' ? pin.signal : pin.feature) === hitOf

  // 分支视图 = 切子树。不是另画一张图：同一棵树、同一套坐标，只是把不在这支里的
  // 接插件和段滤掉，主干从这一段的起点开始画。
  let kept = placements
  let trunkX1: number | null = null
  /** 分支视图只画这棵子树里的段，避免别的车道同名 x 区间的束混进来。 */
  let subtreeSegs: Set<string> | null = null
  if (scope.kind === 'branch') {
    const kidsOf = new Map<string, TreeSegmentRow[]>()
    for (const segment of source.tree.segments) {
      const list = kidsOf.get(segment.from) ?? []
      list.push(segment)
      kidsOf.set(segment.from, list)
    }
    const head = source.tree.segments.find((segment) => segment.id === scope.segment)
    if (head === undefined) {
      kept = []
      subtreeSegs = new Set()
    } else {
      const subtree = new Set<string>()
      const queue = [head.to]
      while (queue.length > 0) {
        const id = queue.shift() as string
        if (subtree.has(id)) continue
        subtree.add(id)
        for (const kid of kidsOf.get(id) ?? []) queue.push(kid.to)
      }
      const inside = new Set(
        source.tree.nodes
          .filter((node) => subtree.has(node.id) && node.kind === '接插件' && node.connector !== '')
          .map((node) => node.connector)
      )
      kept = placements.filter((item) => inside.has(item.connector))
      subtreeSegs = new Set([scope.segment, ...source.tree.segments.filter((seg) => subtree.has(seg.from)).map((seg) => seg.id)])
      // 主干只留「挂点」那一小截：这一段是从主干的某一点分出去的，图上看不出挂点就没有上下文
      const anchor = segX.get(scope.segment)?.x1 ?? Math.min(...kept.map((item) => item.at), 0)
      trunkX1 = anchor - 60
    }
  }

  /*
   * 功能视图 + 「只看这条回路」：把整台都没命中的接插件先滤掉，再走后面同一套布局。
   *
   * 一定要在 `kept` 阶段滤，不能等到画的时候跳过 —— 布局本身（左右游标、避让、
   * 主干 `left/right`、画幅）都是按 `kept` 算的，画的时候跳过会留一地空洞。
   * 一台都没命中时不做裁剪：那会得到一张空图，还不如让用户看到「这个信号没录进孔表」。
   */
  if (hitOf !== '' && scope.kind === 'feature' && scope.only === true) {
    const matched = placements.filter((item) => {
      const connector = byId.get(item.connector)
      if (connector === undefined) return false
      return pinsOf(pinSets, wireAt, connector).some(matches)
    })
    if (matched.length > 0) {
      kept = matched
      // 主干留挂点前一小截：这一段是从主干某处出去的，整段砍掉就看不出它挂在哪儿
      trunkX1 = Math.min(...matched.map((item) => item.at)) - 60
    }
  }

  const houses: BoardHouse[] = []
  for (const placement of kept) {
    const connector = byId.get(placement.connector)
    if (connector === undefined) continue
    const pins = pinsOf(pinSets, wireAt, connector)
    const house = placeHouse(connector, placement, pins)
    if (hitOf !== '') {
      const hit = pins.map(matches)
      // 一台都没命中时不留空的 hit 数组：那会把整台都画淡，看不出结构
      house.hit = hit.some(Boolean) ? hit : null
      if (house.hit !== null && scope.kind === 'feature' && scope.only === true) {
        house.only = true
        trimHouse(house)
      }
    }
    houses.push(house)
  }

  const positions = kept.map((item) => item.at)
  // 二级分支点只画母件还在图上的那几个：分支视图切掉一部分时不能留孤立的环
  const keptIds = new Set(kept.map((item) => item.connector))
  const sides = sideBranches.filter((item) => keptIds.has(item.parent))
  const left = trunkX1 ?? Math.min(0, ...positions)
  // 主干只画到最后一个落点：右端那台接插件挂在自己的汇总线上，主干不该穿进它的护套
  const right = Math.max(trunkX1 === null ? trunkEnd : left + 120, ...positions, left + 120)

  const xs = houses.flatMap((house) => [house.x, house.x + house.w, house.rail.x1, house.rail.x2])
  const ys = houses.flatMap((house) => [house.y, house.y + house.h, house.rail.y1, house.rail.y2])
  const x1 = Math.min(left, ...xs)
  const x2 = Math.max(right, ...xs)
  const y1 = Math.min(TRUNK_Y, ...ys)
  const y2 = Math.max(TRUNK_Y, ...ys, ...sides.map((item) => item.y))
  // 分支图只标这一截里的段长：上游那些数字留着会散在画外，看着像图上多了东西
  const segs =
    scope.kind === 'branch' ? links.filter((link) => link.x > left && link.x < right) : links

  // 分支点只画在主干看得见的范围内：分支视图里不该冒出上游那些点
  const branches = buildBranches(source, spots, flow.segFlow, flow.segArea, flow.splices, placements).filter(
    (item) => item.x >= left - 1 && item.x <= right + 1
  )

  // 主干按段画：每一段的笔宽就是这一段束的粗细，走到分叉点会缩下去
  const segById = new Map(source.tree.segments.map((segment) => [segment.id, segment]))
  const runs: BoardRun[] = []
  for (const [id, span] of segX) {
    if (subtreeSegs !== null && !subtreeSegs.has(id)) continue
    const a = Math.max(span.x1, left)
    const b = Math.min(span.x2, right)
    if (b - a < 1) continue
    const wires = flow.segFlow.get(id) ?? 0
    const area = flow.segArea.get(id)
    const diaMm = area === undefined ? null : bundleDia(area.sumD2, wires)
    const lenMm = segById.get(id)?.lengthMm ?? null
    runs.push({
      id,
      x1: a,
      x2: b,
      y: segY.get(id) ?? TRUNK_Y,
      wires,
      diaMm,
      width: trunkWidth(diaMm),
      unknown: area?.unknown ?? 0,
      lenMm
    })
  }
  runs.sort((leftRun, rightRun) => leftRun.x1 - rightRun.x1)

  // 主干分叉已合并成多车道，不再有断口；`offBranches` 在 readPlacements 里已消费成车道
  const forks: BoardFork[] = scope.kind === 'all' ? forksOf(offBranches, spots, left, right) : []

  /*
   * 并接点画在哪：压接点本身在树上没有节点，只能借它的**锚点**（出线那一头的共同祖先）落位置。
   * 锚在主干分支点上 → 画在那个环的上方一点点；锚在某台接插件上（两端都短、没经过分支点）
   * → 画在那台接插件下面。定位不到的（端点被删了）也留着，`placed=false`，清单里点名。
   *
   * 压接点本身落在**导线（主干线）上**：它本来就是束里一个真实的压接位置，悬空画在线的上方
   * 会被读成「线外还有一个零件」。落到接插件上时同理，点贴在护套轮廓底边上。
   *
   * **每个并接点单独画、单独标名字**：电气上它们必须按信号分开（不同信号压在一起就是短路），
   * 不能合成一个点把 J2/J3/J4 并成「J2×3」—— 那样图上既看不出各是哪个点，进/出根数也
   * 加在一起算错了。落在同一锚点上的几个并接点沿导线左右错开一点，名字行逐行抬高。
   */
  const SPLICE_DOT_GAP = 14
  const SPLICE_LABEL_GAP = 13
  const nodeById = new Map(source.tree.nodes.map((node) => [node.id, node]))
  const spotOf = new Map(spots.map((spot) => [spot.nodeId, spot]))
  const houseOf = new Map(houses.map((house) => [house.id, house]))
  const rawSplices: { info: SpliceInfo; x: number; y: number; at: string; placed: boolean }[] = []
  const anchorCount = new Map<string, number>()
  for (const info of flow.splices.values()) {
    const spot = spotOf.get(info.anchor)
    const anchorConnector = nodeById.get(info.anchor)?.connector ?? ''
    const house = anchorConnector === '' ? undefined : houseOf.get(anchorConnector)
    let x = 0
    let y = 0
    let at = ''
    let placed = false
    if (spot !== undefined) {
      x = spot.x
      y = spot.y
      at = branches.find((item) => item.id === info.anchor)?.short ?? ''
      placed = true
    } else if (house !== undefined) {
      x = house.x + house.w / 2
      y = house.y + house.h
      at = house.code
      placed = true
    }
    if (placed) {
      const key = `${x}|${y}`
      anchorCount.set(key, (anchorCount.get(key) ?? 0) + 1)
    }
    rawSplices.push({ info, x, y, at, placed })
  }
  const anchorIndex = new Map<string, number>()
  const allSplices: BoardSplice[] = rawSplices.map(({ info, x, y, at, placed }) => {
    let dotX = x
    let labelY = y
    if (placed) {
      const key = `${x}|${y}`
      const total = anchorCount.get(key) ?? 1
      const row = anchorIndex.get(key) ?? 0
      anchorIndex.set(key, row + 1)
      dotX = x + (row - (total - 1) / 2) * SPLICE_DOT_GAP
      labelY = y - 14 - row * SPLICE_LABEL_GAP
    }
    return {
      id: info.id,
      name: info.name,
      x: dotX,
      y,
      labelY,
      incoming: info.incoming,
      outgoing: info.outgoing,
      gain: info.outgoing - info.incoming,
      at,
      placed
    }
  })
  const shownSplices = allSplices.filter(
    (item) => !item.placed || (item.x >= left - 1 && item.x <= right + 1)
  )

  /*
   * 分支点出口的那一小段竖线：从基线到吊件横线的高度（`FEED_GAP`）。
   *
   * 奇数台时正中那台自己就有一条从基线直下的竖线，看不出缺；**偶数台一左一右，
   * 两条横线都从基线外 30 处起步，中间那 30 没人画** —— 图上就是「两台接插件
   * 跟分支点断开」。同一个分支点只补一条（key 带上基线 y 和横线 y，二级分支各自独立）。
   */
  const stems: Board['stems'] = []
  const seenStem = new Set<string>()
  /*
   * 有正中那台的簇不用补：它自己的竖线就从基线直下，已经把这 30 盖住了。
   * 补了也不出错（同 x 重叠、颜色不透明），但会多一条「不跟着聚焦淡」的线。
   */
  const centered = new Set<string>()
  for (const house of houses) {
    if (house.feed !== null || house.drop === null) continue
    if (house.side !== 'up' && house.side !== 'down') continue
    centered.add(`${house.drop.x}|${house.baseY}`)
  }
  for (const house of houses) {
    const feed = house.feed
    if (feed === null) continue
    if (Math.abs(feed.y1 - house.baseY) < 0.5) continue
    if (centered.has(`${feed.x1}|${house.baseY}`)) continue
    const key = `${feed.x1}|${house.baseY}|${feed.y1}`
    if (seenStem.has(key)) continue
    seenStem.add(key)
    stems.push({ x1: feed.x1, y1: house.baseY, x2: feed.x1, y2: feed.y1 })
  }

  const segments = spreadSegmentLabels(
    segs.map((link) => ({ x: link.x, y: link.y - 12, text: link.text }))
  )
  const { branches: branchesWithLabels, sides: sidesWithLabels } = placeBranchLabels(
    branches,
    houses,
    stems,
    forks,
    sides,
    shownSplices,
    segments,
    left,
    right
  )

  // 护套外三行字（编号 / 名称 / 型号）在四侧都要留得下：上方约 55、下方约 42、左右按件号长度留 64。
  // 多车道时所有车道基线、束宽和桥接线都算进上下边界，否则导出时下面车道会被裁掉。
  const laneYs = [...new Set([TRUNK_Y, ...runs.map((run) => run.y), ...branches.map((item) => item.y)])]
  const runEdges = runs.flatMap((run) => [run.y - run.width / 2, run.y + run.width / 2])
  const bridgeEdges = bridges.flatMap((item) => [item.y1, item.y2])
  const laneMin = Math.min(TRUNK_Y, ...laneYs, ...runEdges, ...bridgeEdges)
  const laneMax = Math.max(TRUNK_Y, ...laneYs, ...runEdges, ...bridgeEdges)
  let bx1 = x1 - 64
  let by1 = Math.min(y1, laneMin, ...shownSplices.filter((item) => item.placed).map((item) => item.y)) - 62
  let bx2 = x2 + 64
  let by2 = Math.max(y2, laneMax) + 52
  for (const item of branchesWithLabels) {
    const w = Math.max(textW(`${item.short} ${item.own}\u00b7${item.along}`) + 7.4, textW(item.remark) + 4)
    const h = item.remark === '' ? 10 : 21
    bx1 = Math.min(bx1, item.labelX - 4)
    bx2 = Math.max(bx2, item.labelX + w + 4)
    by1 = Math.min(by1, item.labelY - 4)
    by2 = Math.max(by2, item.labelY + h + 4)
  }
  for (const item of sidesWithLabels) {
    const text = item.mm === null ? item.label : `${item.label} ${item.mm}`
    const w = Math.max(textW(text) + 2, textW(item.remark) + 4)
    const h = item.remark === '' ? 10 : 21
    bx1 = Math.min(bx1, item.labelX - 4)
    bx2 = Math.max(bx2, item.labelX + w + 4)
    by1 = Math.min(by1, item.labelY - 4)
    by2 = Math.max(by2, item.labelY + h + 4)
  }

  return {
    houses,
    branches: branchesWithLabels,
    runs,
    forks,
    bridges,
    sideBranches: sidesWithLabels,
    splices: shownSplices,
    stems,
    trunk: { x1: left, x2: right, y: TRUNK_Y },
    segments,
    bounds: {
      /*
       * 四周留 40：编号/型号现在画在护套外面（见 `boardDraw` 的 `pillTitle`），
       * 上挂件往上写两行约 31 高，还得让开插合面的舌，留 24 会被裁掉字头。
       */
      x1: bx1,
      y1: by1,
      x2: bx2,
      y2: by2
    }
  }
}
