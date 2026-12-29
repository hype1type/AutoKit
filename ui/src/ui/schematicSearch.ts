/**
 * 回路图「全束搜索」的纯逻辑（可单测）。
 *
 * 整条线束的接插件 / 孔位 / 导线 / 并接点摊平成可检索条目，并预先算好
 * 「跳到哪只接插件 + 选中哪个对象」—— 视图只管把条目喂给搜索框、按结果导航。
 * 不碰 DOM、不读 api：数据由视图从已有接口凑齐后传进来。
 */
import type { ConnectorRow, PinRow, PinSetRow, SpliceRow, WireRow } from '../api/harness'
import type { SchematicSelection } from './schematic'
import { sizeText } from './schematic'
import { externalEndpointLabel, isExternalEndpoint } from './harnessWire'

export type SearchKind = 'wire' | 'pin' | 'connector' | 'splice'

export interface SearchEntry {
  key: string
  kind: SearchKind
  /** 跳过去要打开的接插件 id。 */
  connectorId: string
  /** 跳过去后选中什么；`null` = 只切接插件。 */
  selection: SchematicSelection
  /** 结果第一行。 */
  title: string
  /** 结果第二行：去向 / 状态 / 型号。 */
  sub: string
  /** 右侧小字：所属接插件编号（接插件自身给角色/型号）。 */
  scope: string
  /** 全部可搜字段（小写空格拼接）。 */
  hay: string
  /** 主字段（线号 / 孔号 / 名称），用于让精确命中排前面。 */
  primary: string
}

export interface SearchSource {
  connectors: ConnectorRow[]
  pins: PinSetRow[]
  wires: WireRow[]
  splices?: SpliceRow[]
}

export const KIND_LABEL: Record<SearchKind, string> = {
  wire: '导线',
  pin: '孔位',
  connector: '接插件',
  splice: '并接点'
}

const SEP = '\u0001'

/** 取一个接插件的第一张孔位配置（和 `pinTable.pinsOfSet` 同口径，不跨模块依赖）。 */
function pinsOfSet(set: PinSetRow | undefined): PinRow[] {
  if (set === undefined) return []
  const keys = Object.keys(set.configs)
  return set.configs[keys[0] ?? '标准'] ?? []
}

function lower(parts: (string | null | undefined)[]): string {
  return parts.filter((part) => part !== null && part !== undefined && part !== '').join(' ').toLowerCase()
}

/** 接插件名称口径：名称空时退回型号（和图纸 / 走线追踪同一口径）。 */
function connectorLabel(connector: ConnectorRow | undefined, fallback: string): string {
  if (connector === undefined) return fallback
  return connector.code || connector.model || fallback
}

function connectorName(connector: ConnectorRow | undefined): string {
  if (connector === undefined) return ''
  return (connector.name ?? '').trim() || (connector.model ?? '').trim()
}

/** 导线一端的文字：接插件 `编号.孔号`，并接点 `并接点 名字`，搭铁 `搭铁 xx`。 */
function endText(
  connectorId: string,
  pinNo: string,
  nodeId: string,
  connectorMap: Map<string, ConnectorRow>,
  spliceMap: Map<string, string>
): string {
  if (connectorId !== '') {
    const code = connectorLabel(connectorMap.get(connectorId), connectorId)
    return pinNo === '' ? code : `${code}.${pinNo}`
  }
  if (isExternalEndpoint(nodeId)) return externalEndpointLabel(nodeId)
  if (nodeId !== '') {
    const name = spliceMap.get(nodeId)
    return name !== undefined && name !== '' ? `并接点 ${name}` : nodeId
  }
  return ''
}

