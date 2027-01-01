/**
 * 走向树：布局与标签（纯函数，可单测；组件只负责画）。
 *
 * 为什么布局在这里而不在 `carre_core`：同一条线束要在界面上、将来的 PDF 上、
 * 导出图上各画一遍，布局参数一旦落进 `meta.json`，换个画布就得改数据
 * （`docs/harness-model.md` §8 第 3、5 条）。所以领域数据里**只有节点和边**。
 *
 * 算法是「先序遍历 + 叶子占行」的简化 tidy tree：
 * - 根的 x 定在第 0 层，子节点依次往右排一层；
 * - 没有子节点的节点占一行（`STEP_Y` 递增），有子节点的取「首尾子节点的中值」。
 *
 * 这足以让一棵树不重叠、不交叉，也不需要把整棵树重排一遍（O(n)）。
 * 不追求「最紧凑」：走向图的读法是「从左往右走」，叶子对齐比省空间重要。
 *
 * **不在这里生成 id**：那是后端的事（`n-0001` / `s-0001`）。前端自己排一套，
 * 换个入口（批量导入）就会撞号。
 */

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../api/harness'
import type { TreeProblem } from './treeProblems'

/** 节点框尺寸（画布与布局共用，改一处就够）。 */
export const NODE_W = 132
export const NODE_H = 40
/** 层与层的水平间距 / 兄弟之间的竖直间距。 */
const LEVEL_GAP = 64
const ROW_GAP = 16
export const STEP_X = NODE_W + LEVEL_GAP
export const STEP_Y = NODE_H + ROW_GAP

export interface Point {
  x: number
  y: number
}

/** 摆好的节点：`x` / `y` 是**框的中心**（画的时候减半个框就行）。 */
export interface PlacedNode {
  id: string
  x: number
  y: number
  depth: number
}

/** 一条要画的边（两端都摆好了才画）。 */
export interface PlacedEdge {
  id: string
  from: string
  to: string
  lengthMm: number | null
  lengthSrc: string
}

export interface TreeLayout {
  nodes: PlacedNode[]
  edges: PlacedEdge[]
  /** 内容的外接尺寸（左上角是 0,0；留白交给画布）。 */
  width: number
  height: number
}

/**
 * 树 → 坐标（**框中心**，整体平移到左上角不从负数开始：第 0 层的框左边正好在 0）。
 *
 * 三条防御（数据本该由后端挡住，但视图不许因为一份坏数据白屏）：
 * 1. 两个上级的节点只认第一个上级（否则同一节点会被摆两次）；
 * 2. 环里的节点当叶子处理（递归会兜圈子，直接断在环上）；
 * 3. 找不到根（整份数据成环）时逐个体面地当根摆，**一个节点都不许丢**。
 */
export function layoutTree(nodes: TreeNodeRow[], segments: TreeSegmentRow[]): TreeLayout {
  const known = new Set(nodes.map((node) => node.id).filter(Boolean))
  const children = new Map<string, string[]>()
  const parent = new Map<string, string>()

  for (const segment of segments) {
    const { from, to } = segment
    if (!known.has(from) || !known.has(to) || from === to) continue
    if (parent.has(to)) continue
    parent.set(to, from)
    const list = children.get(from)
    if (list) list.push(to)
    else children.set(from, [to])
  }

  const placed = new Map<string, Point>()
  const placing = new Set<string>()
  let row = 0

  function place(id: string, depth: number): number {
    const done = placed.get(id)
    if (done) return done.y
    placing.add(id)
    const kids = (children.get(id) ?? []).filter((kid) => !placing.has(kid) && !placed.has(kid))
    let y: number
    if (!kids.length) {
      y = row * STEP_Y
      row += 1
    } else {
      const ys = kids.map((kid) => place(kid, depth + 1))
      y = (ys[0] + ys[ys.length - 1]) / 2
    }
    placing.delete(id)
    placed.set(id, { x: depth * STEP_X, y })
    return y
  }

  for (const node of nodes) {
    if (node.id && !parent.has(node.id)) place(node.id, 0)
  }
  // 成环的数据没有根：剩下的当根摆，宁可画得难看也不能少一个节点
  for (const node of nodes) {
    if (node.id && !placed.has(node.id)) place(node.id, 0)
  }

  // 半框的偏移：坐标是**框中心**，不平移的话第 0 层 / 第 0 行的框会伸到负坐标，
  // 画布不留神就裁掉一条边。
  const halfX = NODE_W / 2
  const halfY = NODE_H / 2
  const out: PlacedNode[] = nodes
    .filter((node) => placed.has(node.id))
    .map((node) => {
      const point = placed.get(node.id) as Point
      const depth = Math.round(point.x / STEP_X)
      return { id: node.id, x: point.x + halfX, y: point.y + halfY, depth }
    })

  const edges: PlacedEdge[] = segments
    .filter(
      (segment) =>
        segment.from !== segment.to &&
        placed.has(segment.from) &&
        placed.has(segment.to)
    )
    .map((segment) => ({
      id: segment.id,
      from: segment.from,
      to: segment.to,
      lengthMm: segment.lengthMm,
      lengthSrc: segment.lengthSrc
    }))

  const maxX = out.reduce((max, node) => Math.max(max, node.x), 0)
  const maxY = out.reduce((max, node) => Math.max(max, node.y), 0)
  return {
    nodes: out,
    edges,
    width: out.length ? maxX + halfX : 0,
    height: out.length ? maxY + halfY : 0
  }
}

// ───────────────────── 主线式布局（结构抽屉用，跟盒子布局并存） ─────────────────────

/**
 * 结构抽屉的画法：**主干沿 x 按段长等比，侧枝从主干上上、下交替吊出去**。
 *
 * 为什么不用 `layoutTree` 那套 132×40 的盒子：抽屉只有 560px 宽，16 个盒子缩放后
 * 每个点只剩二十来像素高，名字根本读不出来 —— 图上那个点本来只是「路上的标记」
 * （接插件是方块、分支点是圆），用 5px 的标记 + 两行 10px 字，同样的宽度能看清四五段。
 *
 * **几何规则和总图（`harnessBoard`）必须是同一套**，否则同一份数据两张图摆出来不是
 * 一个东西：图纸上一台灯在主干上方、另一台在下方，抽屉里却全堆在下面；图纸上
 * 350 / 890 两段长短分明，抽屉里被最小间距抹平成一样长。所以这里照抄了三条：
 *
 * 1. 主干只走「子节点是分支点」的那一支（`pickTrunk`）—— 主干必须穿过所有分支点；
 * 2. 侧枝**上、下交替**（第 1、3、5… 支向上，第 2、4、6… 支向下），和图纸吊件一样；
 *    分支段填了 `方向` 的，照填的走、不再交替（`上` 吊上面、`下` 吊下面、`右` 往前接）；
 * 3. 横轴严格按段长 `mm × FLOW_K`，只有短过 `FLOW_MIN_GAP` 才撑开（标签要放得下），
 *    不再为了让侧枝簇的宽度而额外拉长 —— 一拉长，各段比例就和图纸对不上了。
 */
