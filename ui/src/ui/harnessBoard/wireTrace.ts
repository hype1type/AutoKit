/**
 * 走线追踪（单根导线 / 一条信号名）要挑出来的东西 —— 纯函数，可单测。
 *
 * 复用校验聚焦的 `PinFocus`（哪几台的哪几个孔 + 经过哪几段束），画布那一套裁切
 * 和淡显逻辑就能原样复用，不用再写第二套高亮。额外带上并接点（导线端点落在并接点时
 * 那个实心点也要跟着亮）和线色（高亮中线用线色，而不是一律强调蓝）。
 */
import type { ConnectorRow, PinSetRow, SpliceRow, TreeDoc, WireRow } from '../../api/harness'
import type { PinFocus } from './issueFocus'
import { wireSegmentsOf } from './issueFocus'
import { pinsOfSet, wireEndLabel } from './pinTable'

export interface TraceContext {
  wires: WireRow[]
  pinSets: PinSetRow[]
  connectors: ConnectorRow[]
  splices: SpliceRow[]
  tree: TreeDoc | null
}

export interface WireTrace {
  /** 单线 = 导线 id；信号 = `signal:<名字>`。 */
  key: string
  kind: 'wire' | 'signal'
  /** 图上/面板上显示的名字（导线号 或 信号名）。 */
  label: string
  /** 线色原值（中文色名）；空 = 多色混在一起，画布退回强调色。 */
  color: string
  /** 挑出来的孔与束段（和校验聚焦同一结构）。 */
  focus: PinFocus
  /** 经过/落在的并接点 id。 */
  splices: Set<string>
  /** 这条追踪涉及哪几根线。 */
  wireIds: string[]
}

function addPin(pins: Map<string, Set<string>>, connector: string, pin: string): void {
  if (connector === '' || pin === '') return
  let set = pins.get(connector)
  if (set === undefined) {
    set = new Set<string>()
    pins.set(connector, set)
  }
  set.add(pin)
}

/** 一根导线的端点孔 + 经过束段 + 端点并接点。 */
function traceOfWire(wire: WireRow, ctx: TraceContext): { focus: PinFocus; splices: Set<string> } {
  const pins = new Map<string, Set<string>>()
  addPin(pins, wire.fromConnector, wire.fromPin)
  addPin(pins, wire.toConnector, wire.toPin)
  const segments = wireSegmentsOf(wire, ctx.tree)
  return { focus: { pins, segments }, splices: spliceIdsOf(wire, ctx.splices) }
}

function spliceIdsOf(wire: WireRow, splices: SpliceRow[]): Set<string> {
  const found = new Set<string>()
  const ids = new Set(splices.map((item) => item.id))
  for (const node of [wire.fromNode ?? '', wire.toNode ?? '']) {
    if (node !== '' && ids.has(node)) found.add(node)
  }
  return found
}

function colorCommon(wires: WireRow[]): string {
  const first = wires[0]?.color ?? ''
  if (first === '') return ''
  return wires.every((wire) => wire.color === first) ? first : ''
}

/** 单根导线：高亮它的两端孔、走过的束段和端点的并接点，中线用它自己的线色。 */
export function wireTraceOfWire(wire: WireRow, ctx: TraceContext): WireTrace {
  const traced = traceOfWire(wire, ctx)
  return {
    key: `wire:${wire.id || wire.no}`,
    kind: 'wire',
    label: wire.no || wire.id,
    color: wire.color ?? '',
    focus: traced.focus,
    splices: traced.splices,
    wireIds: [wire.id]
  }
}

/** 这个孔位表里「信号名」列的取值：优先 `signal`，空时退到功能描述（和图纸同一口径）。 */
export function signalOfPin(pin: { signal: string; desc: string }): string {
  return (pin.signal || '').trim() !== '' ? pin.signal.trim() : (pin.desc || '').trim()
}

/** 本束所有出现过的信号名（按名字排序），带落点个数。 */
export function traceSignals(ctx: TraceContext): { name: string; count: number }[] {
  const counts = new Map<string, number>()
  for (const set of ctx.pinSets) {
    for (const pin of pinsOfSet(set)) {
      const name = signalOfPin(pin)
      if (name !== '') counts.set(name, (counts.get(name) ?? 0) + 1)
    }
  }
  return [...counts.entries()]
    .map(([name, count]) => ({ name, count }))
    .sort((a, b) => a.name.localeCompare(b.name, 'zh'))
}

/**
 * 一条信号名：把填了这个信号（或描述）的孔全挑出来，再把这几个孔上的导线走过的束段
 * 连起来。多根线同色时中线就用那个线色，颜色不一就退回强调色。
 */
export function wireTraceOfSignal(signal: string, ctx: TraceContext): WireTrace | null {
  const name = signal.trim()
  if (name === '') return null
  const pins = new Map<string, Set<string>>()
  for (const set of ctx.pinSets) {
    for (const pin of pinsOfSet(set)) {
      if (signalOfPin(pin) === name) addPin(pins, set.connector, pin.no)
    }
  }
  if (pins.size === 0) return null
  const segments = new Set<string>()
  const splices = new Set<string>()
  const wireIds: string[] = []
  const hitWires: WireRow[] = []
  for (const wire of ctx.wires) {
    const fromHit = (pins.get(wire.fromConnector)?.has(wire.fromPin) ?? false)
    const toHit = (pins.get(wire.toConnector)?.has(wire.toPin) ?? false)
    if (!fromHit && !toHit) continue
    hitWires.push(wire)
    wireIds.push(wire.id)
    for (const seg of wireSegmentsOf(wire, ctx.tree)) segments.add(seg)
    for (const id of spliceIdsOf(wire, ctx.splices)) splices.add(id)
  }
  return {
    key: `signal:${name}`,
    kind: 'signal',
    label: name,
    color: colorCommon(hitWires),
    focus: { pins, segments },
    splices,
    wireIds
  }
}

/**
 * 导线某一端的文字：接插件在 `编号-孔号` 后面补上插件名称（`CN1-3 仪表插头`），
 * 空名称不加占位；并接点 / 搭铁原样走 `wireEndLabel`。名称是为了让人一眼看出
 * 这端接的是什么插件，光看编号认不出用途。
 */
function traceEndLabel(wire: WireRow, side: 'from' | 'to', ctx: TraceContext): string {
  const base = wireEndLabel(wire, side, ctx.connectors, ctx.splices)
  const connectorId = (side === 'from' ? wire.fromConnector : wire.toConnector) ?? ''
  if (base === '' || connectorId === '') return base
  const connector = ctx.connectors.find((item) => item.id === connectorId)
  // 和图纸同一口径：名称空时退回型号
  const name = (connector?.name ?? '').trim() || (connector?.model ?? '').trim()
  return name === '' ? base : `${base} ${name}`
}

/** 图上/面板里一根导线的「A → B」文字（接插件带名称）。 */
export function traceEndsText(wire: WireRow, ctx: TraceContext): string {
  const from = traceEndLabel(wire, 'from', ctx)
  const to = traceEndLabel(wire, 'to', ctx)
  return `${from || '—'} → ${to || '—'}`
}