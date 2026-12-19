/**
 * 线束的主干布局：主轴选路、多主干分叉递归成车道、分叉桥接。
 * 只做几何，不碰绘制；`boardModel.buildBoard` 调用后生成 Board。
 */

import type { ConnectorRow, TreeSegmentRow, TreeNodeRow } from '../../api/harness'
import { DEFAULT_SEG_MM, branchLabels, countSubtree, trunkChild } from '../harnessTree'
import { cavityGrid, orientGrid } from './housingTemplate'
import { CELL_W, CELL_H, HEAD_H, HEAD_PAD, FOOT_PAD, LINE_LEN, STUB, DROP_MIN, SIDE_GAP, SIDE_DROP, SIDE_SPREAD, MAX_SIDE_DEPTH, SCALE, TRUNK_Y, FEED_GAP } from './boardMetrics'
import { dropOf, lanesOf } from './boardHouses'
import type { BoardSource, BranchSpot, OffBranch, Placement, SideBranch } from './boardModel'

function readPlacementsSingle(source: BoardSource): {
  placements: Placement[]
  trunkEnd: number
  links: { x: number; y: number; text: string }[]
  spots: BranchSpot[]
  /** 主轴以外、没画进总图的那几支主干（图上标断口，不许静默消失）。 */
  offBranches: OffBranch[]
  /** 每条分支段在图上占的 x 区间：分支视图靠它知道「从哪儿开始画」。 */
  segX: Map<string, { x1: number; x2: number }>
  /** 每条分支段所在主干的基线 y。 */
  segY: Map<string, number>
  /** 二级分支点（吊线接插件身上再分出来的那一层）。 */
  sideBranches: SideBranch[]
} {
  const { tree } = source
  const nodeById = new Map<string, TreeNodeRow>(tree.nodes.map((node) => [node.id, node]))
  const kidsOf = new Map<string, typeof tree.segments>()
  for (const segment of tree.segments) {
    const list = kidsOf.get(segment.from) ?? []
    list.push(segment)
    kidsOf.set(segment.from, list)
  }
  const hasParent = new Set(tree.segments.map((segment) => segment.to))
  const root = tree.nodes.find((node) => !hasParent.has(node.id)) ?? null
  /*
   * 图上要标的字母和抽屉里显示的名字是**同一份**：`branchLabels` 一次算完，
   * 谁用谁查。以前这里自己发一个小字母表、抽屉那边显示 `n-0015`，同一处两个名字。
   */
  const labels = branchLabels(tree.nodes, tree.segments)

  const placements: Placement[] = []
  const links: { x: number; y: number; text: string }[] = []
  const spots: BranchSpot[] = []
  const offBranches: OffBranch[] = []
  const segX = new Map<string, { x1: number; x2: number }>()
  const segY = new Map<string, number>()
  const sideBranches: SideBranch[] = []
  const connById = new Map(source.connectors.map((item) => [item.id, item]))
  /** 竖着摆的护套尺寸：二级分支要贴着母件的边算下一层从哪儿起。 */
  const boxOf = (connector: ConnectorRow | undefined): { w: number; h: number } => {
    if (connector === undefined) return { w: HEAD_PAD * 2 + 2 * CELL_W, h: HEAD_H + 2 * CELL_H + FOOT_PAD }
    const grid = orientGrid(cavityGrid(connector.cavities), true)
    return { w: HEAD_PAD * 2 + grid.cols * CELL_W, h: HEAD_H + grid.rows * CELL_H + FOOT_PAD }
  }

  /*
   * 一级吊线接插件脚下再往下：分支点 → 一排接插件 → 它们脚下再长分支点 …
   *
   * 客车顶棚这种树很容易有三层（主干 → 顶灯总成 → 顶灯左右 → 阅读灯）。以前只画到
   * 第二层，第三层整棵消失；现在从母件外缘往外让一截画一个环，环下面挂一排，哪一台
   * 自己脚下还有分支点就继续 —— 深度封顶 `MAX_SIDE_DEPTH`，脏数据不至于把图撑爆。
   */
  const layoutUnder = (
    motherNodeId: string,
    motherConnector: string,
    motherEdgeY: number,
    x: number,
    side: 'up' | 'down',
    labelBase: string,
    depth: number
  ): void => {
    if (depth >= MAX_SIDE_DEPTH) return
    const kidSpots = (kidsOf.get(motherNodeId) ?? []).filter(
      (kid) => nodeById.get(kid.to)?.kind === '分支点'
    )
    for (const [index, kid] of kidSpots.entries()) {
      const spotNode = nodeById.get(kid.to)
      if (spotNode === undefined) continue
      const ringY = side === 'up' ? motherEdgeY - SIDE_GAP : motherEdgeY + SIDE_GAP
      // 第一层写 `A1`，再往下 `A1.1`、`A1.1.1`：名字里就能看出是第几层，也是结构里那个分支点的名字
      const label = depth === 0 ? `${labelBase}${index + 1}` : `${labelBase}.${index + 1}`
      const kids = (kidsOf.get(spotNode.id) ?? []).filter(
        (sub) => nodeById.get(sub.to)?.kind === '接插件'
      )
      const count = kids.length
      const dxs: number[] = []
      sideBranches.push({
        x,
        y: ringY,
        fromY: motherEdgeY,
        parent: motherConnector,
        mm: kid.lengthMm,
        side,
        label,
        remark: (spotNode.remark ?? '').trim(),
        labelX: x + 9,
        labelY: ringY - 5,
        remarkX: x + 9,
        remarkY: ringY + 6,
        dxs,
        depth
      })
      /*
       * 并排几台之间留多宽：不能比这几台里最宽的那台还窄，否则两个护套叠在一起。
       * 4 列护套（cav > 24）宽 138，会在 132 的间距里压住相邻那台，所以按实际宽度让。
       */
      const widest = Math.max(0, ...kids.map((sub) => {
        const node = nodeById.get(sub.to)
        return boxOf(connById.get(node?.connector ?? '')).w
      }))
      const spread = Math.max(SIDE_SPREAD, widest + 26)
      for (const [k, sub] of kids.entries()) {
        const childNode = nodeById.get(sub.to)
        if (childNode === undefined || childNode.connector === '') continue
        const dx = count > 1 ? (k - (count - 1) / 2) * spread : 0
        dxs.push(dx)
        const at = x + dx
        const mm = sub.lengthMm ?? SIDE_DROP
        const away = Math.max(mm * SCALE, SIDE_DROP)
        const railY = side === 'up' ? ringY - away : ringY + away
        const edgeY =
          side === 'up'
            ? railY - LINE_LEN - STUB - boxOf(connById.get(childNode.connector)).h
            : railY + LINE_LEN + STUB + boxOf(connById.get(childNode.connector)).h
        placements.push({
          connector: childNode.connector,
          side,
          at,
          mm: sub.lengthMm,
          baseY: ringY,
          minDrop: SIDE_DROP
        })
        segX.set(sub.id, { x1: at, x2: at })
        segY.set(sub.id, TRUNK_Y)
        // 这一台自己脚下还有分支点 → 再下一层
        layoutUnder(childNode.id, childNode.connector, edgeY, at, side, label, depth + 1)
      }
    }
  }

  if (root === null) {
    // 无走向：接插件平铺成一条主干，间距固定，至少能看孔位
    let x = 0
    source.connectors.forEach((connector, index) => {
      placements.push({ connector: connector.id, side: index === 0 ? 'left' : (index % 2 === 1 ? 'up' : 'down'), at: x, mm: null })
      x += 380
    })
    return { placements, trunkEnd: Math.max(0, x - 380), links, spots, offBranches, segX, segY, sideBranches }
  }

  // 根接插件占主干左端
  if (root.kind === '接插件' && root.connector !== '') {
    placements.push({ connector: root.connector, side: 'left', at: 0, mm: null })
  }

  /*
   * 主干预走：沿「主干上的标记」那支走 —— 分支点、过孔、固定点都算，遇到接插件就停。
   *
   * 以前这里只认分支点：主干一遇到过孔就 break，**过孔后面那一整段接插件全部静默
   * 消失**（数据在、图上看不到）。结构图那边把过孔画在主干上，图纸却断在过孔前，
   * 两张图的相对位置自然对不上。现在两边同一套口径：过孔 / 固定点串在主干上，
   * 只有分支点进 `spots`（断面和环要靠它算）。
   */
  let x = 0
  let mmRun = 0
  let cursor: TreeNodeRow | null = root
  let upTurn = true
  const chain: { id: string; x: number }[] = []
  /** 已经画过的接插件：件连件那段路自己画了，后面按分支点扫孩子时不能再画一遍。 */
  const drawn = new Set<string>()
  /** 分支段填的方向：`上` / `下` 定侧，`右` 走右延线，空 = 老规矩。 */
  const dirSide = (segment: TreeSegmentRow): 'up' | 'down' | '' => {
    const text = (segment.dir ?? '').trim()
    if (text === '上') return 'up'
    if (text === '下') return 'down'
    return ''
  }
  while (cursor !== null) {
    const kids: TreeSegmentRow[] = kidsOf.get(cursor.id) ?? []
    const onTrunk = kids.filter((segment) => nodeById.get(segment.to)?.kind !== '接插件')
    const branchKids = onTrunk.filter(
      (segment) => nodeById.get(segment.to)?.kind === '分支点'
    )
    /*
     * 一个节点下面挂两条「主路」= 主干在这里分成两路（前舱一路、后舱一路）。
     * 图上只有一条横轴，所以只画一条；**但另一条必须记下来**：
     * 以前这里直接 `kids.find` 取第一条，剩下那支连同它下面的接插件整支消失，
     * 图上什么提示都没有，断面却还把那支的线算在「继续」里 —— 数字对、图不全，最难查。
     */
    const next = trunkChild(branchKids.length > 0 ? branchKids : onTrunk, tree.nodes, tree.segments)
    for (const segment of onTrunk) {
      if (segment === next) continue
      const weight = countSubtree(segment.to, tree.nodes, tree.segments)
      offBranches.push({
        from: cursor.id,
        segment: segment.id,
        // 这一支从它自己那一根段算起：`countSubtree` 只数「进去以后」的
        segs: weight.segs + 1,
        mm: weight.mm + (segment.lengthMm ?? 0),
        devices: weight.devices,
        x,
        y: TRUNK_Y
      })
    }
    if (next === undefined) {
      /*
       * 主干走到这儿没了「路上的标记」，但下面还挂着接插件 —— 这是**件连件**：
       * `分支点 → CN2 → CN3`，或者 `CN1 → CN2` 直连。
       *
       * 以前这里直接 break，那台件连同它下面的一切整棵消失。两台件的图看起来就是
       * 「画不出来」：图上只有最前面一台，后面全没了，也不报错。现在分两种落法：
       *
       * - 这台件**自己下面还有节点** → 它必须站在主干上（`on`，方块骑线），否则它的
       *   下游无处可画；
       * - 它是叶子（后面什么都没有）→ 摆到右延线上（`right`），到此为止。
       *
       * 侧向吊件不归这里管：标了「上 / 下」的接插件是分支点分出去的吊件，留给下面
       * 那个 `chain` 循环按方向画，否则「分支点下两台件」会被硬拽到主干上。
       */
      const connKids = kids.filter(
        (segment) => nodeById.get(segment.to)?.kind === '接插件'
      )
      const carries = (segment: TreeSegmentRow): boolean =>
        (kidsOf.get(segment.to) ?? []).length > 0
      /*
       * 分支点下面只有**一台**接插件：主线就顺着它走下去，那是「件接在路中间」。
       * 分支点下面挂着好几台：那是真的分叉（前舱一路、后舱一路），主干到这里就该结束，
       * 各支按 `chain` 的老规矩画成吊件 —— 不能把其中一支当主干，否则它的下游
       * 会被拽上主干，本来该有的二级分支环（`A1` 那层）整个消失。
       */
      const lone =
        connKids.length === 1 && dirSide(connKids[0]) === ''
          ? connKids[0]
          : undefined
      const carrier =
        cursor.kind === '接插件'
          ? connKids.find((segment) => dirSide(segment) === '')
          : lone
      if (carrier === undefined) break
      const target = nodeById.get(carrier.to)
      if (target === undefined || target.connector === '') break
      const carrierMm = carrier.lengthMm ?? DEFAULT_SEG_MM
      const carrierStart = x
      x += carrierMm * SCALE
      mmRun += carrierMm
      links.push({ x: (carrierStart + x) / 2, y: TRUNK_Y, text: String(carrier.lengthMm ?? '') })
      segX.set(carrier.id, { x1: carrierStart, x2: x })
      segY.set(carrier.id, TRUNK_Y)
      const more = carries(carrier)
      placements.push({
        connector: target.connector,
        side: more ? 'on' : 'right',
        at: x,
        mm: carrier.lengthMm
      })
      drawn.add(target.connector)
      if (!more) break
      cursor = target
      continue
    }
    const length = next.lengthMm ?? DEFAULT_SEG_MM
    const startX = x
    x += length * SCALE
    mmRun += length
    links.push({ x: (startX + x) / 2, y: TRUNK_Y, text: String(next.lengthMm ?? '') })
    segX.set(next.id, { x1: startX, x2: x })
    segY.set(next.id, TRUNK_Y)
    cursor = nodeById.get(next.to) ?? null
    if (cursor === null) break
    const named = cursor.name.trim()
    // 字母由 `branchLabels` 统一发：无名点也有一张脸（「分支点 G」），
    // 而不是让图上标空、抽屉里标 `n-0015`
    const short = labels.get(cursor.id) ?? ''
    chain.push({ id: cursor.id, x })
    /*
     * 只有分支点进 `spots`：断面（这一处进几根、出几根）和那个环都是分支才有的东西。
     * 过孔 / 固定点只是主干上的一个标记，进来会多画一个没有意义的环、多出一张空断面卡片。
     */
    if (cursor.kind === '分支点') {
      // 主干上每经过一个分支点，就记下它的位置与「上游是哪一段」——断面靠这段算
      spots.push({
        nodeId: cursor.id,
        name: named === '' ? '分支点' : named,
        remark: (cursor.remark ?? '').trim(),
        short,
        x,
        y: TRUNK_Y,
        mm: mmRun,
        up: { id: next.id, mm: next.lengthMm },
        kids: kidsOf.get(cursor.id) ?? []
      })
    }
  }

  // 分支点下的接插件：上下交替；主干的最后一支把第一台摆到右端
  const lastId = chain.length > 0 ? chain[chain.length - 1].id : root.id
  const lastIsBranch = nodeById.get(lastId)?.kind === '分支点'
  const lastKids = kidsOf.get(lastId) ?? []
  const lastHasBranchKid = lastKids.some((segment) => nodeById.get(segment.to)?.kind === '分支点')
  const endSide = lastIsBranch && !lastHasBranchKid

  /**
   * 同一个点、同一侧挂好几台时要并排让开，不能叠成一条竖线。
   *
   * 以前靠「上下交替」天然避开；一旦人把两台都标成「上」，它们就会在同一个 `at` 上
   * 完全重合。真实图纸的做法是沿主干方向挨着排、各占一段，所以这里按护套宽度往前推。
   */
  const cursorOf = new Map<string, number>()

  /**
   * 已经摆下的护套占位（世界坐标矩形）。
   *
   * 同一个分支点内部靠 `cursorOf` 一排就够；但**相邻两个分支点的吊件也会撞**：
   * A 的三台往下铺完，可能正好落在 B 下面那台的宽度范围里 —— 数据一变（某段从
   * 300 改成 900），后画的那台护套就盖在前一台身上。以前没有任何检查，图上看不出
   * 问题只是因为 `h-0001` 这几段恰好深浅差得远。
   *
   * 这里逐个记下来，摆新的之前先算矩形、撞了就往右让一格，直到不撞。
   */
  const taken: { x1: number; x2: number; y1: number; y2: number }[] = []

  /** 一台吊件护套在图上占的矩形（与 `placeHouse` 里同一套算式，`dropOf` 也共用）。 */
  const rectOf = (
    side: 'up' | 'down',
    at: number,
    box: { w: number; h: number },
    away: number
  ): { x1: number; x2: number; y1: number; y2: number } => {
    const top =
      side === 'down'
        ? TRUNK_Y + away + LINE_LEN + STUB
        : TRUNK_Y - away - LINE_LEN - STUB - box.h
    return { x1: at - box.w / 2, x2: at + box.w / 2, y1: top, y2: top + box.h }
  }

  /** 横向留出 `SIDE_GAP`、纵向必须真的重叠，才算「撞上了」。 */
  const clashHit = (
    rect: { x1: number; x2: number; y1: number; y2: number },
    other: { x1: number; x2: number; y1: number; y2: number }
  ): boolean =>
    rect.y1 < other.y2 &&
    other.y1 < rect.y2 &&
    rect.x1 < other.x2 + SIDE_GAP &&
    other.x1 < rect.x2 + SIDE_GAP

  /*
   * 占位矩形用网格分桶：以前 `clash` 每次扫整张 `taken`（每摆一台还可能让好几格），
   * 大线束里 branch 一多就是 O(台数²)。分桶只负责缩小候选，判定仍走 `clashHit`，
   * 命中取**插入顺序最靠前**的那一条 —— 与逐条 `find` 的结果完全一致（让位方向依赖它）。
   */
  const CLASH_CELL = 256
  const takenGrid = new Map<string, number[]>()
  const cellOf = (cx: number, cy: number): string => `${cx},${cy}`
  const indexTaken = (index: number): void => {
    const r = taken[index]
    const cx1 = Math.floor(r.x1 / CLASH_CELL)
    const cx2 = Math.floor(r.x2 / CLASH_CELL)
    const cy1 = Math.floor(r.y1 / CLASH_CELL)
    const cy2 = Math.floor(r.y2 / CLASH_CELL)
    for (let cx = cx1; cx <= cx2; cx += 1) {
      for (let cy = cy1; cy <= cy2; cy += 1) {
        const key = cellOf(cx, cy)
        const list = takenGrid.get(key) ?? []
        list.push(index)
        takenGrid.set(key, list)
      }
    }
  }
  const clash = (
    rect: { x1: number; x2: number; y1: number; y2: number }
  ): { x1: number; x2: number } | undefined => {
    // 候选格子 = 判定条件放宽 `SIDE_GAP` 后的包围盒覆盖到的格子
    const qx1 = Math.floor((rect.x1 - SIDE_GAP) / CLASH_CELL)
    const qx2 = Math.floor((rect.x2 + SIDE_GAP) / CLASH_CELL)
    const qy1 = Math.floor(rect.y1 / CLASH_CELL)
    const qy2 = Math.floor(rect.y2 / CLASH_CELL)
    const seen = new Set<number>()
    for (let cx = qx1; cx <= qx2; cx += 1) {
      for (let cy = qy1; cy <= qy2; cy += 1) {
        for (const index of takenGrid.get(cellOf(cx, cy)) ?? []) seen.add(index)
      }
    }
    const order = [...seen].sort((a, b) => a - b)
    for (const index of order) {
      const other = taken[index]
      if (clashHit(rect, other)) return other
    }
    return undefined
  }

  for (const item of chain) {
    const kids = kidsOf.get(item.id) ?? []
    const connSegs = kids.filter((segment) => nodeById.get(segment.to)?.kind === '接插件')
    const atEnd = item.id === lastId && endSide
    const spotShort = labels.get(item.id) ?? ''
    let first = true
    /*
     * 先收再摆：同一分支点下的吊件按「**中 / 右 / 左**」对称摆开。
     *
     * 以前是一路往右排（第一台在分支点正下方，第二台往右一格……），三台就成了
     * 「从左往右一条斜排」。真实图纸里一个捆扎点分出几条支，是中间一台、两边各一台
     * —— 左右都走。要对称就得先知道这一侧一共几台、各自多宽，所以拆成两遍：
     * 先收（这一遍也顺手把「右」支和端部那台发出去），再按档位摆。
     */
    const legs = new Map<
      'up' | 'down',
      { segment: TreeSegmentRow; target: TreeNodeRow; box: { w: number; h: number }; away: number }[]
    >()

    for (const segment of connSegs) {
      const target = nodeById.get(segment.to)
      if (target === undefined || target.connector === '') continue
      // 件连件那段路已经在主干预走里画过了（`on` / `right`），这里不再画第二遍
      if (drawn.has(target.connector)) continue
      const goRight = (segment.dir ?? '').trim() === '右'
      const fixed = dirSide(segment)
      /*
       * 「主干末端那台摆到右端」是**兜底**：人明确填了「上 / 下」时，那条指令优先级
       * 更高，否则末端的分支点下面你标了「上」，图还是把它甩到右边去。
       */
      if (goRight || (atEnd && first && fixed === '')) {
        const step = (segment.lengthMm ?? DEFAULT_SEG_MM) * SCALE
        const key = `${item.id}|right`
        const used = cursorOf.get(key) ?? 0
        const at = item.x + used + step
        placements.push({ connector: target.connector, side: 'right', at, mm: segment.lengthMm })
        links.push({ x: item.x + used + step / 2, y: TRUNK_Y, text: String(segment.lengthMm ?? '') })
        segX.set(segment.id, { x1: item.x + used, x2: at })
        segY.set(segment.id, TRUNK_Y)
        // 这一台占掉「往前走多远」，下一台（同侧同点）从它后面接上
        cursorOf.set(key, used + step + SIDE_GAP)
      } else {
        const side = fixed !== '' ? fixed : upTurn ? 'up' : 'down'
        // 只有「没填方向」的那几台参与交替：填了「上」的不该把下一台的节奏打乱
        if (fixed === '') upTurn = !upTurn
        const list = legs.get(side) ?? []
        list.push({
          segment,
          target,
          box: boxOf(connById.get(target.connector)),
          away: dropOf(segment.lengthMm, DROP_MIN)
        })
        legs.set(side, list)
      }
      first = false
    }

    /*
     * 第二遍：按档位摆。
     *
     * `lanesOf` 给的是「中、右、左、右二、左二…」—— 两台时没有正中，一台右一台左；
     * 三台就是用户要的「左一个、右一个、中间一个」。每一档都从**自己那一侧已占到的
     * 边缘**往外推一个 `SIDE_GAP`，所以宽窄不同的护套间隙仍然一致。
     */
    for (const [side, list] of legs) {
      const lanes = lanesOf(list.length)
      let rightEdge = 0
      let leftEdge = 0
      for (let i = 0; i < list.length; i += 1) {
        const leg = list[i]
        const lane = lanes[i]
        let at =
          lane === 0
            ? item.x
            : lane > 0
              ? item.x + rightEdge + SIDE_GAP + leg.box.w / 2
              : item.x + leftEdge - SIDE_GAP - leg.box.w / 2
        /*
         * 撞上别人的吊件就往**自己这一侧**让（右边的继续往右、左边的继续往左），
         * 让到被撞那台的边缘外一个 `SIDE_GAP`。上限 64 次只防脏数据互相推不开。
         */
        for (let guard = 0; guard < 64; guard += 1) {
          const hit = clash(rectOf(side, at, leg.box, leg.away))
          if (hit === undefined) break
          at = lane < 0 ? hit.x1 - SIDE_GAP - leg.box.w / 2 : hit.x2 + SIDE_GAP + leg.box.w / 2
        }
        taken.push(rectOf(side, at, leg.box, leg.away))
        indexTaken(taken.length - 1)
        if (lane === 0) {
          rightEdge = leg.box.w / 2
          leftEdge = -leg.box.w / 2
        } else if (lane > 0) {
          rightEdge = at - item.x + leg.box.w / 2
        } else {
          leftEdge = at - item.x - leg.box.w / 2
        }
        /*
         * 出口只有一个：都在分支点那个点上。只要没落在分支点正上/正下方，就由一条
         * 横线接回去（`feedX` / `feedY`）—— 否则竖线落在「让开以后」的主干位置上，
         * 图上看起来像从主干中间凭空长出一条线。对称摆开之后几乎每台都需要这条横线。
         */
        placements.push({
          connector: leg.target.connector,
          side,
          at,
          mm: leg.segment.lengthMm,
          feedX: item.x,
          feedY:
            Math.abs(at - item.x) > 0.5
              ? TRUNK_Y + (side === 'up' ? -FEED_GAP : FEED_GAP)
              : undefined
        })
        segX.set(leg.segment.id, { x1: item.x, x2: item.x })
        segY.set(leg.segment.id, TRUNK_Y)

        /*
         * 二级及以下：这台吊线接插件脚下还长着分支点，就再画一层；那一层再长分支点，
         * 继续往下画（`layoutUnder` 递归）。以前这些子树整棵都不出现在图上（静默消失）：
         * 现在每一层都有一个环 + 一条短线，下面的接插件真的有位置可摆。
         */
        const railY = side === 'up' ? TRUNK_Y - leg.away : TRUNK_Y + leg.away
        const edgeY =
          side === 'up' ? railY - LINE_LEN - STUB - leg.box.h : railY + LINE_LEN + STUB + leg.box.h
        layoutUnder(leg.target.id, leg.target.connector, edgeY, at, side, spotShort, 0)
      }
    }
  }

  // 根就是接插件、没有分支点：只画一台
  const trunkEnd = Math.max(x, ...placements.filter((p) => p.side !== 'left').map((p) => p.at), 0)
  return { placements, trunkEnd, links, spots, offBranches, segX, segY, sideBranches }
}