export const FLOW_K = 0.22
export const FLOW_MIN_GAP = 54
export const FLOW_DY = 64
/**
 * 段长没填时按多少毫米估。
 *
 * **必须和 `harnessBoard` 用同一个数**：结构图给 0、图纸给 300，同一根没量过的段
 * 在两张图上就差出一大截，新加的节点永远摆不到图纸那个位置。所以这个常数放在
 * 这里、图纸那边 import（`boardModel` 里原来写死 4 处 `?? 300`）。
 */
export const DEFAULT_SEG_MM = 300
/**
 * 侧枝簇和主轴下一个节点之间留的空。
 *
 * 只有在侧枝**自己还向右长**（不是叶子）时才用得着：那时它的子树会伸进下一段的位置，
 * 主轴得让开。叶子侧枝（图上大多数：分支点下面直接吊一台接插件）不占横向，
 * 主轴就老老实实按段长走。
 */
const FLOW_LEG_GAP = 26
/**
 * 同一侧（都向上 / 都向下）有多支时，每支横向占的最小格子。
 *
 * 图纸那边同一分支点分出两台也是**顺着让开**的（`boardModel` 的 `cursorOf`），
 * 结构图以前把同侧两支画在同一条竖线上 —— 一上一下叠着看，像「一台串一台」，
 * 和图纸的「一个点分出两条」不是一回事。这个数要容得下节点标记（直径 11）
 * 加下面的名字（「分支点 C」约 50px）。
 */
const FLOW_LEG_W = 78

/**
 * 同一侧 N 支的横向档位：`0` = 父节点正上/正下方，`+k` = 右边第 k 列，`-k` = 左边第 k 列。
 *
 * 三支 → 中、右、左（「左边一个、右边一个、中间一个」）；两支 → 右、左（正中留空，对称）；
 * 五支 → 中、右、左、右二、左二。
 *
 * **和图纸的 `lanesOf`（`harnessBoard/boardModel.ts`）必须是同一套**：同一份数据在两张图上
 * 得给出同一个「中/右/左」读法。两边都很短，各自写一份而不是互相 import ——
 * `boardModel` 已经从这里 import `DEFAULT_SEG_MM`，反向引用会成环。
 */
function lanesOf(count: number): number[] {
  const lanes: number[] = []
  if (count % 2 === 1) lanes.push(0)
  let k = 1
  while (lanes.length < count) {
    lanes.push(k)
    if (lanes.length < count) lanes.push(-k)
    k += 1
  }
  return lanes
}
const FLOW_PAD_L = 30
const FLOW_PAD_T = 26
const FLOW_PAD_R = 60
const FLOW_PAD_B = 36
/** 节点标记 + 标签自己占的上下半高：只按 0 算块尺寸，第一支会压在主轴的字上。 */
const SELF_UP = 14
const SELF_DOWN = 40

/**
 * 分支段能填的方向。**空 = 自动**（上、下交替），老数据不带这个字段就是这一档。
 *
 * 只有三个：`上` / `下` 决定这支吊在父节点的哪一边，`右` 表示「从父节点继续往前接」。
 * `左` 不做 —— 单主干的图上向左必然压回已经画过的区域，两张图都没法自洽（§27）。
 */
export const SEG_DIRS = ['', '上', '下', '右'] as const

/** 把数据里的方向串收敛成布局用的三档；认不出来的当自动。 */
export function dirOf(segment: TreeSegmentRow): '' | 'up' | 'down' | 'right' {
  const text = (segment.dir ?? '').trim()
  if (text === '上') return 'up'
  if (text === '下') return 'down'
  if (text === '右') return 'right'
  return ''
}

/** 一条带「是不是主轴」标记的边（画的时候主干画粗、吊线画细）。 */
export interface FlowEdge extends PlacedEdge {
  trunk: boolean
  /** 原始方向串（`上` / `下` / `右` / 空）。画线时「右」支走折线，不拉斜线。 */
  dir: string
}

export interface FlowLayout {
  nodes: PlacedNode[]
  edges: FlowEdge[]
  width: number
  height: number
  /** 主轴上的分支点（概览条上标成小方块的那一串）。 */
  trunkOrder: string[]
}

/**
 * 布局可选的文字度量输入：走向图把节点两行字、分支段标签的实际宽度传进来，
 * 用来撑开同侧档位和主轴间距；不传时保持原来的固定占位（老回归网）。
 */
export interface FlowLayoutOptions {
  /** 平板触屏字号整体放大倍率，默认 1。 */
  scale?: number
  /** 节点文字块需要的宽度（已含左右留白）。 */
  nodeWidth?: (id: string) => number
  /** 节点文字块的高度：上下都要留出这么高，节点文字才不会被竖向走线穿过。 */
  nodeLabelHeight?: number
  /** 分支段标签文字需要的宽度。 */
  edgeWidth?: (segment: TreeSegmentRow) => number
}

/**
 * 一棵子树相对自己这个节点占的范围：向右多宽、向上多高、向下多深。
 *
 * 为什么分成上、下两半而不是一个 `h`：侧枝是**上下交替**吊在主干两边的，
 * 向上的那几支要往上长（y 变小），只记一个总高就没法算「上一支到哪儿结束」。
 */
interface FlowBlock {
  left: number
  right: number
  up: number
  down: number
}

/**
 * 树 → 主线式坐标（标记中心）。
 *
 * **两趟**，和以前「边走边排」不一样：
 *
 * 1. `measure`：自底向上算每棵子树占的范围（右 / 上 / 下）。主轴那一支占
 *    `max(段长步长, 侧枝簇的向右伸展 + 缝)`；侧枝按上下交替分到两边，各自从主轴
 *    一支一支往外摞，每支先让 `FLOW_DY` 再让出它自己的半深。
 * 2. `place`：自顶向下按同一把尺子落坐标。
 *
 * 以前是「侧枝 y = 父 y + 72 × 第几支」，只按父节点避让、而且一律往下：
 * 第一个侧枝的孙子正好落在第二个侧枝的 y 上，于是同一条竖直线上两个节点、两段线、
 * 两行字全部压在一起；同时图纸里那台明明在主干**上方**，抽屉里跑到下面去了。
 * 现在（a）兄弟按「上一支到底了」再往外，（b）上下交替和图纸一致，
 * 任意两块范围不再相交 —— 图上看到的重叠只可能来自真实数据（两个节点同段）。
 *
 * 三条防御和 `layoutTree` 一致（两个上级只认第一个、环上断开、坏数据不许丢节点），
 * 因为它们面对的是同一份可能被手改坏的 `meta.json`。
 */
