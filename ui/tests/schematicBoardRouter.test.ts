import { mount } from '@vue/test-utils'
import { describe, expect, it } from 'vitest'

import SchematicBoardEdge from '../src/components/schematic/SchematicBoardEdge.vue'
import SchematicBoardNode from '../src/components/schematic/SchematicBoardNode.vue'
import type { BoardNode } from '../src/ui/schematicBoard'
import type { RenderedBoardEdge } from '../src/ui/schematicBoardLayout'
import { routeEdges, type EdgeInput, type RoutedSegment } from '../src/ui/schematicBoardRouter'
import { pathTouchesBoxes } from '../src/ui/orthoRoute'
import { spliceBusHeight } from '../src/ui/schematicBoardSplice'
import { wireLabelSize } from '../src/ui/wireAnnotation'
import { schematicPalette } from '../src/ui/schematicStyle'

function node(
  key: string,
  kind: BoardNode['kind'],
  _x: number,
  _y: number,
  width: number,
  height: number
): BoardNode {
  return {
    key,
    kind,
    id: key,
    code: key,
    name: key,
    sub: '',
    width,
    height,
    rows: [
      { pin: '1', signal: 'S1', desc: '', kind: '', fuse: '', ground: '' },
      { pin: '2', signal: 'S2', desc: '', kind: '', fuse: '', ground: '' }
    ],
    rating: '',
    detail: '',
    order: 0
  }
}

function wire(
  id: string,
  from: EdgeInput['from'],
  to: EdgeInput['to']
): EdgeInput {
  return {
    key: `wire:${id}`,
    kind: 'wire',
    wireId: id,
    from,
    to,
    no: id,
    label: id,
    color: ''
  }
}

/** 2 孔接插件高度：40 + 2×22 + 10 = 94，孔 1 中心在 y+51、孔 2 在 y+73。 */
const CONN_H = 94

