/**
 * 功能原理图分页规划：网表 → 页面 / 符号卡片 / 行（带网络标号与跨页引用）。
 *
 * 规则不是「把整束图切块」，而是按现代原理图表达：
 * - 电源网络单独一页，搭铁网络单独一页，信号网络按器件所属系统分页；
 * - 接插件针脚表单独成页；
 * - 每个符号只画到网络标号（短线 + 标号），跨页只留“→P3”引用；
 * - 每页符号 / 行数有上限，超了自动拆页，不往一张图里硬塞。
 *
 * 纯函数，不依赖 Vue / DOM；页面坐标也在这里算好，渲染和导出共用同一份。
 */

import type { NetKind, ElectricalModel, ElectricalNet } from './electricalModel'

export const FUNC_PAGE_WIDTH = 1180
export const FUNC_PAGE_MARGIN = 32
export const FUNC_CARD_GAP = 18
export const FUNC_CARD_W =
  (FUNC_PAGE_WIDTH - FUNC_PAGE_MARGIN * 2 - FUNC_CARD_GAP) / 2
export const FUNC_CARD_HEADER = 46
export const FUNC_ROW_H = 24
export const FUNC_CARD_PAD = 10
const MAX_SYMBOLS_PER_PAGE = 8
const MAX_ROWS_PER_PAGE = 46
const MAX_ROWS_PER_CARD = 36
const MAX_CONNECTORS_PER_PINOUT_PAGE = 5

export type FunctionalPageKind = 'power' | 'ground' | 'logical' | 'module' | 'connector'
export type FunctionalSymbolKind = 'connector' | 'device' | 'fuse' | 'ground' | 'logical'

export interface FunctionalRow {
  label: string
  signal: string
  detail: string
  netId: string
  netLabel: string
  netKind: NetKind | ''
  wires: string[]
  /** 跨页引用（`P3`），由最终页码回填。 */
  crossPages: string[]
}

export interface FunctionalSymbol {
  id: string
  kind: FunctionalSymbolKind
  title: string
  subtitle: string
  rows: FunctionalRow[]
  x: number
  y: number
  width: number
  height: number
}

export interface FunctionalPage {
  id: string
  /** 拆页前所属的逻辑分组 id（电源 / 搭铁 / 模块 / 针脚表）。 */
  groupId: string
  title: string
  subtitle: string
  kind: FunctionalPageKind
  pageNo: number
  width: number
  height: number
  symbols: FunctionalSymbol[]
  netIds: string[]
}

export interface FunctionalNetPage {
  pageNo: number
  pageId: string
  title: string
}

export interface FunctionalPagePlan {
  width: number
  pages: FunctionalPage[]
  netPages: Record<string, FunctionalNetPage[]>
  total: number
}

interface RawSymbol {
  id: string
  kind: FunctionalSymbolKind
  title: string
  subtitle: string
  rows: FunctionalRow[]
}

interface RawPage {
  id: string
  title: string
  subtitle: string
  kind: FunctionalPageKind
  symbols: RawSymbol[]
}

function emptyNetRow(label: string, signal = '', detail = ''): FunctionalRow {
  return { label, signal, detail, netId: '', netLabel: '', netKind: '', wires: [], crossPages: [] }
}

function netRow(label: string, signal: string, detail: string, net: ElectricalNet | undefined): FunctionalRow {
  if (!net) return emptyNetRow(label, signal, detail)
  return {
    label,
    signal,
    detail,
    netId: net.id,
    netLabel: net.label,
    netKind: net.kind,
    wires: net.wires.map((wire) => wire.no).filter(Boolean),
    crossPages: []
  }
}

function moduleKeyOfNet(model: ElectricalModel, net: ElectricalNet): string {
  const connectorMap = new Map(model.connectors.map((item) => [item.id, item]))
  for (const endpoint of net.endpoints) {
    if (endpoint.kind !== 'pin' || !endpoint.connectorId) continue
    const connector = connectorMap.get(endpoint.connectorId)
    if (!connector) continue
    const key = (connector.systemTag || connector.category || connector.deviceName || '').trim()
    if (key) return key
    if (connector.sheets.length > 0 && connector.sheets[0].trim()) return connector.sheets[0].trim()
    if (connector.role.trim()) return connector.role.trim()
  }
  return '未归属'
}


