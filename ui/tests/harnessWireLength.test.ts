/**
 * 走向长度建议：路径求和 + 余量、缺段/并接点/同节点边界，以及不覆盖实测/估算的写入规则。
 */
import { describe, expect, it } from 'vitest'

import type { SpliceRow, TreeDoc, WireRow } from '../src/api/harness'
import { emptyWire, lengthIssues } from '../src/ui/harnessWire'
import {
  applyWireLength,
  buildSpliceAnchors,
  buildWireLengthContext,
  canApplyWireLength,
  estimateWireLength,
  isWireLengthStale,
  normalizeAllowanceMm
} from '../src/ui/harnessWireLength'

const tree: TreeDoc = {
  nodes: [
    { id: 'n1', kind: '接插件', connector: 'c1', name: 'X01', coord: '' },
    { id: 'n2', kind: '分支点', connector: '', name: 'P1', coord: '' },
    { id: 'n3', kind: '接插件', connector: 'c2', name: 'X02', coord: '' },
    { id: 'n4', kind: '接插件', connector: 'c3', name: 'X03', coord: '' }
  ],
  segments: [
    { id: 's1', from: 'n1', to: 'n2', lengthMm: 1000, lengthSrc: '计算', wrap: '' },
    { id: 's2', from: 'n2', to: 'n3', lengthMm: 500, lengthSrc: '计算', wrap: '' },
    { id: 's3', from: 'n2', to: 'n4', lengthMm: 300, lengthSrc: '计算', wrap: '' }
  ],
  problems: []
}

function wireBetween(fromConnector: string, toConnector: string, extra: Partial<WireRow> = {}): WireRow {
  return {
    ...emptyWire(),
    no: 'W01',
    fromConnector,
    fromPin: '1',
    toConnector,
    toPin: '1',
    ...extra
  }
}

function spliceWire(fromNode: string, toConnector: string): WireRow {
  return {
    ...emptyWire(),
    no: 'WS',
    fromNode,
    toConnector,
    toPin: '1'
  }
}

const splices: SpliceRow[] = [{ id: 'j1', name: 'J1' }]

function spliceFixture(): WireRow[] {
  return [
    spliceWire('j1', 'c2'),
    spliceWire('j1', 'c3'),
    {
      ...emptyWire(),
      no: 'WIN',
      fromConnector: 'c1',
      fromPin: '1',
      toNode: 'j1'
    }
  ]
}

describe('走向长度建议', () => {
  it('按唯一路径累加分支段长度，再加每根余量', () => {
    const wires = [wireBetween('c1', 'c2')]
    const ctx = buildWireLengthContext(tree, wires, [])
    const est = estimateWireLength(wires[0], ctx, 100)
    expect(est).toMatchObject({
      status: 'ok',
      pathMm: 1500,
      allowanceMm: 100,
      suggestedMm: 1600,
      segIds: ['s1', 's2'],
      missingSegIds: []
    })
  })

  it('任一段缺长度就只报缺哪几段，不拿 0 顶替', () => {
    const broken: TreeDoc = {
      ...tree,
      segments: tree.segments.map((seg) => (seg.id === 's2' ? { ...seg, lengthMm: null } : seg))
    }
    const wires = [wireBetween('c1', 'c2')]
    const ctx = buildWireLengthContext(broken, wires, [])
    const est = estimateWireLength(wires[0], ctx, 100)
    expect(est.status).toBe('incomplete')
    expect(est.pathMm).toBeNull()
    expect(est.suggestedMm).toBeNull()
    expect(est.missingSegIds).toEqual(['s2'])
  })

  it('同一节点 / 外部端点 / 没有走向树 / 不连通都给出明确状态', () => {
    const same = wireBetween('c1', 'c1')
    const external = { ...emptyWire(), fromConnector: 'c1', fromPin: '1', toNode: 'gnd:gp-1' }
    const wires = [same, external]
    const ctx = buildWireLengthContext(tree, wires, [])
    expect(estimateWireLength(same, ctx).status).toBe('same-node')
    expect(estimateWireLength(external, ctx).status).toBe('unmapped')
    expect(estimateWireLength(same, null).status).toBe('missing-tree')

    const split: TreeDoc = {
      ...tree,
      nodes: [...tree.nodes, { id: 'n9', kind: '接插件', connector: 'c9', name: 'X09', coord: '' }]
    }
    const separate = wireBetween('c1', 'c9')
    const splitCtx = buildWireLengthContext(split, [separate], [])
    expect(estimateWireLength(separate, splitCtx).status).toBe('no-route')
  })

  it('并接点按出线端的共同祖先定位，进线按到锚点的路径算长度', () => {
    const wires = spliceFixture()
    const anchors = buildSpliceAnchors(tree, wires, splices)
    expect(anchors.get('j1')).toBe('n2')
    // 不传 splices 时（长度校验旧入口）也能从非树节点端点反推出同一个锚点
    expect(buildSpliceAnchors(tree, wires).get('j1')).toBe('n2')

    const ctx = buildWireLengthContext(tree, wires, splices)
    const est = estimateWireLength(wires[2], ctx, 0)
    expect(est).toMatchObject({ status: 'ok', pathMm: 1000, suggestedMm: 1000, segIds: ['s1'] })
  })

  it('并接点定位后，旧的 lengthIssues 也能校验经过并接点的导线是否短于路径', () => {
    const wires = spliceFixture()
    wires[2].lengthMm = 500
    wires[2].lengthSrc = '实测'
    const issues = lengthIssues(wires, tree)
    expect(issues.some((text) => text.includes('WIN') && text.includes('1000mm'))).toBe(true)
  })

  it('写入规则：空白或「计算」可写，实测/估算/手填未标来源不覆盖，过期会标记', () => {
    const wires = [wireBetween('c1', 'c2')]
    const ctx = buildWireLengthContext(tree, wires, [])
    const est = estimateWireLength(wires[0], ctx, 100)

    const blank = wireBetween('c1', 'c2')
    expect(canApplyWireLength(blank, est)).toBe(true)
    expect(applyWireLength(blank, est)).toBe(true)
    expect(blank.lengthMm).toBe(1600)
    expect(blank.lengthSrc).toBe('计算')
    expect(canApplyWireLength(blank, est)).toBe(false)
    expect(isWireLengthStale(blank, est)).toBe(false)

    const oldComputed = wireBetween('c1', 'c2', { lengthMm: 1500, lengthSrc: '计算' })
    expect(isWireLengthStale(oldComputed, est)).toBe(true)
    expect(applyWireLength(oldComputed, est)).toBe(true)
    expect(oldComputed.lengthMm).toBe(1600)
    expect(isWireLengthStale(oldComputed, est)).toBe(false)

    for (const locked of [
      wireBetween('c1', 'c2', { lengthMm: 999, lengthSrc: '实测' }),
      wireBetween('c1', 'c2', { lengthMm: 999, lengthSrc: '估算' }),
      wireBetween('c1', 'c2', { lengthMm: 999, lengthSrc: '' })
    ]) {
      expect(canApplyWireLength(locked, est)).toBe(false)
      expect(applyWireLength(locked, est)).toBe(false)
      expect(locked.lengthMm).toBe(999)
    }
  })

  it('余量归一化为非负整数，非法输入归 0', () => {
    expect(normalizeAllowanceMm(100.4)).toBe(100)
    expect(normalizeAllowanceMm('80')).toBe(80)
    expect(normalizeAllowanceMm(-5)).toBe(0)
    expect(normalizeAllowanceMm('abc')).toBe(0)
    expect(normalizeAllowanceMm('')).toBe(0)
  })
})
