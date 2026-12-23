/**
 * 三维线束块的纯逻辑：块值形状、读取结果 → 块值、树摊平、汇总统计。
 *
 * 长度已经在后端（core）按束段逐级汇总成 mm；这里只做显示格式化，不再重算 ——
 * 界面和导出稿（`export.rs::render_harness3d`）读同一份 `长度` 文本，两边才对得上。
 */
import type { Harness3DLevel, Harness3DNode, Harness3DRead } from '../api/harness3d'

export interface Harness3DNodeItem {
  层级: string
  零件号: string
  名称: string
  标题: string
  直径: string
  创造模式: string
  弯曲半径: string
  长度: string
  灵活度: string
  子项?: Harness3DNodeItem[]
}

export interface Harness3DValue {
  读取时间?: string
  产品?: string
  结构?: Harness3DNodeItem[]
  警告?: string[]
  已校对?: boolean
  /** 结构树默认展开到第几层（根为第 1 层；老数据没有按 3 算）。 */
  展开级别?: number
}

const LEVEL_LABELS: Record<Harness3DLevel, string> = {
  geometricalBundle: '几何线束',
  multiBranch: '多分支',
  branch: '分支',
  segment: '束段'
}

export function levelLabel(level: string): string {
  return LEVEL_LABELS[level as Harness3DLevel] ?? String(level || '').trim()
}

/** 按层级序号给中文名：1 几何线束 / 2 多分支 / 3 分支 / 4 束段。 */
export function harnessLevelName(level: number): string {
  return ['', '几何线束', '多分支', '分支', '束段'][Math.trunc(level)] ?? ''
}

/** 把块值收成能用的形状（老数据 / 手工改坏不炸）。 */
export function harness3dValueOf(raw: unknown): Harness3DValue {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  return raw as Harness3DValue
}

/** 默认展开到分支层（沿用原来只看几何线束 / 多分支 / 分支的口径）。 */
export const HARNESS3D_DEFAULT_LEVEL = 3

/** 块值里的展开级别（老数据没有按默认算；坏值夹到至少 1，最大 4 由界面再夹一次）。 */
export function harness3dLevelOf(value: Harness3DValue): number {
  const raw = Number(value.展开级别)
  if (!Number.isFinite(raw)) return HARNESS3D_DEFAULT_LEVEL
  return Math.max(1, Math.trunc(raw))
}

/** 只改「展开级别」这一个字段，其余值原样带回。 */
export function withHarness3dLevel(value: Harness3DValue, level: number): Harness3DValue {
  const raw = Number(level)
  const next = Number.isFinite(raw) ? Math.max(1, Math.trunc(raw)) : HARNESS3D_DEFAULT_LEVEL
  return { ...value, 展开级别: next }
}

function text(value: unknown): string {
  return String(value ?? '').trim()
}

function texts(value: unknown): string[] {
  return Array.isArray(value) ? value.map((item) => String(item ?? '')) : []
}

/** mm 数值 → 展示文本：`8 mm` / `150.5 mm`；没读到长度就是空串（界面显示 —）。 */
export function formatMm(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(Number(value))) return ''
  const number = Number(value)
  const rounded = Math.round(number * 10) / 10
  const body = Number.isInteger(rounded) ? String(rounded) : String(rounded)
  return `${body} mm`
}

function formatRaw(value: string | number | null | undefined): string {
  if (value === null || value === undefined) return ''
  return String(value).trim()
}

function titleOf(partNumber: string, name: string): string {
  if (partNumber && name && partNumber.toLowerCase() !== name.toLowerCase()) {
    return `${partNumber} ${name}`
  }
  return partNumber || name
}

/** 结构树清洗（递归；子项统一成数组）。 */
export function harness3dNodes(value: Harness3DValue): Harness3DNodeItem[] {
  return normalizeNodes(value.结构)
}

function normalizeNodes(list: unknown): Harness3DNodeItem[] {
  if (!Array.isArray(list)) return []
  return list.map((raw) => {
    const node = (raw ?? {}) as Partial<Harness3DNodeItem>
    const partNumber = text(node.零件号)
    const name = text(node.名称)
    return {
      层级: text(node.层级),
      零件号: partNumber,
      名称: name,
      标题: text(node.标题) || titleOf(partNumber, name),
      直径: text(node.直径),
      创造模式: text(node.创造模式),
      弯曲半径: text(node.弯曲半径),
      长度: text(node.长度),
      灵活度: text(node.灵活度),
      子项: normalizeNodes(node.子项)
    }
  })
}

