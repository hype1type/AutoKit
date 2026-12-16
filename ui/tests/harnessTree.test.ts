/**
 * 走向树布局的纯函数。
 *
 * 重点钉四件事：
 * 1. **一棵树不许叠** —— 兄弟之间的竖直间距不小于节点框高（叠了图就没法看）；
 * 2. **父节点居中于子节点之间**，单子节点与父同一行（不然画出来是折的）；
 * 3. **坏数据不许崩**：环、两个上级、孤立节点、找不到根，都要给出坐标；
 * 4. 长度没填就说「未填」，不许显示 0.00 m（那是假数据）。
 *
 * 坐标不进领域数据，所以这里不测「存盘后还在不在」—— 它本来就不存。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import {
  DEFAULT_SEG_MM,
  FLOW_K,
  FLOW_MIN_GAP,
  NODE_H,
  NODE_W,
  STEP_X,
  STEP_Y,
  addChild,
  attachIssue,
  childrenOf,
  clipText,
  detach,
  dirOf,
  layoutFlow,
  layoutTree,
  localTreeIssues,
  nextNewId,
  nodeLines,
  parentOf,
  removeNode,
  reparent,
  segmentLabel,
  setSegmentDir,
  setSegmentLength
} from '../src/ui/harnessTree'

function node(id: string, kind = '分支点', connector = '', name = ''): TreeNodeRow {
  return { id, kind, connector, name, coord: '' }
}

function segment(from: string, to: string, lengthMm: number | null = null): TreeSegmentRow {
  return { id: `${from}-${to}`, from, to, lengthMm, lengthSrc: '', wrap: '' }
}

function connector(id: string, code: string): ConnectorRow {
  return {
    id,
    code,
    name: '',
    deviceId: '',
    role: '插座',
    model: 'DJ7021-6.3-21',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

/** 根 → 分支点 → 两个叶子。 */
function sampleTree(): { nodes: TreeNodeRow[]; segments: TreeSegmentRow[] } {
  return {
    nodes: [node('n-1', '接插件', 'c-1'), node('n-2'), node('n-3', '接插件', 'c-2'), node('n-4')],
    segments: [segment('n-1', 'n-2'), segment('n-2', 'n-3'), segment('n-2', 'n-4')]
  }
}

function at(layout: ReturnType<typeof layoutTree>, id: string) {
  const found = layout.nodes.find((item) => item.id === id)
  expect(found, `节点 ${id} 应该有坐标`).toBeTruthy()
  return found as { x: number; y: number; depth: number }
}