export function layoutFlow(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  options: FlowLayoutOptions = {}
): FlowLayout {
  const scale = Math.max(1, options.scale ?? 1)
  const labelHeight = Math.max(0, options.nodeLabelHeight ?? 0)
  const selfUp = Math.max(SELF_UP * scale, labelHeight > 0 ? 16 * scale + labelHeight : 0)
  const selfDown = Math.max(SELF_DOWN * scale, labelHeight > 0 ? 16 * scale + labelHeight : 0)
  const legGap = FLOW_LEG_GAP * scale
  const legMin = FLOW_LEG_W * scale
  const flowDy = FLOW_DY * scale
  const minGapBase = FLOW_MIN_GAP * scale
  const widthOf = (id: string): number => Math.max(0, options.nodeWidth?.(id) ?? 0)
  const hasNodeWidth = options.nodeWidth !== undefined
  const textLayout = hasNodeWidth || labelHeight > 0
  const flowNodes = nodes.filter((node) => node.kind !== '并接点' && node.kind !== 'splice')
  const known = new Set(flowNodes.map((node) => node.id).filter((id) => id !== ''))
  const byId = new Map(flowNodes.map((node) => [node.id, node]))
  const kids = new Map<string, TreeSegmentRow[]>()
  const hasParent = new Set<string>()

  for (const segment of segments) {
    if (segment.from === segment.to) continue
    if (!known.has(segment.from) || !known.has(segment.to)) continue
    if (hasParent.has(segment.to)) continue
    hasParent.add(segment.to)
    const list = kids.get(segment.from)
    if (list) list.push(segment)
    else kids.set(segment.from, [segment])
  }

  /** 一段该走多远：按段长等比，短的撑到最小间距（标签不能叠）。 */
  const stepOf = (segment: TreeSegmentRow): number =>
    Math.max(
      (segment.lengthMm ?? DEFAULT_SEG_MM) * FLOW_K,
      minGapBase,
      options.edgeWidth ? options.edgeWidth(segment) + 16 : 0
    )

  /**
   * 主轴选哪一支：**只认「主干上的标记」** —— 分支点、过孔、固定点。
   *
   * 接插件是挂在主干上的件，不是主干本身：图纸（`readPlacements`）也只沿
   * 「子节点是分支点」的段往下走，遇到接插件就当吊件挂出去。以前这里把接插件
   * 也算进候选，于是过孔 / 固定点被画成侧枝上下吊着，图纸上却是主干直接穿过去 ——
   * 同一份数据，一张图上「路上有个点」，另一张图上「旁边吊着一个点」。
   *
   * 分支点优先，其次才是过孔 / 固定点；走到头（下面只剩接插件）才退回接插件那支。
   */
  const pickTrunk = (list: TreeSegmentRow[]): TreeSegmentRow | undefined => {
    /*
     * 显式标了「上 / 下」的段只能是侧枝：人已经说了这支吊在两边，再让它当主轴
     * 就等于把这个设置吃掉。全都被标成上下时（一棵竖着长的树）就没有主轴 ——
     * 返回 `undefined`，这一层的孩子全按侧枝摆，图照样画得出来。
     */
    const usable = list.filter((segment) => {
      const dir = dirOf(segment)
      return dir !== 'up' && dir !== 'down'
    })
    if (usable.length === 0) return undefined
    // 显式标了「右」的最优先：那就是「这一段往前接」，主干跟着它走
    const goRight = usable.filter((segment) => dirOf(segment) === 'right')
    if (goRight.length > 0) return trunkChild(goRight, nodes, segments)
    const onTrunk = usable.filter((segment) => byId.get(segment.to)?.kind !== '接插件')
    const pool = onTrunk.length > 0 ? onTrunk : usable
    const branch = pool.filter((segment) => byId.get(segment.to)?.kind === '分支点')
    return trunkChild(branch.length > 0 ? branch : pool, nodes, segments)
  }

  const blocks = new Map<string, FlowBlock>()
  /** 主轴每一步推多远（key = 父节点 id），`place` 里要照同一个数走。 */
  const advanceOf = new Map<string, number>()
  /** 侧枝相对父节点的上下偏移（key = 段 id），`measure` 里定，`place` 里照用。 */
  const offsets = new Map<string, number>()
  /** 侧枝相对父节点横向推多远（key = 段 id）：`右` 支至少推一段，同侧第 2 支起再让一格。 */
  const legDxOf = new Map<string, number>()
  const measuring = new Set<string>()

  function measure(id: string): FlowBlock {
    const done = blocks.get(id)
    if (done !== undefined) return done
    // 环：返回只有自己的范围，让上一层照常摆，不在环上转死
    if (measuring.has(id)) return { left: widthOf(id) / 2 + 8, right: widthOf(id) / 2 + 8, up: selfUp, down: selfDown }
    measuring.add(id)

    const list = kids.get(id) ?? []
    const trunk = pickTrunk(list)

    let right = hasNodeWidth ? widthOf(id) / 2 + 8 : 0
    let left = hasNodeWidth ? widthOf(id) / 2 + 8 : 0
    let up = selfUp
    let down = selfDown
    let sideRight = 0
    let sideLeft = 0
    let sides = 0
    /*
     * 上 / 下两侧各自的横向游标（相对父节点：右为正、左为负）与档位序号。
     *
     * 侧枝不是一路往右排，而是**中 / 右 / 左对称**（和图纸同一套档位，见 `lanesOf`）：
     * 一个分支点分出三支，就是「中间一支、两边各一支」。全往右排读起来像一支串一支，
     * 和图纸对不上。
     */
    let upRight = 0
    let upLeft = 0
    let upSeen = 0
    let downRight = 0
    let downLeft = 0
    let downSeen = 0

    /*
     * 先扫一遍定每支挂哪边、两侧各几支 —— 档位 `lanesOf` 要总数才知道「有没有正中」。
     * 方向仍然是「填了上/下就照它，没填就上下交替」，这一遍不碰任何尺寸。
     */
    const plan: { segment: TreeSegmentRow; upwards: boolean }[] = []
    for (const segment of list) {
      if (trunk !== undefined && segment.id === trunk.id) continue
      const dir = dirOf(segment)
      const auto = dir === ''
      const upwards = dir === 'up' ? true : dir === 'down' ? false : sides % 2 === 0
      if (auto) sides += 1
      plan.push({ segment, upwards })
    }
    const upTotal = plan.filter((item) => item.upwards).length
    const upLanes = lanesOf(upTotal)
    const downLanes = lanesOf(plan.length - upTotal)

    for (const step of plan) {
      const segment = step.segment
      const upwards = step.upwards
      const sub = measure(segment.to)
      /*
       * 吊多深也跟着这一段的长短走（图纸：`mm × 0.6`）。结构图尺度小，
       * 取 `mm × FLOW_K / 2` 再封顶 96 —— 既看得出「这根支比那根长」，
       * 又不会让一个 8 米的段把侧枝甩到一屏之外。
       */
      const lift = Math.min((segment.lengthMm ?? DEFAULT_SEG_MM) * FLOW_K * 0.5, 96)
      /*
       * 纵向**不按「上一支占了多少」往下推**：同侧的支已经在左右另起一列了，
       * 再往下叠一层就变成「一台串一台」的斜排。图纸里同一分支点分出的几台是并排挂的
       * （同一个 `railY`），这里也取同一档深度 —— 各自按自己段长算出 `lift`，
       * 所以「这根支吊得比那根深」照样看得出来。
       */
      // 侧枝最近的一边离主轴保持 flowDy + lift；向上取子树下沿、向下取子树上沿来定节点中心。
      const depth = flowDy + lift + (upwards ? sub.down : sub.up)
      const span = depth + (upwards ? sub.up : sub.down)
      if (upwards) {
        // 负偏移：这一支的顶边离主轴还有 FLOW_DY
        offsets.set(segment.id, -depth)
        up = Math.max(up, span)
      } else {
        offsets.set(segment.id, depth)
        down = Math.max(down, span)
      }
      /*
       * 横向：`0` = 父节点正上/正下方，`+k` = 右边第 k 列，`-k` = 左边第 k 列。
       *
       * `右` 支的「往前走出去一段」也算横向位移 —— 它和「为了让开而错开」是同一件事，
       * 两个值加在一起（以前拆成两个 map、只有 `右` 支有值，于是 `hx-0101` 里分支点 C
       * 分出的两台都落在 C 的正下方同一条竖线，图上看着像串联）。
       */
      const slot = Math.max(sub.right, legMin, widthOf(segment.to))
      const lane = upwards ? upLanes[upSeen] ?? 0 : downLanes[downSeen] ?? 0
      if (upwards) upSeen += 1
      else downSeen += 1
      let shift = 0
      if (lane > 0) {
        const edge = upwards ? upRight : downRight
        shift = edge + legGap + slot / 2
        if (upwards) upRight = shift + slot / 2
        else downRight = shift + slot / 2
      } else if (lane < 0) {
        const edge = upwards ? upLeft : downLeft
        shift = edge - legGap - slot / 2
        if (upwards) upLeft = shift - slot / 2
        else downLeft = shift - slot / 2
      } else {
        // 正中那一支压在父节点上，两侧游标都从它的一半宽起算
        if (upwards) {
          upRight = slot / 2
          upLeft = -slot / 2
        } else {
          downRight = slot / 2
          downLeft = -slot / 2
        }
      }
      const base = dirOf(segment) === 'right' ? stepOf(segment) : 0
      if (base > 0) shift += base
      legDxOf.set(segment.id, shift)
      // 簇的左右边界：同侧多支往左/右铺时，整棵子树都要算进来
      if (shift > 0) {
        sideRight = Math.max(sideRight, shift + Math.max(slot, sub.right))
        sideLeft = Math.max(sideLeft, Math.max(0, sub.left - shift))
      } else if (shift < 0) {
        sideLeft = Math.max(sideLeft, -shift + Math.max(slot, sub.left))
        sideRight = Math.max(sideRight, Math.max(0, shift + sub.right))
      } else {
        sideRight = Math.max(sideRight, Math.max(slot / 2, sub.right))
        sideLeft = Math.max(sideLeft, Math.max(slot / 2, sub.left))
      }
    }

    right = Math.max(right, sideRight)
    left = Math.max(left, sideLeft)

    if (trunk !== undefined) {
      const sub = measure(trunk.to)
      // 主轴要推得比侧枝簇远，否则会长的侧枝会伸进下一个主轴节点。
      // 判据是「簇真的占了横向」（`sideRight`），不看有几支是自动方向：
      // 全部显式标了上/下时 `sides` 还是 0，以前就这么被吃掉，簇会钻到主轴节点底下
      const labelAdvance = hasNodeWidth ? (widthOf(id) + widthOf(trunk.to)) / 2 + 14 : 0
      // 主轴只往右走：避让右侧侧枝簇即可，左侧侧枝不影响主轴推进距离。
      const advance = Math.max(
        stepOf(trunk),
        sideRight > 0 ? sideRight + legGap : 0,
        labelAdvance
      )
      advanceOf.set(id, advance)
      right = Math.max(right, advance + sub.right)
      left = Math.max(left, Math.max(0, sub.left - advance))
      // 主轴是一条水平线：上下都按并集取，别让侧枝伸出主轴子树的范围
      up = Math.max(up, sub.up)
      down = Math.max(down, sub.down)
    }

    measuring.delete(id)
    const block = { left, right, up, down }
    blocks.set(id, block)
    return block
  }

  const pos = new Map<string, Point>()
  const trunkOf = new Map<string, string>()
  const seen = new Set<string>()
  /** 内容坐标（y 可以是负的：向上的侧枝会越过根）。最后统一平移到 `FLOW_PAD_T`。 */
  let maxX = FLOW_PAD_L
  let minX = FLOW_PAD_L
  let minY = 0
  let maxY = 0

  function place(id: string, x: number, y: number): void {
    if (seen.has(id)) return
    seen.add(id)
    // 先把自己这棵子树量出来：`place` 靠 `blocks` 决定主轴让多远、侧枝让多深
    const block = measure(id)
    pos.set(id, { x, y })
    // 边界按子树范围算：只按标记中心会把最后一段的标签裁掉
    maxX = Math.max(maxX, x + block.right)
    minX = Math.min(minX, x - block.left)
    minY = Math.min(minY, y - block.up)
    maxY = Math.max(maxY, y + block.down)
    if (hasNodeWidth) {
      // 节点文字比标记宽：左 / 右边界把两行字也算上，避免靠边的名字被画布裁掉
      minX = Math.min(minX, x - widthOf(id) / 2 - 8)
      maxX = Math.max(maxX, x + widthOf(id) / 2 + 8)
    }

    const list = (kids.get(id) ?? []).filter((segment) => !seen.has(segment.to))
    if (list.length === 0) return
    const trunk = pickTrunk(list)
    if (trunk !== undefined) {
      trunkOf.set(id, trunk.id)
      place(trunk.to, x + (advanceOf.get(id) ?? stepOf(trunk)), y)
    }

    for (const segment of list) {
      if (trunk !== undefined && segment.id === trunk.id) continue
      // 吊线横坐标：同侧第一支就在父节点正上/正下方，第 2 支起往右让一格；
      // 显式标了「右」的那几支再额外往前推一段（`legDxOf` 里已含）
      place(segment.to, x + (legDxOf.get(segment.id) ?? 0), y + (offsets.get(segment.id) ?? flowDy))
    }
  }

  // 有多个根（数据坏的中间态）：一个根一排，全部摆出来，不藏
  for (const node of flowNodes) {
    if (node.id === '' || pos.has(node.id) || hasParent.has(node.id)) continue
    place(node.id, FLOW_PAD_L, pos.size === 0 ? 0 : maxY + 130)
  }
  // 成环的那部分没有根：逐个当根摆，宁可难看也不能少
  for (const node of flowNodes) {
    if (node.id === '' || pos.has(node.id)) continue
    place(node.id, FLOW_PAD_L, maxY + 130)
  }

  // 向上的侧枝把 y 拉到负数了：整幅往下匀一次，左上角仍是 `FLOW_PAD_T`。
  // 节点文字更宽时，左边超出去的部分同理整体右移，保证靠边的名字不被裁掉。
  const shiftY = FLOW_PAD_T - minY
  // 节点文字可能落在节点左侧（占整段文字宽度，超过半宽占位），左右各多留 70px。
  const sidePad = hasNodeWidth ? 70 : 0
  const shiftX = textLayout ? Math.max(0, FLOW_PAD_L + sidePad - minX) : 0
  const padRight = FLOW_PAD_R + sidePad
  const padBottom = FLOW_PAD_B + (labelHeight > 0 ? Math.ceil(labelHeight / 2) : 0)
  const placed: PlacedNode[] = flowNodes
    .filter((node) => pos.has(node.id))
    .map((node) => {
      const point = pos.get(node.id) as Point
      return { id: node.id, x: point.x + shiftX, y: point.y + shiftY, depth: 0 }
    })

  const edges: FlowEdge[] = segments
    .filter((segment) => segment.from !== segment.to && pos.has(segment.from) && pos.has(segment.to))
    .map((segment) => ({
      id: segment.id,
      from: segment.from,
      to: segment.to,
      lengthMm: segment.lengthMm,
      lengthSrc: segment.lengthSrc,
      trunk: trunkOf.get(segment.from) === segment.id,
      dir: segment.dir ?? ''
    }))

  const trunkOrder = trunkBranchOrder(flowNodes, segments).filter((id) => pos.has(id))
  return {
    nodes: placed,
    edges,
    width: maxX + shiftX + padRight,
    height: maxY - minY + FLOW_PAD_T + padBottom,
    trunkOrder
  }
}

