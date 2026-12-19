/**
 * 4.1–4.5 线束展开图布局（纯函数，不碰 DOM / api）。
 *
 * 输入是走向树（含阶段 3 的固定点与包覆），输出可直接渲染的折线路径、固定点 / 包覆坐标，
 * 以及工艺约束提示。所有坐标都是世界坐标（像素），不写回任何持久化数据。
 *
 * 两种模式：
 * - `proportional`（4.2）：段长按 `长度 × 统一比例` 排布；未填长度的段按已填段中位数占位，
 *   并在 `notes` 里明确标出，绝不假装是实测；
 * - `equal`：每段等长，仅用于拓扑示意，不代表真实比例。
 */
import type { FixedPointRow, ProtectionRow, TreeDoc, TreeNodeRow, TreeSegmentRow } from '../../api/harness'

export type ExpandedMode = 'proportional' | 'equal'

export type ExpandedNoteLevel = 'warn' | 'info'

export interface ExpandedNote {
  level: ExpandedNoteLevel
  segmentId: string
  text: string
}

export interface ExpandedPoint {
  x: number
  y: number
}

export interface ExpandedSegment {
  id: string
  from: string
  to: string
  fromLabel: string
  toLabel: string
  /** 水平段 + 垂直段两截组成的折线路径（至少 2 个点）。 */
  path: ExpandedPoint[]
  /** 图上长度（px）。 */
  px: number
  lenMm: number | null
  /** 是否按真实长度比例绘制。 */
  proportional: boolean
  depth: number
}

export interface ExpandedNode {
  id: string
  label: string
  x: number
  y: number
  kind: string
}

export interface ExpandedFixedMark {
  id: string
  segmentId: string
  x: number
  y: number
  label: string
  kind: string
  /** 位置未填时为 true（图上按段中点占位）。 */
  guessed: boolean
}

export interface ExpandedProtectionMark {
  id: string
  segmentId: string
  path: ExpandedPoint[]
  label: string
  material: string
  color: string
  /** 起止未填全，图上只作示意。 */
  guessed: boolean
}

export interface ExpandedLayout {
  mode: ExpandedMode
  proportional: boolean
  width: number
  height: number
  segments: ExpandedSegment[]
  nodes: ExpandedNode[]
  fixed: ExpandedFixedMark[]
  protections: ExpandedProtectionMark[]
  notes: ExpandedNote[]
}

export interface ExpandedInput {
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  fixedPoints?: FixedPointRow[]
  protections?: ProtectionRow[]
}

const ROW_H = 86
const PAD = 48
const MIN_SPAN_PX = 620
const EQUAL_STEP = 140

export function expandedTitle(mode: ExpandedMode): string {
  return mode === 'proportional' ? '线束展开图（按长度比例）' : '线束展开图（等长示意，不按比例）'
}

export function expandedInputOf(tree: TreeDoc | ExpandedInput): ExpandedInput {
  return {
    nodes: tree.nodes,
    segments: tree.segments,
    fixedPoints: tree.fixedPoints ?? [],
    protections: tree.protections ?? []
  }
}

function labelOf(nodes: TreeNodeRow[], id: string): string {
  const node = nodes.find((item) => item.id === id)
  return node?.name || node?.connector || node?.id || id
}

function median(values: number[]): number {
  if (values.length === 0) return 500
  const sorted = [...values].sort((a, b) => a - b)
  const mid = Math.floor(sorted.length / 2)
  return sorted.length % 2 === 1 ? sorted[mid] : Math.round((sorted[mid - 1] + sorted[mid]) / 2)
}

interface NodePos {
  x: number
  y: number
  depth: number
}

/** 把折线按长度比例取点：`t` 0..1 沿总长。 */
export function pointAlong(path: ExpandedPoint[], t: number): ExpandedPoint {
  if (path.length === 0) return { x: 0, y: 0 }
  if (path.length === 1) return path[0]
  const lens: number[] = []
  let total = 0
  for (let i = 1; i < path.length; i += 1) {
    const len = Math.abs(path[i].x - path[i - 1].x) + Math.abs(path[i].y - path[i - 1].y)
    lens.push(len)
    total += len
  }
  if (total === 0) return path[0]
  let remaining = Math.max(0, Math.min(1, t)) * total
  for (let i = 0; i < lens.length; i += 1) {
    if (remaining <= lens[i] || i === lens.length - 1) {
      const ratio = lens[i] === 0 ? 0 : Math.min(1, remaining / lens[i])
      return {
        x: path[i].x + (path[i + 1].x - path[i].x) * ratio,
        y: path[i].y + (path[i + 1].y - path[i].y) * ratio
      }
    }
    remaining -= lens[i]
  }
  return path[path.length - 1]
}

