/**
 * 符号库纯函数：内置数据、合并、检索、SVG 图元生成、绘制命中测试。
 */
import { describe, expect, it } from 'vitest'

import {
  BUILTIN_SYMBOLS,
  elementMarkup,
  emptySymbolDraft,
  filterSymbols,
  mergeSymbols,
  normalizeCustomSymbol,
  splitKeywords,
  symbolInner,
  symbolSvgTag,
  type SymbolDef,
  type SymbolElement
} from '../src/ui/symbolLibrary'
import {
  hitTestElement,
  moveElement,
  snap,
  toSymbolPoint,
  topmostHit
} from '../src/ui/symbolDrawing'

const custom = (over: Partial<SymbolDef> = {}): SymbolDef => ({
  ...emptySymbolDraft('custom-test'),
  name: '测试符号',
  ...over
})

describe('symbolLibrary 内置与合并', () => {
  it('内置 97 个符号，id 唯一，均有 svg；电气符号都有端子', () => {
    expect(BUILTIN_SYMBOLS.length).toBe(97)
    expect(new Set(BUILTIN_SYMBOLS.map((s) => s.id)).size).toBe(97)
    for (const s of BUILTIN_SYMBOLS) {
      expect(s.svg && s.svg.length > 10).toBe(true)
      if (s.category !== '图纸辅助') expect(s.pins.length).toBeGreaterThan(0)
    }
  })

  it('内置符号覆盖电源、保护、开关、负载、传感器、电子、连接、通信与图纸辅助', () => {
    for (const id of ['kl30', 'kl15', 'kl31', 'fusible-link', 'tvs', 'injector', 'hall-sensor', 'mosfet', 'can-node', 'harness-boundary']) {
      expect(BUILTIN_SYMBOLS.some((s) => s.id === id)).toBe(true)
    }
    expect(new Set(BUILTIN_SYMBOLS.map((s) => s.category)).size).toBeGreaterThanOrEqual(10)
  })

  it('mergeSymbols 合并内置与自定义，同 id 时自定义覆盖', () => {
    const merged = mergeSymbols(BUILTIN_SYMBOLS, [custom({ id: 'fuse', name: '自定义保险丝' })])
    expect(merged.length).toBe(97)
    expect(merged.find((s) => s.id === 'fuse')!.name).toBe('自定义保险丝')
    const added = mergeSymbols(BUILTIN_SYMBOLS, [custom()])
    expect(added.length).toBe(98)
  })

  it('normalizeCustomSymbol 给缺失字段补默认值', () => {
    const raw = { id: 'c1', name: '自绘' } as unknown as SymbolDef
    const n = normalizeCustomSymbol(raw)
    expect(n.category).toBe('自定义')
    expect(n.status).toBe('草稿')
    expect(n.source).toBe('项目自定义')
    expect(n.keywords).toEqual([])
    expect(n.pins).toEqual([])
    expect(n.elements).toEqual([])
  })
})

describe('symbolLibrary 检索', () => {
  it('按关键词 / 分类 / 状态筛选并按使用频次排序', () => {
    const list = mergeSymbols(BUILTIN_SYMBOLS, [custom({ name: '测试保险丝座', keywords: ['保险丝'], category: '自定义', status: '草稿', usage: 0 })])
    const hit = filterSymbols(list, { query: '保险丝' })
    expect(hit.map((s) => s.id)).toEqual(expect.arrayContaining(['fuse', 'custom-test']))
    const onlyCustom = filterSymbols(list, { category: '自定义' })
    expect(onlyCustom.map((s) => s.id)).toEqual(['custom-test'])
    const enabled = filterSymbols(list, { status: '启用' })
    expect(enabled.every((s) => s.status === '启用')).toBe(true)
    const relayHit = filterSymbols(BUILTIN_SYMBOLS, { query: '继电器 relay' })
    expect(relayHit.map((s) => s.id)).toEqual(['relay'])
    const byName = filterSymbols(BUILTIN_SYMBOLS, { query: '传感器' })
    expect(byName.map((s) => s.id)).toContain('sensor')
    expect(byName[0].id).toBe('sensor')
    const sorted = filterSymbols(BUILTIN_SYMBOLS, { sort: 'usage' })
    expect(sorted[0].usage).toBeGreaterThanOrEqual(sorted[1].usage)
  })
})

