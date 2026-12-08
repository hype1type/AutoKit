/**
 * 导线表的纯换算与判定（可单测的那一半）。
 *
 * 组件里算错不会报错，只表现为「看起来差一点」——端点拼错、重复线号没标红，
 * 都是这种。所以判定放这里，组件只调用。
 *
 * **不在这里生成线号 / id**：那是 `carre_core::harness` 的事。前端自己排一套，
 * 就会和「以后批量导入走的那条路」算出不同结果（AGENTS §1 的判断标准）。
 *
 * 这里的 `localIssues` 只是**录入时的即时提示**，真正的门在保存时的后端校验
 * （`wire_problems`）。两边规则一致，但只有后端会拒。
 */

import type { ConnectorRow, PinSetRow, WireRow, WireStatsRow } from '../api/harness'

/** 国标 11 色。颜色是图纸语言，存代号不存 RGB（§5.4）。 */
export const WIRE_COLORS = ['黑', '白', '红', '黄', '绿', '蓝', '棕', '灰', '橙', '紫', '粉']

/** 长度来源。**填了长度就必须选一个**，空着等于「不知从哪来的」。 */
export const LENGTH_SOURCES = ['实测', '计算', '估算']

/** 一个可选的端点：某接插件的某个「已用」孔。 */
export interface EndpointOption {
  /** `接插件 id|孔号` —— 拼成一个值给下拉框，拆的时候不会歧义。 */
  value: string
  label: string
  connector: string
  pin: string
}

/** 按接插件分组（下拉框的 `el-option-group` 直接用）。 */
export interface EndpointGroup {
  connector: string
  label: string
  options: EndpointOption[]
}

/** 端点值：`接插件id|孔号`。任一段为空就返回空串（= 没选）。 */
export function endpointKey(connector: string, pin: string): string {
  const left = (connector ?? '').trim()
  const right = (pin ?? '').trim()
  return left && right ? `${left}|${right}` : ''
}

/** 拆端点值；空值给两个空串，不抛。 */
export function splitEndpoint(value: string): { connector: string; pin: string } {
  const text = (value ?? '').trim()
  const at = text.indexOf('|')
  if (at < 0) return { connector: '', pin: '' }
  return { connector: text.slice(0, at), pin: text.slice(at + 1) }
}

/**
 * 能当导线端点的孔：**只有「已用」的孔**。
 *
 * 空置孔没端子、预留孔是将来用的，接到那儿图纸就是错的 —— 所以要在这里就筛掉，
 * 而不是等人选完再报错。
 */
export function endpointGroups(
  connectors: ConnectorRow[],
  pinSets: PinSetRow[]
): EndpointGroup[] {
  return connectors.map((connector) => {
    const set = pinSets.find((item) => item.connector === connector.id)
    const table = set ? (set.configs[Object.keys(set.configs)[0] ?? '标准'] ?? []) : []
    const options = table
      .filter((pin) => pin.state === '已用')
      .map((pin) => ({
        value: endpointKey(connector.id, pin.no),
        // 信号名是这根线的「意思」，选孔时最该看见的就是它
        label: `${connector.code || connector.model} · ${pin.no}${pin.signal ? ` ${pin.signal}` : ''}`,
        connector: connector.id,
        pin: pin.no
      }))
    return {
      connector: connector.id,
      label: `${connector.code || '（未编号）'} ${connector.model}`,
      options
    }
  })
}

/** 拍平成一张表（判定「这个值还存不存在」用）。 */
export function flattenOptions(groups: EndpointGroup[]): EndpointOption[] {
  return groups.flatMap((group) => group.options)
}

/** 端点值的可读文字。找不到（接插件删了 / 孔改了）就把它标出来，不假装没事。 */
export function endpointLabel(value: string, options: EndpointOption[]): string {
  const text = (value ?? '').trim()
  if (!text) return ''
  const hit = options.find((option) => option.value === text)
  return hit ? hit.label : `${splitEndpoint(text).pin}（已失效）`
}

