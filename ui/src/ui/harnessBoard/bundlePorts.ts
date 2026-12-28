/**
 * 线束图出线口（束口）纯函数：
 *
 * - 出线口只属于图纸 / 布局层，不进接插件孔位表、不进导线端点，也不参与 BOM / 完成度 / 电气校验；
 * - 默认每个接插件自动生成一个出线口，跟随接插件符号边缘与出线方向；
 * - 需要多个出线方向时再手动新增，位置按「边 + 沿边偏移」计算；
 * - 出线口到分支点 / 并接点的连线只作为图纸绘制关系保存。
 */
export type BundlePortSide = 'left' | 'right' | 'up' | 'down'

export interface BundlePortRow {
  /** 独立命名空间：port-xxxx，不复用接插件孔号 / 树节点 id。 */
  id: string
  /** 所属接插件 id。 */
  connector: string
  name: string
  /** 仅自定义出线口使用；默认出线口跟随接插件 exitSide。 */
  side?: BundlePortSide
  /** 沿接插件边缘的偏移（px）：左右出线沿 Y 轴，上下出线沿 X 轴；缺省 0。 */
  offset?: number
  /** 图纸绘制关系，只指向 branch:xxx / splice:xxx。 */
  links: string[]
}

export interface BundlePortPatch {
  name?: string
  side?: BundlePortSide
  offset?: number
  links?: string[]
}

export const BUNDLE_PORT_SIDES: BundlePortSide[] = ['left', 'right', 'up', 'down']

export const BUNDLE_PORT_ID_PREFIX = 'port-'

export const BUNDLE_PORT_LINK_PREFIXES = ['branch:', 'splice:'] as const

export function defaultBundlePortId(connectorId: string): string {
  return `${BUNDLE_PORT_ID_PREFIX}${connectorId}`
}

export function isDefaultBundlePortId(id: string, connectorId: string): boolean {
  return id === defaultBundlePortId(connectorId)
}

export function nextBundlePortId(connectorId: string, existingIds: Iterable<string>): string {
  const taken = new Set(existingIds)
  let seq = 2
  let candidate = `${BUNDLE_PORT_ID_PREFIX}${connectorId}-${seq}`
  while (taken.has(candidate)) {
    seq += 1
    candidate = `${BUNDLE_PORT_ID_PREFIX}${connectorId}-${seq}`
  }
  return candidate
}

export function isBundlePortLinkTarget(key: string): boolean {
  return BUNDLE_PORT_LINK_PREFIXES.some((prefix) => key.startsWith(prefix) && key.length > prefix.length)
}

export function isBundlePortSide(value: unknown): value is BundlePortSide {
  return value === 'left' || value === 'right' || value === 'up' || value === 'down'
}

export function normalizeBundlePortRows(raw: unknown): BundlePortRow[] {
  if (!Array.isArray(raw)) return []
  const out: BundlePortRow[] = []
  const seen = new Set<string>()
  for (const item of raw) {
    if (item === null || typeof item !== 'object') continue
    const data = item as Record<string, unknown>
    const id = typeof data.id === 'string' ? data.id.trim() : ''
    const connector = typeof data.connector === 'string' ? data.connector.trim() : ''
    if (!id.startsWith(BUNDLE_PORT_ID_PREFIX) || id.length <= BUNDLE_PORT_ID_PREFIX.length) continue
    if (connector === '' || seen.has(id)) continue
    const rawName = typeof data.name === 'string' ? data.name.trim() : ''
    const name = rawName !== '' ? rawName.slice(0, 24) : '出线口'
    const row: BundlePortRow = { id, connector, name, links: [] }
    if (isBundlePortSide(data.side)) row.side = data.side
    const rawOffset = Number(data.offset)
    if (Number.isFinite(rawOffset)) row.offset = Math.max(-400, Math.min(400, Math.round(rawOffset)))
    if (Array.isArray(data.links)) {
      const links: string[] = []
      for (const link of data.links) {
        if (typeof link !== 'string' || !isBundlePortLinkTarget(link) || links.includes(link)) continue
        links.push(link)
        if (links.length >= 12) break
      }
      row.links = links
    }
    seen.add(id)
    out.push(row)
    if (out.length >= 120) break
  }
  return out
}

/** 默认出线口没有实际定制时不需要写进 layout；保留判断便于 UI 复位。 */
export function isPristineDefaultBundlePort(row: BundlePortRow, connectorId: string): boolean {
  return (
    isDefaultBundlePortId(row.id, connectorId) &&
    row.name === '出线口' &&
    row.links.length === 0 &&
    row.side === undefined &&
    row.offset === undefined
  )
}