/** 整条线束 → 可检索条目。顺序稳定：接插件 → 导线 → 孔位 → 并接点。 */
export function buildSchematicSearchIndex(source: SearchSource): SearchEntry[] {
  const entries: SearchEntry[] = []
  const connectorMap = new Map(source.connectors.map((item) => [item.id, item]))
  const spliceMap = new Map((source.splices ?? []).map((item) => [item.id, item.name || item.id]))
  const pinSets = new Map(source.pins.map((set) => [set.connector, set]))

  // 孔位索引 + 每个孔上的导线（搜索孔位时能跳到导线）
  const pinMap = new Map<string, PinRow>()
  const wireAtPin = new Map<string, WireRow>()
  for (const connector of source.connectors) {
    for (const pin of pinsOfSet(pinSets.get(connector.id))) {
      pinMap.set(`${connector.id}${SEP}${pin.no}`, pin)
    }
  }
  for (const wire of source.wires) {
    if (wire.fromConnector !== '' && wire.fromPin !== '') {
      const key = `${wire.fromConnector}${SEP}${wire.fromPin}`
      if (!wireAtPin.has(key)) wireAtPin.set(key, wire)
    }
    if (wire.toConnector !== '' && wire.toPin !== '') {
      const key = `${wire.toConnector}${SEP}${wire.toPin}`
      if (!wireAtPin.has(key)) wireAtPin.set(key, wire)
    }
  }

  // 1. 接插件
  for (const connector of source.connectors) {
    const code = connector.code || '未编号'
    const name = connector.name.trim()
    const subParts = [connector.model, connector.role].filter((part) => part.trim() !== '')
    entries.push({
      key: `connector:${connector.id}`,
      kind: 'connector',
      connectorId: connector.id,
      selection: null,
      title: name === '' ? code : `${code} · ${name}`,
      sub: subParts.join(' · ') || '接插件',
      scope: connector.role || '接插件',
      hay: lower([
        connector.code,
        connector.name,
        connector.model,
        connector.role,
        connector.deviceId,
        connector.mate,
        connector.remark,
        '接插件'
      ]),
      primary: lower([connector.code, connector.name, connector.model])
    })
  }

  // 2. 导线
  for (const wire of source.wires) {
    const jumpConnector = wire.fromConnector || wire.toConnector
    if (jumpConnector === '') continue
    const nearCode = connectorLabel(connectorMap.get(wire.fromConnector), wire.fromConnector)
    const farCode = connectorLabel(connectorMap.get(wire.toConnector), wire.toConnector)
    const fromText = endText(wire.fromConnector, wire.fromPin, wire.fromNode, connectorMap, spliceMap)
    const toText = endText(wire.toConnector, wire.toPin, wire.toNode, connectorMap, spliceMap)
    const nearPin = pinMap.get(`${wire.fromConnector}${SEP}${wire.fromPin}`)
    const farPin = pinMap.get(`${wire.toConnector}${SEP}${wire.toPin}`)
    const nearName = connectorName(connectorMap.get(wire.fromConnector))
    const farName = connectorName(connectorMap.get(wire.toConnector))
    const size = wire.wire === null ? '' : `${sizeText(wire.wire)} mm²`
    const colors = [wire.color, wire.color2].filter((part) => part !== '').join('/')
    const no = wire.no || wire.id
    const ends = `${fromText || '—'} → ${toText || '—'}`
    entries.push({
      key: `wire:${wire.id || wire.no}`,
      kind: 'wire',
      connectorId: jumpConnector,
      selection: { kind: 'wire', id: wire.id },
      title: `${no}${size === '' ? '' : ` · ${size}`}${colors === '' ? '' : ` ${colors}`}`,
      sub: ends,
      scope: jumpConnector === wire.fromConnector ? nearCode : farCode,
      hay: lower([
        wire.no,
        wire.id,
        wire.color,
        wire.color2,
        colors,
        size,
        wire.remark,
        wire.group,
        fromText,
        toText,
        nearCode,
        farCode,
        nearName,
        farName,
        nearPin?.no,
        nearPin?.signal,
        nearPin?.desc,
        farPin?.no,
        farPin?.signal,
        farPin?.desc,
        spliceMap.get(wire.fromNode),
        spliceMap.get(wire.toNode),
        '导线'
      ]),
      primary: lower([wire.no, wire.id])
    })
  }

  // 3. 孔位
  for (const connector of source.connectors) {
    const code = connectorLabel(connector, connector.id)
    const name = connectorName(connector)
    for (const pin of pinsOfSet(pinSets.get(connector.id))) {
      const wired = wireAtPin.get(`${connector.id}${SEP}${pin.no}`)
      const selection: SchematicSelection = wired !== undefined
        ? { kind: 'wire', id: wired.id }
        : { kind: 'pin', pin: pin.no }
      const state = pin.state || '空置'
      const desc = [pin.signal, pin.desc].filter((part) => part.trim() !== '').join(' · ')
      entries.push({
        key: `pin:${connector.id}:${pin.no}`,
        kind: 'pin',
        connectorId: connector.id,
        selection,
        title: `${code}.${pin.no}${pin.signal ? ` · ${pin.signal}` : ''}`,
        sub: `${state}${desc === '' ? '' : ` · ${desc}`}${wired === undefined ? '' : ` · 导线 ${wired.no || wired.id}`}`,
        scope: code,
        hay: lower([
          code,
          name,
          `${code}.${pin.no}`,
          connector.model,
          pin.no,
          pin.signal,
          pin.desc,
          pin.code,
          pin.kind,
          pin.dir,
          pin.terminal,
          pin.remark,
          state,
          wired?.no,
          '孔位'
        ]),
        primary: lower([`${code}.${pin.no}`, pin.no, pin.signal])
      })
    }
  }

  // 4. 并接点：挑一个有导线挂在上面的接插件作为跳转落点
  for (const splice of source.splices ?? []) {
    const branchConnectors: string[] = []
    const branchWires: string[] = []
    for (const wire of source.wires) {
      const hitFrom = wire.fromNode === splice.id
      const hitTo = wire.toNode === splice.id
      if (!hitFrom && !hitTo) continue
      branchWires.push(wire.no || wire.id)
      const other = hitFrom ? wire.toConnector || wire.fromConnector : wire.fromConnector || wire.toConnector
      if (other !== '' && !branchConnectors.includes(other)) branchConnectors.push(other)
    }
    const jump = branchConnectors[0] ?? ''
    if (jump === '') continue
    const label = splice.name || splice.id
    const codes = branchConnectors.map((id) => connectorLabel(connectorMap.get(id), id)).join(' / ')
    entries.push({
      key: `splice:${splice.id}`,
      kind: 'splice',
      connectorId: jump,
      selection: { kind: 'splice', id: splice.id },
      title: `并接点 ${label}`,
      sub: codes === '' ? '并接点' : codes,
      scope: connectorLabel(connectorMap.get(jump), jump),
      hay: lower([splice.name, splice.id, codes, ...branchWires, '并接点']),
      primary: lower([splice.name, splice.id])
    })
  }

  return entries
}