/**
 * 多主干分叉改成「多车道」：主轴仍在 TRUNK_Y，分出去的主干支各自占一条水平基线，
 * 按整棵子树估算完上下占位后再往下排，互不压住。这样导出的就是整张图，
 * `offBranches` 只作为内部中间产物，不再以断口的形式留在最终图上。
 */
function shiftLocal(
  local: ReturnType<typeof readPlacementsSingle>,
  dx: number,
  dy: number
): ReturnType<typeof readPlacementsSingle> {
  return {
    placements: local.placements.map((item) => ({
      ...item,
      at: item.at + dx,
      baseY: (item.baseY ?? TRUNK_Y) + dy,
      feedY: item.feedY === undefined ? undefined : item.feedY + dy
    })),
    trunkEnd: local.trunkEnd + dx,
    links: local.links.map((item) => ({ ...item, x: item.x + dx, y: item.y + dy })),
    spots: local.spots.map((item) => ({ ...item, x: item.x + dx, y: item.y + dy })),
    offBranches: local.offBranches.map((item) => ({ ...item, x: item.x + dx, y: item.y + dy })),
    segX: new Map([...local.segX.entries()].map(([id, span]) => [id, { x1: span.x1 + dx, x2: span.x2 + dx }])),
    segY: new Map([...local.segY.entries()].map(([id, y]) => [id, y + dy])),
    sideBranches: local.sideBranches.map((item) => ({
      ...item,
      x: item.x + dx,
      y: item.y + dy,
      fromY: item.fromY + dy
    }))
  }
}