/** 已摆节点的祖先 + 后代：悬停 / 选中时只留这一串亮着（其余压暗）。 */
export function branchChainOf(
  segments: TreeSegmentRow[],
  id: string
): Set<string> {
  const parent = new Map<string, string>()
  for (const segment of segments) {
    if (segment.from === segment.to) continue
    if (!parent.has(segment.to)) parent.set(segment.to, segment.from)
  }
  const kids = new Map<string, string[]>()
  for (const segment of segments) {
    if (segment.from === segment.to) continue
    const list = kids.get(segment.from)
    if (list) list.push(segment.to)
    else kids.set(segment.from, [segment.to])
  }
  const keep = new Set<string>([id])
  let cursor: string | undefined = id
  const up = new Set<string>()
  while (cursor !== undefined && !up.has(cursor)) {
    up.add(cursor)
    cursor = parent.get(cursor)
    if (cursor !== undefined) keep.add(cursor)
  }
  const down = new Set<string>()
  const walk = (from: string): void => {
    if (down.has(from)) return
    down.add(from)
    for (const kid of kids.get(from) ?? []) {
      keep.add(kid)
      walk(kid)
    }
  }
  walk(id)
  keep.add(id)
  return keep
}

/** 一个半小时宽的字符算 1，全角（中文）算 2 —— 截断按「看得见的宽度」算。 */
function visualWidth(text: string): number {
  let width = 0
  for (const char of text) {
    width += char.charCodeAt(0) > 0x2e80 ? 2 : 1
  }
  return width
}

