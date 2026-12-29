/**
 * 接插件孔位表的**只读视图**要用的纯换算（可单测）。
 *
 * 孔位编辑表（`PinTable.vue`）里有 12 列 —— 那是给录入的人用的；图纸文档、
 * 打印件上要的是「这个孔是什么、线是什么颜色、走到哪」这几列。两边的口径都从
 * 导线表 + 孔位表现算，不存第二份「去向」。
 */
import type { ConnectorRow, PinRow, PinSetRow, SpliceRow, WireRow } from '../../api/harness'
import { externalEndpointLabel } from '../harnessWire'

/** 一个孔的只读一行。 */
export interface PinViewRow {
  no: string
  state: string
  /** 端子代号（信号名）。 */
  signal: string
  code: string
  desc: string
  kind: string
  dir: string
  /** 线径：`mm² × 100` 的整数。 */
  wire: number | null
  terminal: string
  color: string
  color2: string
  /** 线号；这个孔没有接线时为空。 */
  wireNo: string
  /** 去向：`CN2-3 KL15` / `并接点 466` / `搭铁 G1`；没接线为空。 */
  depart: string
}

/** 取一个孔位表的第一张配置（v1 只有「标准」）。 */
export function pinsOfSet(set: PinSetRow | undefined): PinRow[] {
  if (set === undefined) return []
  const keys = Object.keys(set.configs)
  return set.configs[keys[0] ?? '标准'] ?? []
}

/** 这根线某一端的端点文字。 */
export function wireEndLabel(
  wire: WireRow,
  side: 'from' | 'to',
  connectors: ConnectorRow[],
  splices: SpliceRow[]
): string {
  const connectorId = (side === 'from' ? wire.fromConnector : wire.toConnector) ?? ''
  const pinNo = (side === 'from' ? wire.fromPin : wire.toPin) ?? ''
  const node = (side === 'from' ? wire.fromNode : wire.toNode) ?? ''
  if (connectorId !== '') {
    const connector = connectors.find((item) => item.id === connectorId)
    const code = connector === undefined ? connectorId : connector.code || connector.model || connectorId
    return `${code}-${pinNo}`
  }
  if (node !== '') {
    const external = externalEndpointLabel(node)
    if (external !== '') return external
    const splice = splices.find((item) => item.id === node)
    if (splice !== undefined) return `并接点 ${splice.name || splice.id}`
    return node
  }
  return ''
}

/** 这个接插件的某个孔接的是哪根线（两端都找）。 */
function wireAtPin(wires: WireRow[], connectorId: string, pinNo: string): { wire: WireRow; side: 'from' | 'to' } | null {
  for (const wire of wires) {
    if (wire.fromConnector === connectorId && wire.fromPin === pinNo) return { wire, side: 'from' }
    if (wire.toConnector === connectorId && wire.toPin === pinNo) return { wire, side: 'to' }
  }
  return null
}

/** 一个孔位的只读行；「去向」= 导线表里另一头是谁。 */
export function pinViewRows(
  connector: ConnectorRow,
  pins: PinRow[],
  wires: WireRow[],
  connectors: ConnectorRow[],
  splices: SpliceRow[],
  pinSets: PinSetRow[] = []
): PinViewRow[] {
  return pins.map((pin) => {
    const hit = wireAtPin(wires, connector.id, pin.no)
    let depart = ''
    if (hit !== null) {
      const other = hit.side === 'from' ? 'to' : 'from'
      depart = wireEndLabel(hit.wire, other, connectors, splices)
      const otherConnector = other === 'from' ? hit.wire.fromConnector : hit.wire.toConnector
      const otherPin = other === 'from' ? hit.wire.fromPin : hit.wire.toPin
      const signal = otherConnector === ''
        ? ''
        : pinsOfSet(pinSets.find((set) => set.connector === otherConnector))
            .find((row) => row.no === otherPin)?.signal ?? ''
      if (signal !== '') depart = `${depart} ${signal}`
    }
    return {
      no: pin.no ?? '',
      state: pin.state ?? '',
      signal: pin.signal ?? '',
      code: pin.code ?? '',
      desc: pin.desc ?? '',
      kind: pin.kind ?? '',
      dir: pin.dir ?? '',
      wire: hit === null ? (pin.wire ?? null) : (hit.wire.wire ?? pin.wire ?? null),
      terminal: pin.terminal ?? '',
      // 线色和线径以导线表为准（和图纸同一口径）：同一个孔上的线色不在孔位表里另存一份
      color: hit === null ? '' : hit.wire.color ?? '',
      color2: hit === null ? '' : hit.wire.color2 ?? '',
      wireNo: hit === null ? '' : hit.wire.no || hit.wire.id,
      depart
    }
  })
}