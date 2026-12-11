/**
 * BOM 清单块的纯逻辑：值的形状、合计、读取结果 → 块值。
 *
 * 为什么单独一个文件：`BomField.vue` 只该管画和点，而「数量是不是数字」「产品名
 * 该不该显示」这类判断在组件里算错不会报错，只表现为「看着差一点」。放这儿能单测。
 *
 * 值里同时存两份：`结构`（按父装配分组的树）和 `零件`（全展平的汇总）。
 * 汇总不是另一份数据，是树的累计用量按零件号加出来的 —— 两个数字必须对得上，
 * 所以 `bomValueFrom` 从同一次读取里同时生成，别单独拼。
 *
 * 三张表：结构（装在哪）/ 汇总（一共多少）/ 路径（指到哪个文件）。路径页不另存数据，
 * 由树 + 每个节点带的 `路径` 摊平而来（`pathRows`）—— 清单只有一个真相来源。
 */
import type { BomNode, BomRead, BomRow } from '../api/bom'

/** 结构树的一个节点（存进条目里的形状，中文键，人改文件也读得懂）。 */
export interface BomNodeItem {
  零件号: string
  名称: string
  /** 本层用量：一个父件下装几个（装子装配时按这个备料）。 */
  本层: number
  /** 累计用量：乘上祖先链上每一层的用量（整台总成实际要几个）。 */
  累计: number
  /** 实例名 */
  实例名: string[]
  /**
   * 这个件指向的磁盘文件全路径（正常一条；同号指到两个文件才会有多条）。
   *
   * 老清单没有这一项（那时后端还没读路径）—— 路径页会提示重读一次。
   */
  路径?: string[]
  /** 装配（下面还有子件）。合计零件数时要跳过它。 */
  装配?: boolean
  子件?: BomNodeItem[]
}

/** 汇总表的一行（全树按零件号合并）。 */
export interface BomPart {
  零件号: string
  名称: string
  数量: number
  实例名: string[]
  /** 装配（下面还有子件）。展开子件时标出来，合计零件数要跳过它。 */
  装配?: boolean
}

/** 块的值。 */
export interface BomValue {
  读取时间?: string
  产品?: string
  /** 汇总：全展平、按零件号合并（看总量）。 */
  零件?: BomPart[]
  /** 结构：按父装配分组的树（看「这个零件装在哪」）。老数据没有这个字段。 */
  结构?: BomNodeItem[]
  /** 读取 / 合并时发现的问题，界面上单独一行提示。 */
  警告?: string[]
  /** 人工校对标记（和知识工程块一样跟着数据存，换机器 / 重开都在）。 */
  已校对?: boolean
  /** 这次读的是不是展开子件（老数据没有这个字段，按「只看顶层」算）。 */
  含子零件?: boolean
  /** 系统里已有图纸的零件号（结构页逐行勾的那一列，见 `MarkKind`）。 */
  有图纸?: string[]
  /** 系统里已有数模（3D）的零件号。 */
  有数模?: string[]
}

/**
 * 人工核对的两列：图纸 / 数模。
 *
 * 键是**零件号**而不是行、不是路径：图纸和数模是「这个件有没有上传」，
 * 一个件装在三个子装配里也只该勾一次；按位置记的话，重新读一次指向就错了。
 */
export type MarkKind = '图纸' | '数模'

/** 值里的字段名。 */
const MARK_FIELD: Record<MarkKind, '有图纸' | '有数模'> = {
  图纸: '有图纸',
  数模: '有数模'
}

/** 两种勾选各自命中的零件号（老数据 / 手工改坏的都不让它炸）。 */
export interface BomMarkSets {
  图纸: Set<string>
  数模: Set<string>
}

function markSet(raw: unknown): Set<string> {
  if (!Array.isArray(raw)) return new Set()
  const codes = raw.map((code) => String(code ?? '').trim()).filter((code) => code !== '')
  return new Set(codes)
}

export function bomMarkSets(value: BomValue): BomMarkSets {
  return { 图纸: markSet(value.有图纸), 数模: markSet(value.有数模) }
}

/** 勾 / 取消一格 → 新的块值（别的字段一个都不动）。 */
export function toggleMark(value: BomValue, kind: MarkKind, code: string, next: boolean): BomValue {
  if (code === '') return value
  const list = [...markSet(value[MARK_FIELD[kind]])]
  const at = list.indexOf(code)
  if (next && at < 0) list.push(code)
  if (!next && at >= 0) list.splice(at, 1)
  return { ...value, [MARK_FIELD[kind]]: list }
}

