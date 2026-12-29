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

import type {
  ConnectorRow,
  DeviceRow,
  FuseRow,
  GroundRow,
  PinSetRow,
  SpliceRow,
  TreeDoc,
  WireRow,
  WireStatsRow
} from '../api/harness'

/** 国标 11 色。颜色是图纸语言，存代号不存 RGB（§5.4）。 */
export const WIRE_COLORS = ['黑', '白', '红', '黄', '绿', '蓝', '棕', '灰', '橙', '紫', '粉']

/**
 * 颜色 → 代号（0.2 冻结版）：BK/W/R/G/Y/B/GR/BR/O/V/P，另有 C（青）/LB（浅蓝）/DB（深蓝）/YG（黄绿）。
 * 下拉框显示「BK 黑色」这种；存进数据的仍是中文色名，导出图面按代号标注。
 */
export const WIRE_COLOR_CODES: Record<string, string> = {
  黑: 'BK',
  白: 'W',
  红: 'R',
  黄: 'Y',
  绿: 'G',
  蓝: 'B',
  棕: 'BR',
  灰: 'GR',
  橙: 'O',
  紫: 'V',
  粉: 'P',
  青: 'C',
  浅蓝: 'LB',
  深蓝: 'DB',
  黄绿: 'YG'
}

/** 颜色下拉显示名：`黑` → `BK 黑色`；自定义颜色（allow-create）原样显示。 */
export function wireColorLabel(color: string): string {
  const code = WIRE_COLOR_CODES[color]
  return code ? `${code} ${color}色` : color
}

/** 长度来源。**填了长度就必须选一个**，空着等于「不知从哪来的」。 */
export const LENGTH_SOURCES = ['实测', '计算', '估算']

/** 一个可选的端点：接插件孔位、并接点、搭铁点、器件功能端口或保险丝端子。 */
export interface EndpointOption {
  /** `接插件 id|孔号`、`node:<节点 id>`、`gnd:<id>`、`port:<器件id>:<端口id>`、`fuse:<保险丝id>:IN|OUT`。 */
  value: string
  label: string
  connector: string
  pin: string
}

/** 并接点端点值的前缀。**不能和接插件 id 撞**：id 里没有冒号。 */
export const NODE_PREFIX = 'node:'

/**
 * 搭铁点端点值的前缀，存在 `起点节点` / `终点节点` 里（`gnd:gp-0001`）。
 *
 * 为什么不是新字段：那个字段本来的意思就是「不是某个孔的落点」。多开一组
 * 「起点搭铁 / 终点搭铁」，「只能有一个落点」的判定就要翻倍（§48）。
 *
 * 为什么搭铁点要能当端点：孔上的「接地点」属性只说得出「这根线是地」，
 * 说不到「另一头压在哪个螺栓上」，而压在哪颗螺栓上是有意义的 —— 左前轮罩的地
 * 和尾舱的地不是一回事。
 */
export const GND_PREFIX = 'gnd:'

/** 器件功能端口直接作为导线端点：`port:<器件id>:<端口id>`。 */
export const PORT_PREFIX = 'port:'

/** 保险丝 / 配电盒端子直接作为导线端点：`fuse:<保险丝id>:<IN|OUT>`。 */
export const FUSE_PREFIX = 'fuse:'

/** 并接点作为端点时的值。 */
export function nodeEndpointKey(id: string): string {
  const text = (id ?? '').trim()
  return text ? `${NODE_PREFIX}${text}` : ''
}

/** 搭铁点作为端点时的值（`gnd:gp-0001`）。 */
export function groundEndpointKey(id: string): string {
  const text = (id ?? '').trim()
  return text ? `${GND_PREFIX}${text}` : ''
}

/** 器件功能端口作为端点时的值（`port:d-bat:B+`）。 */
export function portEndpointKey(deviceId: string, portId: string): string {
  const device = (deviceId ?? '').trim()
  const port = (portId ?? '').trim()
  return device && port ? `${PORT_PREFIX}${device}:${port}` : ''
}

/** 保险丝端子作为端点时的值（`fuse:f-0001:IN`）。 */
export function fuseEndpointKey(fuseId: string, terminal: string): string {
  const id = (fuseId ?? '').trim()
  const side = (terminal ?? '').trim().toUpperCase() === 'IN' ? 'IN' : 'OUT'
  return id ? `${FUSE_PREFIX}${id}:${side}` : ''
}