/** 折线切片：取 `t0..t1` 之间的子路径（用于按起止里程画包覆带）。 */
export function slicePath(path: ExpandedPoint[], t0: number, t1: number): ExpandedPoint[] {
  const a = Math.max(0, Math.min(1, t0))
  const b = Math.max(a, Math.min(1, t1))
  const out: ExpandedPoint[] = [pointAlong(path, a)]
  const lens: number[] = []
  let total = 0
  for (let i = 1; i < path.length; i += 1) {
    const len = Math.abs(path[i].x - path[i - 1].x) + Math.abs(path[i].y - path[i - 1].y)
    lens.push(len)
    total += len
  }
  if (total === 0) return out
  let acc = 0
  for (let i = 0; i < lens.length; i += 1) {
    acc += lens[i]
    const t = acc / total
    if (t > a && t < b) out.push(path[i + 1])
  }
  const end = pointAlong(path, b)
  const last = out[out.length - 1]
  if (last.x !== end.x || last.y !== end.y) out.push(end)
  // 去掉相邻重复点
  return out.filter((p, i) => i === 0 || p.x !== out[i - 1].x || p.y !== out[i - 1].y)
}

function validateNotes(input: ExpandedInput, knownMedian: number | null): ExpandedNote[] {
  const notes: ExpandedNote[] = []
  const segById = new Map(input.segments.map((seg) => [seg.id, seg]))
  for (const seg of input.segments) {
    if (seg.lengthMm === null || !(seg.lengthMm > 0)) {
      notes.push({
        level: 'warn',
        segmentId: seg.id,
        text: `分支段 ${seg.id} 未填长度${knownMedian !== null ? `，按已填段中位数 ${knownMedian} mm 占位` : '，按 500 mm 等长占位'}`
      })
    } else if (seg.lengthSrc && seg.lengthSrc !== '实测') {
      notes.push({
        level: 'info',
        segmentId: seg.id,
        text: `分支段 ${seg.id} 长度为 ${seg.lengthMm} mm（来源：${seg.lengthSrc}，非实测值需复核）`
      })
    }
  }
  for (const fp of input.fixedPoints ?? []) {
    const seg = segById.get(fp.segmentId)
    if (!seg) {
      notes.push({ level: 'warn', segmentId: fp.segmentId, text: `固定点 ${fp.id || fp.kind} 挂在不存在的分支段 ${fp.segmentId}` })
      continue
    }
    if (fp.positionMm === null) {
      notes.push({ level: 'warn', segmentId: seg.id, text: `固定点「${fp.name || fp.kind || fp.code || fp.id}」未填位置，图上暂按段中点示意` })
    } else if (!(fp.positionMm >= 0) || (seg.lengthMm !== null && fp.positionMm > seg.lengthMm)) {
      notes.push({ level: 'warn', segmentId: seg.id, text: `固定点「${fp.name || fp.kind}」位置 ${fp.positionMm} mm 超出分支段 ${seg.id} 长度` })
    }
    if (!fp.code.trim() && !fp.name.trim()) {
      notes.push({ level: 'warn', segmentId: seg.id, text: `固定点「${fp.kind || fp.id}」缺少件号 / 名称` })
    }
  }
  for (const pr of input.protections ?? []) {
    const seg = segById.get(pr.segmentId)
    if (!seg) {
      notes.push({ level: 'warn', segmentId: pr.segmentId, text: `包覆 ${pr.id || pr.material} 挂在不存在的分支段 ${pr.segmentId}` })
      continue
    }
    const start = pr.startMm ?? 0
    const end = pr.endMm ?? seg.lengthMm
    if (end !== null && start > end) {
      notes.push({ level: 'warn', segmentId: seg.id, text: `包覆「${pr.material}」起点 ${start} mm 大于终点 ${end} mm` })
    }
    if (seg.lengthMm !== null && end !== null && end > seg.lengthMm) {
      notes.push({ level: 'warn', segmentId: seg.id, text: `包覆「${pr.material}」终点 ${end} mm 超出分支段 ${seg.id} 长度 ${seg.lengthMm} mm` })
    }
    if (pr.overlapPct !== null && pr.overlapPct > 100) {
      notes.push({ level: 'warn', segmentId: seg.id, text: `包覆「${pr.material}」搭接率 ${pr.overlapPct}% 超过 100%` })
    }
    if (!pr.material.trim()) {
      notes.push({ level: 'warn', segmentId: seg.id, text: `分支段 ${seg.id} 的包覆缺少材料` })
    }
  }
  // 4.4 工艺约束：同一段相邻固定点间距过大提醒（> 600 mm），避免线束下垂。
  const bySeg = new Map<string, number[]>()
  for (const fp of input.fixedPoints ?? []) {
    if (fp.positionMm === null) continue
    const list = bySeg.get(fp.segmentId) ?? []
    list.push(fp.positionMm)
    bySeg.set(fp.segmentId, list)
  }
  for (const [segId, positions] of bySeg) {
    const seg = segById.get(segId)
    const start = 0
    const end = seg?.lengthMm ?? null
    const sorted = [...new Set(positions)].sort((a, b) => a - b)
    if (end !== null && sorted.length > 0) {
      if (sorted[0] - start > 600) {
        notes.push({ level: 'warn', segmentId: segId, text: `分支段 ${segId} 从起点到第一个固定点间距 ${sorted[0]} mm，超过 600 mm 建议加固定点` })
      }
      if (end - sorted[sorted.length - 1] > 600) {
        notes.push({ level: 'warn', segmentId: segId, text: `分支段 ${segId} 最后一个固定点距段末 ${end - sorted[sorted.length - 1]} mm，超过 600 mm 建议加固定点` })
      }
    }
    for (let i = 1; i < sorted.length; i += 1) {
      if (sorted[i] - sorted[i - 1] > 600) {
        notes.push({ level: 'warn', segmentId: segId, text: `分支段 ${segId} 相邻固定点间距 ${sorted[i] - sorted[i - 1]} mm，超过 600 mm 建议加固定点` })
      }
    }
  }
  return notes
}