describe('layoutTree', () => {
  it('根在第 0 层，子节点各进一层（框中心平移半框，左上角不从负坐标开始）', () => {
    const { nodes, segments } = sampleTree()
    const layout = layoutTree(nodes, segments)
    expect(at(layout, 'n-1').x).toBe(NODE_W / 2)
    expect(at(layout, 'n-2').x).toBe(NODE_W / 2 + STEP_X)
    expect(at(layout, 'n-3').x).toBe(NODE_W / 2 + STEP_X * 2)
    expect(at(layout, 'n-4').x).toBe(NODE_W / 2 + STEP_X * 2)
    expect(at(layout, 'n-3').depth).toBe(2)
  })

  it('第一个框的左上角正好在原点（不然画布会裁掉一条边）', () => {
    const { nodes, segments } = sampleTree()
    const layout = layoutTree(nodes, segments)
    expect(at(layout, 'n-1').x - NODE_W / 2).toBe(0)
    expect(Math.min(...layout.nodes.map((item) => item.y)) - NODE_H / 2).toBe(0)
  })

  it('兄弟不叠：间距不小于节点框高', () => {
    const { nodes, segments } = sampleTree()
    const layout = layoutTree(nodes, segments)
    const gap = Math.abs(at(layout, 'n-4').y - at(layout, 'n-3').y)
    expect(gap).toBeGreaterThanOrEqual(NODE_H)
    expect(gap).toBe(STEP_Y)
  })

  it('父节点居中于首尾子节点之间；单子节点与父同一行', () => {
    const { nodes, segments } = sampleTree()
    const layout = layoutTree(nodes, segments)
    const parent = at(layout, 'n-2')
    expect(parent.y).toBe((at(layout, 'n-3').y + at(layout, 'n-4').y) / 2)
    // n-1 只有一个子节点：父子在同一行，画出来是一条直线
    expect(at(layout, 'n-1').y).toBe(parent.y)
  })

  it('外接尺寸包住所有节点框', () => {
    const { nodes, segments } = sampleTree()
    const layout = layoutTree(nodes, segments)
    expect(layout.width).toBe(STEP_X * 2 + NODE_W)
    expect(layout.height).toBe(STEP_Y + NODE_H)
  })

  it('空数据给空布局，不报错', () => {
    const layout = layoutTree([], [])
    expect(layout.nodes).toEqual([])
    expect(layout.edges).toEqual([])
    expect(layout.width).toBe(0)
  })

  it('边只画两头都在的：悬空的边直接丢掉', () => {
    const nodes = [node('n-1'), node('n-2')]
    const layout = layoutTree(nodes, [segment('n-1', 'n-2'), segment('n-2', 'n-9')])
    expect(layout.edges.map((edge) => edge.id)).toEqual(['n-1-n-2'])
  })

  it('两个上级只认第一个：节点不会被摆两次', () => {
    const nodes = [node('a'), node('b'), node('c'), node('d')]
    const layout = layoutTree(nodes, [
      segment('a', 'b'),
      segment('a', 'c'),
      segment('b', 'd'),
      segment('c', 'd')
    ])
    expect(layout.nodes).toHaveLength(4)
    expect(layout.nodes.filter((item) => item.id === 'd')).toHaveLength(1)
  })

  it('成环时每个节点照样有坐标，不递归到死', () => {
    const nodes = [node('a'), node('b'), node('c')]
    const layout = layoutTree(nodes, [segment('a', 'b'), segment('b', 'a'), segment('c', 'a')])
    expect(layout.nodes).toHaveLength(3)
    for (const item of layout.nodes) {
      expect(Number.isFinite(item.x)).toBe(true)
      expect(Number.isFinite(item.y)).toBe(true)
    }
  })

  it('孤立节点（没有边）也摆出来', () => {
    const layout = layoutTree([node('a'), node('b')], [])
    expect(layout.nodes).toHaveLength(2)
  })

  it('自环不参与布局', () => {
    const layout = layoutTree([node('a')], [segment('a', 'a')])
    expect(layout.nodes).toHaveLength(1)
    expect(layout.edges).toHaveLength(0)
  })
})

describe('nodeLines', () => {
  it('接插件节点：编号在上、型号在下', () => {
    const lines = nodeLines(node('n-1', '接插件', 'c-1'), [connector('c-1', 'HX-0101.C01')])
    expect(lines.title).toBe('HX-0101.C01')
    expect(lines.sub).toBe('DJ7021-6.3-21')
  })

  it('其它节点：名称在上、类型在下', () => {
    expect(nodeLines(node('n-2', '过孔', '', '前围过孔'), []).title).toBe('前围过孔')
    expect(nodeLines(node('n-2', '过孔'), []).sub).toBe('过孔')
  })

  it('接插件被删了也不空白', () => {
    expect(nodeLines(node('n-1', '接插件', 'c-9'), []).title).toBe('接插件')
  })
})

describe('segmentLabel', () => {
  it('长度没填就说未填，不许显示 0', () => {
    const layout = layoutTree([node('a'), node('b')], [segment('a', 'b')])
    expect(segmentLabel(layout.edges[0])).toBe('长度未填')
  })

  it('长度按米显示，来源跟在后面', () => {
    const layout = layoutTree([node('a'), node('b')], [
      { ...segment('a', 'b', 1250), lengthSrc: '实测' }
    ])
    expect(segmentLabel(layout.edges[0])).toBe('1.25 m · 实测')
  })
})

describe('clipText', () => {
  it('短文本不动，长的加省略号（中文按两个宽度算）', () => {
    expect(clipText('HX-0101', 16)).toBe('HX-0101')
    // 9 个汉字 = 18 宽，预算 10 只能放下 4 个（8 宽）再加省略号
    expect(clipText('前围过孔到发动机舱', 10)).toBe('前围过孔…')
  })
})


// ───────────────────────────── 编辑（只改节点 + 边） ─────────────────────────────