function fuseSymbols(model: ElectricalModel, netMap: Map<string, ElectricalNet>): RawSymbol[] {
  const symbols: RawSymbol[] = []
  for (const fuse of model.fuses) {
    const nets = fuse.netIds.map((id) => netMap.get(id)).filter((net): net is ElectricalNet => Boolean(net))
    const relevant = nets.filter((net) => net.endpoints.some((item) => item.kind === 'fuse' && item.label === fuse.code))
    const rows: FunctionalRow[] = []
    for (const net of relevant.length > 0 ? relevant : nets) {
      for (const endpoint of net.endpoints) {
        if (endpoint.kind !== 'pin') continue
        rows.push(netRow(endpoint.label, endpoint.signal || '', endpoint.desc || '', net))
      }
    }
    if (rows.length === 0) rows.push(emptyNetRow('—', '未挂接孔位'))
    const rating = fuse.ratingMa === null ? '额定未填' : `${Math.round(fuse.ratingMa / 100) / 10} A`
    const box = fuse.boxCode ? ` · ${fuse.boxCode}${fuse.slot ? ` 槽${fuse.slot}` : ''}` : ''
    symbols.push({
      id: `fuse:${fuse.id}`,
      kind: 'fuse',
      title: fuse.code,
      subtitle: `${rating} · 上游 ${fuse.upstream || '未填'}${box}`,
      rows
    })
  }
  return symbols
}

function groundSymbols(model: ElectricalModel, netMap: Map<string, ElectricalNet>): RawSymbol[] {
  return model.grounds.map((ground) => {
    const rows: FunctionalRow[] = []
    const nets: ElectricalNet[] = []
    for (const id of ground.netIds) {
      const net = netMap.get(id)
      if (!net) continue
      if (net.endpoints.some((item) => item.kind === 'ground' && item.label === ground.code)) nets.push(net)
    }
    for (const net of nets.length > 0 ? nets : ground.netIds.map((id) => netMap.get(id)).filter((n): n is ElectricalNet => Boolean(n))) {
      for (const endpoint of net.endpoints) {
        if (endpoint.kind !== 'pin') continue
        rows.push(netRow(endpoint.label, endpoint.signal || '', endpoint.desc || '', net))
      }
    }
    if (rows.length === 0) rows.push(emptyNetRow('—', '未挂接孔位'))
    return {
      id: `ground:${ground.id}`,
      kind: 'ground',
      title: ground.code,
      subtitle: [ground.place, ground.kind].filter(Boolean).join(' · ') || '接地点',
      rows
    }
  })
}

function modulePages(model: ElectricalModel, netMap: Map<string, ElectricalNet>): RawPage[] {
  const groups = new Map<string, ElectricalNet[]>()
  for (const net of model.nets) {
    if (net.kind !== 'signal') continue
    const key = moduleKeyOfNet(model, net)
    const list = groups.get(key) ?? []
    list.push(net)
    groups.set(key, list)
  }
  const pages: RawPage[] = []
  for (const [key, nets] of groups) {
    const netIds = new Set(nets.map((net) => net.id))
    const symbols: RawSymbol[] = []
    for (const connector of model.connectors) {
      const rows: FunctionalRow[] = []
      for (const pin of connector.pins) {
        if (!pin.netId || !netIds.has(pin.netId)) continue
        const net = netMap.get(pin.netId)
        const detail = pin.desc || pin.devicePort ? `${pin.desc || ''}${pin.devicePort ? ` →${pin.deviceTag || '器件'}.${pin.devicePort}` : ''}` : ''
        rows.push(netRow(pin.no, pin.signal || pin.kind || '', detail, net))
      }
      if (rows.length === 0) continue
      const sub = [connector.name, connector.deviceTag].filter(Boolean).join(' · ') || connector.model || '接插件'
      symbols.push({ id: `conn:${connector.id}`, kind: 'connector', title: connector.code, subtitle: sub, rows })
    }
    // 带功能定义的器件在模块页单独画一张功能卡（端口 → 绑定孔位所在网络）
    const allEndpoints = model.nets.flatMap((net) => net.endpoints)
    const portEndKey = (deviceId: string, portId: string): string => `port:${deviceId}:${portId}`
    for (const device of model.devices) {
      if (!device.functional?.kind) continue
      const ports = device.functional.ports ?? []
      const rows: FunctionalRow[] = []
      for (const port of ports) {
        const endpoint = allEndpoints.find(
          (item) => item.kind === 'pin' && item.deviceId === device.id && item.devicePort === port.id
        )
        const portEndpoint = allEndpoints.find(
          (item) => item.kind === 'devicePort' && item.key === portEndKey(device.id, port.id)
        )
        const net = netMap.get(portEndpoint?.netId || endpoint?.netId || '')
        const wireCodes = (model.logicalWires ?? [])
          .filter(
            (wire) =>
              (wire.fromDevice === device.id && wire.fromPort === port.id) ||
              (wire.toDevice === device.id && wire.toPort === port.id)
          )
          .map((wire) => wire.code || wire.id)
          .filter(Boolean)
        const detail = [
          port.role || '',
          endpoint ? `绑定 ${endpoint.label}` : '',
          wireCodes.length ? `显式导线 ${wireCodes.join('/')}` : ''
        ]
          .filter(Boolean)
          .join(' · ')
        const row = netRow(port.id, port.name || port.role || '', detail || '未绑定孔位', net)
        for (const code of wireCodes) {
          if (!row.wires.includes(code)) row.wires.push(code)
        }
        rows.push(row)
      }
      if (rows.length === 0) continue
      symbols.push({
        id: `device:${device.id}`,
        kind: 'device',
        title: `${device.tag || device.id} ${device.name || ''}`.trim(),
        subtitle: `功能定义 · ${device.functional.kind}`,
        rows
      })
    }
    if (symbols.length === 0) continue
    pages.push({
      id: `module:${key}`,
      title: `${key}`,
      subtitle: '信号回路 · 短线接网络标号 / 跨页引用',
      kind: 'module',
      symbols
    })
  }
  pages.sort((a, b) => a.id.localeCompare(b.id, 'zh-Hans-CN'))
  return pages
}