/** 树里能勾的零件号（空编号的行没有可挂的键，界面也不给勾选框）。 */
export function treeCodes(nodes: readonly BomNodeItem[]): string[] {
  const seen = new Set<string>()
  walk(nodes)
  return [...seen]

  function walk(list: readonly BomNodeItem[]) {
    for (const node of list) {
      if (node.零件号 !== '') seen.add(node.零件号)
      walk(node.子件 ?? [])
    }
  }
}

/** 进度：`3/8` —— 「还有几个没核」。total 是树里去重后的零件号数量。 */
export function markProgress(
  nodes: readonly BomNodeItem[],
  marks: ReadonlySet<string>
): { done: number; total: number } {
  const codes = treeCodes(nodes)
  return { done: codes.filter((code) => marks.has(code)).length, total: codes.length }
}

/**
 * 重新读一份清单时，把上一份的勾选按零件号带过来。
 *
 * 别的校对标记（`已校对`）重读就清，这一组不清：勾的是「这个件在系统里有图纸」，
 * 是**件本身的属性**，不是这次快照的属性 —— 重读一次就清空，等于让人从头点一遍。
 * 已经不在树里的件顺手丢掉，免得文件里攒一串看不见的编号。
 */
export function carryMarks(next: BomValue, prev: BomValue): BomValue {
  const codes = new Set(treeCodes(next.结构 ?? []))
  const keep = (kind: MarkKind) => [...markSet(prev[MARK_FIELD[kind]])].filter((code) => codes.has(code))
  const out: BomValue = { ...next }
  const drawings = keep('图纸')
  const models = keep('数模')
  if (drawings.length > 0) out.有图纸 = drawings
  if (models.length > 0) out.有数模 = models
  return out
}

/** 把块值收成能用的形状（老数据 / 手工改坏的字段都不让它炸）。 */
export function bomValueOf(raw: unknown): BomValue {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return {}
  return raw as BomValue
}

/** 数量：非数字按 0 算（宁可显示 0，也不要 NaN 铺满整列）。 */
function count(value: unknown): number {
  return Number.isFinite(Number(value)) ? Math.max(0, Math.trunc(Number(value))) : 0
}

function texts(value: unknown): string[] {
  return Array.isArray(value) ? value.map((name) => String(name ?? '')) : []
}

/** 零件行。 */
export function bomParts(value: BomValue): BomPart[] {
  const list = value.零件
  if (!Array.isArray(list)) return []
  return list.map((part) => ({
    零件号: String(part?.零件号 ?? '').trim(),
    名称: String(part?.名称 ?? '').trim(),
    数量: count(part?.数量),
    实例名: texts(part?.实例名),
    装配: part?.装配 === true
  }))
}

/**
 * 结构树。老数据没有 `结构` 字段 —— 返回空数组，界面退回汇总表（不假装有树）。
 *
 * 递归清洗而不是直接 `as`：树是嵌套的，手工改坏一个 `子件` 就会在渲染里炸，
 * 而炸的位置在深处，报错信息一点用都没有。
 */
export function bomNodes(value: BomValue): BomNodeItem[] {
  return normalizeNodes(value.结构)
}

function normalizeNodes(list: unknown): BomNodeItem[] {
  if (!Array.isArray(list)) return []
  return list.map((node) => ({
    零件号: String(node?.零件号 ?? '').trim(),
    名称: String(node?.名称 ?? '').trim(),
    本层: count(node?.本层),
    累计: count(node?.累计),
    实例名: texts(node?.实例名),
    路径: pathList(node?.路径),
    装配: node?.装配 === true,
    子件: normalizeNodes(node?.子件)
  }))
}

/**
 * 路径列表清洗：去空白、丢空项、按**忽略大小写**去重（Windows 路径）。
 *
 * 后端已经去过一次重，这里再来一次是因为块值是存在文件里的 —— 手改过 / 老数据
 * 都可能带着一堆重复或空串，界面上不该出现「同一行两条一样的路径」。
 */
function pathList(value: unknown): string[] {
  if (!Array.isArray(value)) return []
  const seen = new Set<string>()
  const out: string[] = []
  for (const item of value) {
    const path = String(item ?? '').trim()
    if (path === '') continue
    const key = path.toLowerCase()
    if (seen.has(key)) continue
    seen.add(key)
    out.push(path)
  }
  return out
}

/** 一个节点指向的文件路径（清洗过，可能为空数组）。 */
export function pathsOf(node: BomNodeItem): string[] {
  return pathList(node.路径)
}

/** 有没有结构树（没有就只能看汇总；老清单要重读一次才有）。 */
export function bomHasTree(value: BomValue): boolean {
  return bomNodes(value).length > 0
}