/** 各类型条目数（搜索框空态提示用）。 */
export function countByKind(entries: SearchEntry[]): Record<SearchKind, number> {
  const out: Record<SearchKind, number> = { wire: 0, pin: 0, connector: 0, splice: 0 }
  for (const entry of entries) out[entry.kind] += 1
  return out
}

/**
 * 搜索：按空白分词、每个词都要命中（AND）。主字段精确命中 > 前缀 > 包含 > 只命中副字段；
 * 同分时导线 > 孔位 > 接插件 > 并接点，再按标题排。
 */
export function searchSchematic(entries: SearchEntry[], query: string, limit = 40): SearchEntry[] {
  const tokens = query.trim().toLowerCase().split(/\s+/).filter((token) => token !== '')
  if (tokens.length === 0) return []
  const kindBonus: Record<SearchKind, number> = { wire: 3, pin: 2, connector: 1, splice: 0 }
  const scored: { entry: SearchEntry; score: number }[] = []
  for (const entry of entries) {
    let score = 0
    let ok = true
    for (const token of tokens) {
      if (!entry.hay.includes(token)) {
        ok = false
        break
      }
      if (entry.primary === token) score += 200
      else if (entry.primary.split(/\s+/).includes(token)) score += 160
      else if (entry.primary.startsWith(token)) score += 120
      else if (entry.primary.includes(token)) score += 60
      else score += 15
    }
    if (!ok) continue
    scored.push({ entry, score: score + kindBonus[entry.kind] })
  }
  scored.sort((a, b) => b.score - a.score || a.entry.title.localeCompare(b.entry.title, 'zh'))
  return scored.slice(0, limit).map((item) => item.entry)
}