/**
 * 排布展开图。
 *
 * 树根 = 没有入边的节点（多条根按给定顺序依次错开）。x 沿主走向按段长累加；y 按叶子顺序分行，
 * 内部节点取子节点 y 的平均 —— 分支自然落在两子之间，不需要手工摆位。
 */
export function layoutExpanded(input: ExpandedInput, mode: ExpandedMode): ExpandedLayout {
  const { nodes, segments } = input
  const children = new Map<string, TreeSegmentRow[]>()
  const hasParent = new Set<string>()
  for (const seg of segments) {
    const arr = children.get(seg.from) ?? []
    arr.push(seg)
    children.set(seg.from, arr)
    hasParent.add(seg.to)
  }
  const roots = nodes.filter((node) => !hasParent.has(node.id))
  for (const seg of segments) {
    for (const id of [seg.from, seg.to]) {
      if (!nodes.some((node) => node.id === id) && !roots.some((node) => node.id === id)) {
        roots.push({ id, kind: '分支点', connector: '', name: id, remark: '', coord: '' } as TreeNodeRow)
      }
    }
  }

  const known = segments.map((seg) => seg.lengthMm).filter((v): v is number => v !== null && v > 0)
  const med = known.length > 0 ? median(known) : null
  const fallback = med ?? 500
  const effLen = (seg: TreeSegmentRow): number => (seg.lengthMm !== null && seg.lengthMm > 0 ? seg.lengthMm : fallback)
  const hasUnknown = segments.some((seg) => seg.lengthMm === null || !(seg.lengthMm > 0))

  // 统一比例：让最长根到叶路径占 MIN_SPAN_PX；段为 0 时退回 1。
  let unit = 1
  if (mode === 'proportional') {
    let longest = 0
    const walkSpan = (id: string, acc: number, seen: Set<string>): void => {
      if (seen.has(id)) return
      seen.add(id)
      const nextSeen = new Set(seen)
      const outs = children.get(id) ?? []
      if (outs.length === 0) {
        longest = Math.max(longest, acc)
        return
      }
      for (const seg of outs) walkSpan(seg.to, acc + effLen(seg), nextSeen)
    }
    for (const root of roots) walkSpan(root.id, 0, new Set())
    unit = longest > 0 ? Math.max(0.01, Math.min(0.6, MIN_SPAN_PX / longest)) : 0.3
  }

  const pos = new Map<string, NodePos>()
  const placedSegments = new Map<string, ExpandedSegment>()
  let nextRow = 0

  // 先递归求每个子树的 y（叶子占一行，内部取均值），再写坐标。
  const layoutSubtree = (nodeId: string, x: number, depth: number, seen: Set<string>): { y: number; bottomRow: number } | null => {
    if (seen.has(nodeId)) return null
    const outs = (children.get(nodeId) ?? []).filter((seg) => !seen.has(seg.to))
    if (outs.length === 0) {
      const y = PAD + nextRow * ROW_H
      nextRow += 1
      pos.set(nodeId, { x, y, depth })
      return { y, bottomRow: nextRow }
    }
    const nextSeen = new Set(seen)
    nextSeen.add(nodeId)
    const childYs: number[] = []
    let maxRow = nextRow
    for (const seg of outs) {
      const dx = mode === 'equal' ? EQUAL_STEP : Math.max(4, effLen(seg) * unit)
      const child = layoutSubtree(seg.to, x + dx, depth + 1, nextSeen)
      if (child === null) continue
      childYs.push(child.y)
      maxRow = Math.max(maxRow, child.bottomRow)
    }
    const y = childYs.length > 0 ? childYs.reduce((a, b) => a + b, 0) / childYs.length : PAD + nextRow * ROW_H
    pos.set(nodeId, { x, y, depth })
    return { y, bottomRow: maxRow }
  }

  for (const root of roots) layoutSubtree(root.id, PAD, 0, new Set())

  // 按段生成折线：先水平走到子 x，再垂直落到子 y。
  for (const seg of segments) {
    const a = pos.get(seg.from)
    const b = pos.get(seg.to)
    if (!a || !b) continue
    const path: ExpandedPoint[] =
      Math.abs(b.x - a.x) < 0.5
        ? [{ x: a.x, y: a.y }, { x: b.x, y: b.y }]
        : [{ x: a.x, y: a.y }, { x: b.x, y: a.y }, { x: b.x, y: b.y }]
    const dx = Math.abs(b.x - a.x)
    const dy = Math.abs(b.y - a.y)
    const px = dx + dy
    const proportional = mode === 'proportional' && seg.lengthMm !== null && seg.lengthMm > 0
    placedSegments.set(seg.id, {
      id: seg.id,
      from: seg.from,
      to: seg.to,
      fromLabel: labelOf(nodes, seg.from),
      toLabel: labelOf(nodes, seg.to),
      path,
      px,
      lenMm: seg.lengthMm ?? null,
      proportional,
      depth: b.depth
    })
  }

  const placedNodes: ExpandedNode[] = [...pos.entries()].map(([id, p]) => ({
    id,
    label: labelOf(nodes, id),
    x: p.x,
    y: p.y,
    kind: nodes.find((node) => node.id === id)?.kind ?? '分支点'
  }))

  const fixed: ExpandedFixedMark[] = []
  for (const fp of input.fixedPoints ?? []) {
    const seg = placedSegments.get(fp.segmentId)
    if (!seg) continue
    const len = seg.lenMm !== null && seg.lenMm > 0 ? seg.lenMm : null
    const guessed = fp.positionMm === null || len === null
    const t = len !== null && fp.positionMm !== null ? fp.positionMm / len : 0.5
    const p = pointAlong(seg.path, t)
    fixed.push({
      id: fp.id,
      segmentId: fp.segmentId,
      x: p.x,
      y: p.y,
      label: fp.code || fp.name || fp.kind || '固定点',
      kind: fp.kind,
      guessed
    })
  }

  const protections: ExpandedProtectionMark[] = []
  for (const pr of input.protections ?? []) {
    const seg = placedSegments.get(pr.segmentId)
    if (!seg) continue
    const len = seg.lenMm
    const start = pr.startMm ?? 0
    const end = pr.endMm ?? len
    const guessed = pr.startMm === null || pr.endMm === null || len === null
    let t0 = len !== null && len > 0 ? start / len : 0
    let t1 = len !== null && len > 0 && end !== null ? end / len : 1
    if (!(t0 >= 0)) t0 = 0
    if (t1 < t0) t1 = t0
    t0 = Math.min(1, t0)
    t1 = Math.min(1, t1)
    protections.push({
      id: pr.id,
      segmentId: pr.segmentId,
      path: slicePath(seg.path, t0, t1),
      label: [pr.material, pr.spec, pr.color].filter(Boolean).join(' ') || '包覆',
      material: pr.material,
      color: pr.color,
      guessed
    })
  }

  const notes = validateNotes(input, med)
  const maxX = Math.max(PAD * 2, ...placedNodes.map((n) => n.x))
  const maxY = Math.max(PAD * 2, ...placedNodes.map((n) => n.y))
  return {
    mode,
    proportional: mode === 'proportional' && !hasUnknown && segments.length > 0,
    width: Math.ceil(maxX + PAD + 120),
    height: Math.ceil(maxY + PAD + 40),
    segments: [...placedSegments.values()],
    nodes: placedNodes,
    fixed,
    protections,
    notes
  }
}

/** 给界面 / 导出用的包覆带颜色（按材料，不引入新依赖）。 */
export function protectionColor(material: string): string {
  if (material.includes('波纹')) return '#4a6fa5'
  if (material.includes('热缩')) return '#b5651d'
  if (material.includes('护套')) return '#5b7f5b'
  if (material.includes('护圈')) return '#8a5a9e'
  return '#c9a227'
}