/** 截到预算宽度以内，多出来的用省略号（SVG 的 `text` 不会自己折行）。 */
export function clipText(text: string, budget: number): string {
  const raw = String(text ?? '').trim()
  if (visualWidth(raw) <= budget) return raw
  let out = ''
  let width = 0
  for (const char of raw) {
    const step = char.charCodeAt(0) > 0x2e80 ? 2 : 1
    if (width + step > budget - 1) break
    out += char
    width += step
  }
  return `${out}…`
}

/**
 * 节点上下的两行字。
 *
 * 接插件节点以**编号**为主（图上认的是 `HX-0101.C03`，不是「3 号插头」），
 * 型号放第二行 —— 人对图纸的时候手里拿的是型号。其它节点反过来：名称在上。
 *
 * `labels` 是 `branchLabels` 那张表：无名分支点在图上写「分支点 G」而不是 `n-0015`，
 * 抽屉里也是同一个名字，不然同一处在两个地方叫两个名字。
 */
export function nodeLines(
  node: TreeNodeRow,
  connectors: ConnectorRow[],
  labels?: Map<string, string>
): { title: string; sub: string } {
  const connector = connectors.find((item) => item.id === node.connector)
  if (node.kind === '接插件' && connector) {
    return { title: connector.code || '（未编号）', sub: connector.model }
  }
  const title = displayName(node, connectors, labels)
  // 分支点第二行给 id：图上认字母，但要能追到数据里那条（改结构时按 id 找）
  const sub = node.kind === '分支点' && node.name.trim() === '' ? node.id : node.kind
  return { title, sub }
}

/** 分支段上标的长度：**没填就写「未填」**，不能空着让人以为是 0。 */
export function segmentLabel(segment: PlacedEdge): string {
  if (segment.lengthMm === null || segment.lengthMm === undefined) return '长度未填'
  const millimeters = Math.round(segment.lengthMm)
  return segment.lengthSrc ? `${millimeters} mm · ${segment.lengthSrc}` : `${millimeters} mm`
}

// ─────────────────────── 一套名字（图上 / 抽屉同一份） ───────────────────────

/**
 * 分支点的短名：`分支点 A` → `A`；`分支点 A2` 这种取末段。
 *
 * 图上标的是「第几处」，不是节点 id —— 缩到 20% 时 `n-0015` 根本读不出来。
 * 但名字只能在一个地方算：图上发一个字母、抽屉里显示 id，同一处两个名字，
 * 人对着两处看永远对不上（这是 v4 留下的问题）。
 */
export function shortOfName(name: string): string {
  const raw = String(name ?? '').trim()
  if (raw === '') return ''
  const m = /\s([A-Za-z0-9]+)$/.exec(raw)
  if (m !== null) return m[1]
  return raw.length <= 3 ? raw : ''
}

/** 一支子树里有多少段、多长、几台接了线的接插件。 */
export function countSubtree(
  head: string,
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[]
): { segs: number; mm: number; devices: number } {
  const byId = new Map(nodes.map((node) => [node.id, node]))
  const kids = new Map<string, TreeSegmentRow[]>()
  for (const segment of segments) {
    const list = kids.get(segment.from) ?? []
    list.push(segment)
    kids.set(segment.from, list)
  }
  const seen = new Set<string>()
  const walk = (id: string): { segs: number; mm: number; devices: number } => {
    const out = { segs: 0, mm: 0, devices: 0 }
    if (seen.has(id)) return out
    seen.add(id)
    for (const segment of kids.get(id) ?? []) {
      if (seen.has(segment.to)) continue
      out.segs += 1
      out.mm += segment.lengthMm ?? 0
      const node = byId.get(segment.to)
      if (node?.kind === '接插件' && node.connector !== '') out.devices += 1
      const sub = walk(segment.to)
      out.segs += sub.segs
      out.mm += sub.mm
      out.devices += sub.devices
    }
    return out
  }
  return walk(head)
}

