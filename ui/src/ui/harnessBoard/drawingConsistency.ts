/**
 * 5.1 跨图一致性 + 5.2 DFM / 电气校验（阶段 3/4 增量规则）。
 *
 * 口径：同一份线束数据在原理图（导线端点 + 孔位表）、线束图（走向树）、展开图（长度/固定点/
 * 包覆）三张图上必须指得通。这里只做**能明确判定的不一致**，不猜意图；每条问题都带来源图种，
 * 界面上能直接说清「哪张图对不上」。
 */
import type {
  AttachmentRow,
  ConnectorRow,
  FixedPointRow,
  PinRow,
  PinSetRow,
  ProtectionRow,
  SpliceRow,
  TreeNodeRow,
  TreeSegmentRow,
  WireDoc,
  WireRow
} from '../../api/harness'
import { externalEndpointLabel, isExternalEndpoint } from '../harnessWire'

export type ConsistencySource = '原理图' | '线束图' | '展开图'

export interface ConsistencyIssue {
  id: string
  severity: 'error' | 'warn'
  /** 以哪张图为主发现的问题（另图缺失）。 */
  source: ConsistencySource
  /** 5.1 跨图不一致 / 5.2 DFM / 5.2 电气。 */
  kind: 'consistency' | 'dfm' | 'electrical'
  text: string
}

export interface ConsistencyInput {
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  wires: Pick<WireDoc, 'wires' | 'splices'>
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  fixedPoints?: FixedPointRow[]
  protections?: ProtectionRow[]
  attachments?: AttachmentRow[]
}

function pinListOf(set: PinSetRow | undefined): PinRow[] {
  if (!set) return []
  return Object.values(set.configs ?? {}).flat()
}

function shortNode(node: TreeNodeRow | undefined, fallback: string): string {
  return node?.name || node?.connector || node?.id || fallback
}

/** 导线的两端是否能在接插件 / 并接点里找到。 */
function checkWireEnd(
  wire: WireRow,
  side: '起点' | '终点',
  connectorId: string,
  pin: string,
  node: string,
  ctx: {
    connectorIds: Set<string>
    pinNumbers: Map<string, Set<string>>
    spliceIds: Set<string>
    connectorsById: Map<string, ConnectorRow>
  },
  out: ConsistencyIssue[]
): void {
  const no = wire.no || wire.id
  if (node !== '') {
    if (connectorId !== '' || pin !== '') {
      out.push({
        id: `wire:${wire.id}:${side}:both`,
        severity: 'error',
        source: '原理图',
        kind: 'consistency',
        text: `导线 ${no} ${side}同时填了节点端点和接插件孔位，图上会产生两个不同端点`
      })
    }
    if (isExternalEndpoint(node)) {
      const label = externalEndpointLabel(node)
      if (label.includes('格式不对')) {
        out.push({
          id: `wire:${wire.id}:${side}:external`,
          severity: 'error',
          source: '原理图',
          kind: 'consistency',
          text: `导线 ${no} ${side}的外部端点格式不对：${node}`
        })
      }
      return
    }
    if (!ctx.spliceIds.has(node)) {
      out.push({
        id: `wire:${wire.id}:${side}:splice`,
        severity: 'error',
        source: '原理图',
        kind: 'consistency',
        text: `导线 ${no} ${side}指向的并接点 ${node} 在线束并接点表里不存在`
      })
    }
    return
  }
  if (connectorId === '' || pin === '') {
    out.push({
      id: `wire:${wire.id}:${side}:empty`,
      severity: 'error',
      source: '原理图',
      kind: 'consistency',
      text: `导线 ${no} ${side}缺少接插件或孔号，原理图 / 接线图都画不出来`
    })
    return
  }
  if (!ctx.connectorIds.has(connectorId)) {
    out.push({
      id: `wire:${wire.id}:${side}:connector`,
      severity: 'error',
      source: '原理图',
      kind: 'consistency',
      text: `导线 ${no} ${side}引用的接插件 ${connectorId} 在线束接插件表里不存在`
    })
    return
  }
  const pins = ctx.pinNumbers.get(connectorId)
  if (!pins || !pins.has(pin)) {
    const code = ctx.connectorsById.get(connectorId)?.code || connectorId
    out.push({
      id: `wire:${wire.id}:${side}:pin`,
      severity: 'error',
      source: '原理图',
      kind: 'consistency',
      text: `导线 ${no} ${side}的孔号 ${code}-${pin} 在该接插件孔位表里不存在`
    })
  }
}

