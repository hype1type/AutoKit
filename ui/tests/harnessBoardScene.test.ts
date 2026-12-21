import { describe, expect, it } from 'vitest'

import type { ConnectorRow, PinSetRow, SpliceRow, TreeDoc, TreeNodeRow, TreeSegmentRow, WireRow } from '../src/api/harness'
import { buildHarnessScene, cleanPositions, type HarnessSceneInput } from '../src/ui/harnessBoard/scene'

function connector(id: string, code: string): ConnectorRow {
  return {
    id,
    code,
    name: `接插件 ${code}`,
    deviceId: '',
    role: '',
    model: '',
    cavities: 2,
    mate: '',
    pinMap: '',
    sheets: [],
    remark: ''
  }
}

function pinSet(connectorId: string, pins: { no: string; signal?: string }[]): PinSetRow {
  return {
    connector: connectorId,
    configs: {
      标准: pins.map((pin) => ({
        no: pin.no,
        state: '已用',
        signal: pin.signal ?? '',
        code: '',
        desc: '',
        descSrc: '',
        kind: '',
        dir: '',
        currentMa: null,
        wire: 100,
        terminal: '',
        fuse: '',
        ground: '',
        remark: ''
      }))
    }
  }
}

function node(id: string, kind: string, connectorId = '', name = ''): TreeNodeRow {
  return { id, kind, connector: connectorId, name, remark: '', coord: '' }
}

function seg(id: string, from: string, to: string, lengthMm: number | null): TreeSegmentRow {
  return { id, from, to, lengthMm, lengthSrc: lengthMm === null ? '' : '实测', wrap: '' }
}

function wire(id: string, no: string, from: [string, string], to: [string, string], segments: string[] = []): WireRow {
  return {
    id,
    no,
    fromConnector: from[0],
    fromPin: from[1],
    fromNode: '',
    toConnector: to[0],
    toPin: to[1],
    toNode: '',
    wire: 75,
    color: '红',
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments,
    remark: ''
  }
}

function fixture(): HarnessSceneInput {
  const tree: TreeDoc = {
    nodes: [
      node('n-1', '接插件', 'c-1', '顶灯 1'),
      node('n-2', '分支点', '', '分支点 A'),
      node('n-3', '接插件', 'c-2', '尾灯 2'),
      node('n-4', '并接点', '', '并接点 466')
    ],
    segments: [
      seg('s-1', 'n-1', 'n-2', 420),
      seg('s-2', 'n-2', 'n-3', 880)
    ],
    problems: []
  }
  const splices: SpliceRow[] = [{ id: 'n-4', name: '466' }]
  const wires: WireRow[] = [
    wire('w-1', 'W0001', ['c-1', '1'], ['c-2', '1'], ['s-1', 's-2']),
    {
      ...wire('w-2', 'W0002', ['c-1', '2'], ['c-2', '2']),
      toConnector: '',
      toPin: '',
      toNode: 'n-4'
    }
  ]
  return {
    connectors: [connector('c-1', 'HX01'), connector('c-2', 'HX02')],
    pins: [pinSet('c-1', [{ no: '1', signal: '30' }, { no: '2', signal: '31' }]), pinSet('c-2', [{ no: '1', signal: '30' }, { no: '2', signal: '31' }])],
    wires,
    splices,
    tree
  }
}

describe('线束图公共画板场景', () => {
  it('把接插件 / 分支点 / 并接点 / 分支段翻成场景节点与路由边', () => {
    const scene = buildHarnessScene(fixture())
    expect(scene.nodes.map((n) => n.kind).sort()).toEqual(['branch', 'connector', 'connector', 'splice'])
    expect(scene.edges).toHaveLength(2)
    for (const edge of scene.edges) {
      expect(edge.points.length).toBeGreaterThanOrEqual(2)
      expect(edge.d).toMatch(/^M /)
      expect(edge.label).toContain('mm')
    }
    // 接插件卡片带孔位线号，并接点保留它连到的导线线号
    const first = scene.nodes.find((n) => n.connectorId === 'c-1')!
    expect(first.pins.map((p) => p.wireNo)).toEqual(['W0001', 'W0002'])
    const splice = scene.nodes.find((n) => n.kind === 'splice')!
    expect(splice.splice?.wires).toEqual(['W0002'])
    expect(scene.bounds.width).toBeGreaterThan(0)
    expect(scene.bounds.height).toBeGreaterThan(0)
  })

  it('手动坐标优先于自动布局，且不改变节点尺寸', () => {
    const input = fixture()
    const auto = buildHarnessScene(input)
    const key = auto.nodes.find((n) => n.connectorId === 'c-1')!.key
    const scene = buildHarnessScene(input, { positions: { [key]: { x: 500, y: 260 } } })
    const moved = scene.nodes.find((n) => n.key === key)!
    expect(moved.x).toBe(500)
    expect(moved.y).toBe(260)
    expect(moved.width).toBe(auto.nodes.find((n) => n.key === key)!.width)
    // 边仍然会绕过移动后的节点，路径随之改变
    expect(scene.edges.some((e) => e.points.some((p) => p.x !== 0 || p.y !== 0))).toBe(true)
  })

  it('分支范围只留子树节点；功能只看回路只留命中的接插件与通路上的分支点', () => {
    const input = fixture()
    const branch = buildHarnessScene(input, { scope: { kind: 'branch', segment: 's-2' } })
    expect(branch.nodes.map((n) => n.key)).toEqual(['n-3'])
    expect(branch.edges).toHaveLength(0)

    const feature = buildHarnessScene(input, { scope: { kind: 'feature', value: '30', only: true } })
    expect(feature.nodes.map((n) => n.key).sort()).toEqual(['n-1', 'n-2', 'n-3'])
    expect(feature.edges).toHaveLength(2)
    const pinHit = feature.nodes.find((n) => n.connectorId === 'c-1')!.pins.find((p) => p.no === '1')
    expect(pinHit?.hit).toBe(true)
  })

  it('不在走向树里的接插件也补成孤立节点，不丢数据', () => {
    const input = fixture()
    input.connectors.push(connector('c-9', 'HX09'))
    const scene = buildHarnessScene(input)
    expect(scene.nodes.some((n) => n.connectorId === 'c-9' && n.kind === 'connector')).toBe(true)
  })

  it('位置清洗只保留有限的数值坐标', () => {
    expect(cleanPositions({ a: { x: 1, y: 2 }, b: { x: '3', y: 4 }, c: null, d: { x: 1, y: Number.NaN } })).toEqual({
      a: { x: 1, y: 2 }
    })
  })
})