/**
 * 主干在一点有**两条分支子节点**时选哪条：段数多的（走得更远），段数一样再比总长。
 */
export function trunkChild(
  candidates: TreeSegmentRow[],
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[]
): TreeSegmentRow | undefined {
  // 只有一个候选时不比：`countSubtree` 会把整棵下游子树走一遍，主干链上每个点都算一次就是 O(点 × 段)
  if (candidates.length === 1) return candidates[0]
  let best: TreeSegmentRow | undefined
  let score = -1
  for (const segment of candidates) {
    const weight = countSubtree(segment.to, nodes, segments)
    const value = weight.segs * 1e7 + weight.mm
    if (value > score) {
      score = value
      best = segment
    }
  }
  return best
}

/** 主干链上依次经过的分支点（图上画环的那一串，顺序 = 从根往后）。 */
export function trunkBranchOrder(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[]
): string[] {
  const byId = new Map(nodes.map((node) => [node.id, node]))
  const kids = new Map<string, TreeSegmentRow[]>()
  for (const segment of segments) {
    const list = kids.get(segment.from) ?? []
    list.push(segment)
    kids.set(segment.from, list)
  }
  const hasParent = new Set(segments.map((segment) => segment.to))
  let cursor = nodes.find((node) => !hasParent.has(node.id)) ?? null
  const order: string[] = []
  const guard = new Set<string>()
  while (cursor !== null && !guard.has(cursor.id)) {
    guard.add(cursor.id)
    const branches = (kids.get(cursor.id) ?? []).filter(
      (segment) => byId.get(segment.to)?.kind === '分支点'
    )
    const next = trunkChild(branches, nodes, segments)
    if (next === undefined) break
    const to = byId.get(next.to)
    if (to === undefined) break
    order.push(to.id)
    cursor = to
  }
  return order
}

/**
 * 无名分支点补字母：`A`、`B`、`C`……跳过已经被名字占用的。
 *
 * 一次算完，图上和抽屉都用这张表 —— 加一个点之后，原来那些 A~F 不会改名
 * （名字一变，人对账的记录就全乱）。
 */
export function branchLabels(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[]
): Map<string, string> {
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'
  const taken = new Set<string>()
  for (const node of nodes) {
    if (node.kind !== '分支点') continue
    const short = shortOfName(node.name)
    if (short !== '') taken.add(short)
  }
  const labels = new Map<string, string>()
  const byId = new Map(nodes.map((item) => [item.id, item]))
  let cursor = 0
  for (const id of trunkBranchOrder(nodes, segments)) {
    const node = byId.get(id)
    if (node === undefined) continue
    const short = shortOfName(node.name)
    if (short !== '') {
      labels.set(id, short)
      continue
    }
    while (cursor < letters.length && taken.has(letters[cursor])) cursor += 1
    if (cursor >= letters.length) continue
    const letter = letters[cursor]
    taken.add(letter)
    cursor += 1
    labels.set(id, letter)
  }
  return labels
}

/** 一处节点对外显示的名字（图上、抽屉、下拉都走这里）。 */
export function displayName(
  node: TreeNodeRow,
  connectors: ConnectorRow[],
  labels?: Map<string, string>
): string {
  if (node.name.trim() !== '') return node.name.trim()
  if (node.kind === '接插件') {
    const connector = connectors.find((item) => item.id === node.connector)
    if (connector !== undefined && connector.code.trim() !== '') return connector.code.trim()
    if (connector !== undefined && connector.model.trim() !== '') return connector.model.trim()
    // 接插件被删了 / 还没选：图上先写「接插件」，别拿 id 冒充器件号和型号
    return '接插件'
  }
  const letter = labels?.get(node.id) ?? ''
  if (node.kind === '分支点' && letter !== '') return `分支点 ${letter}`
  return node.id
}

/**
 * 分支段的段号：`L1`、`L2`……按**主干顺序**排，吊线跟在它挂的那个点后面。
 *
 * 不写进数据：段号是「从这棵树推出来的读法」，和坐标一样（§8 第 6 条）。裁线表、
 * 图上标注、抽屉里都用这一份，改结构时自动跟着变 —— 存死一个号，人一挪节点
 * 就得手工重排，改漏一处就对不上账。
 */
export function segmentNumbers(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[]
): Map<string, string> {
  const byId = new Map(nodes.map((node) => [node.id, node]))
  const kids = new Map<string, TreeSegmentRow[]>()
  for (const segment of segments) {
    const list = kids.get(segment.from) ?? []
    list.push(segment)
    kids.set(segment.from, list)
  }
  const rank = (segment: TreeSegmentRow): number => {
    const kind = byId.get(segment.to)?.kind
    if (kind === '分支点') return 0
    if (kind === '接插件') return 1
    return 2
  }
  const numbers = new Map<string, string>()
  let count = 0
  const seen = new Set<string>()
  const visit = (id: string): void => {
    // 先走主干（分支点），再走挂在它下面的设备：图纸读起来是「干线先看完，再看吊线」
    const list = [...(kids.get(id) ?? [])].sort((a, b) => rank(a) - rank(b))
    for (const segment of list) {
      if (seen.has(segment.id)) continue
      seen.add(segment.id)
      count += 1
      numbers.set(segment.id, `L${count}`)
      visit(segment.to)
    }
  }
  const hasParent = new Set(segments.map((segment) => segment.to))
  for (const node of nodes) {
    if (!hasParent.has(node.id)) visit(node.id)
  }
  // 走不到的边（多根、坏数据）也必须有号：一条边没号，图上就少一句「这是哪一段」
  for (const segment of segments) {
    if (numbers.has(segment.id)) continue
    count += 1
    numbers.set(segment.id, `L${count}`)
  }
  return numbers
}

// ───────────────────────── 编辑（只改「节点 + 边」） ─────────────────────────

/**
 * 编辑的口径：**改图 = 改数据**。
 *
 * 拖节点不是「把盒子挪到那儿」，而是「把它挂到那个节点下面」—— 位置永远是算出来的，
 * 数据里只有「谁挂在谁下面」（`docs/harness-model.md` §8 第 6 条、§14）。所以下面这些
 * 函数操作的全是节点与边，没有一个坐标。
 *
 * 都在这里做而不是在组件里：`TreeEditor` 要能撤销、要能单测，而「能不能挂过去」
 * 这套判断（不能成环、不能挂自己）在事件回调里写一遍必然漏。
 */

/** 节点类型的全集（与 `carre_core::harness::NodeKind` 对齐）。 */
export const TREE_KINDS = ['接插件', '过孔', '固定点', '分支点'] as const