/** 树的一行（已按展开状态摊平，界面直接 v-for）。 */
export interface TreeRow {
  node: BomNodeItem
  depth: number
  /** 位置路径（`0/2/1`）：节点没有稳定 id，折叠状态只能按位置记。 */
  path: string
  hasChildren: boolean
  open: boolean
}

/** 按折叠状态把树摊平成行（收起的节点，子件真的不在列表里）。 */
export function visibleTree(nodes: readonly BomNodeItem[], open: Record<string, boolean>): TreeRow[] {
  const rows: TreeRow[] = []
  walk(nodes, 0, '')
  return rows

  function walk(list: readonly BomNodeItem[], depth: number, parent: string) {
    list.forEach((node, index) => {
      const path = parent ? `${parent}/${index}` : String(index)
      const children = node.子件 ?? []
      const hasChildren = children.length > 0
      const isOpen = hasChildren && open[path] === true
      rows.push({ node, depth, path, hasChildren, open: isOpen })
      if (isOpen) walk(children, depth + 1, path)
    })
  }
}

/**
 * 默认展开：只展开**根层有子件的节点**（一眼看到第 2 层）。
 *
 * 全展开的话，一个几百件的总成一次就铺出上千行 —— 默认收着，让人先看清顶层结构，
 * 再一层层点下去。
 */
export function defaultOpen(nodes: readonly BomNodeItem[]): Record<string, boolean> {
  const open: Record<string, boolean> = {}
  nodes.forEach((node, index) => {
    if ((node.子件?.length ?? 0) > 0) open[String(index)] = true
  })
  return open
}

/** 全部展开（连最深的零件都铺出来；大的总成会很长，由用户主动点）。 */
export function allOpen(nodes: readonly BomNodeItem[]): Record<string, boolean> {
  const open: Record<string, boolean> = {}
  walk(nodes, '')
  return open

  function walk(list: readonly BomNodeItem[], parent: string) {
    list.forEach((node, index) => {
      const path = parent ? `${parent}/${index}` : String(index)
      const children = node.子件 ?? []
      if (children.length === 0) return
      open[path] = true
      walk(children, path)
    })
  }
}

/** 路径页的一行（整棵树摊平，包含装配行）。 */
export interface PathRow {
  node: BomNodeItem
  /** 层级：只用来缩进，让人看出「这是个总成下面的件」。 */
  depth: number
  /** 位置路径（`0/2`）：节点没有稳定 id，v-for 的 key 按位置给。 */
  path: string
}

/**
 * 路径页的行：**整棵树按结构页的顺序摊平**（装配在前、它的零件紧随其后，深度优先）。
 *
 * 用户定的口径就是「按产品、零件的顺序」—— 也就是结构页那个行序，不去重、不排序：
 * 路径页是逐行核对「这个件指到哪个目录」，按零件号合并会让人看不出它装在哪儿，
 * 按字母序排又要重新对号。
 *
 * 和结构页的区别只有一个：这里**不受折叠状态影响**，所有层级一次铺全 ——
 * 核对路径时没人愿意一层层点开。
 */
export function pathRows(nodes: readonly BomNodeItem[]): PathRow[] {
  const rows: PathRow[] = []
  walk(nodes, 0, '')
  return rows

  function walk(list: readonly BomNodeItem[], depth: number, parent: string) {
    list.forEach((node, index) => {
      const path = parent ? `${parent}/${index}` : String(index)
      rows.push({ node, depth, path })
      walk(node.子件 ?? [], depth + 1, path)
    })
  }
}

/** 这份清单里有没有读到过路径（老清单 / 全脱载时没有，路径页要提示重读）。 */
export function bomHasPaths(nodes: readonly BomNodeItem[]): boolean {
  return pathRows(nodes).some((row) => pathsOf(row.node).length > 0)
}

/** 合计：品种数 + 总件数（用汇总表算，树视图也用这一份，口径一致）。 */
export function bomTotals(parts: readonly BomPart[]): { kinds: number; pieces: number } {
  return {
    kinds: parts.length,
    pieces: parts.reduce((sum, part) => sum + (Number.isFinite(part.数量) ? part.数量 : 0), 0)
  }
}

/**
 * 其中有多少个是**子装配**（件数，不是品种数）。
 *
 * 展开子件时，装配行和它的零件会同时出现在表里 —— 「共 N 件」直接加总就把同一批零件
 * 数了两遍。所以界面上写成「X 个零件（另有 Y 个子装配）」：`X = pieces - 本函数`。
 */