export function upsertBundlePortRow(
  rows: readonly BundlePortRow[],
  id: string,
  connectorId: string,
  patch: BundlePortPatch
): BundlePortRow[] {
  const index = rows.findIndex((row) => row.id === id)
  const base: BundlePortRow =
    index >= 0
      ? { ...rows[index], links: [...rows[index].links] }
      : { id, connector: connectorId, name: '出线口', links: [] }
  const next: BundlePortRow = { ...base }
  if (patch.name !== undefined) {
    const name = patch.name.trim()
    next.name = name !== '' ? name.slice(0, 24) : '出线口'
  }
  if (patch.side !== undefined) {
    if (isBundlePortSide(patch.side) && !isDefaultBundlePortId(id, connectorId)) next.side = patch.side
  }
  if (patch.offset !== undefined) {
    if (Number.isFinite(patch.offset) && !isDefaultBundlePortId(id, connectorId)) {
      next.offset = Math.max(-400, Math.min(400, Math.round(patch.offset)))
    }
  }
  if (patch.links !== undefined) {
    const links: string[] = []
    for (const link of patch.links) {
      if (!isBundlePortLinkTarget(link) || links.includes(link)) continue
      links.push(link)
      if (links.length >= 12) break
    }
    next.links = links
  }
  if (isPristineDefaultBundlePort(next, connectorId)) {
    return rows.filter((row) => row.id !== id)
  }
  if (index < 0) return [...rows, next]
  return rows.map((row) => (row.id === id ? next : row))
}

function nextBundlePortName(rows: readonly BundlePortRow[], connectorId: string): string {
  const used = new Set(rows.filter((row) => row.connector === connectorId).map((row) => row.name))
  let seq = 2
  while (used.has(`出线口 ${seq}`)) seq += 1
  return `出线口 ${seq}`
}

export function addBundlePortRow(
  rows: readonly BundlePortRow[],
  connectorId: string,
  side: BundlePortSide,
  offset = 0
): { rows: BundlePortRow[]; id: string } {
  const id = nextBundlePortId(
    connectorId,
    rows.map((row) => row.id)
  )
  const name = nextBundlePortName(rows, connectorId)
  const safeOffset = Number.isFinite(offset) ? Math.max(-400, Math.min(400, Math.round(offset))) : 0
  return {
    rows: [...rows, { id, connector: connectorId, name, side, offset: safeOffset, links: [] }],
    id
  }
}

export function removeBundlePortRow(
  rows: readonly BundlePortRow[],
  id: string,
  connectorId: string
): BundlePortRow[] {
  if (isDefaultBundlePortId(id, connectorId)) return [...rows]
  return rows.filter((row) => row.id !== id)
}

/** 新增出线口时默认换到下一个方向，避免和默认出线口重叠。 */
export function nextBundlePortSide(side: BundlePortSide): BundlePortSide {
  const order: BundlePortSide[] = ['right', 'down', 'left', 'up']
  const index = order.indexOf(side)
  return order[(index + 1) % order.length]
}

/**
 * 为新增出线口挑一个不重叠的「所在边 + 沿边偏移」：
 * 先依次换到默认出线方向之外的空闲边；四边都占用后，挑最空的一边并沿边错开 48px。
 * 默认出线口自身占着默认边中间（offset 0），排在最后才参与冲突避让。
 */
export function suggestBundlePortPlacement(
  rows: readonly BundlePortRow[],
  connectorId: string,
  defaultSide: BundlePortSide
): { side: BundlePortSide; offset: number } {
  const extras = rows.filter(
    (row) => row.connector === connectorId && !isDefaultBundlePortId(row.id, connectorId)
  )
  const sideOf = (row: BundlePortRow): BundlePortSide => row.side ?? defaultSide
  const extrasOn = (side: BundlePortSide): BundlePortRow[] => extras.filter((row) => sideOf(row) === side)
  const candidates: BundlePortSide[] = []
  let cursor = defaultSide
  for (let i = 0; i < 4; i += 1) {
    cursor = nextBundlePortSide(cursor)
    candidates.push(cursor)
  }
  for (const side of candidates) {
    if (side !== defaultSide && extrasOn(side).length === 0) return { side, offset: 0 }
  }
  const occupiedCount = (side: BundlePortSide): number =>
    extrasOn(side).length + (side === defaultSide ? 1 : 0)
  let side = candidates[0]
  for (const candidate of candidates) {
    if (occupiedCount(candidate) < occupiedCount(side)) side = candidate
  }
  const used = new Set(extrasOn(side).map((row) => Math.round(row.offset ?? 0)))
  if (side === defaultSide) used.add(0)
  for (let delta = 48; delta <= 400; delta += 48) {
    for (const offset of [delta, -delta]) {
      if (!used.has(offset)) return { side, offset }
    }
  }
  for (let offset = -400; offset <= 400; offset += 1) {
    if (!used.has(offset)) return { side, offset }
  }
  return { side, offset: 0 }
}