describe('原理图走线器', () => {
  it('from→to 方向反过来时，在两端之间走竖通道，不绕整张图外圈', () => {
    const a = node('conn:a', 'connector', 64, 112, 236, CONN_H)
    const b = node('conn:b', 'connector', 386, 112, 236, CONN_H)
    const [edge] = routeEdges(
      [wire('w1', { nodeKey: 'conn:b', pin: '2' }, { nodeKey: 'conn:a', pin: '1' })],
      { 'conn:a': { x: 64, y: 112 }, 'conn:b': { x: 386, y: 112 } },
      new Map([['conn:a', a], ['conn:b', b]])
    )
    expect(edge.points[0]).toEqual({ x: 386, y: 185 })
    expect(edge.points[edge.points.length - 1]).toEqual({ x: 300, y: 163 })
    expect(edge.points.every((pt) => pt.y >= 160 && pt.y <= 190)).toBe(true)
    expect(edge.points.some((pt) => pt.x > 300 && pt.x < 386)).toBe(true)
    const firstRun = Math.hypot(edge.points[1].x - edge.points[0].x, edge.points[1].y - edge.points[0].y)
    expect(firstRun).toBeGreaterThanOrEqual(40)
    expect(edge.d).toContain('Q ')
  })

  it('同列同侧锚点贴着列外侧走，不再绕到画布顶部/底部', () => {
    const a = node('conn:a', 'connector', 64, 112, 236, CONN_H)
    const b = node('conn:b', 'connector', 64, 280, 236, CONN_H)
    const [edge] = routeEdges(
      [wire('w1', { nodeKey: 'conn:a', pin: '2' }, { nodeKey: 'conn:b', pin: '1' })],
      { 'conn:a': { x: 64, y: 112 }, 'conn:b': { x: 64, y: 280 } },
      new Map([['conn:a', a], ['conn:b', b]])
    )
    expect(edge.points.some((pt) => Math.abs(pt.x - 344) < 0.5)).toBe(true)
    expect(edge.points.every((pt) => pt.y >= 185 && pt.y <= 331)).toBe(true)
    expect(edge.points[1].x - edge.points[0].x).toBeGreaterThanOrEqual(44)
  })

  it('接到搭铁点顶部时，最后一段必须竖着进入，不能横贴顶边', () => {
    const a = node('conn:a', 'connector', 64, 112, 236, CONN_H)
    const g = node('ground:g', 'ground', 386, 400, 144, 74)
    const [edge] = routeEdges(
      [wire('w1', { nodeKey: 'conn:a', pin: '1' }, { nodeKey: 'ground:g' })],
      { 'conn:a': { x: 64, y: 112 }, 'ground:g': { x: 386, y: 400 } },
      new Map([['conn:a', a], ['ground:g', g]])
    )
    const last = edge.points[edge.points.length - 1]
    const prev = edge.points[edge.points.length - 2]
    expect(last).toEqual({ x: 458, y: 400 })
    expect(prev.x).toBe(last.x)
    expect(prev.y).toBe(374)
  })

  it('两个搭铁点之间从节点上方横连，不从顶边横穿', () => {
    const g1 = node('ground:g1', 'ground', 64, 400, 144, 74)
    const g2 = node('ground:g2', 'ground', 386, 400, 144, 74)
    const [edge] = routeEdges(
      [wire('w1', { nodeKey: 'ground:g1' }, { nodeKey: 'ground:g2' })],
      { 'ground:g1': { x: 64, y: 400 }, 'ground:g2': { x: 386, y: 400 } },
      new Map([['ground:g1', g1], ['ground:g2', g2]])
    )
    expect(edge.points[0]).toEqual({ x: 136, y: 400 })
    expect(edge.points[edge.points.length - 1]).toEqual({ x: 458, y: 400 })
    expect(edge.points.slice(1, -1).every((pt) => pt.y === 374)).toBe(true)
  })

  it('跨列直连被中间元件挡住时，绕到元件上方/下方，不从节点身上穿过去', () => {
    const a = node('conn:a', 'connector', 64, 112, 236, CONN_H)
    const mid = node('conn:mid', 'connector', 386, 112, 236, CONN_H)
    const b = node('conn:b', 'connector', 708, 112, 236, CONN_H)
    const [edge] = routeEdges(
      [wire('w1', { nodeKey: 'conn:a', pin: '1' }, { nodeKey: 'conn:b', pin: '1' })],
      {
        'conn:a': { x: 64, y: 112 },
        'conn:mid': { x: 386, y: 112 },
        'conn:b': { x: 708, y: 112 }
      },
      new Map([['conn:a', a], ['conn:mid', mid], ['conn:b', b]])
    )
    expect(edge.points.length).toBeGreaterThanOrEqual(5)
    for (let i = 0; i + 1 < edge.points.length; i++) {
      const p = edge.points[i]
      const q = edge.points[i + 1]
      const crossesMid =
        Math.max(p.x, q.x) > 387 &&
        Math.min(p.x, q.x) < 621 &&
        Math.max(p.y, q.y) > 113 &&
        Math.min(p.y, q.y) < 205
      expect(crossesMid).toBe(false)
    }
    expect(edge.points.some((pt) => pt.y > 205)).toBe(true)
  })

  it('并接点连线从总线柱右侧端口出线，不把自己当成障碍绕到上/下方', () => {
    const splice = node('splice:s', 'splice', 64, 112, 110, 40)
    const conn = node('conn:a', 'connector', 386, 112, 236, CONN_H)
    const [edge] = routeEdges(
      [wire('w1', { nodeKey: 'splice:s' }, { nodeKey: 'conn:a', pin: '1' })],
      { 'splice:s': { x: 64, y: 112 }, 'conn:a': { x: 386, y: 112 } },
      new Map([
        ['splice:s', splice],
        ['conn:a', conn]
      ])
    )
    // 锚点 = 并接点母线柱右边缘 (64 + 41 + 28 = 133)，端口在柱体中心 y = 112 + 20；
    // 接插件孔 1 中心 y = 112 + 51
    expect(edge.points).toEqual([
      { x: 133, y: 132 },
      { x: 259.5, y: 132 },
      { x: 259.5, y: 163 },
      { x: 386, y: 163 }
    ])
  })

  it('通道基值略有差别的两条线各走各的，不会因 48px 分桶忽聚忽散导致分轨跳动', () => {
    const s1 = node('splice:s1', 'splice', 64, 112, 110, 40)
    const s2 = node('splice:s2', 'splice', 64, 250, 110, 40)
    const c1 = node('conn:a', 'connector', 386, 112, 236, CONN_H)
    const c2 = node('conn:b', 'connector', 400, 250, 236, CONN_H)
    const edges = routeEdges(
      [
        wire('w1', { nodeKey: 'splice:s1' }, { nodeKey: 'conn:a', pin: '1' }),
        wire('w2', { nodeKey: 'splice:s2' }, { nodeKey: 'conn:b', pin: '1' })
      ],
      {
        'splice:s1': { x: 64, y: 112 },
        'splice:s2': { x: 64, y: 250 },
        'conn:a': { x: 386, y: 112 },
        'conn:b': { x: 400, y: 250 }
      },
      new Map([
        ['splice:s1', s1],
        ['splice:s2', s2],
        ['conn:a', c1],
        ['conn:b', c2]
      ])
    )
    const verticalX = edges.map((edge) => edge.points.find((pt, i) => i > 0 && Math.abs(pt.x - edge.points[i - 1].x) < 0.1)?.x)
    // 两条线的自然通道中心分别是 259.5 / 266.5；以前分桶会额外加 ±4 的分轨偏移
    expect(verticalX).toEqual([259.5, 266.5])
  })

  it('多条线汇在并接点时，标签互相避让且不压在线上', () => {
    const splice = node('splice:s', 'splice', 64, 112, 110, 40)
    const a = node('conn:a', 'connector', 386, 112, 236, CONN_H)
    const b = node('conn:b', 'connector', 386, 260, 236, CONN_H)
    const edges = routeEdges(
      [
        { ...wire('w1', { nodeKey: 'splice:s' }, { nodeKey: 'conn:a', pin: '1' }), label: 'W0001 0.75 R/W KL30' },
        { ...wire('w2', { nodeKey: 'splice:s' }, { nodeKey: 'conn:b', pin: '1' }), label: 'W0002 0.50 R/B KL15' }
      ],
      {
        'splice:s': { x: 64, y: 112 },
        'conn:a': { x: 386, y: 112 },
        'conn:b': { x: 386, y: 260 }
      },
      new Map([
        ['splice:s', splice],
        ['conn:a', a],
        ['conn:b', b]
      ])
    )
    expect(edges).toHaveLength(2)
    const boxes = edges.map((edge) => {
      const size = wireLabelSize(edge.label, 10)
      return {
        x1: edge.labelPoint.x - size.width / 2,
        y1: edge.labelPoint.y - size.height / 2,
        x2: edge.labelPoint.x + size.width / 2,
        y2: edge.labelPoint.y + size.height / 2
      }
    })
    const boxHitsSegment = (
      box: { x1: number; y1: number; x2: number; y2: number },
      s: RoutedSegment | { x1: number; y1: number; x2: number; y2: number }
    ): boolean => {
      const minX = Math.min(s.x1, s.x2)
      const maxX = Math.max(s.x1, s.x2)
      const minY = Math.min(s.y1, s.y2)
      const maxY = Math.max(s.y1, s.y2)
      return maxX >= box.x1 && minX <= box.x2 && maxY >= box.y1 && minY <= box.y2
    }
    for (const box of boxes) {
      for (const edge of edges) {
        for (let i = 0; i + 1 < edge.points.length; i++) {
          expect(
            boxHitsSegment(box, {
              x1: edge.points[i].x,
              y1: edge.points[i].y,
              x2: edge.points[i + 1].x,
              y2: edge.points[i + 1].y
            })
          ).toBe(false)
        }
      }
    }
    const [first, second] = boxes
    expect(first.x1 < second.x2 + 4 && first.x2 > second.x1 - 4 && first.y1 < second.y2 + 4 && first.y2 > second.y1 - 4).toBe(false)
  })

  it('上下汇入为主时并接点从顶部/底部端口出线，母线排横向展开', () => {
    const splice = node('splice:s', 'splice', 300, 200, 110, 44)
    splice.splicePorts = { inCount: 1, outCount: 1 }
    const top = node('conn:top', 'connector', 300, 40, 110, CONN_H)
    const bottom = node('conn:bottom', 'connector', 300, 420, 110, CONN_H)
    const positions = {
      'splice:s': { x: 300, y: 200 },
      'conn:top': { x: 300, y: 40 },
      'conn:bottom': { x: 300, y: 420 }
    }
    const byKey = new Map<string, BoardNode>([
      ['splice:s', splice],
      ['conn:top', top],
      ['conn:bottom', bottom]
    ])
    const edges = routeEdges(
      [
        wire('up', { nodeKey: 'splice:s' }, { nodeKey: 'conn:top', pin: '1' }),
        wire('down', { nodeKey: 'splice:s' }, { nodeKey: 'conn:bottom', pin: '1' })
      ],
      positions,
      byKey
    )
    const up = edges.find((edge) => edge.wireId === 'up')!
    const down = edges.find((edge) => edge.wireId === 'down')!
    // 顶部端口：从横向母线排上沿出发，第一段竖直向上。
    expect(up.points[0].y).toBeCloseTo(212)
    expect(up.points[1].y).toBeLessThan(up.points[0].y)
    expect(Math.abs(up.points[1].x - up.points[0].x)).toBeLessThan(1e-6)
    // 底部端口：从母线排下沿出发，第一段竖直向下。
    expect(down.points[0].y).toBeCloseTo(240)
    expect(down.points[1].y).toBeGreaterThan(down.points[0].y)
    expect(Math.abs(down.points[1].x - down.points[0].x)).toBeLessThan(1e-6)
  })

  it('方案 A：并接点入线走左侧端口、出线走右侧端口且各自独占反排通道', () => {
    const splice = node('splice:s', 'splice', 300, 112, 110, spliceBusHeight(2, 5))
    splice.splicePorts = { inCount: 2, outCount: 5 }
    const leftNodes = [112, 206].map((y, index) => node(`conn:l${index}`, 'connector', 64, y, 236, CONN_H))
    const rightYs = [112, 240, 360, 480, 600]
    const rightNodes = rightYs.map((y, index) => node(`conn:r${index}`, 'connector', 520, y, 236, CONN_H))
    const positions: Record<string, { x: number; y: number }> = {
      'splice:s': { x: 300, y: 112 }
    }
    leftNodes.forEach((item, index) => {
      positions[item.key] = { x: 64, y: [112, 206][index] }
    })
    rightNodes.forEach((item, index) => {
      positions[item.key] = { x: 520, y: rightYs[index] }
    })
    const inputs: EdgeInput[] = [
      ...leftNodes.map((item, index) =>
        wire(`in-${index}`, { nodeKey: item.key, pin: '1' }, { nodeKey: 'splice:s' })
      ),
      ...rightNodes.map((item, index) =>
        wire(`out-${index}`, { nodeKey: 'splice:s' }, { nodeKey: item.key, pin: '1' })
      )
    ]
    const byKey = new Map<string, BoardNode>([
      ['splice:s', splice],
      ...leftNodes.map((item) => [item.key, item] as [string, BoardNode]),
      ...rightNodes.map((item) => [item.key, item] as [string, BoardNode])
    ])
    const edges = routeEdges(inputs, positions, byKey)
    const byWire = new Map(edges.map((edge) => [edge.wireId, edge]))

    // 2 根入线从左侧固定端口进：端口按对端 y 升序分到上下两个口。
    expect(byWire.get('in-0')!.points[byWire.get('in-0')!.points.length - 1]).toEqual({ x: 341, y: 176 })
    expect(byWire.get('in-1')!.points[byWire.get('in-1')!.points.length - 1]).toEqual({ x: 341, y: 200 })

    // 5 根出线从右侧各自端口出：端口 y 按目标高度排开。
    const outPortYs = rightNodes.map((_, index) => byWire.get(`out-${index}`)!.points[0].y)
    expect(outPortYs).toEqual([140, 164, 188, 212, 236])
    expect(rightNodes.map((_, index) => byWire.get(`out-${index}`)!.points[0].x)).toEqual([369, 369, 369, 369, 369])

    // 每根出线独占一条竖向通道；目标越靠上的线通道越靠右，避免同组线交叉。
    const verticalXs = rightNodes.map((_, index) => {
      const points = byWire.get(`out-${index}`)!.points
      const vertical = points.find((pt, i) => i > 0 && Math.abs(pt.x - points[i - 1].x) < 0.1)
      return vertical!.x
    })
    expect(verticalXs).toEqual([475, 457, 439, 421, 403])
    expect([...verticalXs].sort((a, b) => b - a)).toEqual(verticalXs)
  })

  it('所有走线（含端点接插件）不穿、不贴、不擦接插件矩形', () => {
    const a = node('conn:a', 'connector', 64, 112, 236, CONN_H)
    a.rows.push(
      { pin: '3', signal: 'S3', desc: '', kind: '', fuse: '', ground: '' },
      { pin: '4', signal: 'S4', desc: '', kind: '', fuse: '', ground: '' }
    )
    a.height = 40 + 4 * 22 + 10
    const mid = node('conn:mid', 'connector', 360, 112, 236, CONN_H)
    const b = node('conn:b', 'connector', 656, 112, 236, CONN_H)
    const splice = node('splice:s', 'splice', 64, 380, 110, 40)
    const byKey = new Map<string, BoardNode>([
      ['conn:a', a],
      ['conn:mid', mid],
      ['conn:b', b],
      ['splice:s', splice]
    ])
    const positions = {
      'conn:a': { x: 64, y: 112 },
      'conn:mid': { x: 360, y: 112 },
      'conn:b': { x: 656, y: 112 },
      'splice:s': { x: 64, y: 380 }
    }
    const edges = routeEdges(
      [
        wire('w1', { nodeKey: 'conn:a', pin: '1' }, { nodeKey: 'conn:b', pin: '1' }),
        wire('w2', { nodeKey: 'conn:a', pin: '2' }, { nodeKey: 'conn:b', pin: '2' }),
        wire('w3', { nodeKey: 'conn:a', pin: '3' }, { nodeKey: 'conn:b', pin: '1' }),
        wire('w4', { nodeKey: 'conn:a', pin: '4' }, { nodeKey: 'conn:b', pin: '2' }),
        wire('w5', { nodeKey: 'splice:s' }, { nodeKey: 'conn:mid', pin: '1' }),
        wire('w6', { nodeKey: 'conn:mid', pin: '2' }, { nodeKey: 'conn:b', pin: '1' })
      ],
      positions,
      byKey
    )
    const connectors = [
      { node: a, pos: positions['conn:a'] },
      { node: mid, pos: positions['conn:mid'] },
      { node: b, pos: positions['conn:b'] }
    ].map(({ node: item, pos }) => ({
      x1: pos.x,
      y1: pos.y,
      x2: pos.x + item.width,
      y2: pos.y + item.height
    }))
    for (const edge of edges) {
      expect(pathTouchesBoxes(edge.points, connectors), `${edge.wireId} 接触接插件`).toBe(false)
    }
  })
})