/** 占位 id 前缀：**必须与 `carre_core::harness::tree::NEW_PREFIX` 一致**。 */
export const NEW_ID_PREFIX = 'new-'

export interface TreeData {
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
}

function emptyNode(id: string, kind: string): TreeNodeRow {
  return { id, kind, connector: '', name: '', remark: '', coord: '' }
}

function link(from: string, to: string): TreeSegmentRow {
  return { id: '', from, to, lengthMm: null, lengthSrc: '', wrap: '' }
}

/** 这条边是不是「挂到 to 上」的那条（一个节点只有一个上级，有几条就是数据坏了）。 */
export function incomingOf(segments: TreeSegmentRow[], id: string): TreeSegmentRow | null {
  return segments.find((segment) => segment.to === id && segment.from !== id) ?? null
}

/** 上级 id（根返回 null）。有多个上级时只认第一条，和 `layoutTree` 一个口径。 */
export function parentOf(segments: TreeSegmentRow[], id: string): string | null {
  return incomingOf(segments, id)?.from ?? null
}

export function childrenOf(segments: TreeSegmentRow[], id: string): string[] {
  return segments.filter((segment) => segment.from === id && segment.to !== id).map((s) => s.to)
}

/** 新节点的占位 id。正式 id 由后端分配，这里只求「在本份数据里不撞」。 */
export function nextNewId(nodes: TreeNodeRow[]): string {
  const taken = new Set(nodes.map((node) => node.id))
  let index = 1
  while (taken.has(`${NEW_ID_PREFIX}${index}`)) index += 1
  return `${NEW_ID_PREFIX}${index}`
}

/**
 * 能不能把 `id` 挂到 `parentId` 下面？返回拒绝的理由，`null` = 可以。
 *
 * 挡住的三件事，每一件都是布局算不出来的那种坏：
 * - 挂自己：自己成了自己的上级，等于把盒子从图上摘掉；
 * - 挂到自己的下级（或更深的地方）：成环，布局递归会一直转；
 * - 挂到一个不存在的节点：边悬空，画不出来。
 */
export function attachIssue(
  nodes: TreeNodeRow[],
  segments: TreeSegmentRow[],
  id: string,
  parentId: string
): string | null {
  if (id === parentId) return '不能挂在自己下面'
  const known = new Set(nodes.map((node) => node.id))
  if (!known.has(parentId)) return '上级不在走向里（可能刚被删掉）'
  if (parentOf(segments, id) === parentId) return '已经是它的下级了'

  // 从目标上级往根走，路上碰到自己 = 挂过去会成环
  const seen = new Set<string>()
  let cursor: string | null = parentId
  while (cursor) {
    if (cursor === id) return '会成环：它是自己的下级（或更深的地方）'
    if (seen.has(cursor)) break
    seen.add(cursor)
    cursor = parentOf(segments, cursor)
  }
  return null
}

/** 换上级。已经有入边就改那条（**长度跟着走**），没有就新开一条。 */
export function reparent(data: TreeData, id: string, parentId: string): TreeData {
  const edge = incomingOf(data.segments, id)
  if (edge) {
    return {
      nodes: data.nodes,
      segments: data.segments.map((segment) =>
        segment === edge ? { ...segment, from: parentId } : segment
      )
    }
  }
  return { nodes: data.nodes, segments: [...data.segments, link(parentId, id)] }
}

/** 断开上级：节点变成一条新链的起点（不合法，保存时会被「多个起点」拦住）。 */
export function detach(data: TreeData, id: string): TreeData {
  return {
    nodes: data.nodes,
    segments: data.segments.filter((segment) => segment.to !== id)
  }
}

/** 加一个下级：接在 `parentId` 下面，返回新数据与占位 id。 */
export function addChild(
  data: TreeData,
  parentId: string | null,
  kind: string,
  name = ''
): { data: TreeData; id: string } {
  const id = nextNewId(data.nodes)
  const node = emptyNode(id, kind)
  if (name.trim() !== '') node.name = name.trim()
  const nodes = [...data.nodes, node]
  if (!parentId) return { data: { nodes, segments: data.segments }, id }
  return { data: { nodes, segments: [...data.segments, link(parentId, id)] }, id }
}

/** 长度来源的可信度：合并后只能取**最弱**的那一段，不然图上会冒出「实测」的猜测。 */
const SRC_RANK: Record<string, number> = { 实测: 3, 计算: 2, 估算: 1 }
const RANK_SRC = ['', '估算', '计算', '实测']

/**
 * 删掉中间节点后，绕过它的那一段有多长：**两段相加**。
 *
 * 以前这里给的是 `link()` 的空长度 —— 删一个分支点，下游那些 1400mm 的段全变成
 * 「长度未填」，图上直接写「长度未填」，裁线表少一截。物理上并没有断：原来那条路
 * 还在，只是不再在这里分叉，所以绕过它的总长就是「进入那一段 + 出去那一段」。
 *
 * 来源取弱的那一边（实测 + 估算 = 估算）；任一段没填长度，合并后也不能假装知道。
 * 包扎方式两边不同时不挑一个：接起来的那一段其实是两种，留空比猜一个诚实。
 */
export function mergeLength(
  into: TreeSegmentRow,
  out: TreeSegmentRow
): Pick<TreeSegmentRow, 'lengthMm' | 'lengthSrc' | 'wrap'> {  const wrap = into.wrap === out.wrap ? into.wrap : ''
  const a = into.lengthMm
  const b = out.lengthMm
  if (a === null || a === undefined || b === null || b === undefined) {
    return { lengthMm: null, lengthSrc: '', wrap }
  }
  const rank = Math.min(SRC_RANK[into.lengthSrc.trim()] ?? 0, SRC_RANK[out.lengthSrc.trim()] ?? 0)
  return { lengthMm: a + b, lengthSrc: RANK_SRC[rank] ?? '', wrap }
}

/**
 * 删一个节点：它的下级**挂到它的上级**（子树不断），连到它的边全部消失。
 *
 * 不采用「连下级一起删」：走向图里删掉中间一个分支点，人是想「这条路直接过去」，
 * 不是想把后面三个接插件一起删掉。它是根的时候下级各自成根 —— 会显示「多个起点」，
 * 人自己接回去，这比悄悄挑一个当新根诚实。
 *
 * **但重连出来的边必须带上长度**：`parent → kid` 的那一段等于「原来进入它的那一段 +
 * 它到 kid 那一段」，两段的长度与来源按 `mergeLength` 合起来。一个下级的节点删掉后
 * 就是两段并一段，图上那一截的长度不该变。
 */
export function removeNode(data: TreeData, id: string): TreeData {
  const into = incomingOf(data.segments, id)
  const out = data.segments.filter((segment) => segment.from === id && segment.to !== id)
  const nodes = data.nodes.filter((node) => node.id !== id)
  const segments = data.segments.filter((segment) => segment.from !== id && segment.to !== id)
  // 没有上级（它是起点）：下级各自成根，没有可合并的上游段，长度只能留空
  if (!into) return { nodes, segments }
  return {
    nodes,
    segments: [
      ...segments,
      ...out.map((segment) => ({ ...link(into.from, segment.to), ...mergeLength(into, segment) }))
    ]
  }
}