describe('走向编辑', () => {
  it('换上级只改边的一端，长度跟着走', () => {
    const data = sampleTree()
    data.segments[1].lengthMm = 1200
    const next = reparent(data, 'n-3', 'n-1')
    const edge = next.segments.find((item) => item.to === 'n-3')
    expect(edge?.from).toBe('n-1')
    expect(edge?.lengthMm).toBe(1200)
    expect(next.segments).toHaveLength(3)
    expect(data.segments[1].from, '入参不能被改').toBe('n-2')
  })

  it('原本是根的节点挂过去要新建一条边', () => {
    const data = sampleTree()
    const next = reparent(data, 'n-1', 'n-2')
    expect(parentOf(next.segments, 'n-1')).toBe('n-2')
    expect(next.segments).toHaveLength(4)
  })

  it('挂自己 / 挂到自己的下级 / 挂到不存在的节点，全部拒绝', () => {
    const { nodes, segments } = sampleTree()
    expect(attachIssue(nodes, segments, 'n-2', 'n-2')).toContain('自己')
    expect(attachIssue(nodes, segments, 'n-2', 'n-3')).toContain('成环')
    expect(attachIssue(nodes, segments, 'n-2', 'n-4')).toContain('成环')
    expect(attachIssue(nodes, segments, 'n-2', 'n-9')).toContain('不在走向里')
    expect(attachIssue(nodes, segments, 'n-2', 'n-1'), '挂到现上级是废话，不算错也不算能').toBeTruthy()
    expect(attachIssue(nodes, segments, 'n-3', 'n-2')).toContain('已经是')
    expect(attachIssue(nodes, segments, 'n-3', 'n-4'), '挂到兄弟下面可以').toBeNull()
  })

  it('删中间节点：下级挂到它的上级，子树不断', () => {
    const next = removeNode(sampleTree(), 'n-2')
    expect(next.nodes.map((item) => item.id)).toEqual(['n-1', 'n-3', 'n-4'])
    expect(next.segments.every((item) => item.from !== 'n-2' && item.to !== 'n-2')).toBe(true)
    expect(parentOf(next.segments, 'n-3')).toBe('n-1')
    expect(parentOf(next.segments, 'n-4')).toBe('n-1')
  })

  it('删根节点：下级各自成根，由「多个起点」提示人来接', () => {
    // 先把 n-3 挪到根下面，让根有两个孩子 —— 删掉它才会剩下两个起点
    const twoRoots = reparent(sampleTree(), 'n-3', 'n-1')
    const next = removeNode(twoRoots, 'n-1')
    expect(childrenOf(next.segments, 'n-1')).toEqual([])
    expect(parentOf(next.segments, 'n-2')).toBeNull()
    expect(parentOf(next.segments, 'n-3')).toBeNull()
    expect(localTreeIssues(next).join('\n')).toContain('起点')
  })

  it('断开上级 = 节点变成起点（不合法，但要能造出来给人看）', () => {
    const next = detach(sampleTree(), 'n-3')
    expect(parentOf(next.segments, 'n-3')).toBeNull()
    expect(next.nodes).toHaveLength(4)
  })

  it('加节点：占位 id 不撞现有的，新节点立刻挂上去', () => {
    const data = sampleTree()
    expect(nextNewId(data.nodes)).toBe('new-1')
    const { data: next, id } = addChild(data, 'n-2', '过孔')
    expect(id).toBe('new-1')
    expect(next.nodes.at(-1)).toMatchObject({ id, kind: '过孔' })
    expect(parentOf(next.segments, id)).toBe('n-2')
    // 再加一个不能又叫 new-1
    expect(nextNewId(next.nodes)).toBe('new-2')
  })

  it('长度清空时来源一起清掉（不然存着「实测」却没有数）', () => {
    const data = sampleTree()
    data.segments[0].lengthMm = 800
    data.segments[0].lengthSrc = '实测'
    const cleared = setSegmentLength(data, data.segments[0].id, null, '实测')
    expect(cleared.segments[0].lengthMm).toBeNull()
    expect(cleared.segments[0].lengthSrc).toBe('')
  })

  it('正常的树没有本地问题；孤立节点要报出来', () => {
    expect(localTreeIssues(sampleTree())).toEqual([])
    const data = sampleTree()
    data.nodes.push(node('n-9'))
    expect(localTreeIssues(data).join('\n')).toContain('孤立')
  })
})

