import { describe, expect, it } from 'vitest'

import type { TreeSegmentRow, TreeNodeRow } from '../src/api/harness'
import { layoutFlow } from '../src/ui/harnessTree'
import {
  estimateTextWidth,
  layoutRouteLabels,
  nodeFootprint,
  overlaps,
  routeFontMetrics,
  routeNodeLabelWidth
} from '../src/ui/routeLabels'

function node(id: string, kind = '分支点', name = ''): TreeNodeRow {
  return { id, kind, connector: '', name, coord: '' }
}

function segment(from: string, to: string, lengthMm = 300, dir = ''): TreeSegmentRow {
  return { id: `${from}-${to}`, from, to, lengthMm, lengthSrc: '估算', wrap: '', dir }
}

function denseFixture() {
  const nodes = [
    node('r', '接插件', 'HX-0101.C01'),
    node('c', '分支点', '分支点 C'),
    node('b', '分支点', '主干 B'),
    node('b1', '接插件', 'HX-0101.C09'),
    node('c01', '接插件', 'HX-0101.C02'),
    node('c02', '接插件', 'HX-0101.C03'),
    node('c03', '接插件', 'HX-0101.C04'),
    node('c04', '接插件', 'HX-0101.C05')
  ]
  const segments = [
    segment('r', 'c', 350, '右'),
    segment('c', 'b', 459),
    segment('b', 'b1', 600),
    segment('c', 'c01', 160, '下'),
    segment('c', 'c02', 160, '下'),
    segment('c', 'c03', 160, '下'),
    segment('c', 'c04', 160, '下')
  ]
  const text = new Map<string, { title: string; sub: string }>()
  for (const n of nodes) {
    if (n.kind === '接插件') {
      text.set(n.id, { title: n.name, sub: 'TYCO-AMP-1749820-9-双排防水' })
    } else {
      text.set(n.id, { title: n.id === 'c' ? 'C' : 'B', sub: n.id })
    }
  }
  return { nodes, segments, text }
}

function compute(touch: boolean, splices: { id: string; name: string; anchor: string }[] = []) {
  const { nodes, segments, text } = denseFixture()
  const metrics = routeFontMetrics(touch)
  const layout = layoutFlow(nodes, segments, {
    scale: touch ? 1.2 : 1,
    nodeWidth: (id) => routeNodeLabelWidth(text.get(id)?.title ?? '', text.get(id)?.sub ?? '', metrics),
    edgeWidth: (seg) => estimateTextWidth(`L1 ${Math.round(seg.lengthMm ?? 0)}`, metrics.edgeFont, true)
  })
  const labels = layoutRouteLabels({
    layout,
    nodeText: (id) => text.get(id) ?? { title: id, sub: '' },
    edgeText: (edge) => {
      const index = segments.findIndex((item) => item.id === edge.id) + 1
      return `L${index} ${Math.round(edge.lengthMm ?? 0)}`
    },
    touch,
    splices
  })
  return { layout, labels }
}

describe('routeLabels（走向图文字度量与避让）', () => {
  it('文字宽度按字号和全角/半角区分', () => {
    expect(estimateTextWidth('HX-0101', 10)).toBeGreaterThan(estimateTextWidth('HX', 10))
    expect(estimateTextWidth('分支点 C', 10)).toBeGreaterThan(estimateTextWidth('AB C', 10))
    expect(estimateTextWidth('HX-0101', 12)).toBeGreaterThan(estimateTextWidth('HX-0101', 10))
  })

  it('把节点文字宽度交给 layoutFlow 后，同侧多支的档位会跟着撑开', () => {
    const { nodes, segments, text } = denseFixture()
    const metrics = routeFontMetrics(false)
    const layout = layoutFlow(nodes, segments, {
      nodeWidth: (id) => routeNodeLabelWidth(text.get(id)?.title ?? '', text.get(id)?.sub ?? '', metrics)
    })
    const c01 = layout.nodes.find((item) => item.id === 'c01')!
    const c04 = layout.nodes.find((item) => item.id === 'c04')!
    // 四支同侧吊件中心距至少容得下一台接插件的长型号，不能挤成同一条线
    expect(Math.abs(c01.x - c04.x)).toBeGreaterThan(150)
    const boxes = layout.nodes.map((item) => {
      const t = text.get(item.id) ?? { title: item.id, sub: '' }
      return nodeFootprint(item.id, item.x, item.y, t.title, t.sub, metrics).box
    })
    // 节点之间不互相压住（至少密集的同侧四支与主干点之间）
    for (let i = 0; i < boxes.length; i += 1) {
      for (let j = i + 1; j < boxes.length; j += 1) {
        expect(overlaps(boxes[i], boxes[j]), `${layout.nodes[i].id}/${layout.nodes[j].id}`).toBe(false)
      }
    }
  })

  it('桌面与触屏：段标签都不压节点、不压其他段标签', () => {
    for (const touch of [false, true]) {
      const { layout, labels } = compute(touch)
      const nodes = [...labels.nodeBoxes.values()]
      const placed = [...labels.edges.values()]
      expect(placed).toHaveLength(layout.edges.length)
      for (let i = 0; i < placed.length; i += 1) {
        for (const box of nodes) {
          expect(overlaps(placed[i].box, box), `edge ${placed[i].id} vs node`).toBe(false)
        }
        for (let j = i + 1; j < placed.length; j += 1) {
          expect(overlaps(placed[i].box, placed[j].box), `${placed[i].id}/${placed[j].id}`).toBe(false)
        }
      }
    }
  })

  it('并接点按锚点只读叠加：多个并接点错开，且不压节点和段标签', () => {
    const splices = [
      { id: 'n-101', name: '466', anchor: 'c' },
      { id: 'n-102', name: '467', anchor: 'c' },
      { id: 'n-103', name: '468', anchor: 'c' },
      { id: 'n-104', name: '定位不到', anchor: 'missing' }
    ]
    const { layout, labels } = compute(false, splices)
    expect(labels.splices).toHaveLength(3)
    const anchor = layout.nodes.find((item) => item.id === 'c')!
    const occupied = [
      ...labels.nodeBoxes.values(),
      ...[...labels.edges.values()].map((item) => item.box)
    ]
    for (let i = 0; i < labels.splices.length; i += 1) {
      const item = labels.splices[i]
      expect(item.anchorX).toBe(anchor.x)
      expect(item.anchorY).toBe(anchor.y)
      expect(item.text).toContain('并 ')
      for (const box of occupied) {
        expect(overlaps(item.box, box), `splice ${item.id}`).toBe(false)
      }
      for (let j = i + 1; j < labels.splices.length; j += 1) {
        expect(overlaps(item.box, labels.splices[j].box), `${item.id}/${labels.splices[j].id}`).toBe(false)
      }
    }
  })
})