/** 读取结果 → 块值（重新读时校对标记归零）。 */
export function harness3dValueFrom(read: Harness3DRead, at: Date = new Date()): Harness3DValue {
  const value: Harness3DValue = {
    读取时间: at.toLocaleString('zh-CN', { hour12: false }),
    产品: text(read.product),
    结构: nodesFromWire(read.tree ?? []),
    已校对: false
  }
  if (Array.isArray(read.warnings) && read.warnings.length > 0) {
    value.警告 = [...read.warnings]
  }
  return value
}

function nodesFromWire(nodes: readonly Harness3DNode[]): Harness3DNodeItem[] {
  return nodes.map((node) => {
    const partNumber = text(node.partNumber)
    const name = text(node.name)
    return {
      层级: levelLabel(node.level),
      零件号: partNumber,
      名称: name,
      标题: titleOf(partNumber, name),
      直径: formatMm(node.diameterMm),
      创造模式: formatRaw(node.creationMode),
      弯曲半径: formatMm(node.bendRadiusMm),
      长度: formatMm(node.lengthMm),
      灵活度: formatRaw(node.flexibility),
      子项: nodesFromWire(node.children ?? [])
    }
  })
}

export function withChecked(value: Harness3DValue, checked: boolean): Harness3DValue {
  return { ...value, 已校对: checked }
}

export interface HarnessTreeRow {
  node: Harness3DNodeItem
  depth: number
  path: string
  hasChildren: boolean
  open: boolean
}

/** 按折叠状态摊平成行（收起的分支不渲染子行）。 */
export function visibleRows(
  nodes: readonly Harness3DNodeItem[],
  open: Record<string, boolean>
): HarnessTreeRow[] {
  const rows: HarnessTreeRow[] = []
  walk(nodes, 0, '')
  return rows

  function walk(list: readonly Harness3DNodeItem[], depth: number, parent: string) {
    list.forEach((node, index) => {
      const path = parent ? `${parent}/${index}` : String(index)
      const children = node.子项 ?? []
      const hasChildren = children.length > 0
      const isOpen = hasChildren && open[path] === true
      rows.push({ node, depth, path, hasChildren, open: isOpen })
      if (isOpen) walk(children, depth + 1, path)
    })
  }
}

/** 默认展开到分支层：几何线束 + 多分支展开，分支下的束段先收着。 */
export function defaultOpen(nodes: readonly Harness3DNodeItem[]): Record<string, boolean> {
  const open: Record<string, boolean> = {}
  walk(nodes, 0, '')
  return open

  function walk(list: readonly Harness3DNodeItem[], depth: number, parent: string) {
    list.forEach((node, index) => {
      const path = parent ? `${parent}/${index}` : String(index)
      const children = node.子项 ?? []
      if (children.length === 0) return
      if (depth < 2) open[path] = true
      walk(children, depth + 1, path)
    })
  }
}

export function allOpen(nodes: readonly Harness3DNodeItem[]): Record<string, boolean> {
  const open: Record<string, boolean> = {}
  walk(nodes, 0, '')
  return open

  function walk(list: readonly Harness3DNodeItem[], depth: number, parent: string) {
    list.forEach((node, index) => {
      const path = parent ? `${parent}/${index}` : String(index)
      const children = node.子项 ?? []
      if (children.length === 0) return
      open[path] = true
      walk(children, depth + 1, path)
    })
  }
}

export interface HarnessStats {
  geo: number
  multi: number
  branch: number
  segment: number
}

/** 整棵树各层级节点数（头部摘要用）。 */
export function harnessStats(nodes: readonly Harness3DNodeItem[]): HarnessStats {
  const stats: HarnessStats = { geo: 0, multi: 0, branch: 0, segment: 0 }
  walk(nodes)
  return stats

  function walk(list: readonly Harness3DNodeItem[]) {
    for (const node of list) {
      if (node.层级 === '几何线束') stats.geo += 1
      else if (node.层级 === '多分支') stats.multi += 1
      else if (node.层级 === '分支') stats.branch += 1
      else if (node.层级 === '束段') stats.segment += 1
      walk(node.子项 ?? [])
    }
  }
}

/** 导出 / 概览用的一行文字：`3 个几何线束 · 4 个多分支 · 12 个分支 · 48 个束段`。 */
export function statsText(stats: HarnessStats): string {
  return `${stats.geo} 个几何线束 · ${stats.multi} 个多分支 · ${stats.branch} 个分支 · ${stats.segment} 个束段`
}

export { texts }