describe('导线绘制', () => {
  it('边组件直接按正交折线绘制，不再生成跨线桥弧线或遮罩', () => {
    const palette = schematicPalette(false)
    const edge: RenderedBoardEdge = {
      key: 'wire:w1',
      kind: 'wire',
      wireId: 'w1',
      fromKey: 'A',
      toKey: 'B',
      pinFrom: '1',
      pinTo: '1',
      points: [{ x: 0, y: 50 }, { x: 100, y: 50 }, { x: 100, y: 100 }],
      d: 'M 0.0 50.0 L 100.0 50.0 L 100.0 100.0',
      labelPoint: { x: 50, y: 50 },
      no: 'W01',
      label: 'W01',
      color: '#2f6fc4'
    }
    const wrapper = mount(SchematicBoardEdge, {
      props: {
        edge,
        color: '#2f6fc4',
        labelVisible: true,
        selected: false,
        focused: false,
        dimmed: false,
        issue: false,
        palette
      }
    })
    expect(wrapper.findAll('circle')).toHaveLength(0)
    const d = wrapper.find('.edge-line').attributes('d')
    expect(d).toBe(edge.d)
    expect(d).not.toContain('A ')
  })

  it('线号标签分两行显示：第一行线号，第二行规格与信号', () => {
    const palette = schematicPalette(false)
    const edge: RenderedBoardEdge = {
      key: 'wire:w2',
      kind: 'wire',
      wireId: 'w2',
      fromKey: 'A',
      toKey: 'B',
      pinFrom: '1',
      pinTo: '1',
      points: [{ x: 0, y: 50 }, { x: 200, y: 50 }],
      d: 'M 0.0 50.0 L 200.0 50.0',
      labelPoint: { x: 100, y: 50 },
      no: 'W0001',
      label: 'W0001 0.75 R/W KL30',
      color: '#2f6fc4'
    }
    const wrapper = mount(SchematicBoardEdge, {
      props: {
        edge,
        color: '#2f6fc4',
        labelVisible: true,
        selected: false,
        focused: false,
        dimmed: false,
        issue: false,
        palette
      }
    })
    expect(wrapper.find('rect').attributes('height')).toBe('28')
    const texts = wrapper.findAll('text').map((node) => node.text())
    expect(texts).toEqual(['W0001', '0.75 R/W KL30'])
  })

  it('线层与标签层分开渲染：line 层没有标签，label 层没有导线', () => {
    const palette = schematicPalette(false)
    const edge: RenderedBoardEdge = {
      key: 'wire:w3',
      kind: 'wire',
      wireId: 'w3',
      fromKey: 'A',
      toKey: 'B',
      pinFrom: '1',
      pinTo: '1',
      points: [{ x: 0, y: 50 }, { x: 200, y: 50 }],
      d: 'M 0.0 50.0 L 200.0 50.0',
      labelPoint: { x: 100, y: 50 },
      no: 'W0003',
      label: 'W0003 0.75 R KL30',
      color: '#2f6fc4'
    }
    const props = {
      edge,
      color: '#2f6fc4',
      labelVisible: true,
      selected: false,
      focused: false,
      dimmed: false,
      issue: false,
      palette
    }
    const lineLayer = mount(SchematicBoardEdge, { props: { ...props, phase: 'line' as const } })
    expect(lineLayer.find('.edge-line').exists()).toBe(true)
    expect(lineLayer.find('.board-edge-label').exists()).toBe(false)

    const labelLayer = mount(SchematicBoardEdge, { props: { ...props, phase: 'label' as const } })
    expect(labelLayer.find('.edge-line').exists()).toBe(false)
    expect(labelLayer.find('.board-edge-label').exists()).toBe(true)
  })
})

