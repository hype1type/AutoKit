/**
 * 原理图绘制模式的前端即时检查：只做结构提示，最终回写校验仍由后端兜底。
 */
import type { SchematicPage } from '../api/schematicEditor'
import { pinAnchor } from './schematicEditorModel'
import { pointOnPageWires } from './schematicEditorOps'

export interface EditorIssue {
  severity: 'error' | 'warn'
  message: string
}

export function validateEditorPage(page: SchematicPage): EditorIssue[] {
  const out: EditorIssue[] = []
  checkNodeRefs(page, out)
  checkWireEndpoints(page, out)
  checkUnconnectedPins(page, out)
  checkNetLabels(page, out)
  checkJunctions(page, out)
  return out
}

function checkNodeRefs(page: SchematicPage, out: EditorIssue[]) {
  const seen = new Map<string, string>()
  for (const node of page.nodes) {
    if (node.kind === 'ground' || node.symbolId === 'ground') continue
    const ref = node.ref.trim()
    if (!ref) {
      out.push({ severity: 'error', message: `节点 ${node.id} 缺少位号` })
      continue
    }
    const other = seen.get(ref)
    if (other && other !== node.id) {
      out.push({ severity: 'error', message: `位号 ${ref} 重复（${other} 与 ${node.id}）` })
    }
    seen.set(ref, node.id)
    const emptyPort = node.pins.find((pin) => !(node.pinBindings[pin] ?? '').trim())
    if (emptyPort && node.kind !== 'ground') {
      out.push({ severity: 'error', message: `节点 ${ref} 的引脚 ${emptyPort} 还没映射功能端口` })
    }
    const ports = new Set<string>()
    for (const pin of node.pins) {
      const port = (node.pinBindings[pin] ?? '').trim()
      if (!port) continue
      if (ports.has(port)) {
        out.push({ severity: 'error', message: `节点 ${ref} 的功能端口 ${port} 被重复映射` })
      }
      ports.add(port)
    }
  }
}

function checkWireEndpoints(page: SchematicPage, out: EditorIssue[]) {
  const nodes = new Map(page.nodes.map((node) => [node.id, node]))
  for (const wire of page.wires) {
    const endpoints = [wire.from, wire.to]
    for (const end of endpoints) {
      const node = nodes.get(end.nodeId)
      if (!node || !node.pins.includes(end.pinId)) {
        out.push({ severity: 'error', message: `导线 ${wire.id} 的端点不存在` })
        break
      }
    }
  }
}

function checkUnconnectedPins(page: SchematicPage, out: EditorIssue[]) {
  const used = new Set<string>()
  for (const wire of page.wires) {
    used.add(`${wire.from.nodeId}:${wire.from.pinId}`)
    used.add(`${wire.to.nodeId}:${wire.to.pinId}`)
  }
  for (const node of page.nodes) {
    for (const pin of node.pins) {
      if (!used.has(`${node.id}:${pin}`)) {
        out.push({
          severity: 'warn',
          message: `节点 ${node.ref || node.id} 的引脚 ${pin} 还没接线`
        })
      }
    }
  }
}

function checkNetLabels(page: SchematicPage, out: EditorIssue[]) {
  const wireIds = new Set(page.wires.map((wire) => wire.id))
  for (const label of page.netLabels) {
    if (!wireIds.has(label.wireId)) {
      out.push({ severity: 'error', message: `网络标签「${label.text}」挂在不存在的导线上` })
    }
  }
  for (const wire of page.wires) {
    if (!pinAnchorOfWire(page, wire)) {
      out.push({ severity: 'warn', message: `导线 ${wire.id} 的引脚锚点暂时算不出来` })
    }
  }
}

function pinAnchorOfWire(page: SchematicPage, wire: SchematicPage['wires'][number]): boolean {
  const from = page.nodes.find((node) => node.id === wire.from.nodeId)
  const to = page.nodes.find((node) => node.id === wire.to.nodeId)
  return Boolean(from && to && pinAnchor(from, wire.from.pinId) && pinAnchor(to, wire.to.pinId))
}

function checkJunctions(page: SchematicPage, out: EditorIssue[]) {
  for (const junction of page.junctions) {
    if (!pointOnPageWires(page, junction, 0.8)) {
      out.push({
        severity: 'error',
        message: `连接点 ${junction.id} 没有落在任何导线上（删除后重新点在导线上）`
      })
    }
  }
}

export function summarizeIssues(issues: EditorIssue[]): string {
  const errors = issues.filter((item) => item.severity === 'error').length
  const warns = issues.length - errors
  if (!errors && !warns) return '结构检查通过'
  return `结构检查：${errors} 个错误 · ${warns} 个警告`
}