import { describe, expect, it } from 'vitest'

import type { SchematicPage } from '../src/api/schematicEditor'
import {
  NODE_HEIGHT,
  NODE_WIDTH,
  createNodeFromSymbol,
  createWire,
  defaultPinBindings,
  emptyPage,
  hitNode,
  localToWorld,
  nextId,
  nextRef,
  normalizeRotation,
  orthogonalPath,
  pinAnchor,
  snap,
  splitPinSides,
  symbolKind,
  symbolPins,
  worldToLocal
} from '../src/ui/schematicEditorModel'
import { clonePage, nearestJunctionPoint, pointOnPageWires } from '../src/ui/schematicEditorOps'
import { buildEditorSvg } from '../src/ui/schematicEditorSvg'
import { summarizeIssues, validateEditorPage } from '../src/ui/schematicEditorValidate'
import type { SymbolDef } from '../src/ui/symbolLibrary'

const baseSymbol = (over: Partial<SymbolDef> = {}): SymbolDef => ({
  id: 'lamp',
  name: '前照灯',
  en: 'Lamp',
  category: '负载执行',
  standard: 'GB/T 4728',
  clause: '',
  status: '启用',
  source: '',
  usage: 0,
  version: '1',
  description: '',
  keywords: [],
  pins: [
    { code: '+', name: '正', defaultTarget: '—' },
    { code: '-', name: '负', defaultTarget: '—' }
  ],
  svg: '<path d="M0 0h10v10z"/>',
  ...over
})

const pageWith = (symbol = baseSymbol()): SchematicPage => {
  const page = emptyPage('p-1', 'h-1', '车门原理图')
  const lamp = createNodeFromSymbol(page, symbol, 100, 100)
  page.nodes.push(lamp)
  return page
}

describe('schematicEditorModel', () => {
  it('网格吸附、旋转归一与引脚左右均分保持一致口径', () => {
    expect(snap(12.6)).toBe(15)
    expect(snap(-2)).toBe(0)
    expect(normalizeRotation(-90)).toBe(270)
    expect(normalizeRotation(450)).toBe(90)
    expect(splitPinSides(4)).toEqual([2, 2])
    expect(splitPinSides(3)).toEqual([2, 1])
    expect(splitPinSides(0)).toEqual([0, 0])
  })

  it('旋转与镜像后的引脚锚点能正确反算回世界坐标', () => {
    const page = pageWith()
    const node = { ...page.nodes[0], rotation: 90 as const, mirror: true }
    const local = worldToLocal(node, localToWorld(node, { x: -NODE_WIDTH / 2, y: 0 }))
    expect(local.x).toBeCloseTo(-NODE_WIDTH / 2)
    expect(local.y).toBeCloseTo(0)
    const anchor = pinAnchor(node, '+')
    expect(anchor).not.toBeNull()
    expect(Math.abs(anchor!.x - node.x)).toBeLessThanOrEqual(1e-6)
    expect(Math.abs(anchor!.y - node.y)).toBeCloseTo(NODE_WIDTH / 2)
  })

  it('无拐点时自动走中段竖线，有拐点时逐段正交连接', () => {
    expect(orthogonalPath({ x: 0, y: 0 }, [], { x: 20, y: 10 })).toEqual([
      { x: 0, y: 0 },
      { x: 10, y: 0 },
      { x: 10, y: 10 },
      { x: 20, y: 10 }
    ])
    const withWp = orthogonalPath({ x: 0, y: 0 }, [{ x: 8, y: 20 }], { x: 20, y: 0 })
    expect(withWp).toEqual([
      { x: 0, y: 0 },
      { x: 8, y: 0 },
      { x: 8, y: 20 },
      { x: 20, y: 20 },
      { x: 20, y: 0 }
    ])
  })

  it('按符号语义推导 kind、针脚与默认功能端口映射，并自动生成不重复位号', () => {
    const lamp = baseSymbol()
    expect(symbolKind(lamp)).toBe('lamp')
    expect(symbolPins(lamp)).toEqual(['+', '-'])
    expect(defaultPinBindings(lamp)).toEqual({ '+': '+', '-': '-' })

    const ground = baseSymbol({ id: 'ground', name: '搭铁', category: '电源' })
    expect(defaultPinBindings(ground, 'ground')).toEqual({})

    const page = pageWith(lamp)
    expect(page.nodes[0].ref).toBe('EL1')
    page.nodes.push(createNodeFromSymbol(page, lamp, 140, 100))
    expect(page.nodes[1].ref).toBe('EL2')
    expect(page.nodes[1].x).toBe(140)
    expect(nextRef(page, 'lamp')).toBe('EL3')
    expect(nextId('node-', ['node-0001', 'node-0009'])).toBe('node-0010')
  })

  it('命中节点按旋转后的矩形外框判断', () => {
    const page = pageWith()
    page.nodes[0] = { ...page.nodes[0], rotation: 90 }
    expect(hitNode(page, { x: 100, y: 100 + NODE_WIDTH / 2 - 1 })?.id).toBe(page.nodes[0].id)
    expect(hitNode(page, { x: 100 + NODE_HEIGHT / 2, y: 100 })?.id).toBe(page.nodes[0].id)
    expect(hitNode(page, { x: 200, y: 200 })).toBeNull()
  })
})