/** 新的一行：**线号与 id 留空**，由后端在保存时分配。 */
export function emptyWire(): WireRow {
  return {
    id: '',
    no: '',
    fromConnector: '',
    fromPin: '',
    toConnector: '',
    toPin: '',
    wire: null,
    color: '',
    color2: '',
    lengthMm: null,
    lengthSrc: '',
    group: '',
    segments: [],
    remark: ''
  }
}

/**
 * 录入时的即时问题清单（与后端 `wire_problems` 同规则）。
 *
 * 每一条都是「会做出错图纸」的错，不是风格问题，所以不提供「忽略」。
 */
export function localIssues(wires: WireRow[], options: EndpointOption[]): string[] {
  const known = new Set(options.map((option) => option.value))
  const seen = new Map<string, number>()
  const issues: string[] = []

  wires.forEach((wire, index) => {
    const no = (wire.no ?? '').trim()
    const name = no || `第 ${index + 1} 行`
    if (!no) {
      issues.push(`第 ${index + 1} 行没有线号`)
    } else {
      seen.set(no, (seen.get(no) ?? 0) + 1)
    }

    const from = endpointKey(wire.fromConnector, wire.fromPin)
    const to = endpointKey(wire.toConnector, wire.toPin)
    if (!from) issues.push(`${name}：起点没选（接插件 + 孔）`)
    if (!to) issues.push(`${name}：终点没选（接插件 + 孔）`)
    if (from && !known.has(from)) {
      issues.push(`${name}：起点 ${splitEndpoint(from).pin} 不在已用孔上`)
    }
    if (to && !known.has(to)) {
      issues.push(`${name}：终点 ${splitEndpoint(to).pin} 不在已用孔上`)
    }
    if (from && from === to) issues.push(`${name}：起点和终点是同一个孔`)

    const length = wire.lengthMm
    if (length !== null && length !== undefined && !(wire.lengthSrc ?? '').trim()) {
      issues.push(`${name}：填了长度但没写来源（实测 / 计算 / 估算）`)
    }
  })

  for (const [no, count] of seen) {
    if (count > 1) issues.push(`线号 ${no} 有 ${count} 根：线号是这根线的钥匙，必须唯一`)
  }
  return issues
}

/** 即时统计（保存后以后端返回的为准，这里只是让人边填边看见进度）。 */
export function localStats(wires: WireRow[], options: EndpointOption[]): WireStatsRow {
  const known = new Set(options.map((option) => option.value))
  const seen = new Map<string, number>()
  const stats: WireStatsRow = {
    total: wires.length,
    noWire: 0,
    noLength: 0,
    noLengthSrc: 0,
    dangling: 0,
    duplicateNo: 0
  }
  for (const wire of wires) {
    if (wire.wire === null || wire.wire === undefined) stats.noWire += 1
    if (wire.lengthMm === null || wire.lengthMm === undefined) {
      stats.noLength += 1
    } else if (!(wire.lengthSrc ?? '').trim()) {
      stats.noLengthSrc += 1
    }
    const from = endpointKey(wire.fromConnector, wire.fromPin)
    const to = endpointKey(wire.toConnector, wire.toPin)
    if (!known.has(from) || !known.has(to)) stats.dangling += 1
    const no = (wire.no ?? '').trim()
    if (no) seen.set(no, (seen.get(no) ?? 0) + 1)
  }
  for (const count of seen.values()) {
    if (count > 1) stats.duplicateNo += count - 1
  }
  return stats
}

/** 长度：输入框的文字 ↔ mm 整数。空串给 null（**不给 0**）。 */
export function parseLengthMm(text: string): number | null {
  const trimmed = String(text ?? '').trim()
  if (!trimmed) return null
  const value = Number(trimmed)
  if (!Number.isFinite(value) || value < 0) return null
  return Math.round(value)
}

/** 同上，反方向。 */
export function lengthText(mm: number | null): string {
  return mm === null || mm === undefined ? '' : String(mm)
}

/**
 * mm → 米，两位小数（BOM 里报长度用米）。
 *
 * 表里逐行报毫米会排成一列七八位数，看不出量级；但**下料必须按毫米**，
 * 所以导出的 CSV 里仍然是 mm，这里只改显示。
 */
export function metersText(mm: number): string {
  if (!Number.isFinite(mm) || mm <= 0) return ''
  return (mm / 1000).toFixed(2)
}