/** 显式逻辑导线单独成页：每条线一张卡，列出起点 / 终点端口与所在网络标号。 */
function logicalPages(model: ElectricalModel, netMap: Map<string, ElectricalNet>): RawPage[] {
  const wires = model.logicalWires ?? []
  if (wires.length === 0) return []
  const deviceMap = new Map(model.devices.map((item) => [item.id, item]))
  const endpoints = model.nets.flatMap((net) => net.endpoints)
  const portLabel = (deviceId: string, portId: string): string =>
    `${deviceMap.get(deviceId)?.tag || deviceId}.${portId}`
  const netOf = (deviceId: string, portId: string): ElectricalNet | undefined => {
    const endpoint = endpoints.find(
      (item) => item.kind === 'devicePort' && item.key === `port:${deviceId}:${portId}`
    )
    return endpoint?.netId ? netMap.get(endpoint.netId) : undefined
  }
  const symbols: RawSymbol[] = wires.map((wire) => {
    const code = wire.code || wire.id
    const fromName = deviceMap.get(wire.fromDevice)?.name || ''
    const toName = deviceMap.get(wire.toDevice)?.name || ''
    return {
      id: `logical:${wire.id || code}`,
      kind: 'logical',
      title: code,
      subtitle: ['显式逻辑导线', wire.remark].filter(Boolean).join(' · '),
      rows: [
        netRow('起点', portLabel(wire.fromDevice, wire.fromPort), fromName, netOf(wire.fromDevice, wire.fromPort)),
        netRow('终点', portLabel(wire.toDevice, wire.toPort), toName, netOf(wire.toDevice, wire.toPort))
      ]
    }
  })
  return [
    {
      id: 'logical',
      title: '显式逻辑导线',
      subtitle: '器件端口之间的显式逻辑连接 · 两端直接并网',
      kind: 'logical',
      symbols
    }
  ]
}

function connectorPinoutPages(model: ElectricalModel, netMap: Map<string, ElectricalNet>): RawPage[] {
  const symbols: RawSymbol[] = model.connectors.map((connector) => {
    const rows: FunctionalRow[] = connector.pins.map((pin) => {
      const detail = [pin.desc, pin.devicePort ? `${pin.deviceTag || '器件'}.${pin.devicePort}` : ''].filter(Boolean).join(' · ')
      return netRow(pin.no, pin.signal || pin.kind || '', detail, pin.netId ? netMap.get(pin.netId) : undefined)
    })
    return {
      id: `pinout:${connector.id}`,
      kind: 'connector' as const,
      title: connector.code,
      subtitle: [connector.name, connector.deviceTag, connector.model].filter(Boolean).join(' · ') || '接插件',
      rows
    }
  })
  const pages: RawPage[] = []
  for (let i = 0; i < symbols.length; i += MAX_CONNECTORS_PER_PINOUT_PAGE) {
    pages.push({
      id: `pinout:${Math.floor(i / MAX_CONNECTORS_PER_PINOUT_PAGE) + 1}`,
      title: '接插件针脚表',
      subtitle: '孔号 / 端子代号 / 去向 / 网络',
      kind: 'connector',
      symbols: symbols.slice(i, i + MAX_CONNECTORS_PER_PINOUT_PAGE)
    })
  }
  return pages
}

