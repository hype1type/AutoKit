/**
 * 分组树的纯逻辑：迁移、找子节点、算深度、删除上提、切成渲染用的树。
 *
 * 为什么单拎出来：这些规则错一条都不会报错，只表现为「组看着在、条目没了」
 * 「改名以后父子关系断了」这类要靠人眼发现的问题。放这儿能一行行测。
 *
 * 数据形状（`ui_extra.json` 里存的）：
 *
 * ```json
 * { "v": 2,
 *   "groups": [{ "id": "g1", "name": "第一批", "parent": null }],
 *   "assign": { "条目id": "g1" } }
 * ```
 *
 * **引用一律用 id，不用组名**：组名会改，父子同名也挡不住；老数据（`groups` 是
 * 字符串数组、`assign` 存组名）由 `normalizeGroups` 一次性迁移成这个形状。
 */

export interface GroupNode {
  id: string
  name: string
  /** 父组 id；`null` = 根组。 */
  parent: string | null
}

/** `ui_extra.json` 里可能读到的形状（老的 / 新的 / 手工改坏的）。 */
export interface SavedGroups {
  v?: number
  groups?: unknown
  assign?: Record<string, string>
}

/** 叶子/分支都有的渲染视图。`id` 为空串表示「未分组」这个虚拟节点。 */
export interface GroupTreeNode<T> {
  id: string
  name: string
  /** 根 = 1，用来算缩进。 */
  depth: number
  /** 直接挂在这个组上的条目。 */
  entries: T[]
  children: GroupTreeNode<T>[]
  /** 含所有子组的条目数（父组标题上显示这个）。 */
  total: number
}

/** 默认最多 5 层（用户定的）：再深侧栏缩进就吃光宽度了。 */
export const MAX_DEPTH = 5

function isNode(value: unknown): value is GroupNode {
  if (!value || typeof value !== 'object') return false
  const node = value as Partial<GroupNode>
  return typeof node.id === 'string' && typeof node.name === 'string'
}

/**
 * 读到的数据 → `{ nodes, assign }`。老数据在这里迁移，之后全仓只认 id。
 *
 * 迁移两种情况都容忍：
 * * `groups` 是字符串数组（老） → 生成 `g1…`，`parent` 全 null；
 * * `groups` 已经是对象数组（新） → 直接用，但把断掉的 `parent` 拉回根
 *   （父组被手工删掉时不能让这棵树半悬着）。
 *
 * `assign` 的值可能是 id 也可能是老组名，逐个按「先当 id、再当名字」解析；
 * 都不认得的直接丢掉 —— 留着会指向一个不存在的组，条目在侧栏里凭空消失。
 */
export function normalizeGroups(saved: SavedGroups | null | undefined): {
  nodes: GroupNode[]
  assign: Record<string, string>
} {
  const raw = saved?.groups
  let nodes: GroupNode[] = []

  if (Array.isArray(raw) && raw.every((item) => typeof item === 'string')) {
    nodes = (raw as string[]).map((name, index) => ({
      id: `g${index + 1}`,
      name,
      parent: null
    }))
  } else if (Array.isArray(raw)) {
    nodes = raw.filter(isNode).map((node) => ({
      id: node.id,
      name: node.name,
      parent: typeof node.parent === 'string' ? node.parent : null
    }))
  }

  // 组名去重：重名的都留着，但重名会让「按名字找」全乱，后来的加序号
  const seen = new Set<string>()
  for (const node of nodes) {
    let name = node.name.trim() || '未命名组'
    if (seen.has(name)) {
      let n = 2
      while (seen.has(`${name} ${n}`)) n += 1
      name = `${name} ${n}`
    }
    node.name = name
    seen.add(name)
  }

  const ids = new Set(nodes.map((node) => node.id))
  for (const node of nodes) {
    if (node.parent !== null && !ids.has(node.parent)) node.parent = null
  }
  // 深度超限的节点（老数据或被手工改坏）：挂回根，宁可层级变浅也不要悬空
  for (const node of nodes) {
    if (node.parent && depthOf(nodes, node.parent) >= MAX_DEPTH) node.parent = null
  }

  const byName = new Map(nodes.map((node) => [node.name, node.id]))
  const assign: Record<string, string> = {}
  for (const [entryId, target] of Object.entries(saved?.assign ?? {})) {
    if (typeof target !== 'string') continue
    const id = ids.has(target) ? target : byName.get(target)
    if (id) assign[entryId] = id
  }
  return { nodes, assign }
}

