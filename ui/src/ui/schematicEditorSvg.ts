/**
 * 原理图绘制模式导出：把结构化图纸序列化为干净 SVG（无选择框 / 手柄 / 编辑网格）。
 */
import type { SchematicPage, SchematicPoint } from '../api/schematicEditor'
import {
  NODE_HEIGHT,
  NODE_WIDTH,
  PAPER_SIZES,
  pinAnchorLocal,
  polylineMidpoint,
  wirePolyline
} from './schematicEditorModel'
import { symbolMarkup } from './schematicEditorOps'
import type { SymbolDef } from './symbolLibrary'

const INK = '#1f2937'
const MUTED = '#6b7280'
const ACCENT = '#3b6ea5'

function esc(text: string): string {
  return String(text ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
}

function fmt(value: number): string {
  return String(Math.round(value * 100) / 100)
}

function pointsAttr(points: SchematicPoint[]): string {
  return points.map((point) => `${fmt(point.x)},${fmt(point.y)}`).join(' ')
}

function nodeMarkup(page: SchematicPage, symbolMap: Map<string, SymbolDef>): string {
  return page.nodes
    .map((node) => {
      const symbol = symbolMap.get(node.symbolId)
      const rotation = node.rotation || 0
      const flip = node.mirror ? -1 : 1
      const body = `<g transform="translate(${fmt(node.x)} ${fmt(node.y)}) rotate(${rotation}) scale(${flip} 1)">
        <rect x="${-NODE_WIDTH / 2}" y="${-NODE_HEIGHT / 2}" width="${NODE_WIDTH}" height="${NODE_HEIGHT}" rx="2.5" fill="#ffffff" stroke="${INK}" stroke-width="0.55"/>
        <g transform="translate(${-9} ${-11}) scale(0.75)" fill="none" stroke="${INK}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${symbolMarkup(symbol)}</g>
        ${pinLabels(node)}
      </g>
      <text x="${fmt(node.x)}" y="${fmt(node.y - NODE_HEIGHT / 2 - 2.2)}" text-anchor="middle" font-size="3.4" font-weight="700" fill="${INK}">${esc(node.ref || node.id)}</text>
      <text x="${fmt(node.x)}" y="${fmt(node.y + NODE_HEIGHT / 2 + 4)}" text-anchor="middle" font-size="2.7" fill="${MUTED}">${esc(node.name)}</text>`
      return body
    })
    .join('')
}

function pinLabels(node: SchematicPage['nodes'][number]): string {
  return node.pins
    .map((pin) => {
      const local = pinAnchorLocal(node, pin)
      if (!local) return ''
      const left = local.x < 0
      const x = left ? -NODE_WIDTH / 2 + 2 : NODE_WIDTH / 2 - 2
      const anchor = left ? 'start' : 'end'
      return `<circle cx="${local.x}" cy="${local.y}" r="1.1" fill="${ACCENT}"/>
        <text x="${x}" y="${fmt(local.y + 1)}" text-anchor="${anchor}" font-size="2.2" fill="${MUTED}">${esc(pin)}</text>`
    })
    .join('')
}

function wireMarkup(page: SchematicPage): string {
  return page.wires
    .map((wire) => {
      const points = wirePolyline(page, wire)
      if (!points.length) return ''
      const net = wire.net ? `<text x="${fmt(points[0].x)}" y="${fmt(points[0].y - 2)}" font-size="2.6" fill="${ACCENT}">${esc(wire.net)}</text>` : ''
      return `<polyline points="${pointsAttr(points)}" fill="none" stroke="${INK}" stroke-width="0.7" stroke-linecap="round" stroke-linejoin="round"/>${net}`
    })
    .join('')
}

function labelMarkup(page: SchematicPage): string {
  return page.netLabels
    .map((label) => {
      const wire = page.wires.find((item) => item.id === label.wireId)
      if (!wire) return ''
      const mid = polylineMidpoint(wirePolyline(page, wire))
      const width = Math.max(10, label.text.length * 2.5 + 4)
      return `<g transform="translate(${fmt(mid.x)} ${fmt(mid.y)})">
        <rect x="${-width / 2}" y="-4.2" width="${width}" height="6.4" rx="1.2" fill="#ffffff" stroke="${ACCENT}" stroke-width="0.35"/>
        <text x="0" y="0.2" text-anchor="middle" font-size="2.9" font-weight="700" fill="${ACCENT}">${esc(label.text)}</text>
      </g>`
    })
    .join('')
}

function junctionMarkup(page: SchematicPage): string {
  return page.junctions
    .map((j) => `<circle cx="${fmt(j.x)}" cy="${fmt(j.y)}" r="1.8" fill="${ACCENT}"/>`)
    .join('')
}

function gridMarkup(width: number, height: number): string {
  return `<defs><pattern id="grid" width="5" height="5" patternUnits="userSpaceOnUse">
    <path d="M 5 0 L 0 0 0 5" fill="none" stroke="#e5e7eb" stroke-width="0.15"/>
  </pattern></defs>
  <rect x="0" y="0" width="${width}" height="${height}" fill="url(#grid)"/>`
}

function titleBlockMarkup(page: SchematicPage, width: number, height: number): string {
  const w = 84
  const h = 34
  const x = width - 10 - w
  const y = height - 10 - h
  const tb = page.titleBlock
  const rows: [string, string][] = [
    ['图名', tb.title || page.name],
    ['图号', tb.number || '—'],
    ['版本', tb.version || 'v1.0'],
    ['设计', tb.designer || '—'],
    ['日期', tb.date || '—']
  ]
  const lines = rows
    .map(([k, v], index) => {
      const yy = y + 6.5 + index * 5.8
      return `<text x="${x + 3}" y="${yy}" font-size="2.6" fill="${MUTED}">${esc(k)}</text>
        <text x="${x + 18}" y="${yy}" font-size="2.9" fill="${INK}">${esc(v)}</text>`
    })
    .join('')
  return `<g>
    <rect x="${x}" y="${y}" width="${w}" height="${h}" fill="#ffffff" stroke="${INK}" stroke-width="0.5"/>
    <line x1="${x + 15}" y1="${y}" x2="${x + 15}" y2="${y + h}" stroke="${INK}" stroke-width="0.3"/>
    ${lines}
  </g>`
}

export function buildEditorSvg(page: SchematicPage, symbols: SymbolDef[], clean = false): string {
  const size = PAPER_SIZES[page.paper] ?? PAPER_SIZES['A3-landscape']
  const width = size.width
  const height = size.height
  const symbolMap = new Map(symbols.map((symbol) => [symbol.id, symbol]))
  return `<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="${Math.round(width * 3.2)}" height="${Math.round(height * 3.2)}" viewBox="0 0 ${width} ${height}" font-family="Microsoft YaHei, Consolas, sans-serif">
  <rect width="${width}" height="${height}" fill="#ffffff"/>
  ${clean ? '' : gridMarkup(width, height)}
  <rect x="5" y="5" width="${width - 10}" height="${height - 10}" fill="none" stroke="${INK}" stroke-width="0.45"/>
  ${wireMarkup(page)}
  ${junctionMarkup(page)}
  ${nodeMarkup(page, symbolMap)}
  ${labelMarkup(page)}
  ${titleBlockMarkup(page, width, height)}
</svg>`
}