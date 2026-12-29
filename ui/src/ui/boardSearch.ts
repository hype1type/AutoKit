/**
 * 原理图画板搜索：按线号 / 接插件 / 孔位 / 网络找目标，返回统一的定位结果。
 * 纯函数，不碰 DOM；排序只按「编号完全匹配 → 前缀匹配 → 包含」做轻量优先级。
 */
import type { BoardModel } from './schematicBoard'

export type BoardSearchKind = 'node' | 'pin' | 'wire' | 'net'

export interface BoardSearchHit {
  kind: BoardSearchKind
  /** 节点 / 孔位 / 网络用 id；导线用 wire id。 */
  id: string
  /** 孔位命中时的孔号。 */
  pin?: string
  label: string
  sub: string
  score: number
}

function norm(value: string): string {
  return value.trim().toLowerCase()
}

function tokensOf(query: string): string[] {
  return norm(query)
    .split(/\s+/)
    .filter(Boolean)
}

function matchScore(query: string, tokens: string[], primary: string, haystack: string): number {
  const q = norm(query)
  if (!q) return -1
  const p = norm(primary)
  const h = norm(haystack)
  if (!tokens.every((token) => h.includes(token))) return -1
  if (p === q) return 0
  if (p.startsWith(q)) return 1
  if (p.includes(q)) return 2
  return 3
}

export function searchBoard(model: BoardModel, query: string, limit = 24): BoardSearchHit[] {
  const tokens = tokensOf(query)
  if (tokens.length === 0) return []
  const nodeByKey = new Map(model.nodes.map((node) => [node.key, node]))
  const hits: BoardSearchHit[] = []

  for (const node of model.nodes) {
    const kindText = { connector: '接插件', device: '器件', splice: '并接点', fuse: '保险丝', ground: '搭铁点' }[node.kind] ?? node.kind
    const primary = node.code || node.key
    const portText =
      node.kind === 'device' ? node.rows.map((row) => `${row.pin} ${row.signal} ${row.desc} ${row.bind ?? ''}`).join(' ') : ''
    const haystack = [node.code, node.name, node.sub, node.detail, node.id, node.key, kindText, node.rating, portText]
      .filter(Boolean)
      .join(' ')
    const score = matchScore(query, tokens, primary, haystack)
    if (score >= 0) {
      hits.push({
        kind: 'node',
        id: node.key,
        label: node.code || node.name || node.key,
        sub: [kindText, node.name, node.detail].filter(Boolean).join(' · '),
        score
      })
    }
    if (node.kind === 'connector') {
      for (const row of node.rows) {
        if (!row.pin) continue
        const pinLabel = `${node.code}.${row.pin}`
        const pinHay = [pinLabel, row.pin, row.signal, row.desc, row.bind, node.code, node.name, '孔位']
          .filter(Boolean)
          .join(' ')
        const pinScore = matchScore(query, tokens, pinLabel, pinHay)
        if (pinScore >= 0) {
          hits.push({
            kind: 'pin',
            id: node.key,
            pin: row.pin,
            label: pinLabel,
            sub: [node.name, row.signal || row.desc, row.bind ? `绑定 ${row.bind}` : ''].filter(Boolean).join(' · '),
            score: pinScore + 1
          })
        }
      }
    }
  }

  const endLabel = (end: { nodeKey: string; pin?: string }): string => {
    const node = nodeByKey.get(end.nodeKey)
    const name = node?.code || node?.name || end.nodeKey
    return end.pin ? `${name}.${end.pin}` : name
  }

  for (const wire of model.wires) {
    const from = endLabel(wire.from)
    const to = endLabel(wire.to)
    const fromSignal = wire.from.pin ? model.pinIndex[`${wire.from.nodeKey}#${wire.from.pin}`]?.signal ?? '' : ''
    const toSignal = wire.to.pin ? model.pinIndex[`${wire.to.nodeKey}#${wire.to.pin}`]?.signal ?? '' : ''
    const primary = wire.no || wire.id
    const haystack = [wire.no, wire.id, from, to, fromSignal, toSignal, wire.color, wire.color2, wire.remark]
      .filter(Boolean)
      .join(' ')
    const score = matchScore(query, tokens, primary, haystack)
    if (score >= 0) {
      hits.push({
        kind: 'wire',
        id: wire.id,
        label: wire.no || wire.id,
        sub: `${from} → ${to}${fromSignal || toSignal ? ` · ${fromSignal || toSignal}` : ''}`,
        score: score + 0.5
      })
    }
  }

  for (const net of model.nets) {
    const primary = net.label || net.id
    const haystack = [net.label, net.id, net.signals.join(' '), net.nodes.map((key) => nodeByKey.get(key)?.code ?? key).join(' ')]
      .filter(Boolean)
      .join(' ')
    const score = matchScore(query, tokens, primary, haystack)
    if (score >= 0) {
      hits.push({
        kind: 'net',
        id: net.id,
        label: net.label || `网络 ${net.id}`,
        sub: `${net.wires.length} 根线${net.signals.length ? ` · ${net.signals.slice(0, 3).join(' / ')}` : ''}`,
        score: score + 0.8
      })
    }
  }

  hits.sort((a, b) => a.score - b.score || a.label.localeCompare(b.label))
  const seen = new Set<string>()
  const out: BoardSearchHit[] = []
  for (const hit of hits) {
    const key = `${hit.kind}:${hit.id}:${hit.pin ?? ''}`
    if (seen.has(key)) continue
    seen.add(key)
    out.push(hit)
    if (out.length >= limit) break
  }
  return out
}