describe('symbolLibrary SVG 生成', () => {
  it('六种图元都能生成合法 SVG 片段', () => {
    const els: SymbolElement[] = [
      { kind: 'line', x: 2, y: 2, x2: 10, y2: 10 },
      { kind: 'rect', x: 4, y: 5, w: 8, h: 6 },
      { kind: 'circle', x: 12, y: 12, r: 4 },
      { kind: 'polyline', points: [[2, 20], [6, 18], [10, 20]] },
      { kind: 'arc', x: 3, y: 3, x2: 9, y2: 3, sweep: 1 },
      { kind: 'text', x: 12, y: 14, text: 'K1', size: 5 }
    ]
    const markup = els.map(elementMarkup)
    expect(markup[0]).toBe('<line x1="2" y1="2" x2="10" y2="10"/>')
    expect(markup[1]).toContain('<rect x="4" y="5" width="8" height="6"')
    expect(markup[2]).toBe('<circle cx="12" cy="12" r="4"/>')
    expect(markup[3]).toContain('<polyline points="2,20 6,18 10,20"')
    expect(markup[4]).toContain('A 3 3 0 0 1 9 3')
    expect(markup[5]).toContain('>K1</text>')
  })

  it('自定义符号的 symbolInner 来自 elements；内置符号优先用 svg', () => {
    const c = custom({ elements: [{ kind: 'line', x: 1, y: 1, x2: 9, y2: 9 }] })
    expect(symbolInner(c)).toBe('<line x1="1" y1="1" x2="9" y2="9"/>')
    expect(symbolInner(BUILTIN_SYMBOLS[0])).toBe(BUILTIN_SYMBOLS[0].svg)
    expect(symbolSvgTag(c)).toContain('viewBox="0 0 24 24"')
  })

  it('splitKeywords 支持中英文逗号 / 顿号 / 空格并去重', () => {
    expect(splitKeywords('保险丝, 熔断器、fuse  fuse')).toEqual(['保险丝', '熔断器', 'fuse'])
  })
})

describe('symbolDrawing 绘制辅助', () => {
  it('snap 按 0.5 吸附；toSymbolPoint 换算并限幅', () => {
    expect(snap(1.26, 0.5)).toBe(1.5)
    expect(snap(1.24, 0.5)).toBe(1)
    const rect = { left: 100, top: 50, width: 240, height: 240 }
    expect(toSymbolPoint(100 + 120, 50 + 120, rect)).toEqual([12, 12])
    expect(toSymbolPoint(0, 0, rect)).toEqual([0, 0])
    expect(toSymbolPoint(9999, 9999, rect)).toEqual([24, 24])
  })

  it('hitTestElement 命中直线 / 圆 / 矩形边框，不命中远处与矩形空心', () => {
    const line: SymbolElement = { kind: 'line', x: 2, y: 2, x2: 10, y2: 2 }
    expect(hitTestElement(line, 5, 2.2)).toBe(true)
    expect(hitTestElement(line, 5, 8)).toBe(false)
    const circle: SymbolElement = { kind: 'circle', x: 12, y: 12, r: 5 }
    expect(hitTestElement(circle, 12, 7.2)).toBe(true)
    expect(hitTestElement(circle, 12, 12)).toBe(false)
    const rect: SymbolElement = { kind: 'rect', x: 4, y: 4, w: 10, h: 8 }
    expect(hitTestElement(rect, 4, 8)).toBe(true)
    expect(hitTestElement(rect, 9, 8)).toBe(false)
  })

  it('topmostHit 命中后画的图元', () => {
    const els: SymbolElement[] = [
      { kind: 'line', x: 2, y: 8, x2: 22, y2: 8 },
      { kind: 'line', x: 8, y: 2, x2: 8, y2: 22 }
    ]
    expect(topmostHit(els, 8, 8)).toBe(1)
    expect(topmostHit(els, 15, 8)).toBe(0)
    expect(topmostHit(els, 20, 20)).toBe(-1)
  })

  it('moveElement 平移且限幅在 0–24', () => {
    const moved = moveElement({ kind: 'line', x: 2, y: 3, x2: 8, y2: 9 }, 0.5, -0.5)
    expect(moved).toMatchObject({ x: 2.5, y: 2.5, x2: 8.5, y2: 8.5 })
    const clamped = moveElement({ kind: 'rect', x: 23, y: 0, w: 1, h: 1 }, 2, -2)
    expect(clamped).toMatchObject({ x: 24, y: 0 })
    const poly = moveElement({ kind: 'polyline', points: [[1, 1], [2, 2]] }, 1, 1)
    expect(poly.points).toEqual([[2, 2], [3, 3]])
  })
})