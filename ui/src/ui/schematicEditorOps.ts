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
import { symbolInner, type SymbolDef } from './symbolLibrary'
import {
  distanceToSegment,
  nextId,
  normalizeRotation,
  snap,
  wirePolyline
} from './schematicEditorModel'

export interface EditorSelection {
  kind: 'node' | 'wire' | 'junction'
  id: string
}

export function clonePage(page: SchematicPage): SchematicPage {
  return JSON.parse(JSON.stringify(page)) as SchematicPage
}

export function symbolMarkup(symbol: SymbolDef | undefined): string {
  return symbol ? symbolInner(symbol) : ''
}

interface WireSegment {
  a: SchematicPoint
  b: SchematicPoint
  wireIndex: number
}

function wireSegments(page: SchematicPage): WireSegment[] {
  const out: WireSegment[] = []
  page.wires.forEach((wire, wireIndex) => {
    const points = wirePolyline(page, wire)
    for (let i = 0; i < points.length - 1; i += 1) {
      out.push({ a: points[i], b: points[i + 1], wireIndex })
    }
  })
  return out
}

function closestOnSegment(
  point: SchematicPoint,
  a: SchematicPoint,
  b: SchematicPoint
): { point: SchematicPoint; distance: number } {
  const dx = b.x - a.x
  const dy = b.y - a.y
  const len2 = dx * dx + dy * dy
  if (len2 < 1e-9) {
    return { point: { ...a }, distance: Math.hypot(point.x - a.x, point.y - a.y) }
  }
  const t = Math.max(0, Math.min(1, ((point.x - a.x) * dx + (point.y - a.y) * dy) / len2))
  const projected = { x: a.x + t * dx, y: a.y + t * dy }
  return { point: projected, distance: Math.hypot(point.x - projected.x, point.y - projected.y) }
}

function segmentIntersection(a: WireSegment, b: WireSegment): SchematicPoint | null {
  const rx = a.b.x - a.a.x
  const ry = a.b.y - a.a.y
  const sx = b.b.x - b.a.x
  const sy = b.b.y - b.a.y
  const denom = rx * sy - ry * sx
  if (Math.abs(denom) < 1e-9) return null
  const t = ((b.a.x - a.a.x) * sy - (b.a.y - a.a.y) * sx) / denom
  const u = ((b.a.x - a.a.x) * ry - (b.a.y - a.a.y) * rx) / denom
  if (t < -1e-6 || t > 1 + 1e-6 || u < -1e-6 || u > 1 + 1e-6) return null
  return { x: a.a.x + t * rx, y: a.a.y + t * ry }
}

/** 判断连接点是否落在某条导线上（与后端 0.8mm 容差一致）。 */
export function pointOnPageWires(
  page: SchematicPage,
  point: SchematicPoint,
  tolerance = 0.8
): boolean {
  return wireSegments(page).some(
    (segment) => distanceToSegment(point, segment.a, segment.b) <= tolerance
  )
}

/**
 * 放置连接点时把点吸附到导线上：
 * - 靠近两条导线交叉处时优先吸到交点，避免只并到其中一条；
 * - 只靠近一条导线时吸到最近导线上的垂足；
 * - 附近没有导线则返回最近导线垂足（没有就是 null，由调用方退回 5mm 网格）。
 */
export function nearestJunctionPoint(
  page: SchematicPage,
  point: SchematicPoint,
  maxDistance = 6
): SchematicPoint | null {
  const segments = wireSegments(page)
  let best: SchematicPoint | null = null
  let bestDistance = maxDistance
  const nearWires = new Set<number>()
  for (const segment of segments) {
    const hit = closestOnSegment(point, segment.a, segment.b)
    if (hit.distance <= maxDistance) {
      nearWires.add(segment.wireIndex)
      if (hit.distance <= bestDistance) {
        bestDistance = hit.distance
        best = hit.point
      }
    }
  }
  if (nearWires.size >= 2) {
    let crossing: SchematicPoint | null = null
    let crossingDistance = maxDistance
    for (let i = 0; i < segments.length; i += 1) {
      for (let j = i + 1; j < segments.length; j += 1) {
        if (segments[i].wireIndex === segments[j].wireIndex) continue
        const hit = segmentIntersection(segments[i], segments[j])
        if (!hit) continue
        const distance = Math.hypot(point.x - hit.x, point.y - hit.y)
        if (distance <= crossingDistance) {
          crossingDistance = distance
          crossing = hit
        }
      }
    }
    if (crossing) return crossing
  }
  return best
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