/** 某组的父级下直接子组（保持数组顺序）。 */
export function childrenOf(nodes: readonly GroupNode[], parent: string | null): GroupNode[] {
  return nodes.filter((node) => node.parent === parent)
}

/** 根的深度是 1；找不到返回 0。 */
export function depthOf(nodes: readonly GroupNode[], id: string): number {
  let depth = 0
  let cursor: GroupNode | undefined = nodes.find((node) => node.id === id)
  // 上限只是防御环形数据：正常数据在 normalize 那一步就把环拉平了
  while (cursor && depth <= MAX_DEPTH + 1) {
    depth += 1
    const parentId = cursor.parent
    cursor = parentId ? nodes.find((node) => node.id === parentId) : undefined
  }
  return depth
}

/** 自己 + 所有子孙的 id。 */
export function subtreeIds(nodes: readonly GroupNode[], id: string): string[] {
  const out = [id]
  for (const child of childrenOf(nodes, id)) out.push(...subtreeIds(nodes, child.id))
  return out
}

/** 子树的高度（自己算 1 层）。 */
function subtreeHeight(nodes: readonly GroupNode[], id: string): number {
  const children = childrenOf(nodes, id)
  if (children.length === 0) return 1
  return 1 + Math.max(...children.map((child) => subtreeHeight(nodes, child.id)))
}

/**
 * 能不能把 `id` 挂到 `parent` 下面。
 *
 * 三类拒绝：挂到自己身上 / 挂到自己的子孙上（环）、超深度、目标不存在。
 * 返回 `reason` 是给界面直接用的中文，不用再翻译一遍。
 */
export function canMove(
  nodes: readonly GroupNode[],
  id: string,
  parent: string | null,
  maxDepth = MAX_DEPTH
): { ok: boolean; reason?: string } {
  if (parent === null) return { ok: true }
  if (parent === id) return { ok: false, reason: '不能把组挂到自己下面' }
  if (!nodes.some((node) => node.id === parent)) {
    return { ok: false, reason: '目标组已经不在了' }
  }
  if (subtreeIds(nodes, id).includes(parent)) {
    return { ok: false, reason: '不能把组挂到自己的子组下面' }
  }
  const nextDepth = depthOf(nodes, parent) + subtreeHeight(nodes, id)
  if (nextDepth > maxDepth) {
    return { ok: false, reason: `最多 ${maxDepth} 层：这一支会变成 ${nextDepth} 层` }
  }
  return { ok: true }
}

/** 删掉一个组：子组上提一层（不级联删），返回新的 nodes。 */
export function removeNode(nodes: readonly GroupNode[], id: string): GroupNode[] {
  const target = nodes.find((node) => node.id === id)
  if (!target) return [...nodes]
  return nodes
    .filter((node) => node.id !== id)
    .map((node) => (node.parent === id ? { ...node, parent: target.parent } : node))
}

/**
 * 按树切成渲染用的结构。
 *
 * `assign` 指向不存在的组 → 落回未分组（和以前一样的口径：不许让条目凭空消失）。
 * 未分组永远排在最后，`id` 是空串。
 */
export function buildTree<T extends { id: string }>(
  nodes: readonly GroupNode[],
  entries: readonly T[],
  assign: Record<string, string>
): GroupTreeNode<T>[] {
  const known = new Set(nodes.map((node) => node.id))
  const buckets = new Map<string, T[]>()
  buckets.set('', [])
  for (const entry of entries) {
    const raw = assign[entry.id] ?? ''
    const key = raw && known.has(raw) ? raw : ''
    if (!buckets.has(key)) buckets.set(key, [])
    buckets.get(key)!.push(entry)
  }

  const make = (node: GroupNode, depth: number): GroupTreeNode<T> => {
    const own = buckets.get(node.id) ?? []
    const children = childrenOf(nodes, node.id).map((child) => make(child, depth + 1))
    return {
      id: node.id,
      name: node.name,
      depth,
      entries: own,
      children,
      total: own.length + children.reduce((sum, child) => sum + child.total, 0)
    }
  }

  const out = childrenOf(nodes, null).map((node) => make(node, 1))
  out.push({
    id: '',
    name: '',
    depth: 1,
    entries: buckets.get('') ?? [],
    children: [],
    total: (buckets.get('') ?? []).length
  })
  return out
}