describe('并接点名牌', () => {
  it('改成小圆角收边、按编号收窄的工程名牌', () => {
    const palette = schematicPalette(false)
    const splice = node('splice:s', 'splice', 64, 112, 110, 40)
    splice.code = 'J1'
    const wrapper = mount(SchematicBoardNode, {
      props: {
        node: splice,
        x: 64,
        y: 112,
        selected: false,
        selectedPin: '',
        palette
      }
    })
    const label = wrapper.find('.splice-label')
    expect(label.exists()).toBe(true)
    expect(Number(label.attributes('rx'))).toBeLessThanOrEqual(4)
    expect(Number(label.attributes('height'))).toBe(20)
    expect(Number(label.attributes('width'))).toBe(44)
    expect(wrapper.text()).toContain('J1')
  })

  it('方案 A：总线柱按入/出端口数绘制端口、spine 和汇总', () => {
    const palette = schematicPalette(false)
    const splice = node('splice:s', 'splice', 64, 112, 110, spliceBusHeight(2, 5))
    splice.code = 'J1'
    splice.splicePorts = { inCount: 2, outCount: 5 }
    const wrapper = mount(SchematicBoardNode, {
      props: {
        node: splice,
        x: 64,
        y: 112,
        selected: false,
        selectedPin: '',
        palette
      }
    })
    expect(wrapper.find('.splice-body').exists()).toBe(true)
    expect(wrapper.find('.splice-spine').exists()).toBe(true)
    expect(wrapper.findAll('.splice-port-in')).toHaveLength(2)
    expect(wrapper.findAll('.splice-port-out')).toHaveLength(5)
    expect(wrapper.find('.splice-summary').text()).toBe('2 进 · 5 出')
  })

  it('横向母线排：上下端口按计划落点，spine 横向展开', () => {
    const palette = schematicPalette(false)
    const splice = node('splice:s', 'splice', 64, 112, 110, 44)
    splice.code = 'J2'
    splice.splicePorts = { inCount: 2, outCount: 1 }
    const wrapper = mount(SchematicBoardNode, {
      props: {
        node: splice,
        x: 64,
        y: 112,
        selected: false,
        selectedPin: '',
        palette,
        splicePlan: {
          orientation: 'horizontal',
          sideCounts: { left: 0, right: 0, top: 2, bottom: 1 }
        }
      }
    })
    expect(wrapper.findAll('.splice-port-top')).toHaveLength(2)
    expect(wrapper.findAll('.splice-port-bottom')).toHaveLength(1)
    expect(wrapper.findAll('.splice-port-left')).toHaveLength(0)
    const spine = wrapper.find('.splice-spine')
    expect(Number(spine.attributes('y1'))).toBeCloseTo(Number(spine.attributes('y2')))
    expect(Number(spine.attributes('x1'))).toBeLessThan(Number(spine.attributes('x2')))
  })
})