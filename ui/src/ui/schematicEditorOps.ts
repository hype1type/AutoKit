/**
 * 原理图绘制模式的图纸文档操作：修改页面对象的纯函数与符号 SVG 渲染色块。
 *
 * 组件只负责把用户动作转成这里的函数调用，并统一走撤销 / 重做历史。
 */
import type {
  NodeRotation,
  SchematicNode,
  SchematicPage,
  SchematicPoint,
  SchematicWire
} from '../api/schematicEditor'
import type { SymbolDef } from './symbolLibrary'
import { nextId, normalizeRotation, snap } from './schematicEditorModel'

export interface EditorSelection {
  kind: 'node' | 'wire' | 'junction'
  id: string
}

export function clonePage(page: SchematicPage): SchematicPage {
  return JSON.parse(JSON.stringify(page)) as SchematicPage
}

export function symbolMarkup(symbol: SymbolDef | undefined): string {
  if (!symbol) return ''
  if (symbol.svg) return symbol.svg
  const elements = symbol.elements ?? []
  return elements
    .map((el) => {
      const x = el.x ?? 0
      const y = el.y ?? 0
      if (el.kind === 'line') return `<line x1="${x}" y1="${y}" x2="${el.x2 ?? 0}" y2="${el.y2 ?? 0}"/>`
      if (el.kind === 'rect') return `<rect x="${x}" y="${y}" width="${el.w ?? 0}" height="${el.h ?? 0}" rx="0.6"/>`
      if (el.kind === 'circle') return `<circle cx="${x}" cy="${y}" r="${el.r ?? 0}"/>`
      if (el.kind === 'polyline') {
        const points = (el.points ?? []).map((p) => `${p[0]},${p[1]}`).join(' ')
        return points ? `<polyline points="${points}" fill="none"/>` : ''
      }
      return ''
    })
    .join('')
}

export function selectionExists(page: SchematicPage, selection: EditorSelection): boolean {
  if (selection.kind === 'node') return page.nodes.some((item) => item.id === selection.id)
  if (selection.kind === 'wire') return page.wires.some((item) => item.id === selection.id)
  return page.junctions.some((item) => item.id === selection.id)
}

export function moveNodeInPage(page: SchematicPage, id: string, x: number, y: number): void {
  const node = page.nodes.find((item) => item.id === id)
  if (!node) return
  node.x = x
  node.y = y
}

export function rotateNodeInPage(page: SchematicPage, id: string): void {
  const node = page.nodes.find((item) => item.id === id)
  if (node) node.rotation = normalizeRotation(node.rotation + 90) as NodeRotation
}

export function mirrorNodeInPage(page: SchematicPage, id: string): void {
  const node = page.nodes.find((item) => item.id === id)
  if (node) node.mirror = !node.mirror
}

export function patchNodeInPage(
  page: SchematicPage,
  id: string,
  patch: Partial<SchematicNode>
): void {
  const node = page.nodes.find((item) => item.id === id)
  if (node) Object.assign(node, patch)
}

export function setPinPortInPage(
  page: SchematicPage,
  nodeId: string,
  pinId: string,
  port: string
): void {
  const node = page.nodes.find((item) => item.id === nodeId)
  if (!node) return
  if (port) {
    node.pinBindings[pinId] = port
    page.bindings.pins[`${nodeId}:${pinId}`] = port
  } else {
    delete node.pinBindings[pinId]
    delete page.bindings.pins[`${nodeId}:${pinId}`]
  }
}

export function patchWireInPage(
  page: SchematicPage,
  id: string,
  patch: Partial<SchematicWire>
): void {
  const wire = page.wires.find((item) => item.id === id)
  if (wire) Object.assign(wire, patch)
}

export function setWireLabelInPage(page: SchematicPage, wireId: string, text: string): void {
  page.netLabels = page.netLabels.filter((item) => item.wireId !== wireId)
  if (!text) return
  page.netLabels.push({
    id: nextId('label-', page.netLabels.map((item) => item.id)),
    wireId,
    text
  })
}

export function clearNodeBindingInPage(page: SchematicPage, nodeId: string): void {
  delete page.bindings.nodes[nodeId]
  for (const key of Object.keys(page.bindings.pins)) {
    if (key.startsWith(`${nodeId}:`)) delete page.bindings.pins[key]
  }
}

export function deleteSelectionInPage(
  page: SchematicPage,
  selection: EditorSelection
): void {
  if (selection.kind === 'node') {
    page.nodes = page.nodes.filter((item) => item.id !== selection.id)
    const removed = new Set(
      page.wires
        .filter((wire) => wire.from.nodeId === selection.id || wire.to.nodeId === selection.id)
        .map((wire) => wire.id)
    )
    page.wires = page.wires.filter((wire) => !removed.has(wire.id))
    page.netLabels = page.netLabels.filter((label) => !removed.has(label.wireId))
    clearNodeBindingInPage(page, selection.id)
  } else if (selection.kind === 'wire') {
    page.wires = page.wires.filter((item) => item.id !== selection.id)
    page.netLabels = page.netLabels.filter((label) => label.wireId !== selection.id)
  } else {
    page.junctions = page.junctions.filter((item) => item.id !== selection.id)
  }
}

export function addJunctionInPage(page: SchematicPage, point: SchematicPoint): string {
  const id = nextId('j-', page.junctions.map((item) => item.id))
  page.junctions.push({ id, x: snap(point.x), y: snap(point.y) })
  return id
}