export function bomAssemblyPieces(parts: readonly BomPart[]): number {
  return parts.reduce(
    (sum, part) => (part.装配 ? sum + (Number.isFinite(part.数量) ? part.数量 : 0) : sum),
    0
  )
}

/**
 * 数量的悬停提示：`Q1.1、Q1.2`。
 *
 * 合并之后实例名没有单独一列了（用户的要求是「不要路径」），但追溯单个件时它有用 ——
 * 挂在数量上，不占地方。
 *
 * 展开子件后一行可能有上百个实例（一颗螺栓装在几十个子装配里），全列出来悬停框会
 * 铺满整屏，所以只显示前 12 个，其余折成「等 N 个」。
 */
export function instanceTitle<T extends { 数量?: number; 实例名?: string[] }>(part: T): string {
  const names = (part.实例名 ?? []).filter((name) => name !== '')
  if (names.length === 0) return `数量 ${part.数量 ?? 0}`
  const shown = names.slice(0, 12).join('、')
  return names.length > 12 ? `${shown} 等 ${names.length} 个` : shown
}

/** 上次读取的结果 → 块值。`expand` 记进值里（合计口径要靠它），`at` 只给测试用。 */
export function bomValueFrom(read: BomRead, expand = true, at: Date = new Date()): BomValue {
  const parts: BomPart[] = read.rows.map((row: BomRow) => ({
    零件号: row.partNumber,
    名称: row.name,
    数量: row.quantity,
    实例名: row.instances,
    装配: row.assembly === true
  }))
  const value: BomValue = {
    读取时间: at.toLocaleString('zh-CN', { hour12: false }),
    产品: read.product,
    零件: parts,
    结构: nodesFromWire(read.tree ?? []),
    含子零件: expand,
    // 重新读就是另一份清单了：上次的校对标记必须清掉，否则「已校对」会张冠李戴
    已校对: false
  }
  if (read.warnings.length > 0) value.警告 = [...read.warnings]
  return value
}

/** 后端节点 → 块值节点（键改成中文，和文件里其它块一致）。 */
function nodesFromWire(nodes: readonly BomNode[]): BomNodeItem[] {
  return nodes.map((node) => ({
    零件号: String(node.partNumber ?? '').trim(),
    名称: String(node.name ?? '').trim(),
    本层: count(node.quantity),
    累计: count(node.total),
    实例名: texts(node.instances),
    路径: pathList(node.paths),
    装配: node.assembly === true,
    子件: nodesFromWire(node.children ?? [])
  }))
}

/**
 * 名称列显示哪个：**能解析成标准件的行用标准件库里的名字**，其余用 CATIA 实例名。
 *
 * 实例名去掉 `.N` 是用户要的「树里那一行」（`支架.1` → `支架`）；但标准件的实例名
 * 就是编号（`Q32005.1` → `Q32005`），直接显示等于只有一列编号。这类行必须换成
 * 标准件库里对应条目的名称（`Q32005` → 六角法兰面螺栓），否则和「知识工程」块对不上账。
 *
 * 判据用 `found`（解析是否落到目录），不是「目录里有没有名字」—— 目录里查不到
 * 名字的自研件不能被当成标准件替换成空。
 */
export function displayName(
  part: { 名称: string },
  info: { found?: boolean; name?: string } | undefined
): string {
  const catalog = info?.found === true ? (info.name ?? '').trim() : ''
  return catalog || part.名称.trim()
}

/**
 * 这个零件号能不能**解析成某一类标准件** —— 能就在行上挂「产品」按钮。
 *
 * `part_infos` 的 `found` 才是判据：对不上时 `code` 只是型号原样大写，
 * 看着像编号但不是目录里的东西，挂按钮只会弹出「还没挂图」。
 * 返回的是**品种编号**（`Q32005` → `Q320`），点开看的是这一类标准件的图。
 */
export function resolvedCode(info: { found?: boolean; code?: string } | undefined): string {
  return info?.found === true ? (info.code ?? '').trim() : ''
}

/** 一行在界面上显示的名字（标准件换成库名）。树和汇总表共用同一个口径。 */
export function rowName(
  part: { 零件号: string; 名称: string },
  infos: Record<string, { found?: boolean; name?: string } | undefined>
): string {
  return displayName(part, infos[part.零件号])
}

/** 一行要不要挂「产品」按钮（返回品种编号，空 = 不挂）。 */
export function rowCode(
  part: { 零件号: string },
  infos: Record<string, { found?: boolean; code?: string } | undefined>
): string {
  return resolvedCode(infos[part.零件号])
}