describe('layoutFlow（结构抽屉的主线式布局）', () => {
  function flow(nodes: TreeNodeRow[], segments: TreeSegmentRow[]) {
    return layoutFlow(nodes, segments)
  }
  function xy(layout: ReturnType<typeof layoutFlow>, id: string) {
    const found = layout.nodes.find((item) => item.id === id)
    expect(found, `节点 ${id} 应该有坐标`).toBeTruthy()
    return found as { x: number; y: number }
  }
  /** 主干 → 一个分支点，分支点下面一条吊线（和演示数据同一形状）。 */
  function trunkWithLeg() {
    return flow(
      [node('n-1', '接插件', 'c-1'), node('n-2'), node('n-3'), node('n-4', '接插件', 'c-2')],
      [segment('n-1', 'n-2', 800), segment('n-2', 'n-3', 1400), segment('n-2', 'n-4', 250)]
    )
  }

  it('主干往右走；吊线横坐标不动，第一支向上（和图纸同一种吊法）', () => {
    const layout = trunkWithLeg()
    const root = xy(layout, 'n-1')
    const junction = xy(layout, 'n-2')
    const next = xy(layout, 'n-3')
    const leg = xy(layout, 'n-4')

    expect(junction.x).toBeGreaterThan(root.x)
    expect(next.x).toBeGreaterThan(junction.x)
    // 吊线不往右走：竖直上去/下去，不然看起来像主干又分出一条向右的支
    expect(leg.x).toBe(junction.x)
    expect(leg.y).toBeLessThan(junction.y)
  })

  it('同一分支点下的两支吊件分居主干两侧（图纸也是一台在上一台在下）', () => {
    // `n-3` 是分支点、当主轴继续走；`n-4` / `n-5` 两台件挂在 `n-2` 上，正好一上一下
    const layout = flow(
      [
        node('n-1'),
        node('n-2'),
        node('n-3'),
        node('n-4', '接插件', 'c-1'),
        node('n-5', '接插件', 'c-2')
      ],
      [
        segment('n-1', 'n-2', 500),
        segment('n-2', 'n-3', 400),
        segment('n-2', 'n-4', 300),
        segment('n-2', 'n-5', 320)
      ]
    )
    const hub = xy(layout, 'n-2')
    expect(xy(layout, 'n-4').x).toBe(hub.x)
    expect(xy(layout, 'n-5').x).toBe(hub.x)
    expect(xy(layout, 'n-4').y).toBeLessThan(hub.y)
    expect(xy(layout, 'n-5').y).toBeGreaterThan(hub.y)
  })

  /**
   * `hx-0101` 的分支点 C：同一个点分出两台（C01 / C02）都填了「下」。
   *
   * 图纸上是并排吊着（同一个 `railY`，靠 `feed` 横线接回分支点），结构图以前把两支
   * 摆在同一条竖线上、只是一深一浅 —— 读起来像「一台串一台」，和图纸对不上。
   */
  it('同一分支点同侧分出两条：一右一左（居中对称），同一高度档', () => {
    const layout = flow(
      [
        node('r', '接插件', 'c-0'),
        node('c'),
        node('b'),
        node('c01', '接插件', 'c-1'),
        node('c02', '接插件', 'c-2')
      ],
      [
        segment('r', 'c', 350),
        segment('c', 'b', 459),
        { ...segment('c', 'c01', 300), id: 's-a', dir: '下' },
        { ...segment('c', 'c02', 300), id: 's-b', dir: '下' }
      ]
    )
    const at = xy(layout, 'c')
    const first = xy(layout, 'c01')
    const second = xy(layout, 'c02')
    // 两台都吊在下边、同一个高度档（像图纸的同一个 railY）
    expect(first.y).toBeGreaterThan(at.y)
    expect(second.y).toBe(first.y)
    // 一右一左：两台分居父节点两侧，正中留空（图纸里也是对称分出去两条）
    expect(Math.min(first.x, second.x)).toBeLessThan(at.x)
    expect(Math.max(first.x, second.x)).toBeGreaterThan(at.x)
    expect(Math.abs(first.x - second.x)).toBeGreaterThanOrEqual(60)
  })

  it('同侧三支是「中 / 右 / 左」，和图纸同一套档位', () => {
    const layout = flow(
      [
        node('r', '接插件', 'c-0'),
        node('c'),
        node('b'),
        node('c01', '接插件', 'c-1'),
        node('c02', '接插件', 'c-2'),
        node('c03', '接插件', 'c-3')
      ],
      [
        segment('r', 'c', 350),
        segment('c', 'b', 459),
        { ...segment('c', 'c01', 300), dir: '下' },
        { ...segment('c', 'c02', 300), dir: '下' },
        { ...segment('c', 'c03', 300), dir: '下' }
      ]
    )
    const at = xy(layout, 'c')
    const houses = ['c01', 'c02', 'c03'].map((id) => xy(layout, id))
    // 同一高度档
    expect(houses[1].y).toBe(houses[0].y)
    expect(houses[2].y).toBe(houses[0].y)
    // 一台压在父节点上（正中），另外两台一右一左
    expect(houses.filter((item) => Math.abs(item.x - at.x) < 1).length).toBe(1)
    expect(houses.filter((item) => item.x > at.x + 1).length).toBe(1)
    expect(houses.filter((item) => item.x < at.x - 1).length).toBe(1)
  })

  it('同侧三支时主轴节点让开，不压在第 3 支身上', () => {
    const layout = flow(
      [
        node('r', '接插件', 'c-0'),
        node('c'),
        node('b'),
        node('c01', '接插件', 'c-1'),
        node('c02', '接插件', 'c-2'),
        node('c03', '接插件', 'c-3')
      ],
      [
        segment('r', 'c', 350),
        segment('c', 'b', 459),
        { ...segment('c', 'c01', 300), dir: '下' },
        { ...segment('c', 'c02', 300), dir: '下' },
        { ...segment('c', 'c03', 300), dir: '下' }
      ]
    )
    const last = xy(layout, 'c03')
    const next = xy(layout, 'b')
    // 主轴节点必须在最后一支的右边（留出那一格 + 缝），不然会压字
    expect(next.x - last.x).toBeGreaterThanOrEqual(60)
  })

  it('主轴必须穿过分支点：末端接插件那条长链不许把主干拐走', () => {
    // `r` 下两支：`j`（分支点，只带一台件）和 `p`（接插件，还接了 3 段）。
    // 按「子树段数最多」选主轴的旧写法会拐进 `p`；图纸的主干永远穿过分支点。
    const layout = flow(
      [
        node('r', '接插件', 'c-0'),
        node('j'),
        node('j1', '接插件', 'c-1'),
        node('p', '接插件', 'c-2'),
        node('p1', '接插件', 'c-3'),
        node('p2', '接插件', 'c-4')
      ],
      [
        segment('r', 'j', 600),
        segment('j', 'j1', 600),
        segment('r', 'p', 300),
        segment('p', 'p1', 300),
        segment('p1', 'p2', 300)
      ]
    )
    const root = xy(layout, 'r')
    const junction = xy(layout, 'j')
    const plug = xy(layout, 'p')
    expect(junction.y).toBe(root.y)
    expect(junction.x).toBeGreaterThan(root.x)
    expect(plug.x).toBe(root.x)
    expect(plug.y).not.toBe(root.y)
  })

  it('横轴按段长等比：1400 的段步长大于 800 的段', () => {
    const layout = trunkWithLeg()
    const root = xy(layout, 'n-1')
    const junction = xy(layout, 'n-2')
    const next = xy(layout, 'n-3')
    expect(next.x - junction.x).toBeGreaterThan(junction.x - root.x)
  })

  it('短段被撑到最小间距，标签不许撞在一起', () => {
    const layout = flow([node('n-1'), node('n-2')], [segment('n-1', 'n-2', 50)])
    expect(xy(layout, 'n-2').x - xy(layout, 'n-1').x).toBeGreaterThanOrEqual(FLOW_MIN_GAP)
  })

  it('主轴那条边标 trunk，吊线不标', () => {
    const layout = trunkWithLeg()
    const trunkIds = layout.edges.filter((edge) => edge.trunk).map((edge) => edge.id)
    expect(trunkIds).toContain('n-1-n-2')
    expect(trunkIds).toContain('n-2-n-3')
    expect(trunkIds).not.toContain('n-2-n-4')
  })

  it('两个根 / 成环的节点也各有坐标，一个都不许丢', () => {
    const layout = flow(
      [node('a'), node('b'), node('c')],
      [segment('a', 'b'), segment('b', 'a')]
    )
    expect(layout.nodes.map((item) => item.id).sort()).toEqual(['a', 'b', 'c'])
    expect(xy(layout, 'c').y).toBeGreaterThan(0)
  })

  /**
   * 「全都叠在一起」那个 bug 的形状：一个分支点下面**两支都各带一支**。
   *
   * 主轴走 `t → t1 → t2 → t3`（三段，段数最多，所以被选成主轴），
   * `s1`、`s2` 是它的两个侧枝，`s1` 自己又分了 `s1a`（主轴）/ `s1b`（侧枝）。
   * 老算法「侧枝 y = 父 y + 72 × 第几支」只按父节点避让：
   * `s2` 落在 `y+144`，而 `s1` 的侧枝 `s1b` 也是 `y+72+72 = y+144` —— 同一坐标的第二个节点。
   */
  function twoLegsWithTheirOwnLegs() {
    return flow(
      [
        node('n-1', '接插件', 'c-1'),
        node('t'),
        node('t1'),
        node('t2'),
        node('t3', '接插件', 'c-2'),
        node('s1'),
        node('s1a', '接插件', 'c-3'),
        node('s1b', '接插件', 'c-4'),
        node('s2', '接插件', 'c-5')
      ],
      [
        segment('n-1', 't', 800),
        segment('t', 't1', 600),
        segment('t1', 't2', 600),
        segment('t2', 't3', 600),
        segment('n-1', 's1', 300),
        segment('s1', 's1a', 300),
        segment('s1', 's1b', 300),
        segment('n-1', 's2', 300)
      ]
    )
  }

  it('侧枝的孙子不许压在下一个侧枝身上（按整棵子树避让，不是按父节点）', () => {
    const layout = twoLegsWithTheirOwnLegs()
    const s1 = xy(layout, 's1')
    const s1b = xy(layout, 's1b')
    const s2 = xy(layout, 's2')

    // 老算法这两点完全重合
    expect(s2.y).toBeGreaterThan(s1b.y)
    expect(s1b.x).toBe(s1.x)
    expect(s2.x).toBe(s1.x)
  })

  it('任意两个节点都不许落在同一格（图上不再有压字）', () => {
    const layout = twoLegsWithTheirOwnLegs()
    const clash: string[] = []
    for (const a of layout.nodes) {
      for (const b of layout.nodes) {
        if (a.id >= b.id) continue
        if (Math.abs(a.x - b.x) < 30 && Math.abs(a.y - b.y) < 30) clash.push(`${a.id}/${b.id}`)
      }
    }
    expect(clash).toEqual([])
  })

  it('主轴仍然是一条直的：一串主轴节点同高，侧枝在轴外', () => {
    const layout = twoLegsWithTheirOwnLegs()
    const trunkY = xy(layout, 't').y
    expect(xy(layout, 'n-1').y).toBe(trunkY)
    expect(xy(layout, 't1').y).toBe(trunkY)
    expect(xy(layout, 't2').y).toBe(trunkY)
    expect(xy(layout, 't3').y).toBe(trunkY)
    // 侧枝一上一下分居两侧，都不是主轴的高度
    expect(Math.abs(xy(layout, 's1').y - trunkY)).toBeGreaterThan(20)
    expect(Math.abs(xy(layout, 's2').y - trunkY)).toBeGreaterThan(20)
    expect(xy(layout, 's1').y).toBeLessThan(xy(layout, 's2').y)
  })

  it('侧枝簇伸得比段长还宽时，主轴让开，不钻进去', () => {
    // `b` 是个长链（占得多），`a` 短；主轴推进必须让开侧枝簇的宽度
    const layout = flow(
      [
        node('r'),
        node('b'),
        node('b1'),
        node('b2'),
        node('b3'),
        node('b4'),
        node('b5'),
        node('a', '接插件', 'c-1')
      ],
      [
        segment('r', 'b', 800),
        segment('b', 'b1', 200),
        segment('b1', 'b2', 200),
        segment('b2', 'b3', 200),
        segment('b3', 'b4', 200),
        segment('b4', 'b5', 200),
        segment('r', 'a', 200)
      ]
    )
    const root = xy(layout, 'r')
    const b = xy(layout, 'b')
    const a = xy(layout, 'a')
    expect(a.x).toBe(root.x)
    // 主轴第一段按段长走 800×0.11 = 88，比最小间距大
    expect(b.x - root.x).toBeGreaterThanOrEqual(88)
  })

  /**
   * `meta.json` 里并接点和走向节点挤同一个「节点」数组（core 里它就是 `Node`）。
   * 它没有段，混进布局就是一堆「孤立节点」竖着排 —— `h-0002` 里 99 个就是 10900px。
   */
  it('过孔 / 固定点在主轴上，不吊成侧枝（图纸也是主干直接穿过）', () => {
    const layout = flow(
      [
        node('n-1', '接插件', 'c-1'),
        node('n-2'),
        node('n-3', '过孔', '', '过孔 1'),
        node('n-4', '接插件', 'c-2')
      ],
      [
        segment('n-1', 'n-2', 600),
        segment('n-2', 'n-3', 500),
        segment('n-3', 'n-4', 700)
      ]
    )
    const hub = xy(layout, 'n-2')
    // 过孔和分支点同高：它在路上，不在旁边
    expect(xy(layout, 'n-3').y).toBe(hub.y)
    expect(xy(layout, 'n-3').x).toBeGreaterThan(hub.x)
    // 末端接插件沿主轴摆在右边（图纸也是 `side: 'right'`，不吊在过孔那一列）
    expect(xy(layout, 'n-4').x).toBeGreaterThan(xy(layout, 'n-3').x)
    expect(xy(layout, 'n-4').y).toBe(hub.y)
  })

  it('段长没填时两张图用同一个估计值：300mm', () => {
    const blank = flow([node('a'), node('b')], [segment('a', 'b', null)])
    const long = flow([node('a'), node('b')], [segment('a', 'b', 600)])
    const blankStep = xy(blank, 'b').x - xy(blank, 'a').x
    const longStep = xy(long, 'b').x - xy(long, 'a').x
    // 结构图：mm × FLOW_K（这个数只有图纸知道就会对不上）
    expect(blankStep).toBeCloseTo(DEFAULT_SEG_MM * FLOW_K, 5)
    // 两张图对同一段的「每毫米多少像素」必须相同
    expect(blankStep / DEFAULT_SEG_MM).toBeCloseTo(longStep / 600, 5)
  })

  it('并接点节点不进走向图（压接点没有位置）', () => {
    const layout = flow(
      [node('n-1', '接插件', 'c-1'), node('n-2', '并接点', '', 'J1'), node('n-3')],
      [segment('n-1', 'n-3', 300)]
    )
    expect(layout.nodes.map((item) => item.id).sort()).toEqual(['n-1', 'n-3'])
  })

  it('并接点不再一个个报「孤立」，只汇成一条，且不添乱', () => {
    const data = sampleTree()
    data.nodes.push(node('n-91', '并接点'), node('n-92', '并接点'))
    const text = localTreeIssues(data).join('\n')
    expect(text).toContain('2 个并接点节点')
    expect(text).not.toContain('n-91')
    // 树本身没坏，除这条之外不该多出问题
    expect(localTreeIssues(data).length).toBe(1)
  })
})

