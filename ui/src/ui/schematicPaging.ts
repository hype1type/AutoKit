/**
 * 原理图分区 / 跨页（2.3）。
 *
 * 图页不是新实体（`docs/harness-model.md` §17 第 1 条）：接插件上的 `sheets`
 * 就是图页声明，格式 `<图号>/<页次>`，页次可省。这里只做两件纯计算：
 *
 * 1. 把节点按声明归到各页；没声明的跟随通过导线 / 供电 / 接地连到的第一页；
 *    整束都没有声明时仍然是一页「整束」——空页签不能出现在工具栏上。
 * 2. 找出两端不在同一页的导线，生成跨页引用（`W0001 → HX-0101-00/2`），
 *    画在页边，和传统电气图的「接续箭头」同义。
 *
 * 不校验图号是否在 `drawings` 列表里（§17 第 5 条）；页次是字符串不是数字
 * （§17 第 4 条，`B4` / `3-1` 都合法）。
 */

export interface PageNodeInput {
  key: string
  kind: string
  sheets?: string[]
}

export interface PageWireInput {
  id: string
  no: string
  from: { nodeKey: string; pin?: string }
  to: { nodeKey: string; pin?: string }
}

export interface BoardPage {
  /** 原始图页声明（`HX-0101-00/2`）；自动归页时是内部键。 */
  key: string
  /** 图页上写的短名（`P2` 或 `HX-0101-00/2`）。 */
  short: string
  /** 完整显示名。 */
  label: string
  /** 这一页包含的节点 key（`conn:c-0001` / `node:n-0001` …）。 */
  nodes: string[]
  /** 没有显式声明、跟着邻居归进来的页。 */
  auto: boolean
}

export interface CrossPageRef {
  wireId: string
  no: string
  /** 本端节点（在这一页上的那个端点）。 */
  nodeKey: string
  pin: string
  /** 另一端所在页。 */
  targetKey: string
  targetShort: string
  /** 另一端的节点 / 孔（显示「去 C03.1」）。 */
  targetNode: string
  targetPin: string
}

export interface BoardPageIndex {
  /** 只有一页时也会有一条（`整束`），调用方按 `pages.length > 1` 决定是否显示切页。 */
  pages: BoardPage[]
  /** 节点 key → 主图页 key。多页声明的接插件取第一条作主页。 */
  nodePage: Record<string, string>
  /** 节点 key → 它出现的全部图页 key。 */
  nodePages: Record<string, string[]>
  /** 两端不同页的导线，本页一侧的跨页引用。 */
  refs: Record<string, CrossPageRef[]>
}

export const UNPAGED_KEY = '__unpaged__'
export const SINGLE_PAGE_KEY = '__all__'

/** 解析一条 `sheets` 声明；空串返回 null。只拆第一个 `/`，后面仍允许带 `/`。 */
export function parseSheetRef(raw: string): { key: string; label: string; short: string } | null {
  const text = raw.trim()
  if (!text) return null
  const cut = text.indexOf('/')
  if (cut < 0) {
    return { key: text, label: `${text} · 整张`, short: text }
  }
  const drawing = text.slice(0, cut).trim()
  const page = text.slice(cut + 1).trim()
  if (!drawing || !page) {
    // `/2` 是 §17 第 3 条定义的坏值：保存时后端已经拦了；这里当未分页，
    // 不在前端偷偷补一个图号（补出来的图号是假数据）。
    return null
  }
  const short = `P${page}`
  return { key: `${drawing}/${page}`, label: `${drawing} · 第 ${page} 页`, short }
}

/**
 * 按自然顺序排页：`P2` 在 `P10` 前面；没有数字的按字符串。
 * 自动归页（`__unpaged__`）永远排最后。
 */
export function sortPageKeys(keys: string[]): string[] {
  return [...keys].sort((a, b) => {
    if (a === b) return 0
    if (a === UNPAGED_KEY) return 1
    if (b === UNPAGED_KEY) return -1
    const na = Number(a.match(/(\d+)(?!.*\d)/)?.[1] ?? Number.NaN)
    const nb = Number(b.match(/(\d+)(?!.*\d)/)?.[1] ?? Number.NaN)
    if (Number.isFinite(na) && Number.isFinite(nb) && na !== nb) return na - nb
    return a.localeCompare(b, 'zh-CN')
  })
}