/**
 * 按关键字筛这棵树（侧栏搜索框用）。空关键字原样返回，不复制节点。
 *
 * 规则两条，都是为了「搜完还知道东西在哪」：
 * * **组名命中的整组留下**（含它所有的条目和子组）—— 搜「支架」应该看到支架组里
 *   有什么，而不是一个空组标题；
 * * 否则只留命中的条目，外加**通往它们的祖先组**。沿途组的 `total` 重算成
 *   筛完的条数，标题上的数字才不会和看到的东西对不上。
 *
 * `hit` 拿到的是已经 trim + 转小写的关键字，调用方不必自己再处理一遍。
 */
export function filterTree<T>(
  nodes: readonly GroupTreeNode<T>[],
  keyword: string,
  hit: (item: T, kw: string) => boolean
): GroupTreeNode<T>[] {
  const kw = keyword.trim().toLowerCase()
  if (!kw) return nodes as GroupTreeNode<T>[]

  const walk = (list: readonly GroupTreeNode<T>[]): GroupTreeNode<T>[] => {
    const out: GroupTreeNode<T>[] = []
    for (const node of list) {
      // 「未分组」没有名字，只能靠条目决定去留
      if (node.name && node.name.toLowerCase().includes(kw)) {
        out.push(node)
        continue
      }
      const entries = node.entries.filter((item) => hit(item, kw))
      const children = walk(node.children)
      if (entries.length === 0 && children.length === 0) continue
      out.push({
        ...node,
        entries,
        children,
        total: entries.length + children.reduce((sum, child) => sum + child.total, 0)
      })
    }
    return out
  }

  return walk(nodes)
}

/** 侧栏条目的排序方式：默认（存储顺序，也就是手工/新建顺序）或按标题。 */
export type SortMode = 'default' | 'name'

/**
 * 按标题排序（返回新数组，不动入参）。
 *
 * 用 `localeCompare` 带 `zh-Hans-CN`：中文按拼音而不是按码位，否则「张」会排到
 * 「安」前面。`numeric` 让「第 2 章」排在「第 10 章」前 —— 编号型标题很常见，
 * 按字符比会得到 10 < 2 这种结果。`sensitivity: 'base'` 忽略大小写和全半角差异。
 *
 * **没标题的排最后**：空标题在界面上显示成「（无标题）」，混在有名字的中间
 * 既难找又显得排序没生效。
 */
export function sortByTitle<T>(list: readonly T[], titleOf: (item: T) => string): T[] {
  return [...list].sort((a, b) => {
    const left = titleOf(a).trim()
    const right = titleOf(b).trim()
    if (!left) return right ? 1 : 0
    if (!right) return -1
    return left.localeCompare(right, 'zh-Hans-CN', { numeric: true, sensitivity: 'base' })
  })
}

/**
 * 把树里**每个节点的条目**按标题重排（节点顺序、`total` 都不动）。
 *
 * 侧栏排序就是调它：组与组之间的先后是用户手建的，不能跟着名字走；
 * 而 `total` 是条数，重排不影响它。返回新树（不改入参，computed 里直接调）。
 */
export function sortTreeByTitle<T>(
  nodes: readonly GroupTreeNode<T>[],
  titleOf: (item: T) => string
): GroupTreeNode<T>[] {
  return nodes.map((node) => ({
    ...node,
    entries: sortByTitle(node.entries, titleOf),
    children: sortTreeByTitle(node.children, titleOf)
  }))
}

/** 从根到这一组的名字路径（`总成 / 支架`），给状态提示用。 */
export function pathOf(nodes: readonly GroupNode[], id: string): string[] {
  const names: string[] = []
  let cursor: GroupNode | undefined = nodes.find((node) => node.id === id)
  while (cursor) {
    names.unshift(cursor.name)
    const parentId = cursor.parent
    cursor = parentId ? nodes.find((node) => node.id === parentId) : undefined
  }
  return names
}

/** 生成一个没被占用的 id（`g1`、`g2`…）。 */
export function nextId(nodes: readonly GroupNode[]): string {
  let max = 0
  for (const node of nodes) {
    const match = /^g(\d+)$/.exec(node.id)
    if (match) max = Math.max(max, Number(match[1]))
  }
  return `g${max + 1}`
}

/** 找到一个可用的组名（重名时加「 2」「 3」）。 */
export function nextName(nodes: readonly GroupNode[], name: string): string {
  const taken = new Set(nodes.map((node) => node.name))
  if (!taken.has(name)) return name
  let n = 2
  while (taken.has(`${name} ${n}`)) n += 1
  return `${name} ${n}`
}