/** 这个端点值是不是搭铁点。 */
export function isGroundEndpoint(value: string): boolean {
  return (value ?? '').trim().startsWith(GND_PREFIX)
}

/** 这个端点值是不是外部端点（搭铁点 / 器件端口 / 保险丝端子），即不是接插件孔或裸并接点。 */
export function isExternalEndpoint(value: string): boolean {
  const text = (value ?? '').trim()
  return text.startsWith(GND_PREFIX) || text.startsWith(PORT_PREFIX) || text.startsWith(FUSE_PREFIX)
}

/** 外部端点的可读文字；并接点（裸 id）返回空串。 */
export function externalEndpointLabel(value: string): string {
  const text = (value ?? '').trim()
  if (text.startsWith(GND_PREFIX)) return `搭铁 ${text.slice(GND_PREFIX.length) || '（未填）'}`
  if (text.startsWith(PORT_PREFIX)) {
    const rest = text.slice(PORT_PREFIX.length)
    const at = rest.indexOf(':')
    if (at <= 0 || at === rest.length - 1) return `端口（格式不对）${rest}`
    return `端口 ${rest.slice(0, at)}.${rest.slice(at + 1)}`
  }
  if (text.startsWith(FUSE_PREFIX)) {
    const rest = text.slice(FUSE_PREFIX.length)
    const at = rest.indexOf(':')
    if (at <= 0 || at === rest.length - 1) return `保险丝（格式不对）${rest}`
    const id = rest.slice(0, at).trim()
    const terminal = rest.slice(at + 1).trim()
    if (id === '' || (terminal !== 'IN' && terminal !== 'OUT')) return `保险丝（格式不对）${rest}`
    return `保险丝 ${id} ${terminal}`
  }
  return ''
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

/**
 * 拆端点值；空值全给空串，不抛。
 *
 * `node:` 开头的落在 `node` 上（另外两项为空）—— 三者只有一个会非空。
 * `gnd:` / `port:` / `fuse:` 开头的是外部端点：**整串原样落到 `node` 上**（写回
 * `fromNode` 时不能再加 `node:` 前缀，否则存进去就是 `node:gnd:gp-0001`）。
 */
export function splitEndpoint(value: string): { connector: string; pin: string; node: string } {
  const text = (value ?? '').trim()
  if (!text) return { connector: '', pin: '', node: '' }
  if (isExternalEndpoint(text)) return { connector: '', pin: '', node: text }
  if (text.startsWith(NODE_PREFIX)) {
    return { connector: '', pin: '', node: text.slice(NODE_PREFIX.length) }
  }
  const at = text.indexOf('|')
  if (at < 0) return { connector: '', pin: '', node: '' }
  return { connector: text.slice(0, at), pin: text.slice(at + 1), node: '' }
}

/** 一根导线某一端的端点值（`接插件id|孔号` / `node:id` / `gnd:` / `port:` / `fuse:`）。 */
export function endpointOf(wire: WireRow, side: 'from' | 'to'): string {
  const node = (side === 'from' ? wire.fromNode : wire.toNode) ?? ''
  // 外部端点存的就是整串（带前缀），原样交回去
  if (isExternalEndpoint(node)) return node.trim()
  if (node.trim()) return nodeEndpointKey(node)
  return side === 'from'
    ? endpointKey(wire.fromConnector, wire.fromPin)
    : endpointKey(wire.toConnector, wire.toPin)
}

/**
 * 能当导线端点的孔：**只有「已用」的孔**。
 *
 * 空置孔没端子、预留孔是将来用的，接到那儿图纸就是错的 —— 所以要在这里就筛掉，
 * 而不是等人选完再报错。
 */
export function endpointGroups(
  connectors: ConnectorRow[],
  pinSets: PinSetRow[],
  splices: SpliceRow[] = [],
  grounds: GroundRow[] = [],
  devices: DeviceRow[] = [],
  fuses: FuseRow[] = []
): EndpointGroup[] {
  const rows: EndpointGroup[] = connectors.map((connector) => {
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

  // 并接点单独一组放最后：它是「线从哪儿来」的另一种答案，和接插件的孔不是同类
  if (splices.length) {
    rows.push({
      connector: NODE_PREFIX,
      label: '并接点',
      options: splices.map((splice) => ({
        value: nodeEndpointKey(splice.id),
        label: `${splice.name || '（未起名）'} · 并接点`,
        connector: '',
        pin: ''
      }))
    })
  }
  // 搭铁点也自成一组：线鼻压在车身螺栓上，那头不是一个孔（§48）
  if (grounds.length) {
    rows.push({
      connector: GND_PREFIX,
      label: '搭铁点',
      options: grounds.map((ground) => ({
        value: groundEndpointKey(ground.id),
        label: `${ground.code || ground.id}${ground.place ? ` · ${ground.place}` : ''} · 搭铁`,
        connector: '',
        pin: ''
      }))
    })
  }

  // 器件功能端口：蓄电池极柱、起动机螺栓这类「线直接进器件」的落点，没有孔位表可挂。
  const portOptions: EndpointOption[] = []
  for (const device of devices) {
    const ports = device.functional?.ports ?? []
    for (const port of ports) {
      if (!port.id) continue
      const tag = device.tag || device.id
      const portName = port.name || port.id
      portOptions.push({
        value: portEndpointKey(device.id, port.id),
        label: `${tag} ${device.name || ''} · ${port.id} ${portName}`.replace(/\s+/g, ' ').trim(),
        connector: PORT_PREFIX,
        pin: ''
      })
    }
  }
  if (portOptions.length) {
    rows.push({ connector: PORT_PREFIX, label: '器件端口', options: portOptions })
  }

  // 保险丝端子：直接压在保险丝盒 IN / OUT 端子上，不经过接插件孔。
  const fuseOptions: EndpointOption[] = []
  for (const fuse of fuses) {
    if (!fuse.id) continue
    const code = fuse.code || fuse.id
    fuseOptions.push(
      {
        value: fuseEndpointKey(fuse.id, 'IN'),
        label: `${code} IN`,
        connector: FUSE_PREFIX,
        pin: ''
      },
      {
        value: fuseEndpointKey(fuse.id, 'OUT'),
        label: `${code} OUT`,
        connector: FUSE_PREFIX,
        pin: ''
      }
    )
  }
  if (fuseOptions.length) {
    rows.push({ connector: FUSE_PREFIX, label: '保险丝端子', options: fuseOptions })
  }
  return rows
}

/** 拍平成一张表（判定「这个值还存不存在」用）。 */
export function flattenOptions(groups: EndpointGroup[]): EndpointOption[] {
  return groups.flatMap((group) => group.options)
}

/** 二级菜单的一格：第一列是接插件，第二列是这台接插件的孔。 */
export interface EndpointNode {
  value: string
  label: string
  disabled?: boolean
  children?: EndpointNode[]
}

/**
 * 端点选择器要的二级树：**先选接插件，再选孔**。
 *
 * 为什么不再是一个平铺的长列表：选项数是「接插件台数 × 每台孔数」。31 台 8 孔就是
 * 248 条，全塞在一个下拉里，找一个孔要滚很久，而且滚的过程中看不见「这是哪一台的孔」。
 * 分两级之后第一列是十几二十台接插件（附孔数，孔多的那台一眼能认出来），
 * 选中一台才展开它自己的几个孔 —— 第二列永远不会长。
 *
 * 没有已用孔的接插件仍然列出（灰掉、标一句），而不是悄悄消失：那个人多半是
 * 还没去「接插件·孔位」把孔设成「已用」，列表里无声少一台，比灰着更难查。
 *
 * 叶子 label 与 `endpointLabel()` 用的是同一个字符串（`C01 · 3 KL30`）：
 * 选完之后格子里显示的字、悬停看到的全名、失效时的标注，三处必须是同一句。
 */
export function endpointTree(groups: EndpointGroup[]): EndpointNode[] {
  return groups.map((group) => {
    const empty = group.options.length === 0
    const splice = group.connector === NODE_PREFIX
    const external =
      group.connector === GND_PREFIX ||
      group.connector === PORT_PREFIX ||
      group.connector === FUSE_PREFIX
    return {
      value: group.connector || `group:${group.label}`,
      label: empty
        ? `${group.label}（${external ? '无可选项' : '无已用孔'}）`
        : external || splice
          ? `${group.label}（${group.options.length} 个）`
          : `${group.label} · ${group.options.length} 孔`,
      disabled: empty || undefined,
      // 第二级的 value 都不带前缀 —— 前缀由第一级那格表达，拼值的时候再加，
      // 不然会拼成 `node:node:n-0003` / `port:port:d-1:1` 这种重复前缀。
      children: group.options.map((option) => ({
        value: splice
          ? splitEndpoint(option.value).node
          : external
            ? option.value.slice(group.connector.length)
            : option.pin,
        label: option.label
      }))
    }
  })
}

/**
 * 端点值 → 二级菜单的两级路径（`c-0001|3` → `['c-0001','3']`）。
 *
 * 认不出来（值坏了、或者旧数据格式变了）就给空数组：宁可显示成「没选」，
 * 也不能拼一条指向别处的路径 —— 那会悄悄改掉这一行的端点。
 */
export function endpointPath(value: string): string[] {
  const text = (value ?? '').trim()
  if (!text) return []
  const prefix = [GND_PREFIX, PORT_PREFIX, FUSE_PREFIX, NODE_PREFIX].find((item) =>
    text.startsWith(item)
  )
  if (prefix !== undefined) {
    const id = text.slice(prefix.length)
    return id ? [prefix, id] : []
  }
  const at = text.indexOf('|')
  if (at <= 0 || at === text.length - 1) return []
  return [text.slice(0, at), text.slice(at + 1)]
}

/** 二级菜单的两级路径 → 端点值（`['c-0001','3']` → `c-0001|3`；并接点是 `node:n-0003`）。 */
export function endpointFromPath(path: Array<string | number>): string {
  const parent = String(path[0] ?? '').trim()
  const child = String(path[1] ?? '').trim()
  if (!parent || !child) return ''
  if (
    parent === NODE_PREFIX ||
    parent === GND_PREFIX ||
    parent === PORT_PREFIX ||
    parent === FUSE_PREFIX
  ) {
    return `${parent}${child}`
  }
  return `${parent}|${child}`
}

/**
 * 行窗口化：总共有 `total` 行、滚到 `scrollTop`、视口高 `viewHeight`，
 * 这一帧该画哪一段（`first` 起画 `count` 行，上下各留 `overscan` 行余量）。
 *
 * 一屏放不下 195 行，而一行 10 个控件 —— 全画出来就要现挂 2000 个控件，
 * 进页面卡的那几秒全花在这儿。按滚动位置切片后，渲染量只跟视口高度有关，跟总行数无关。
 * 纯算术单独拎出来，好在单测里钉住「滚到底能滚到最后一行」这种最容易算错的地方。
 */
export function visibleRange(
  total: number,
  scrollTop: number,
  viewHeight: number,
  rowHeight: number,
  overscan: number
): { first: number; count: number } {
  if (total <= 0) return { first: 0, count: 0 }
  const row = rowHeight > 0 ? rowHeight : 1
  const span = Math.ceil(Math.max(0, viewHeight) / row) + overscan * 2 + 2
  const raw = Math.floor(Math.max(0, scrollTop) / row) - overscan
  // 夹住上界：滚到底（或滚过头）时，这一段要**填满视口并停在最后一行**，
  // 不然一帧只画一行，底下就是一大片空白。
  const first = Math.max(0, Math.min(raw, total - span))
  return { first, count: Math.max(0, Math.min(total - first, span)) }
}

/** 端点值的可读文字。找不到（接插件删了 / 孔改了 / 并接点删了 / 搭铁点删了）就标出来，不假装没事。 */
export function endpointLabel(value: string, options: EndpointOption[]): string {
  const text = (value ?? '').trim()
  if (!text) return ''
  const hit = options.find((option) => option.value === text)
  if (hit) return hit.label
  if (isGroundEndpoint(text)) return `${text.slice(GND_PREFIX.length) || '(空)'}（搭铁点已删除）`
  if (text.startsWith(PORT_PREFIX)) return `${externalEndpointLabel(text)}（器件端口已失效）`
  if (text.startsWith(FUSE_PREFIX)) return `${externalEndpointLabel(text)}（保险丝端子已失效）`
  const parts = splitEndpoint(text)
  return parts.node ? '（并接点已删除）' : `${parts.pin}（已失效）`
}

/** 新的一行：**线号与 id 留空**，由后端在保存时分配。 */
export function emptyWire(): WireRow {
  return {
    id: '',
    no: '',
    fromConnector: '',
    fromPin: '',
    fromNode: '',
    toConnector: '',
    toPin: '',
    toNode: '',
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
 *
 * **线号空着不算错**：保存时后端按最大值往下发号（`wire_no`，删掉的号不复用）。
 * 这里以前把空线号也列进问题里，于是「留空自动编号」的整张表永远存不下去 ——
 * 前端先拦一道，后端根本轮不到发号。
 */
export function localIssues(
  wires: WireRow[],
  options: EndpointOption[],
  /** 走向树：有它才能查「长度和路径对不对得上」；没传就跳过那两条（不报假错）。 */
  tree: TreeDoc | null = null
): string[] {
  const known = new Set(options.map((option) => option.value))
  const seen = new Map<string, number>()
  const issues: string[] = []

  wires.forEach((wire, index) => {
    const no = (wire.no ?? '').trim()
    const name = no || `第 ${index + 1} 行`
    if (no) seen.set(no, (seen.get(no) ?? 0) + 1)

    const from = endpointOf(wire, 'from')
    const to = endpointOf(wire, 'to')
    if (!from) issues.push(`${name}：起点没选（接插件孔、并接点、搭铁点、器件端口或保险丝端子）`)
    if (!to) issues.push(`${name}：终点没选（接插件孔、并接点、搭铁点、器件端口或保险丝端子）`)
    if (from && !known.has(from)) {
      issues.push(`${name}：起点 ${endpointLabel(from, options)} 找不到落点`)
    }
    if (to && !known.has(to)) {
      issues.push(`${name}：终点 ${endpointLabel(to, options)} 找不到落点`)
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
  // 长度与路径的账：放最后，前面几条都是「这一行填错了」，这两条是「行与行之间不自洽」
  issues.push(...lengthIssues(wires, tree))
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
    const from = endpointOf(wire, 'from')
    const to = endpointOf(wire, 'to')
    if (!known.has(from) || !known.has(to)) stats.dangling += 1
    const no = (wire.no ?? '').trim()
    if (no) seen.set(no, (seen.get(no) ?? 0) + 1)
  }
  for (const count of seen.values()) {
    if (count > 1) stats.duplicateNo += count - 1
  }
  return stats
}

/** 一条导线的问题落在哪个格子上：用于表格里把错的那一格标出来，而不是只在顶上报个数。 */
export type WireIssueField =
  | 'no'
  | 'from'
  | 'to'
  | 'both'
  | 'wire'
  | 'length'
  | 'lengthSrc'
  | 'row'

export interface WireRowIssue {
  field: WireIssueField
  level: 'bad' | 'warn'
  text: string
}

/**
 * 逐行问题清单（与 `localIssues` / 后端 `wire_problems` 同一套口径）。
 *
 * 顶上统计只报总数，人看不出是哪一根；这个函数把问题钉到具体行和具体格子，
 * 导线表据此标红/标黄并给悬停说明。
 */
export function wireRowIssues(
  wires: WireRow[],
  options: EndpointOption[],
  tree: TreeDoc | null = null
): WireRowIssue[][] {
  const known = new Set(options.map((option) => option.value))
  const seen = new Map<string, number>()
  for (const wire of wires) {
    const no = (wire.no ?? '').trim()
    if (no) seen.set(no, (seen.get(no) ?? 0) + 1)
  }
  const nodeOfConnector = new Map<string, string>()
  if (tree !== null) {
    for (const node of tree.nodes) {
      if (node.kind === '接插件' && node.connector !== '') nodeOfConnector.set(node.connector, node.id)
    }
  }
  // 父指针索引全表只建一次（每行重建一遍是 O(行 × 段)）
  const index = routeIndex(tree)

  return wires.map((wire) => {
    const out: WireRowIssue[] = []
    const no = (wire.no ?? '').trim()
    if (no && (seen.get(no) ?? 0) > 1) {
      out.push({
        field: 'no',
        level: 'bad',
        text: `线号 ${no} 在本表出现 ${seen.get(no)} 次：线号是这根线的钥匙，必须唯一`
      })
    }

    const from = endpointOf(wire, 'from')
    const to = endpointOf(wire, 'to')
    if (!from) {
      out.push({ field: 'from', level: 'bad', text: '起点没选（接插件孔、并接点、搭铁点、器件端口或保险丝端子）' })
    } else if (!known.has(from)) {
      out.push({ field: 'from', level: 'bad', text: `起点 ${endpointLabel(from, options)} 找不到落点` })
    }
    if (!to) {
      out.push({ field: 'to', level: 'bad', text: '终点没选（接插件孔、并接点、搭铁点、器件端口或保险丝端子）' })
    } else if (!known.has(to)) {
      out.push({ field: 'to', level: 'bad', text: `终点 ${endpointLabel(to, options)} 找不到落点` })
    }
    if (from && from === to) {
      out.push({ field: 'both', level: 'bad', text: '起点和终点是同一个孔' })
    }

    if (wire.wire === null || wire.wire === undefined) {
      out.push({ field: 'wire', level: 'bad', text: '没填线径（截面积，mm²）' })
    }

    const length = wire.lengthMm
    if (length === null || length === undefined) {
      out.push({ field: 'length', level: 'warn', text: '还没填长度（mm）' })
    } else {
      if (!(wire.lengthSrc ?? '').trim()) {
        out.push({
          field: 'lengthSrc',
          level: 'bad',
          text: '填了长度但没写来源（实测 / 计算 / 估算）'
        })
      }
      if (tree !== null) {
        const fromNode = wire.fromConnector !== '' ? nodeOfConnector.get(wire.fromConnector) ?? '' : wire.fromNode
        const toNode = wire.toConnector !== '' ? nodeOfConnector.get(wire.toConnector) ?? '' : wire.toNode
        const route = routeWithIndex(index, fromNode, toNode)
        if (route !== null && route.pathMm !== null && length < route.pathMm) {
          out.push({
            field: 'length',
            level: 'bad',
            text: `填了 ${length}mm，比它走的路径 ${route.pathMm}mm 还短（导线只会比路径长，不会短）`
          })
        }
      }
    }
    return out
  })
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

/**
 * 新建并接点时的默认名称：`J1`、`J2`……
 *
 * 只是「别让它空着」：图纸上真正的名字通常是那根线号（`466`），建完要让人改。
 * 后端 `next_splice_name` 是同一条规则（重名挡保存的那道门在它那儿）。
 */
export function nextSpliceName(splices: SpliceRow[]): string {
  const taken = new Set(splices.map((row) => (row.name ?? '').trim().toLowerCase()))
  let index = 1
  while (taken.has(`j${index}`)) index += 1
  return `J${index}`
}

// ─── 走向路径：两台设备之间那条唯一的线 ─────────────────────────

/** 一条路线：跨过的段 + 段长之和。`pathMm` 为 null = 有段没填长度，算不出来。 */
export interface RouteResult {
  /** 段 id，按「从起点往终点」的顺序。 */
  segs: string[]
  /** 段长之和；任何一段没填长度就是 null（不拿 0 顶上）。 */
  pathMm: number | null
}

/**
 * 走向树的父指针索引：同一张树算多条路线时只建一次。
 *
 * 以前 `routeBetween` 每次调用都遍历 `tree.segments` 重建 `parentOf`，导线表 / 断面
 * 循环里每根线调一次就是 O(线数 × 段数)。加索引后 `routeBetween` 仍然保留（单独算一条
 * 路线走它），批量循环用 `routeIndex` + `routeWithIndex`。
 */
export interface RouteIndex {
  parentOf: Map<string, { seg: string; from: string; mm: number | null }>
  guard: number
}

export function routeIndex(tree: TreeDoc | null): RouteIndex | null {
  if (tree === null) return null
  const parentOf = new Map<string, { seg: string; from: string; mm: number | null }>()
  for (const segment of tree.segments) {
    if (segment.to !== segment.from) {
      parentOf.set(segment.to, { seg: segment.id, from: segment.from, mm: segment.lengthMm })
    }
  }
  return { parentOf, guard: tree.nodes.length + 2 }
}

/**
 * 走向树上两个节点之间**唯一**的那条路径。
 *
 * 树连通无环，所以两根线只要端点相同，路径就相同、理论长度也相同 —— 这是
 * 「同一对端子之间的线长应该一致」的依据，也是「填的长度不能比路径还短」的依据。
 *
 * 两边各自往上溯到最近的共同祖先（LCA），起点侧的段正着排、终点侧的段倒着排。
 */
export function routeWithIndex(index: RouteIndex | null, from: string, to: string): RouteResult | null {
  if (index === null) return null
  const head = (from ?? '').trim()
  const tail = (to ?? '').trim()
  if (!head || !tail || head === tail) return null

  const { parentOf, guard } = index
  const ascend = (node: string): { nodes: string[]; steps: Array<{ seg: string; mm: number | null }> } => {
    const nodes: string[] = []
    const steps: Array<{ seg: string; mm: number | null }> = []
    let cur: string | null = node
    // 数据坏掉（成环）时不能让界面一直转：按节点数封顶
    for (let i = 0; cur !== null && i < guard; i += 1) {
      nodes.push(cur)
      const up = parentOf.get(cur)
      if (up === undefined) break
      steps.push({ seg: up.seg, mm: up.mm })
      cur = up.from
    }
    return { nodes, steps }
  }

  const a = ascend(head)
  const b = ascend(tail)
  const at = new Map(a.nodes.map((id, i) => [id, i]))
  const joint = b.nodes.find((id) => at.has(id))
  if (joint === undefined) return null
  const ia = at.get(joint) as number
  const ib = b.nodes.indexOf(joint)

  // 起点侧按「从起点往祖先」的顺序走，终点侧正好相反 —— 拼起来才是起点到终点
  const used = [...a.steps.slice(0, ia), ...b.steps.slice(0, ib)]
  return {
    segs: [
      ...a.steps.slice(0, ia).map((step) => step.seg),
      ...b.steps.slice(0, ib).map((step) => step.seg).reverse()
    ],
    pathMm: used.some((step) => step.mm === null)
      ? null
      : used.reduce((sum, step) => sum + (step.mm ?? 0), 0)
  }
}

/** 单条路线的便捷入口（内部建一次索引）。批量算路请用 `routeIndex` + `routeWithIndex`。 */
export function routeBetween(tree: TreeDoc | null, from: string, to: string): RouteResult | null {
  return routeWithIndex(routeIndex(tree), from, to)
}

/**
 * 导线长度的问题清单。**只有能算的地方才算，算不出来就不吭声**。
 *
 * 两条规则，一条硬一条软：
 * 1. 硬：填的长度**不能比它走的路径还短**。线还要绕过分支点包扎、留压接余量，只会更长。
 *    这条不用阈值，也不可能误报。
 * 2. 软：同一条路径上的线，长度不该一个 1200 一个 2400。取中位数，偏离
 *    `max(10%, 150mm)` 就提示 —— 差异应该只来自余量，不该差出一个分支段。
 */
export function lengthIssues(wires: WireRow[], tree: TreeDoc | null): string[] {
  if (tree === null) return []
  const nodeOfConnector = new Map<string, string>()
  for (const node of tree.nodes) {
    if (node.kind === '接插件' && node.connector !== '') nodeOfConnector.set(node.connector, node.id)
  }

  const issues: string[] = []
  // 父指针索引全束只建一次（以前每根线重建一遍是 O(线 × 段)）
  const routeIdx = routeIndex(tree)
  /** 路径键 → 这一组的行（只在「长度填了」的行里分组）。 */
  const groups = new Map<string, Array<{ name: string; mm: number; pathMm: number | null }>>()

  wires.forEach((wire, index) => {
    const length = wire.lengthMm
    const from = wire.fromConnector !== '' ? nodeOfConnector.get(wire.fromConnector) ?? '' : wire.fromNode
    const to = wire.toConnector !== '' ? nodeOfConnector.get(wire.toConnector) ?? '' : wire.toNode
    const route = routeWithIndex(routeIdx, from, to)
    if (route === null) return
    if (length === null || length === undefined) {
      // 没填长度就不分组：缺长度是另一条规则（`noLength`），不在这里喊
      return
    }
    const name = (wire.no ?? '').trim() || `第 ${index + 1} 行`
    if (route.pathMm !== null && length < route.pathMm) {
      issues.push(
        `${name}：填了 ${length}mm，比它走的路径 ${route.pathMm}mm 还短（导线只会比路径长，不会短）`
      )
    }
    const key = [...route.segs].sort().join('>')
    const list = groups.get(key) ?? []
    list.push({ name, mm: length, pathMm: route.pathMm })
    groups.set(key, list)
  })

  for (const list of groups.values()) {
    if (list.length < 2) continue
    const sorted = [...list].sort((a, b) => a.mm - b.mm)
    const median = sorted[Math.floor(sorted.length / 2)].mm
    const tol = Math.max(median * 0.1, 150)
    const low = sorted[0]
    const high = sorted[sorted.length - 1]
    if (high.mm - low.mm <= tol) continue
    const path = low.pathMm === null ? '路径长度还没填全' : `路径 ${low.pathMm}mm`
    issues.push(
      `${low.name}～${high.name} 走同一条路径（${path}），长度却从 ${low.mm}mm 到 ${high.mm}mm：同一条路径上的线长应该一致，差异只该来自余量`
    )
  }
  return issues
}