/** 粗估一块布局的上下边界：车道打包只需要知道这一支会向下/向上占多深。 */
function localRange(local: ReturnType<typeof readPlacementsSingle>, source: BoardSource): { minY: number; maxY: number } {
  const connById = new Map(source.connectors.map((item) => [item.id, item]))
  let minY = TRUNK_Y
  let maxY = TRUNK_Y
  for (const item of local.placements) {
    const base = item.baseY ?? TRUNK_Y
    if (item.side === 'left' || item.side === 'right' || item.side === 'on') {
      const conn = connById.get(item.connector)
      const h = conn === undefined ? 180 : boxOfConnector(conn).h
      minY = Math.min(minY, base - h)
      maxY = Math.max(maxY, base + h)
    } else {
      const away = dropOf(item.mm, item.minDrop ?? DROP_MIN)
      const conn = connById.get(item.connector)
      const h = conn === undefined ? 180 : boxOfConnector(conn).h
      if (item.side === 'up') {
        minY = Math.min(minY, base - away - LINE_LEN - STUB - h)
        maxY = Math.max(maxY, base + 40)
      } else {
        maxY = Math.max(maxY, base + away + LINE_LEN + STUB + h)
        minY = Math.min(minY, base - 40)
      }
    }
  }
  for (const item of local.sideBranches) {
    minY = Math.min(minY, item.y - SIDE_DROP - 240)
    maxY = Math.max(maxY, item.y + SIDE_DROP + 240)
  }
  return { minY, maxY }
}