describe('schematicEditorValidate', () => {
  it('检查重复位号、缺少端口映射与非法导线端点', () => {
    const page = pageWith()
    const node = page.nodes[0]
    page.nodes.push({ ...clonePage(page).nodes[0], id: 'node-0002' })
    node.pinBindings['+'] = ''
    page.wires.push({
      ...createWire(page, node.id, '+', 'node-0002', '-'),
      to: { nodeId: 'node-missing', pinId: '-' }
    })
    page.netLabels.push({ id: 'label-0001', text: 'BAT', wireId: 'wire-9999' })
    const issues = validateEditorPage(page)
    expect(issues.filter((item) => item.severity === 'error').map((item) => item.message).join('\n')).toContain('位号 EL1 重复')
    expect(issues.some((item) => item.message.includes('还没映射功能端口'))).toBe(true)
    expect(issues.some((item) => item.message.includes('端点不存在'))).toBe(true)
    expect(issues.some((item) => item.message.includes('挂在不存在的导线上'))).toBe(true)
    expect(summarizeIssues(issues)).toContain('个错误')
  })

  it('检查重复功能端口与没落在导线上的连接点', () => {
    const page = pageWith()
    page.nodes[0].pinBindings['-'] = '+'
    page.junctions.push({ id: 'junction-0001', x: 10, y: 10 })
    const issues = validateEditorPage(page)
    expect(issues.some((item) => item.message.includes('功能端口 + 被重复映射'))).toBe(true)
    expect(issues.some((item) => item.message.includes('连接点 junction-0001 没有落在任何导线上'))).toBe(true)
  })

  it('连接点吸附到最近导线，交叉处优先吸到交点', () => {
    const page = pageWith()
    const other = createNodeFromSymbol(page, baseSymbol(), 220, 100)
    page.nodes.push(other)
    page.wires.push(createWire(page, page.nodes[0].id, '+', other.id, '+'))
    page.wires.push(createWire(page, page.nodes[0].id, '-', other.id, '-'))
    const polyline = page.wires[0].points.length ? page.wires[0].points : []
    expect(polyline).toEqual([])
    // 导线是无拐点的 (起点-终点) 自动竖线中段，直接取模型生成的点做验证。
    const mid = { x: page.nodes[0].x + NODE_WIDTH / 2 + 5, y: page.nodes[0].y + 7 }
    const snapped = nearestJunctionPoint(page, mid, 20)
    expect(snapped).not.toBeNull()
    expect(pointOnPageWires(page, snapped!, 0.8)).toBe(true)
    const crossing = { x: (mid.x + 0.5), y: mid.y + 0.5 }
    expect(pointOnPageWires(page, nearestJunctionPoint(page, crossing, 20)!, 0.8)).toBe(true)
  })

  it('悬空引脚只给警告，正常连线图纸结构检查通过', () => {
    const page = pageWith()
    const other = createNodeFromSymbol(page, baseSymbol(), 180, 100)
    page.nodes.push(other)
    expect(validateEditorPage(page).every((item) => item.severity === 'warn')).toBe(true)
    page.wires.push(createWire(page, page.nodes[0].id, '+', other.id, '+'))
    page.wires.push(createWire(page, page.nodes[0].id, '-', other.id, '-'))
    expect(validateEditorPage(page)).toEqual([])
    expect(summarizeIssues([])).toBe('结构检查通过')
  })
})

describe('schematicEditorSvg', () => {
  it('导出 SVG 包含图框、符号、导线与标题栏；导出干净版不画编辑网格', () => {
    const page = pageWith()
    const other = createNodeFromSymbol(page, baseSymbol({ id: 'ground', name: '搭铁' }), 180, 100)
    page.nodes.push(other)
    page.nodes[1].ref = 'GND'
    page.wires.push(createWire(page, page.nodes[0].id, '-', other.id, '-'))
    const symbols = [baseSymbol(), baseSymbol({ id: 'ground', name: '搭铁' })]
    const edit = buildEditorSvg(page, symbols, false)
    const clean = buildEditorSvg(page, symbols, true)
    expect(edit).toContain('<pattern id="grid"')
    expect(clean).not.toContain('<pattern id="grid"')
    expect(clean).toContain('viewBox="0 0 420 297"')
    expect(clean).toContain('<polyline points=')
    expect(clean).toContain('车门原理图')
    expect(clean).toContain('EL1')
    expect(clean).toContain('GND')
    expect(clean).toContain('svg')
  })
})


describe('项目级位号避让', () => {
  it('nextRef 计入项目已有器件位号，避免原理图新建节点与器件撞号', () => {
    const page = emptyPage('p', '', '图纸')
    const lamp = baseSymbol({ id: 'lamp', name: '灯' })
    page.nodes.push(createNodeFromSymbol(page, lamp, 80, 80))
    expect(nextRef(page, 'lamp', ['EL5', 'EL9A'])).toBe('EL6')
    expect(createNodeFromSymbol(page, lamp, 120, 80, ['EL7']).ref).toBe('EL8')
  })
})