/**
 * 分支段的方向（`dir`）：`上` / `下` 指定吊在哪边，`右` 从父节点往前接。
 *
 * 这一次的目的很具体：**人能在结构图里说「这一支吊在上面」**，而且这句话在图纸上
 * 是同一个意思（`boardModel` 用的是同一个判断）。留空仍是老的上下交替 —— 老数据
 * 一个字段都没有，图必须和以前一模一样（上面那些用例就是这条的回归网）。
 */
describe('分支段方向（上 / 下 / 右）', () => {
  function flow(nodes: TreeNodeRow[], segments: TreeSegmentRow[]) {
    return layoutFlow(nodes, segments)
  }
  function xy(layout: ReturnType<typeof layoutFlow>, id: string) {
    const found = layout.nodes.find((item) => item.id === id)
    expect(found, `节点 ${id} 应该有坐标`).toBeTruthy()
    return found as { x: number; y: number }
  }
  function withDir(from: string, to: string, dir: string, lengthMm = 300): TreeSegmentRow {
    return { ...segment(from, to, lengthMm), dir }
  }

  /** 主干 n-1 → n-2 → n-3，n-2 下面挂 c-1 / c-2 两台。 */
  function hub(specs: TreeSegmentRow[]) {
    return flow(
      [
        node('n-1', '接插件', 'c-1'),
        node('n-2'),
        node('n-3'),
        node('n-4', '接插件', 'c-2'),
        node('n-5', '接插件', 'c-3')
      ],
      [segment('n-1', 'n-2', 500), segment('n-2', 'n-3', 400), ...specs]
    )
  }

  it('填「上」就上、填「下」就下，顺序无关（不再交替）', () => {
    const layout = hub([withDir('n-2', 'n-4', '下'), withDir('n-2', 'n-5', '上')])
    const at = xy(layout, 'n-2')
    expect(xy(layout, 'n-4').y).toBeGreaterThan(at.y)
    expect(xy(layout, 'n-5').y).toBeLessThan(at.y)
  })

  it('两台都填「上」时一右一左（居中对称），不叠成一个点', () => {
    const layout = hub([withDir('n-2', 'n-4', '上'), withDir('n-2', 'n-5', '上')])
    const at = xy(layout, 'n-2')
    const first = xy(layout, 'n-4')
    const second = xy(layout, 'n-5')
    expect(first.y).toBeLessThan(at.y)
    expect(second.y).toBeLessThan(at.y)
    // 同侧两支：图纸里是并排分居两侧（同一个 railY），结构图也一样 —— 正中留空
    expect(Math.min(first.x, second.x)).toBeLessThan(at.x)
    expect(Math.max(first.x, second.x)).toBeGreaterThan(at.x)
    expect(Math.abs(second.x - first.x)).toBeGreaterThan(60)
  })

  it('填「右」：从父节点往前接，横坐标往右推一段，不贴在父节点正下方', () => {
    const layout = hub([withDir('n-2', 'n-4', '右', 500)])
    const at = xy(layout, 'n-2')
    expect(xy(layout, 'n-4').x).toBeGreaterThan(at.x + FLOW_MIN_GAP)
  })

  it('填了「上 / 下」的段不当主轴：主轴仍穿过分支点', () => {
    // n-2 下面两支：n-3 是分支点（默认，走主干）、n-4 是接插件且标了「上」
    const layout = flow(
      [node('n-1'), node('n-2'), node('n-3'), node('n-4', '接插件', 'c-1')],
      [segment('n-1', 'n-2', 500), segment('n-2', 'n-3', 400), withDir('n-2', 'n-4', '上')]
    )
    expect(xy(layout, 'n-3').x).toBeGreaterThan(xy(layout, 'n-2').x)
    expect(xy(layout, 'n-4').x).toBe(xy(layout, 'n-2').x)
  })

  it('方向串只认三个值，别的一律当自动（手改坏的 meta.json 不许改布局）', () => {
    expect(dirOf({ ...segment('a', 'b'), dir: '上' })).toBe('up')
    expect(dirOf({ ...segment('a', 'b'), dir: '下' })).toBe('down')
    expect(dirOf({ ...segment('a', 'b'), dir: '右' })).toBe('right')
    expect(dirOf({ ...segment('a', 'b'), dir: '左' })).toBe('')
    expect(dirOf({ ...segment('a', 'b'), dir: '  上 ' })).toBe('up')
    expect(dirOf(segment('a', 'b'))).toBe('')
  })

  it('setSegmentDir 只改那一段，别的段和节点都不动', () => {
    const data = sampleTree()
    const next = setSegmentDir(data, 'n-2-n-4', '上')
    expect(next.segments.find((item) => item.id === 'n-2-n-4')?.dir).toBe('上')
    expect(next.segments.find((item) => item.id === 'n-2-n-3')?.dir).toBeUndefined()
    expect(next.nodes).toBe(data.nodes)
    // 传个不认识的値：当成「自动」，不许写进数据
    expect(setSegmentDir(data, 'n-2-n-4', '左').segments[2].dir).toBe('')
  })
})