/**
 * 在某条分支段的中间插一个分支点，把它拆成两段（图上双击主干就是这条路）。
 *
 * 返回拒绝理由（string），或者新数据 + 新节点 id。拒绝只有三种，都是「不知道拆在哪」：
 * 段不在了、段还没填长度、拆分点落在端口上。
 *
 * 长度按 `atMm` 分给两段、来源照抄原来的 —— 拆分不改变总长，也不该改变「这个数是实测
 * 还是估的」。**新段的 id 留空**，由后端分配（和「加节点」同一条路）。
 */
export function splitSegment(
  data: TreeData,
  segmentId: string,
  atMm: number,
  name = ''
): { data: TreeData; id: string } | string {
  const segment = data.segments.find((item) => item.id === segmentId)
  if (segment === undefined) return '这条分支段不在了（可能刚被删掉）'
  const total = segment.lengthMm
  if (total === null || total === undefined) {
    return '这一段还没填长度，拆不了：不知道「拆在多少毫米处」'
  }
  const at = Math.round(atMm)
  if (!Number.isFinite(at) || at <= 0 || at >= total) return `拆分点要在 0~${total}mm 之间`

  const id = nextNewId(data.nodes)
  const node = emptyNode(id, '分支点')
  if (name.trim() !== '') node.name = name.trim()
  const nodes = [...data.nodes, node]
  const segments: TreeSegmentRow[] = []
  for (const item of data.segments) {
    if (item.id !== segmentId) {
      segments.push(item)
      continue
    }
    segments.push({ ...item, to: id, lengthMm: at })
    segments.push({
      ...link(id, item.to),
      lengthMm: total - at,
      lengthSrc: item.lengthSrc
    })
  }
  return { data: { nodes, segments }, id }
}

/** 改一条分支段的长度 / 来源。`lengthMm` 传 null 表示清空。 */
export function setSegmentLength(  data: TreeData,
  segmentId: string,
  lengthMm: number | null,
  lengthSrc: string
): TreeData {
  return {
    nodes: data.nodes,
    segments: data.segments.map((segment) =>
      segment.id === segmentId
        ? { ...segment, lengthMm, lengthSrc: lengthMm === null ? '' : lengthSrc }
        : segment
    )
  }
}

/** 改一条分支段的方向（`上` / `下` / `右` / 空 = 自动）。 */
export function setSegmentDir(data: TreeData, segmentId: string, dir: string): TreeData {
  const clean = SEG_DIRS.includes(dir as (typeof SEG_DIRS)[number]) ? dir : ''
  return {
    nodes: data.nodes,
    segments: data.segments.map((segment) =>
      segment.id === segmentId ? { ...segment, dir: clean } : segment
    )
  }
}

/** 改一个节点的类型 / 关联接插件 / 名称。换类型时把用不上的字段清掉。 */
export function setNode(
  data: TreeData,
  id: string,
  patch: Partial<Pick<TreeNodeRow, 'kind' | 'connector' | 'name' | 'remark' | 'coord'>>
): TreeData {
  return {
    nodes: data.nodes.map((node) => {
      if (node.id !== id) return node
      const next = { ...node, ...patch }
      if (next.kind !== '接插件') next.connector = ''
      return next
    }),
    segments: data.segments
  }
}

/**
 * 本地就能看出来的问题（**不是**后端那套校验的翻版）。
 *
 * 只报「编辑器自己会造出来的那几种」：多个起点、孤立节点。其它的（悬空、多上级、成环）
 * 靠 `attachIssue` 在操作前就挡住，不在这里再判一遍 —— 两套规则迟早对不上，
 * 对不上的时候人不知道该信哪个。
 */
export function localTreeIssueItems(data: TreeData, connectors: ConnectorRow[] = []): TreeProblem[] {
  const issues: TreeProblem[] = []
  /*
   * 并接点（`NodeKind::Splice`）和走向节点在 `meta.json` 里挤同一个数组，
   * 但它们没有段、也不该有位置。这里先摘出去：不摘的话每个都会被报成「孤立节点」——
   * `h-0002` 就是 99 条一样的提示，真正的问题全被淹掉。
   */
  const splices = data.nodes.filter(
    (node) => node.id !== '' && (node.kind === '并接点' || node.kind === 'splice')
  )
  const live = data.nodes.filter(
    (node) => node.id !== '' && node.kind !== '并接点' && node.kind !== 'splice'
  )
  if (splices.length > 0) {
    issues.push({
      text: `结构里混了 ${splices.length} 个并接点节点：它们属于「节点 → 并接点」页签、不参与走向（图上看不见，也不许在这里加）`
    })
  }
  if (live.length <= 1) return issues

  const roots = live.filter((node) => parentOf(data.segments, node.id) === null)
  if (roots.length > 1) {
    issues.push({
      text: `有 ${roots.length} 个起点：一条线束的走向只有一个根，多出来的要挂到某个节点下面`,
      target: { kind: 'node', id: roots[0].id }
    })
  }

  /*
   * 一台接插件只能被一个节点占用。
   *
   * 接插件在走向里是有位置的（位置由它的节点给出），两个节点抢同一台等于给它两个位置；
   * 画板会照画两台同名的 CN2，而导线算到哪一台只有一处能赢 —— 断面从那里开始错，
   * 而且图上一点看不出来（两台长得一样）。所以这里和属性面板的下拉一起拦。
   */
  const used = new Map<string, string[]>()
  for (const node of live) {
    if (node.kind !== '接插件' || node.connector.trim() === '') continue
    const list = used.get(node.connector) ?? []
    list.push(node.id)
    used.set(node.connector, list)
  }
  for (const [connector, ids] of used) {
    if (ids.length < 2) continue
    const code = connectors.find((row) => row.id === connector)?.code || connector
    const where = ids
      .map((id) => live.find((node) => node.id === id)?.name || id)
      .join('、')
    issues.push({
      text: `接插件 ${code} 被 ${ids.length} 个节点占用（${where}）：一台接插件在走向里只能挂一个位置`,
      target: { kind: 'node', id: ids[0] }
    })
  }

  const touched = new Set<string>()
  for (const segment of data.segments) {
    touched.add(segment.from)
    touched.add(segment.to)
  }
  const lonely = live.filter((node) => !touched.has(node.id))
  for (const node of lonely) {
    issues.push({
      text: `节点 ${node.name || node.id} 没有连到任何分支段（孤立节点画不出走向）`,
      target: { kind: 'node', id: node.id }
    })
  }
  return issues
}

export function localTreeIssues(data: TreeData, connectors: ConnectorRow[] = []): string[] {
  return localTreeIssueItems(data, connectors).map((item) => item.text)
}
