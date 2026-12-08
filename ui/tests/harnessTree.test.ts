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
  NODE_H,
  NODE_W,
  STEP_X,
  STEP_Y,
  clipText,
  layoutTree,
  nodeLines,
  segmentLabel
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
    deviceId: '',
    role: '插座',
    model: 'DJ7021-6.3-21',
    cavities: 2,
    mate: '',
    pinMap: '',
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