export function checkHarnessConsistency(input: ConsistencyInput): ConsistencyIssue[] {
  const out: ConsistencyIssue[] = []
  const connectorIds = new Set(input.connectors.map((item) => item.id))
  const connectorsById = new Map(input.connectors.map((item) => [item.id, item]))
  const pinNumbers = new Map<string, Set<string>>()
  for (const set of input.pins) {
    const current = pinNumbers.get(set.connector) ?? new Set<string>()
    for (const pin of pinListOf(set)) current.add(pin.no)
    pinNumbers.set(set.connector, current)
  }
  const spliceIds = new Set((input.wires.splices as SpliceRow[]).map((item) => item.id))

  // 5.1 原理图 ↔ 孔位 / 并接点；同时统计孔位被多根线占用（5.2 电气）。
  const pinUse = new Map<string, string[]>()
  for (const wire of input.wires.wires) {
    const ctx = { connectorIds, pinNumbers, spliceIds, connectorsById }
    checkWireEnd(wire, '起点', wire.fromConnector, wire.fromPin, wire.fromNode, ctx, out)
    checkWireEnd(wire, '终点', wire.toConnector, wire.toPin, wire.toNode, ctx, out)
    const endpoints: [string, string, string][] = [
      [wire.fromConnector, wire.fromPin, '起点'],
      [wire.toConnector, wire.toPin, '终点']
    ]
    for (const [connectorId, pin, side] of endpoints) {
      if (!connectorId || !pin) continue
      const key = `${connectorId}:${pin}`
      const list = pinUse.get(key) ?? []
      list.push(`${wire.no || wire.id}（${side}）`)
      pinUse.set(key, list)
    }
  }
  for (const [key, users] of pinUse) {
    if (users.length <= 1) continue
    const [connectorId, pin] = key.split(':')
    const code = connectorsById.get(connectorId)?.code || connectorId
    out.push({
      id: `pin:${key}:multi`,
      severity: 'error',
      source: '原理图',
      kind: 'electrical',
      text: `孔位 ${code}-${pin} 被 ${users.length} 根导线同时占用：${users.join('、')}（同一孔位只允许一根线，分支应走并接点）`
    })
  }

  // 5.1 走向树 ↔ 接插件 / 导线：
  const nodeIds = new Set(input.nodes.map((node) => node.id))
  const segmentIds = new Set(input.segments.map((seg) => seg.id))
  for (const node of input.nodes) {
    if (node.kind === '接插件' && node.connector && !connectorIds.has(node.connector)) {
      out.push({
        id: `node:${node.id}:connector`,
        severity: 'error',
        source: '线束图',
        kind: 'consistency',
        text: `走向节点「${shortNode(node, node.id)}」指向的接插件 ${node.connector} 已不存在（悬空引用）`
      })
    }
  }
  let rootCount = 0
  const childCount = new Map<string, number>()
  for (const seg of input.segments) {
    if (!nodeIds.has(seg.from) || !nodeIds.has(seg.to)) {
      out.push({
        id: `seg:${seg.id}:endpoint`,
        severity: 'error',
        source: '线束图',
        kind: 'consistency',
        text: `分支段 ${seg.id} 指向不存在的节点（${!nodeIds.has(seg.from) ? seg.from : ''}${!nodeIds.has(seg.from) && !nodeIds.has(seg.to) ? '、' : ''}${!nodeIds.has(seg.to) ? seg.to : ''}）`
      })
    }
    childCount.set(seg.to, (childCount.get(seg.to) ?? 0) + 1)
    if (seg.lengthMm === null || seg.lengthMm <= 0) {
      out.push({
        id: `seg:${seg.id}:length`,
        severity: 'warn',
        source: '展开图',
        kind: 'dfm',
        text: `分支段 ${seg.id} 没有有效长度，展开图只能按占位长度示意`
      })
    }
  }
  for (const node of input.nodes) {
    if (!childCount.has(node.id)) rootCount += 1
  }
  if (input.segments.length > 0 && rootCount !== 1) {
    out.push({
      id: 'tree:roots',
      severity: 'warn',
      source: '线束图',
      kind: 'consistency',
      text: `走向树有 ${rootCount} 个起点（正常应为 1 个），展开图会把它排成多段独立走线`
    })
  } else if (input.segments.length === 0 && input.wires.wires.length > 0) {
    out.push({
      id: 'tree:empty',
      severity: 'warn',
      source: '线束图',
      kind: 'consistency',
      text: '已有导线但走向树还是空的：展开图无段可画，请先在走向页铺开结构'
    })
  }
  for (const wire of input.wires.wires) {
    for (const segId of wire.segments ?? []) {
      if (!segmentIds.has(segId)) {
        out.push({
          id: `wire:${wire.id}:seg:${segId}`,
          severity: 'warn',
          source: '原理图',
          kind: 'consistency',
          text: `导线 ${wire.no || wire.id} 标注经过分支段 ${segId}，但走向树里已没有这一段`
        })
      }
    }
  }

  // 5.2 DFM：固定点 / 包覆 / 附件
  const segById = new Map(input.segments.map((seg) => [seg.id, seg]))
  const bySeg = new Map<string, number[]>()
  for (const fp of input.fixedPoints ?? []) {
    const seg = segById.get(fp.segmentId)
    if (!seg) {
      out.push({
        id: `fp:${fp.id}:seg`,
        severity: 'error',
        source: '展开图',
        kind: 'consistency',
        text: `固定点「${fp.code || fp.name || fp.id || fp.kind}」挂在已不存在的分支段 ${fp.segmentId}`
      })
      continue
    }
    if (fp.positionMm === null) {
      out.push({
        id: `fp:${fp.id}:pos`,
        severity: 'warn',
        source: '展开图',
        kind: 'dfm',
        text: `固定点「${fp.code || fp.name || fp.id}」未填位置（距段起点 mm），展开图只能放段中点示意`
      })
    } else {
      if (fp.positionMm < 0 || (seg.lengthMm !== null && fp.positionMm > seg.lengthMm)) {
        out.push({
          id: `fp:${fp.id}:range`,
          severity: 'error',
          source: '展开图',
          kind: 'dfm',
          text: `固定点「${fp.code || fp.name || fp.id}」位置 ${fp.positionMm} mm 超出分支段 ${seg.id}（${seg.lengthMm ?? '未填'} mm）`
        })
      }
      const list = bySeg.get(fp.segmentId) ?? []
      list.push(fp.positionMm)
      bySeg.set(fp.segmentId, list)
    }
    if (!fp.code.trim() && !fp.name.trim()) {
      out.push({
        id: `fp:${fp.id}:code`,
        severity: 'warn',
        source: '展开图',
        kind: 'dfm',
        text: `固定点 ${fp.id || fp.kind} 缺少件号与名称，无法采购或核对`
      })
    }
  }
  for (const [segId, positions] of bySeg) {
    const seg = segById.get(segId)
    if (!seg || seg.lengthMm === null || positions.length === 0) continue
    const sorted = [...new Set(positions)].sort((a, b) => a - b)
    if (sorted[0] > 600) {
      out.push({
        id: `fp:gap:${segId}:head`,
        severity: 'warn',
        source: '展开图',
        kind: 'dfm',
        text: `分支段 ${segId} 起点到第一个固定点间距 ${sorted[0]} mm，超过 600 mm 建议加固定点`
      })
    }
    if (seg.lengthMm - sorted[sorted.length - 1] > 600) {
      out.push({
        id: `fp:gap:${segId}:tail`,
        severity: 'warn',
        source: '展开图',
        kind: 'dfm',
        text: `分支段 ${segId} 最后一个固定点距段末 ${seg.lengthMm - sorted[sorted.length - 1]} mm，超过 600 mm 建议加固定点`
      })
    }
    for (let i = 1; i < sorted.length; i += 1) {
      if (sorted[i] - sorted[i - 1] > 600) {
        out.push({
          id: `fp:gap:${segId}:${i}`,
          severity: 'warn',
          source: '展开图',
          kind: 'dfm',
          text: `分支段 ${segId} 相邻固定点间距 ${sorted[i] - sorted[i - 1]} mm，超过 600 mm 建议加固定点`
        })
      }
    }
  }
  for (const pr of input.protections ?? []) {
    const seg = segById.get(pr.segmentId)
    if (!seg) {
      out.push({
        id: `pr:${pr.id}:seg`,
        severity: 'error',
        source: '展开图',
        kind: 'consistency',
        text: `包覆「${pr.material || pr.id}」挂在已不存在的分支段 ${pr.segmentId}`
      })
      continue
    }
    if (!pr.material.trim()) {
      out.push({
        id: `pr:${pr.id}:material`,
        severity: 'warn',
        source: '展开图',
        kind: 'dfm',
        text: `分支段 ${seg.id} 的包覆缺少材料`
      })
    }
    const start = pr.startMm ?? 0
    const end = pr.endMm ?? seg.lengthMm
    if (end !== null && start > end) {
      out.push({
        id: `pr:${pr.id}:range`,
        severity: 'error',
        source: '展开图',
        kind: 'dfm',
        text: `包覆「${pr.material || pr.id}」起点 ${start} mm 大于终点 ${end} mm`
      })
    }
    if (seg.lengthMm !== null && end !== null && end > seg.lengthMm) {
      out.push({
        id: `pr:${pr.id}:over`,
        severity: 'error',
        source: '展开图',
        kind: 'dfm',
        text: `包覆「${pr.material || pr.id}」终点 ${end} mm 超出分支段 ${seg.id} 长度 ${seg.lengthMm} mm`
      })
    }
    if (pr.overlapPct !== null && (pr.overlapPct < 0 || pr.overlapPct > 100)) {
      out.push({
        id: `pr:${pr.id}:overlap`,
        severity: 'error',
        source: '展开图',
        kind: 'dfm',
        text: `包覆「${pr.material || pr.id}」搭接率 ${pr.overlapPct}% 不在 0–100% 范围内`
      })
    }
  }
  for (const item of input.attachments ?? []) {
    if (!item.code.trim() && !item.name.trim()) {
      out.push({
        id: `at:${item.id}:empty`,
        severity: 'warn',
        source: '展开图',
        kind: 'dfm',
        text: `手工附件 ${item.id || item.kind} 既没有件号也没有名称，无法进入采购清单`
      })
    }
    if (!(item.qty > 0)) {
      out.push({
        id: `at:${item.id}:qty`,
        severity: 'warn',
        source: '展开图',
        kind: 'dfm',
        text: `手工附件「${item.code || item.name || item.id}」数量不大于 0`
      })
    }
  }
  return out
}

export function consistencySummary(issues: ConsistencyIssue[]): { errors: number; warnings: number; bySource: Record<ConsistencySource, number> } {
  const bySource: Record<ConsistencySource, number> = { 原理图: 0, 线束图: 0, 展开图: 0 }
  let errors = 0
  let warnings = 0
  for (const issue of issues) {
    bySource[issue.source] += 1
    if (issue.severity === 'error') errors += 1
    else warnings += 1
  }
  return { errors, warnings, bySource }
}