function splitRawPages(raw: RawPage[]): RawPage[] {
  const out: RawPage[] = []
  for (const page of raw) {
    const expanded: RawSymbol[] = []
    for (const symbol of page.symbols) {
      if (symbol.rows.length <= MAX_ROWS_PER_CARD) {
        expanded.push(symbol)
        continue
      }
      for (let i = 0; i < symbol.rows.length; i += MAX_ROWS_PER_CARD) {
        const part = Math.floor(i / MAX_ROWS_PER_CARD) + 1
        expanded.push({
          ...symbol,
          id: `${symbol.id}:r${part}`,
          title: `${symbol.title}（续${part}）`,
          rows: symbol.rows.slice(i, i + MAX_ROWS_PER_CARD)
        })
      }
    }
    const chunks: RawSymbol[][] = []
    let cur: RawSymbol[] = []
    let rowCount = 0
    for (const symbol of expanded) {
      const nextRows = symbol.rows.length
      if (cur.length > 0 && (cur.length >= MAX_SYMBOLS_PER_PAGE || rowCount + nextRows > MAX_ROWS_PER_PAGE)) {
        chunks.push(cur)
        cur = []
        rowCount = 0
      }
      cur.push(symbol)
      rowCount += nextRows
    }
    if (cur.length > 0) chunks.push(cur)
    if (chunks.length === 0) chunks.push([])
    chunks.forEach((symbols, index) => {
      out.push({
        ...page,
        id: chunks.length > 1 ? `${page.id}#${index + 1}` : page.id,
        title: chunks.length > 1 ? `${page.title}（续${index + 1}）` : page.title,
        symbols
      })
    })
  }
  return out
}

function symbolHeight(rows: number): number {
  return FUNC_CARD_HEADER + Math.max(1, rows) * FUNC_ROW_H + FUNC_CARD_PAD
}

function layoutPage(page: RawPage): FunctionalPage {
  const symbols: FunctionalSymbol[] = []
  let y = 86
  for (let i = 0; i < page.symbols.length; i += 2) {
    const pair = page.symbols.slice(i, i + 2)
    const heights = pair.map((item) => symbolHeight(item.rows.length))
    pair.forEach((item, col) => {
      const height = symbolHeight(item.rows.length)
      symbols.push({
        ...item,
        rows: item.rows.map((row) => ({ ...row, crossPages: [...row.crossPages] })),
        x: FUNC_PAGE_MARGIN + col * (FUNC_CARD_W + FUNC_CARD_GAP),
        y,
        width: FUNC_CARD_W,
        height
      })
    })
    y += Math.max(...heights) + FUNC_CARD_GAP
  }
  const height = Math.max(440, y + 68)
  return {
    id: page.id,
    groupId: page.id.split('#')[0],
    title: page.title,
    subtitle: page.subtitle,
    kind: page.kind,
    pageNo: 0,
    width: FUNC_PAGE_WIDTH,
    height,
    symbols,
    netIds: []
  }
}

export function planFunctionalPages(model: ElectricalModel): FunctionalPagePlan {
  const netMap = new Map(model.nets.map((net) => [net.id, net]))
  const raw: RawPage[] = []
  const powerNets = model.nets.filter((net) => net.kind === 'power')
  const groundNets = model.nets.filter((net) => net.kind === 'ground')
  const powerSymbols = fuseSymbols(model, netMap)
  if (powerSymbols.length > 0 || powerNets.length > 0) {
    raw.push({
      id: 'power',
      title: '电源分配',
      subtitle: '保险丝 / 配电盒 · 上游与下游网络标号',
      kind: 'power',
      symbols: powerSymbols
    })
  }
  const groundSymbolsList = groundSymbols(model, netMap)
  if (groundSymbolsList.length > 0 || groundNets.length > 0) {
    raw.push({
      id: 'ground',
      title: '搭铁网络',
      subtitle: '接地点 · 搭铁孔位与网络标号',
      kind: 'ground',
      symbols: groundSymbolsList
    })
  }
  raw.push(...logicalPages(model, netMap))
  raw.push(...modulePages(model, netMap))
  raw.push(...connectorPinoutPages(model, netMap))

  const pages = splitRawPages(raw).map(layoutPage)
  pages.forEach((page, index) => {
    page.pageNo = index + 1
  })

  const netPages: Record<string, FunctionalNetPage[]> = {}
  for (const page of pages) {
    const ids: string[] = []
    for (const symbol of page.symbols) {
      for (const row of symbol.rows) {
        if (row.netId && !ids.includes(row.netId)) ids.push(row.netId)
      }
    }
    page.netIds = ids
    for (const netId of ids) {
      const list = netPages[netId] ?? []
      list.push({ pageNo: page.pageNo, pageId: page.id, title: page.title })
      netPages[netId] = list
    }
  }
  for (const page of pages) {
    for (const symbol of page.symbols) {
      for (const row of symbol.rows) {
        if (!row.netId) continue
        row.crossPages = (netPages[row.netId] ?? [])
          .filter((item) => item.pageNo !== page.pageNo)
          .map((item) => `P${item.pageNo}`)
      }
    }
  }
  return { width: FUNC_PAGE_WIDTH, pages, netPages, total: pages.length }
}

export function pageOfNet(plan: FunctionalPagePlan, netId: string): number {
  const first = plan.netPages[netId]?.[0]
  return first ? first.pageNo : 0
}