/** 一个接插件竖放时的护套尺寸（与 `placeHouse` 一致，只用来粗算车道高度）。 */
function boxOfConnector(connector: ConnectorRow): { w: number; h: number } {
  const grid = orientGrid(cavityGrid(connector.cavities), true)
  return { w: HEAD_PAD * 2 + grid.cols * CELL_W, h: HEAD_H + grid.rows * CELL_H + FOOT_PAD }
}

/**
 * 整棵走向树合成一张图：
 * - 主轴调用 `readPlacementsSingle`；
 * - 每个 `offBranch` 切出独立子树，再递归 `readPlacementsSingle`，然后按车道往下排；
 * - 分叉处记一根竖向 `bridge`，让子干和父干的连接关系在图上看得见。
 */
export function readPlacements(source: BoardSource): ReturnType<typeof readPlacementsSingle> & {
  bridges: { x: number; y1: number; y2: number }[]
} {
  const main = readPlacementsSingle(source)
  const merged = shiftLocal(main, 0, 0)
  const bridges: { x: number; y1: number; y2: number }[] = []
  const queue: OffBranch[] = [...merged.offBranches]
  const range = localRange(merged, source)
  let cursorY = range.maxY + 140

  const subSourceOf = (segmentId: string): BoardSource | null => {
    const head = source.tree.segments.find((seg) => seg.id === segmentId)
    if (head === undefined) return null
    const childSegs = new Map<string, TreeSegmentRow[]>()
    for (const seg of source.tree.segments) {
      const list = childSegs.get(seg.from) ?? []
      list.push(seg)
      childSegs.set(seg.from, list)
    }
    const segList: TreeSegmentRow[] = []
    const nodes = new Set<string>([head.to])
    const visited = new Set<string>([head.to])
    const travel = [head.to]
    while (travel.length > 0) {
      const cur = travel.shift() as string
      for (const child of childSegs.get(cur) ?? []) {
        segList.push(child)
        nodes.add(child.to)
        if (!visited.has(child.to)) {
          visited.add(child.to)
          travel.push(child.to)
        }
      }
    }
    const nodeList = source.tree.nodes.filter((node) => nodes.has(node.id))
    return { ...source, tree: { ...source.tree, nodes: nodeList, segments: segList } }
  }

  while (queue.length > 0) {
    const off = queue.shift() as OffBranch
    const sub = subSourceOf(off.segment)
    if (sub === null) continue
    const local = readPlacementsSingle(sub)
    const r = localRange(local, sub)
    const dy = cursorY - r.minY
    const shifted = shiftLocal(local, off.x, dy)
    const laneBaseY = TRUNK_Y + dy
    bridges.push({ x: off.x, y1: off.y, y2: laneBaseY })
    cursorY += r.maxY - r.minY + 140

    merged.placements.push(...shifted.placements)
    merged.trunkEnd = Math.max(merged.trunkEnd, shifted.trunkEnd)
    merged.links.push(...shifted.links)
    merged.spots.push(...shifted.spots)
    merged.sideBranches.push(...shifted.sideBranches)
    for (const [id, span] of shifted.segX) merged.segX.set(id, span)
    for (const [id, y] of shifted.segY) merged.segY.set(id, y)
    queue.push(...shifted.offBranches)
  }
  return { ...merged, offBranches: [], bridges }
}