/** 把节点分到各页。输入按节点 + 导线；返回页表与每个节点的归属。 */
export function buildBoardPages(nodes: PageNodeInput[], wires: PageWireInput[]): BoardPageIndex {
  const declared = new Map<string, string[]>()
  for (const node of nodes) {
    const keys: string[] = []
    for (const raw of node.sheets ?? []) {
      const parsed = parseSheetRef(raw)
      if (parsed && !keys.includes(parsed.key)) keys.push(parsed.key)
    }
    declared.set(node.key, keys)
  }

  const declaredKeys = [...new Set([...declared.values()].flat())]
  // 整束一条声明都没有：单页模式，不造假的「第 1 页 / 共 1 页」切页。
  if (declaredKeys.length === 0) {
    const all = nodes.map((node) => node.key)
    return {
      pages: [{ key: SINGLE_PAGE_KEY, short: '整束', label: '整束（未分页）', nodes: all, auto: true }],
      nodePage: Object.fromEntries(all.map((key) => [key, SINGLE_PAGE_KEY])),
      nodePages: Object.fromEntries(all.map((key) => [key, [SINGLE_PAGE_KEY]])),
      refs: {}
    }
  }

  const pagesMap = new Map<string, Set<string>>()
  const ensure = (key: string): Set<string> => {
    let set = pagesMap.get(key)
    if (!set) {
      set = new Set()
      pagesMap.set(key, set)
    }
    return set
  }
  ensure(UNPAGED_KEY)
  const nodePages: Record<string, string[]> = {}
  for (const node of nodes) {
    const keys = declared.get(node.key) ?? []
    if (keys.length > 0) {
      nodePages[node.key] = [...keys]
      for (const key of keys) ensure(key).add(node.key)
    } else {
      nodePages[node.key] = [UNPAGED_KEY]
      ensure(UNPAGED_KEY).add(node.key)
    }
  }

  // 没有声明的节点跟随邻居：反复扫导线，直到没有新归属。
  // 只在「一端已明确、一端未分页」时传播；同页邻接不会把未分页节点拉走。
  const neighborOf = new Map<string, string[]>()
  const link = (a: string, b: string) => {
    if (!neighborOf.has(a)) neighborOf.set(a, [])
    if (!neighborOf.has(b)) neighborOf.set(b, [])
    neighborOf.get(a)!.push(b)
    neighborOf.get(b)!.push(a)
  }
  for (const wire of wires) {
    if (wire.from.nodeKey && wire.to.nodeKey) link(wire.from.nodeKey, wire.to.nodeKey)
  }
  let changed = true
  while (changed) {
    changed = false
    for (const node of nodes) {
      if ((nodePages[node.key] ?? []).some((key) => key !== UNPAGED_KEY)) continue
      const neighbors = neighborOf.get(node.key) ?? []
      const hit = neighbors
        .map((other) => (nodePages[other] ?? []).find((key) => key !== UNPAGED_KEY))
        .find((key): key is string => Boolean(key))
      if (!hit) continue
      nodePages[node.key] = [hit]
      pagesMap.get(UNPAGED_KEY)!.delete(node.key)
      ensure(hit).add(node.key)
      changed = true
    }
  }

  // 传播不动的未分页节点（连通分量整块都没声明）单独留一页「未分页」。
  const keys = sortPageKeys([...pagesMap.keys()].filter((key) => pagesMap.get(key)!.size > 0))
  const pages: BoardPage[] = keys.map((key) => {
    const nodesIn = [...pagesMap.get(key)!]
    if (key === SINGLE_PAGE_KEY) {
      return { key, short: '整束', label: '整束（未分页）', nodes: nodesIn, auto: true }
    }
    if (key === UNPAGED_KEY) {
      return { key, short: '未分页', label: '未分页（没填所在图页）', nodes: nodesIn, auto: true }
    }
    const parsed = parseSheetRef(key)
    return {
      key,
      short: parsed?.short ?? key,
      label: parsed?.label ?? key,
      nodes: nodesIn,
      auto: false
    }
  })

  const pageOf: Record<string, string> = {}
  const pageShort = new Map(pages.map((page) => [page.key, page.short]))
  for (const page of pages) for (const key of page.nodes) pageOf[key] = page.key

  const refs: Record<string, CrossPageRef[]> = {}
  const pushRef = (wire: PageWireInput, near: PageWireInput['from'], far: PageWireInput['from']) => {
    const nearPage = pageOf[near.nodeKey] ?? UNPAGED_KEY
    const farPage = pageOf[far.nodeKey] ?? UNPAGED_KEY
    if (nearPage === farPage) return
    const list = refs[nearPage] ?? []
    list.push({
      wireId: wire.id,
      no: wire.no || wire.id,
      nodeKey: near.nodeKey,
      pin: near.pin ?? '',
      targetKey: farPage,
      targetShort: pageShort.get(farPage) ?? farPage,
      targetNode: far.nodeKey,
      targetPin: far.pin ?? ''
    })
    refs[nearPage] = list
  }
  for (const wire of wires) {
    pushRef(wire, wire.from, wire.to)
    pushRef(wire, wire.to, wire.from)
  }

  return { pages, nodePage: pageOf, nodePages, refs }
}

/** 当前只显示一页时，标题栏该写第几页 / 共几页；全图模式仍返回 1/1。 */
export function pageMetaFor(index: BoardPageIndex, activeKey: string): { page: number; pages: number } {
  if (index.pages.length <= 1) return { page: 1, pages: 1 }
  if (!activeKey) return { page: 1, pages: index.pages.length }
  const at = index.pages.findIndex((page) => page.key === activeKey)
  return { page: at >= 0 ? at + 1 : 1, pages: index.pages.length }
}

/** 当前页上的跨页引用（全图模式不显示）。 */
export function refsForPage(index: BoardPageIndex, activeKey: string): CrossPageRef[] {
  if (!activeKey) return []
  return index.refs[activeKey] ?? []
}