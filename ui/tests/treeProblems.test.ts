/**
 * 走向画布问题条目：结构化目标 + 去重。
 */
import { describe, expect, it } from 'vitest'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../src/api/harness'
import { branchPointProblemItems, branchPointWarnings } from '../src/ui/nodeModule'
import { localTreeIssueItems, localTreeIssues } from '../src/ui/harnessTree'
import { dedupeTreeProblems } from '../src/ui/treeProblems'

const CONNECTOR = {
  id: 'c-1',
  code: 'CN1',
  name: '主插头',
  model: 'X-2',
  cavities: 2
} as unknown as ConnectorRow

function node(id: string, kind: string, extra: Partial<TreeNodeRow> = {}): TreeNodeRow {
  return { id, kind, connector: '', name: '', remark: '', coord: '', ...extra }
}

function segment(id: string, from: string, to: string): TreeSegmentRow {
  return { id, from, to, lengthMm: 100, lengthSrc: '实测', wrap: '' }
}

describe('treeProblems 去重', () => {
  it('同一文案只留一条，并优先保留带定位目标的', () => {
    const out = dedupeTreeProblems([
      { text: ' 同样的问题 ' },
      { text: '同样的问题', target: { kind: 'node', id: 'n-0001' } },
      { text: '' }
    ])
    expect(out).toEqual([
      { text: '同样的问题', target: { kind: 'node', id: 'n-0001' } }
    ])
  })
})

describe('分支点问题带目标节点', () => {
  it('一进一出、空分支点都指向对应节点，同时保留旧文案 API', () => {
    const nodes = [
      node('n-0001', '接插件', { connector: 'c-1' }),
      node('n-0002', '分支点'),
      node('n-0003', '过孔'),
      node('n-0004', '分支点')
    ]
    const segments = [
      segment('s-0001', 'n-0001', 'n-0002'),
      segment('s-0002', 'n-0002', 'n-0003'),
      segment('s-0003', 'n-0003', 'n-0004')
    ]
    const items = branchPointProblemItems(nodes, segments, [CONNECTOR])
    expect(items.map((item) => item.target)).toEqual([
      { kind: 'node', id: 'n-0002' },
      { kind: 'node', id: 'n-0004' }
    ])
    expect(branchPointWarnings(nodes, segments, [CONNECTOR])).toEqual(items.map((item) => item.text))
  })
})

describe('本地走向问题带目标节点', () => {
  it('多起点指向第一个根，孤立节点指向自己', () => {
    const nodes = [
      node('n-0001', '接插件', { connector: 'c-1' }),
      node('n-0002', '过孔'),
      node('n-0003', '固定点'),
      node('n-0004', '过孔')
    ]
    const segments = [segment('s-0001', 'n-0001', 'n-0002')]
    const items = localTreeIssueItems({ nodes, segments }, [CONNECTOR])
    const multiRoot = items.find((item) => item.text.includes('个起点'))
    expect(multiRoot?.target).toEqual({ kind: 'node', id: 'n-0001' })
    const lonely = items.filter((item) => item.text.includes('孤立节点'))
    expect(lonely.map((item) => item.target)).toEqual([
      { kind: 'node', id: 'n-0003' },
      { kind: 'node', id: 'n-0004' }
    ])
    expect(localTreeIssues({ nodes, segments }, [CONNECTOR])).toEqual(items.map((item) => item.text))
  })

  it('一台接插件被多个节点占用时指向第一个占用节点', () => {
    const nodes = [
      node('n-0001', '接插件', { connector: 'c-1' }),
      node('n-0002', '接插件', { connector: 'c-1' })
    ]
    const items = localTreeIssueItems({ nodes, segments: [] }, [CONNECTOR])
    const dup = items.find((item) => item.text.includes('被 2 个节点占用'))
    expect(dup?.target).toEqual({ kind: 'node', id: 'n-0001' })
  })
})
