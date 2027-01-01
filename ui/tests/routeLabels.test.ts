import { describe, expect, it } from 'vitest'

import type { TreeSegmentRow, TreeNodeRow } from '../src/api/harness'
import { layoutFlow } from '../src/ui/harnessTree'
import {
  estimateTextWidth,
  layoutRouteLabels,
  nodeFootprint,
  overlaps,
  polylineBendCount,
  polylineIntersectsRect,
  routeEdgePolyline,
  routeFlowPolylines,
  routeFontMetrics,
  routeNodeLabelHeight,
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
    nodeLabelHeight: routeNodeLabelHeight(metrics),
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

function linesOf(layout: ReturnType<typeof layoutFlow>) {
  const polylines = routeFlowPolylines(layout.nodes, layout.edges)
  return layout.edges.map((edge) => polylines.get(edge.id)!).filter(Boolean)
}

/** 两条线段是否共线且重叠（交叉不算，只有压在同一根线上才算重合）。 */
function collinearOverlap(
  a: { x: number; y: number },
  b: { x: number; y: number },
  c: { x: number; y: number },
  d: { x: number; y: number }
): boolean {
  const aHorizontal = Math.abs(a.y - b.y) < 0.5
  const cHorizontal = Math.abs(c.y - d.y) < 0.5
  if (aHorizontal && cHorizontal && Math.abs(a.y - c.y) < 0.5) {
    const lo = Math.min(a.x, b.x)
    const hi = Math.max(a.x, b.x)
    const lo2 = Math.min(c.x, d.x)
    const hi2 = Math.max(c.x, d.x)
    return Math.min(hi, hi2) - Math.max(lo, lo2) > 0.5
  }
  const aVertical = Math.abs(a.x - b.x) < 0.5
  const cVertical = Math.abs(c.x - d.x) < 0.5
  if (aVertical && cVertical && Math.abs(a.x - c.x) < 0.5) {
    const lo = Math.min(a.y, b.y)
    const hi = Math.max(a.y, b.y)
    const lo2 = Math.min(c.y, d.y)
    const hi2 = Math.max(c.y, d.y)
    return Math.min(hi, hi2) - Math.max(lo, lo2) > 0.5
  }
  return false
}

function hasCollinearOverlap(pointsA: { x: number; y: number }[], pointsB: { x: number; y: number }[]) {
  for (let i = 0; i + 1 < pointsA.length; i += 1) {
    for (let j = 0; j + 1 < pointsB.length; j += 1) {
      if (collinearOverlap(pointsA[i], pointsA[i + 1], pointsB[j], pointsB[j + 1])) return true
    }
  }
  return false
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
      nodeWidth: (id) => routeNodeLabelWidth(text.get(id)?.title ?? '', text.get(id)?.sub ?? '', metrics),
      nodeLabelHeight: routeNodeLabelHeight(metrics)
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

  it('桌面与触屏：段标签都不压节点、不压其他段标签，也不与任何走线相交', () => {
    for (const touch of [false, true]) {
      const { layout, labels } = compute(touch)
      const lines = linesOf(layout)
      const nodeBoxes = [...labels.nodeBoxes.values()]
      const nodeTextBoxes = [...labels.nodeLabels.values()].map((item) => item.box)
      // 节点文字之间不能互相压住，文字框（不含标记圆）也不能被线段穿过
      for (let i = 0; i < nodeTextBoxes.length; i += 1) {
        const box = nodeTextBoxes[i]
        expect(box.x >= 0 && box.y >= 0 && box.x + box.w <= layout.width && box.y + box.h <= layout.height, `node text ${i} 出画布`).toBe(true)
        for (let l = 0; l < lines.length; l += 1) {
          expect(polylineIntersectsRect(lines[l], nodeTextBoxes[i]), `node text ${i} vs line ${l}`).toBe(false)
        }
        for (let j = i + 1; j < nodeTextBoxes.length; j += 1) {
          expect(overlaps(nodeTextBoxes[i], nodeTextBoxes[j]), `node text ${i}/${j}`).toBe(false)
        }
      }
      const placed = [...labels.edges.values()]
      expect(placed).toHaveLength(layout.edges.length)
      for (let i = 0; i < placed.length; i += 1) {
        for (const box of nodeBoxes) {
          expect(overlaps(placed[i].box, box), `edge ${placed[i].id} vs node`).toBe(false)
        }
        for (let l = 0; l < lines.length; l += 1) {
          expect(
            polylineIntersectsRect(lines[l], placed[i].box),
            `edge ${placed[i].id} vs line ${l}`
          ).toBe(false)
        }
        for (let j = i + 1; j < placed.length; j += 1) {
          expect(overlaps(placed[i].box, placed[j].box), `${placed[i].id}/${placed[j].id}`).toBe(false)
        }
      }
    }
  })

  it('并接点按锚点只读叠加：多个并接点错开，且不压节点、段标签和走线', () => {
    const splices = [
      { id: 'n-101', name: '466', anchor: 'c' },
      { id: 'n-102', name: '467', anchor: 'c' },
      { id: 'n-103', name: '468', anchor: 'c' },
      { id: 'n-104', name: '定位不到', anchor: 'missing' }
    ]
    const { layout, labels } = compute(false, splices)
    const lines = linesOf(layout)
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
      for (let l = 0; l < lines.length; l += 1) {
        expect(polylineIntersectsRect(lines[l], item.box), `splice ${item.id} vs line ${l}`).toBe(false)
      }
      for (let j = i + 1; j < labels.splices.length; j += 1) {
        expect(overlaps(item.box, labels.splices[j].box), `${item.id}/${labels.splices[j].id}`).toBe(false)
      }
    }
  })

  it('同一分支点分出的多支侧枝不共线重合，各自从节点不同扇点出线且不压水平主干', () => {
    const { layout } = compute(false)
    const polylines = routeFlowPolylines(layout.nodes, layout.edges)
    const lines = layout.edges.map((edge) => ({ id: edge.id, points: polylines.get(edge.id)! }))
    for (let i = 0; i < lines.length; i += 1) {
      for (let j = i + 1; j < lines.length; j += 1) {
        expect(
          hasCollinearOverlap(lines[i].points, lines[j].points),
          `${lines[i].id} / ${lines[j].id} 共线重合`
        ).toBe(false)
      }
    }
    const hub = layout.nodes.find((item) => item.id === 'c')!
    const side = layout.edges.filter((edge) => edge.from === 'c' && edge.id !== 'c-b')
    expect(side).toHaveLength(4)
    const starts = side.map((edge) => polylines.get(edge.id)![0].x)
    expect(new Set(starts.map((x) => Math.round(x * 10))).size).toBe(side.length)
    for (const edge of side) {
      const points = polylines.get(edge.id)!
      for (let i = 0; i + 1 < points.length; i += 1) {
        const a = points[i]
        const b = points[i + 1]
        const horizontal = Math.abs(a.y - b.y) < 0.5
        if (horizontal) expect(Math.abs(a.y - hub.y) > 1).toBe(true)
        expect(Math.abs(a.x - b.x) < 0.5 || horizontal).toBe(true)
      }
      expect(polylineBendCount(points)).toBeLessThanOrEqual(2)
    }
  })

  it('两个同向「下」分支分居父节点左右时，横向跑道也不共线重叠', () => {
    const nodes = [
      node('root', '分支点', 'A'),
      node('left', '接插件', 'HX-0101.C01'),
      node('right', '接插件', 'HX-0101.C02')
    ]
    const segments = [
      segment('root', 'left', 160, '下'),
      segment('root', 'right', 160, '下')
    ]
    const layout = layoutFlow(nodes, segments)
    const polylines = routeFlowPolylines(layout.nodes, layout.edges)
    const lines = layout.edges.map((edge) => ({ id: edge.id, points: polylines.get(edge.id)! }))
    expect(lines).toHaveLength(2)
    expect(hasCollinearOverlap(lines[0].points, lines[1].points)).toBe(false)
    // 两支从父节点分出的横向折线段不能落在同一水平线上
    const bends = lines.map((item) => {
      const points = item.points
      for (let i = 0; i + 1 < points.length; i += 1) {
        if (Math.abs(points[i].y - points[i + 1].y) < 0.5 && Math.abs(points[i].x - points[i + 1].x) > 0.5) {
          return points[i].y
        }
      }
      return NaN
    })
    expect(Number.isFinite(bends[0])).toBe(true)
    expect(Number.isFinite(bends[1])).toBe(true)
    expect(Math.abs(bends[0] - bends[1])).toBeGreaterThan(0.5)
  })

  it('走向折线严格正交：错位分支先竖颈后横折，最多两个拐弯，没有斜线段、不走回头路', () => {
    const from = { x: 100, y: 100 }
    const cases: { to: { x: number; y: number }; dir: string }[] = [
      { to: { x: 240, y: 190 }, dir: '' },
      { to: { x: 260, y: 160 }, dir: '右' },
      { to: { x: 240, y: 106 }, dir: '' },
      { to: { x: 240, y: 115 }, dir: '' },
      { to: { x: 240, y: 85 }, dir: '' },
      { to: { x: 103, y: 160 }, dir: '右' },
      { to: { x: 100, y: 240 }, dir: '' }
    ]
    for (const item of cases) {
      const points = routeEdgePolyline(from, item.to, item.dir)
      expect(points.length).toBeGreaterThanOrEqual(2)
      let previous: { x: number; y: number } | null = null
      for (let i = 0; i + 1 < points.length; i += 1) {
        const a = points[i]
        const b = points[i + 1]
        expect(Math.abs(a.x - b.x) < 0.5 || Math.abs(a.y - b.y) < 0.5).toBe(true)
        if (previous !== null) {
          const vx = a.x - previous.x
          const vy = a.y - previous.y
          const wx = b.x - a.x
          const wy = b.y - a.y
          // 同一轴上的连续两段不能反向折回（掉头）
          expect(vx * wx + vy * wy, `backtrack at ${i}`).toBeGreaterThanOrEqual(-0.001)
        }
        previous = a
      }
      expect(polylineBendCount(points)).toBeLessThanOrEqual(2)
    }
  })
})
