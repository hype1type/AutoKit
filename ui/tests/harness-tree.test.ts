/**
 * 临时验证（跑完就删）：删点合并段长、主干分叉不丢支、接插件重复占用。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow } from '../src/api/harness'
import { buildBoard } from '../src/ui/harnessBoard/boardModel'
import { localTreeIssues, removeNode, type TreeData } from '../src/ui/harnessTree'

function seg(id: string, from: string, to: string, lengthMm: number | null, lengthSrc: string) {
  return { id, from, to, lengthMm, lengthSrc, wrap: '胶带' }
}

function node(id: string, kind: string, connector: string) {
  return { id, kind, connector, name: '', coord: '' }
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

  it('主轴选段数更多的那支，短支进 forks 而不是消失', () => {
    const data = board()
    // 主轴走 n-2 → n-5 → n-6，图上应该有 CN1、CN3、CN4、CN5（CN2 属于短支，画不下）
    expect(data.houses.map((item) => item.code).sort()).toEqual(['CN1', 'CN3', 'CN4', 'CN5'])
    expect(data.forks).toHaveLength(1)
    expect(data.forks[0].label).toContain('另 1 支')
    expect(data.forks[0].label).toContain('2 段')
    expect(data.forks[0].label).toContain('1 台')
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


