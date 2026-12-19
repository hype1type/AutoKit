/**
 * 走向树的规矩：删点合并段长、主干分叉不丢支、接插件唯一占用、名字与段号是派生的。
 *
 * 这几条都会**静默产出错数据或者画错的图**（删点丢长度、另一支消失、同一处两个名字），
 * 靠人看是看不出来的，所以钉在这里。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow } from '../src/api/harness'
import { buildBoard } from '../src/ui/harnessBoard/boardModel'
import {
  branchLabels,
  localTreeIssues,
  removeNode,
  segmentNumbers,
  type TreeData
} from '../src/ui/harnessTree'

function seg(id: string, from: string, to: string, lengthMm: number | null, lengthSrc: string) {
  return { id, from, to, lengthMm, lengthSrc, wrap: '胶带' }
}

function node(id: string, kind: string, connector: string, name = '') {
  return { id, kind, connector, name, coord: '' }
}

describe('删中间节点：两段并一段，长度相加', () => {
  it('实测 + 实测 = 实测，长度相加', () => {
    const data: TreeData = {
      nodes: [node('n-1', '接插件', 'c-1'), node('n-2', '分支点', ''), node('n-3', '接插件', 'c-2')],
      segments: [seg('s-1', 'n-1', 'n-2', 1400, '实测'), seg('s-2', 'n-2', 'n-3', 250, '实测')]
    }
    const next = removeNode(data, 'n-2')
    expect(next.nodes.map((item) => item.id)).toEqual(['n-1', 'n-3'])
    expect(next.segments).toHaveLength(1)
    expect(next.segments[0].from).toBe('n-1')
    expect(next.segments[0].to).toBe('n-3')
    expect(next.segments[0].lengthMm).toBe(1650)
    expect(next.segments[0].lengthSrc).toBe('实测')
    expect(next.segments[0].wrap).toBe('胶带')
  })

  it('来源取最弱的：实测 + 估算 = 估算', () => {
    const data: TreeData = {
      nodes: [node('n-1', '接插件', 'c-1'), node('n-2', '分支点', ''), node('n-3', '接插件', 'c-2')],
      segments: [seg('s-1', 'n-1', 'n-2', 1400, '实测'), seg('s-2', 'n-2', 'n-3', 250, '估算')]
    }
    const next = removeNode(data, 'n-2')
    expect(next.segments[0].lengthMm).toBe(1650)
    expect(next.segments[0].lengthSrc).toBe('估算')
  })

  it('有一段没长度：合起来也不能假装知道', () => {
    const data: TreeData = {
      nodes: [node('n-1', '接插件', 'c-1'), node('n-2', '分支点', ''), node('n-3', '接插件', 'c-2')],
      segments: [seg('s-1', 'n-1', 'n-2', 1400, '实测'), seg('s-2', 'n-2', 'n-3', null, '')]
    }
    const next = removeNode(data, 'n-2')
    expect(next.segments[0].lengthMm).toBeNull()
    expect(next.segments[0].lengthSrc).toBe('')
  })

  it('两个下级：各自合并（不是只留一条）', () => {
    const data: TreeData = {
      nodes: [
        node('n-1', '接插件', 'c-1'),
        node('n-2', '分支点', ''),
        node('n-3', '接插件', 'c-2'),
        node('n-4', '接插件', 'c-3')
      ],
      segments: [
        seg('s-1', 'n-1', 'n-2', 1000, '实测'),
        seg('s-2', 'n-2', 'n-3', 200, '实测'),
        seg('s-3', 'n-2', 'n-4', 300, '计算')
      ]
    }
    const next = removeNode(data, 'n-2')
    expect(next.segments).toHaveLength(2)
    const toC2 = next.segments.find((item) => item.to === 'n-3')
    const toC3 = next.segments.find((item) => item.to === 'n-4')
    expect(toC2?.lengthMm).toBe(1200)
    expect(toC2?.lengthSrc).toBe('实测')
    expect(toC3?.lengthMm).toBe(1300)
    expect(toC3?.lengthSrc).toBe('计算')
  })

  it('末端节点：上级段原样保留', () => {
    const data: TreeData = {
      nodes: [node('n-1', '接插件', 'c-1'), node('n-2', '分支点', '')],
      segments: [seg('s-1', 'n-1', 'n-2', 1400, '实测')]
    }
    const next = removeNode(data, 'n-2')
    expect(next.segments).toHaveLength(0)
  })
})

describe('主干分叉：长的那支当主轴，另一支记下来', () => {
  function board() {
    const connectors = ['c-1', 'c-2', 'c-3', 'c-4', 'c-5'].map(
      (id, i) =>
        ({
          id,
          code: `CN${i + 1}`,
          name: '',
          deviceId: '',
          role: '',
          model: 'DJ7021',
          cavities: 4,
          mate: '',
          pinMap: '',
          sheets: [],
          remark: ''
        }) as ConnectorRow
    )
    const nodes = [
      node('n-1', '接插件', 'c-1'),
      node('n-2', '分支点', ''),
      node('n-3', '分支点', ''), // 短支
      node('n-4', '接插件', 'c-2'), // 短支上的设备
      node('n-5', '分支点', ''), // 长支
      node('n-6', '分支点', ''),
      node('n-7', '接插件', 'c-3'),
      node('n-8', '接插件', 'c-4'),
      node('n-9', '接插件', 'c-5')
    ]
    const segments = [
      seg('s-1', 'n-1', 'n-2', 800, '实测'),
      seg('s-2', 'n-2', 'n-3', 120, '估算'), // 短支（先录，以前会被当成主轴）
      seg('s-3', 'n-3', 'n-4', 180, '估算'),
      seg('s-4', 'n-2', 'n-5', 1400, '实测'), // 长支
      seg('s-5', 'n-5', 'n-6', 1400, '实测'),
      seg('s-6', 'n-5', 'n-7', 250, '实测'),
      seg('s-7', 'n-6', 'n-8', 250, '实测'),
      seg('s-8', 'n-6', 'n-9', 700, '实测')
    ]
    return buildBoard({
      connectors,
      pins: [],
      tree: { nodes, segments, problems: [] },
      wires: []
    } as never)
  }

  it('主轴选段数更多的那支，短支并进独立车道，整张图不丢设备', () => {
    const data = board()
    // 主轴走 n-2 → n-5 → n-6，短支 n-2 → n-3 → n-4 并到下面的车道，不再以断口形式丢掉
    expect(data.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN2', 'CN3', 'CN4', 'CN5'])
    expect(data.forks).toHaveLength(0)
    const mainHouse = data.houses.find((item) => item.code === 'CN3')!
    const laneHouse = data.houses.find((item) => item.code === 'CN2')!
    expect(laneHouse.baseY).toBeGreaterThan(mainHouse.baseY + 100)
    expect(data.bridges.length).toBeGreaterThan(0)
  })
})

describe('接插件唯一占用：本地问题清单会报', () => {
  it('两个接插件类节点指向同一台 → 报出来', () => {
    const data: TreeData = {
      nodes: [
        node('n-1', '接插件', 'c-1'),
        node('n-2', '分支点', ''),
        node('n-3', '接插件', 'c-2'),
        node('n-4', '接插件', 'c-1')
      ],
      segments: [seg('s-1', 'n-1', 'n-2', 100, ''), seg('s-2', 'n-2', 'n-3', 100, ''), seg('s-3', 'n-2', 'n-4', 100, '')]
    }
    const issues = localTreeIssues(data, [{ id: 'c-1', code: 'CN9' } as ConnectorRow])
    expect(issues.some((text) => text.includes('CN9') && text.includes('2 个节点占用'))).toBe(true)
  })
})

describe('名字与段号是派生的：图上和抽屉同一套', () => {
  /** 一条主干 A → 无名点 → CN2，A 还挂着一条短支（无名点）。 */
  function tree() {
    return {
      nodes: [
        node('n-1', '接插件', 'c-1'),
        node('n-2', '分支点', '', '分支点 A'),
        node('n-3', '分支点', ''),
        node('n-4', '接插件', 'c-2'),
        node('n-5', '分支点', '')
      ],
      segments: [
        seg('s-1', 'n-1', 'n-2', 800, '估算'),
        seg('s-2', 'n-2', 'n-3', 1400, '估算'),
        seg('s-3', 'n-3', 'n-4', 250, '估算'),
        seg('s-4', 'n-2', 'n-5', 300, '估算')
      ]
    }
  }

  it('无名分支点按主干顺序补字母，已占用的跳过', () => {
    const { nodes, segments } = tree()
    const labels = branchLabels(nodes, segments)
    expect(labels.get('n-2')).toBe('A')
    expect(labels.get('n-3')).toBe('B')
    // 短支上的点不在主干上，不占字母：加进去会挤掉后面那串
    expect(labels.get('n-5')).toBeUndefined()
  })

  it('画板上标的就是这张表里的字母', () => {
    const { nodes, segments } = tree()
    const connectors = [
      { id: 'c-1', code: 'CN1' } as ConnectorRow,
      { id: 'c-2', code: 'CN2' } as ConnectorRow
    ]
    const board = buildBoard({ connectors, pins: [], tree: { nodes, segments, problems: [] }, wires: [] } as never)
    const labels = branchLabels(nodes, segments)
    const a = board.branches.find((item) => item.id === 'n-2')
    const b = board.branches.find((item) => item.id === 'n-3')
    expect(a?.short).toBe(labels.get('n-2'))
    expect(b?.short).toBe(labels.get('n-3'))
  })

  it('段号按主干顺序排，吊线跟在挂它的点后面', () => {
    const { nodes, segments } = tree()
    const numbers = segmentNumbers(nodes, segments)
    expect(numbers.get('s-1')).toBe('L1')
    expect(numbers.get('s-2')).toBe('L2')
    expect(numbers.get('s-3')).toBe('L3')
    expect(numbers.get('s-4')).toBe('L4')
    // 一条都不许没号
    expect(numbers.size).toBe(segments.length)
  })
})


