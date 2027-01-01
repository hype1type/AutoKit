/**
 * 线束画布上那些「从数据算出来给工具栏看」的纯信息：分支下拉、功能下拉、标题栏摘要。
 *
 * 不碰响应式、不碰画布：输入数据，输出字符串或选项，组件只负责把它塞进 computed。
 */
import type { PinSetRow, TreeDoc, TreeNodeRow } from '../../api/harness'
import type { Board } from './boardModel'

export interface BranchOption {
  id: string
  label: string
}

/** 接插件内部 id → 人能认的名字（节点名或接插件编号）。 */
export function connectorNameOf(tree: TreeDoc | null, id: string): string {
  if (tree === null) return ''
  const node = tree.nodes.find((item) => item.connector === id)
  return node === undefined ? id : node.name !== '' ? node.name : id
}

function nodeName(node: TreeNodeRow | undefined, tree: TreeDoc): string {
  if (node === undefined) return '（未知节点）'
  // 没写名称就退回节点号：分支下拉只显示「分支点」这种类型名时，人分不清是哪一段
  const base = node.name !== '' ? node.name : node.id
  if (node.connector === '') return base
  const other = connectorNameOf(tree, node.connector)
  // 演示数据里节点名本身就是「项目.接插件」，再接一遍就成「CN1 CN1」了
  if (other === '' || base === other || base.includes(other) || other.includes(base)) return base
  return `${base} ${other}`
}

/** 分支下拉：每一条分支段都是一个可切的子树。 */
export function branchOptionsOf(tree: TreeDoc | null): BranchOption[] {
  if (tree === null) return []
  const byId = new Map(tree.nodes.map((node) => [node.id, node]))
  return tree.segments.map((segment) => ({
    id: segment.id,
    label: `${nodeName(byId.get(segment.from), tree)} → ${nodeName(byId.get(segment.to), tree)}${
      segment.lengthMm === null ? '' : ` ${segment.lengthMm}mm`
    }`
  }))
}

/** 功能下拉：优先信号名（`SPD`），没填才退到功能描述；两者混排会出一堆重复项。 */
export function featureOptionsOf(pinRows: PinSetRow[]): string[] {
  const seen = new Set<string>()
  for (const set of pinRows) {
    for (const row of set.configs['标准'] ?? []) {
      const signal = (row.signal ?? '').trim()
      const pick = signal !== '' ? signal : (row.desc ?? '').trim()
      if (pick !== '') seen.add(pick)
    }
  }
  return [...seen].sort((a, b) => a.localeCompare(b, 'zh'))
}

export interface SummaryInput {
  board: Board | null
  checked: ReadonlySet<string>
  issueCount: number
  errorCount: number
  kind: 'all' | 'branch' | 'feature'
  branchId: string
  featureValue: string
  onlyPath: boolean
}

/** 标题栏那句摘要：接插件/端子数、分支点待核、二级分支/并接、校验、未画入总图的主干。 */
export function summaryOf({ board, checked, issueCount, errorCount, kind, branchId, featureValue, onlyPath }: SummaryInput): string {
  if (board === null) return '线束图'
  const pins = board.houses.reduce((sum, house) => sum + house.pins.filter((pin) => pin.state === '已用').length, 0)
  const parts = [`${board.houses.length} 台接插件`, `${pins} 根已用端子`]
  if (board.branches.length > 0) {
    const open = board.branches.filter((item) => item.level !== 'ok' && !checked.has(item.id)).length
    parts.push(`${board.branches.length} 个分支点${open === 0 ? '' : ` · ${open} 处待核`}`)
  }
  if (board.sideBranches.length > 0) {
    // 二级及以下的分支点不在这本断面账上，但图上画着，标题栏要说清有几处
    parts.push(`二级 ${board.sideBranches.length} 处`)
  }
  if (board.splices.length > 0) {
    // 并接点让「分出」比「进入」多，不写清数量，人一对断面数字就会以为算错了
    parts.push(`并接 ${board.splices.length} 处`)
  }
  if (issueCount > 0) {
    parts.push(`校验 ${errorCount} 错 · ${issueCount - errorCount} 提醒`)
  }
  if (board.forks.length > 0) {
    // 总图只有一条横轴：多出来的主干支画不下，但必须写在标题栏里，不能让人以为「数据丢了」
    const off = board.forks.reduce((sum, item) => sum + item.segments.length, 0)
    parts.push(`另有 ${off} 支主干没画进总图（点分叉标记看）`)
  }
  if (kind === 'branch' && branchId !== '') parts.push('分支图')
  if (kind === 'feature' && featureValue !== '') {
    parts.push(`功能：${featureValue}${onlyPath ? '（只看回路）' : ''}`)
  }
  return parts.join(' · ')
}