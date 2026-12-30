/**
 * 侧栏分组的布局（纯函数）。
 *
 * 侧栏有两类组：
 *
 * - **内置组**（`builtin:parts` / `builtin:elec` / `builtin:data`）：程序本体，
 *   标题与成员固定，顺序固定在最前面。它们的「成员」来自 `views/registry.ts`，
 *   不在这份布局里。
 * - **自定义组**：用户自己建的，里面只装**数据页**（`page:xxx`）。
 *
 * 所以布局只管两件事：组的顺序与折叠状态、数据页归在哪个组、什么顺序。
 * 没归进任何自定义组的数据页统一放在末尾的内置虚拟组「未分组」里。
 * 内置工具不参与拖动 —— 它们是程序本体，拖进自定义组只会让「找不到那个功能」。
 *
 * 存 `carre/data/ui_extra.json`（前端自己的界面状态），不走 `saveUi`：
 * `storage::UiState` 的字段是固定的，重复保存会把不认识的键丢掉。
 */

/** 一个分组。 */
export interface SidebarGroupNode {
  id: string
  title: string
  collapsed: boolean
  /** 内置组：不能改名、不能删除、顺序固定在前。 */
  builtin: boolean
  /** 组内的数据页 id（`page:<页面名>`，按显示顺序）。内置工具不在这里。 */
  pages: string[]
}

export interface SidebarLayout {
  groups: SidebarGroupNode[]
}

/** 「汽车标准件」：程序本体的内置工具（标准件解析 / 目录 / 接插件解析 …），不接收数据页。 */
export const GROUP_PARTS_ID = 'builtin:parts'
/**
 * 「电气」：线束与接插件库（程序本体 + 接收数据页）。
 *
 * 排在中间是有意的：它在概念上接着「汽车标准件」（接插件解析在那边，结果写进
 * 这边的孔位），又在「数据工具」之前（数据工具是通用容器）。
 */
export const GROUP_ELEC_ID = 'builtin:elec'
/** 「数据工具」：只有程序本体（数据模板）。 */
export const GROUP_DATA_ID = 'builtin:data'
/** 「未分组」：没有归进任何自定义组的数据页，固定排在最后。 */
export const GROUP_UNGROUPED_ID = 'builtin:ungrouped'

const BUILTIN_TITLES: [string, string][] = [
  [GROUP_PARTS_ID, '汽车标准件'],
  [GROUP_ELEC_ID, '电气'],
  [GROUP_DATA_ID, '数据工具']
]

const UNGROUPED_TITLE = '未分组'

/** 这个组能不能装数据页（「汽车标准件」与「数据工具」不行）。 */
export function acceptsPages(group: SidebarGroupNode): boolean {
  return group.id !== GROUP_PARTS_ID && group.id !== GROUP_DATA_ID
}

/** 默认布局：三个前置内置组 + 末尾的「未分组」。 */
export function defaultLayout(): SidebarLayout {
  return {
    groups: [
      ...BUILTIN_TITLES.map(([id, title]) => ({
        id,
        title,
        collapsed: false,
        builtin: true,
        pages: []
      })),
      { id: GROUP_UNGROUPED_ID, title: UNGROUPED_TITLE, collapsed: false, builtin: true, pages: [] }
    ]
  }
}

/** 从 `ui_extra` 里读出来的东西可能是任何形态。 */
function asGroups(raw: unknown): unknown[] {
  if (!raw || typeof raw !== 'object') return []
  const groups = (raw as { groups?: unknown }).groups
  return Array.isArray(groups) ? groups : []
}

interface RawGroup {
  id?: unknown
  title?: unknown
  collapsed?: unknown
  pages?: unknown
}

/**
 * 把磁盘上的布局修成一份能用的。
 *
 * 要处理三种现实情况：
 *
 * 1. 文件是旧版写的 / 被人手改过 —— 结构不对就整份回默认，不抛错；
 * 2. 布局里记着一个**已经删掉**的数据页 —— 剔掉，否则侧栏会出现点不开的空项；
 * 3. 新建了一个数据页，布局里没有它 —— 补进「数据工具」，否则它永远不显示
 *    （用户会以为新建失败）。
 */
export function normalizeLayout(raw: unknown, pageIds: string[]): SidebarLayout {
  const known = new Set(pageIds)
  // 数据页是异步扫出来的：列表还是空的说明**还没扫到**，这时候不能当成
  // 「这些页都被删了」把归组信息裁掉 —— 否则启动瞬间读到磁盘布局就把用户
  // 拖进自定义组的数据页全丢回「数据工具」，下一次 normalize 再写盘，
  // 表现为「分组后关掉软件又恢复原样」。等页真的扫出来（列表非空）再裁。
  const trustPages = pageIds.length > 0
  const seenPages = new Set<string>()
  const out: SidebarGroupNode[] = []
  const seenGroups = new Set<string>()
  let ungroupedPages: string[] = []
  let ungroupedCollapsed = false

  const takePages = (rawPages: unknown): string[] => {
    const pages: string[] = []
    if (!Array.isArray(rawPages)) return pages
    for (const page of rawPages) {
      if (typeof page !== 'string') continue
      // 不认识的页（已删）与重复归组都丢掉，保留第一次出现的位置
      if (trustPages && !known.has(page)) continue
      if (seenPages.has(page)) continue
      seenPages.add(page)
      pages.push(page)
    }
    return pages
  }

  for (const item of asGroups(raw)) {
    const group = item as RawGroup
    const id = typeof group.id === 'string' ? group.id.trim() : ''
    if (!id || seenGroups.has(id)) continue
    const isFrontBuiltin = BUILTIN_TITLES.some(([builtinId]) => builtinId === id)
    const isUngrouped = id === GROUP_UNGROUPED_ID
    // 未知的内置 id（以后删掉某个内置组）就当普通组处理，不丢用户数据
    const title = isFrontBuiltin
      ? BUILTIN_TITLES.find(([builtinId]) => builtinId === id)![1]
      : isUngrouped
        ? UNGROUPED_TITLE
        : (typeof group.title === 'string' ? group.title.trim() : '')
    if (!title) continue
    seenGroups.add(id)

    if (isUngrouped) {
      ungroupedCollapsed = group.collapsed === true
      ungroupedPages = ungroupedPages.concat(takePages(group.pages))
      continue
    }
    if (id === GROUP_DATA_ID) {
      // 兼容旧布局：未归组的页以前挂在「数据工具」名下，读出来时迁到「未分组」
      ungroupedPages = ungroupedPages.concat(takePages(group.pages))
      out.push({
        id,
        title,
        collapsed: group.collapsed === true,
        builtin: true,
        pages: []
      })
      continue
    }
    out.push({
      id,
      title,
      collapsed: group.collapsed === true,
      builtin: isFrontBuiltin,
      pages: takePages(group.pages)
    })
  }

  // 前置内置组必须都在，且固定在最前（汽车标准件 → 电气 → 数据工具）
  const builtins: SidebarGroupNode[] = []
  for (const [id, title] of BUILTIN_TITLES) {
    const found = out.find((group) => group.id === id)
    builtins.push(found ?? { id, title, collapsed: false, builtin: true, pages: [] })
  }
  const customs = out.filter((group) => !group.builtin)

  // 没归组的数据页补到「未分组」末尾
  for (const pageId of pageIds) {
    if (!seenPages.has(pageId)) {
      seenPages.add(pageId)
      ungroupedPages.push(pageId)
    }
  }

  // 「未分组」是内置的虚拟组，固定排在所有自定义组之后
  return {
    groups: [
      ...builtins,
      ...customs,
      {
        id: GROUP_UNGROUPED_ID,
        title: UNGROUPED_TITLE,
        collapsed: ungroupedCollapsed,
        builtin: true,
        pages: ungroupedPages
      }
    ]
  }
}

function indexOfGroup(layout: SidebarLayout, id: string): number {
  return layout.groups.findIndex((group) => group.id === id)
}

/** 某个数据页现在在哪个组（找不到返回空串）。 */
export function groupIdOfPage(layout: SidebarLayout, pageId: string): string {
  return layout.groups.find((group) => group.pages.includes(pageId))?.id ?? ''
}

/**
 * 把数据页挪到 `targetId` 组里、`beforePageId` 那一项之前（不给就放末尾）。
 *
 * 目标组不收数据页（「汽车标准件」）时原样返回 —— 调用方不用自己判，
 * 拖上去不会产生一个「页跑进程序本体组」的坏状态。
 */
export function movePage(
  layout: SidebarLayout,
  pageId: string,
  targetId: string,
  beforePageId?: string | null
): SidebarLayout {
  const target = layout.groups.find((group) => group.id === targetId)
  if (!target || !acceptsPages(target)) return layout

  const groups = layout.groups.map((group) => ({
    ...group,
    pages: group.pages.filter((page) => page !== pageId)
  }))
  const dest = groups.find((group) => group.id === targetId)!
  const at = beforePageId ? dest.pages.indexOf(beforePageId) : -1
  if (at >= 0) dest.pages.splice(at, 0, pageId)
  else dest.pages.push(pageId)
  return { groups }
}

/** 建一个自定义组（`id` 由调用方生成，保证唯一）。固定插在「未分组」之前。 */
export function addGroup(layout: SidebarLayout, id: string, title: string): SidebarLayout {
  const name = title.trim()
  if (!name || indexOfGroup(layout, id) >= 0) return layout
  const groups = [...layout.groups]
  const at = indexOfGroup(layout, GROUP_UNGROUPED_ID)
  const node: SidebarGroupNode = { id, title: name, collapsed: false, builtin: false, pages: [] }
  if (at >= 0) groups.splice(at, 0, node)
  else groups.push(node)
  return { groups }
}

/** 改名（内置组不动，名字没变也返回原对象 —— 免得白写一次盘）。 */
export function renameGroup(layout: SidebarLayout, id: string, title: string): SidebarLayout {
  const name = title.trim()
  const target = layout.groups.find((group) => group.id === id)
  if (!name || !target || target.builtin || target.title === name) return layout
  return {
    groups: layout.groups.map((group) =>
      group.id === id ? { ...group, title: name } : group
    )
  }
}

/** 删组：组里的数据页送回「未分组」，不跟着组一起消失。 */
export function removeGroup(layout: SidebarLayout, id: string): SidebarLayout {
  const target = layout.groups.find((group) => group.id === id)
  if (!target || target.builtin) return layout
  return {
    groups: layout.groups
      .filter((group) => group.id !== id)
      .map((group) =>
        group.id === GROUP_UNGROUPED_ID
          ? { ...group, pages: [...group.pages, ...target.pages] }
          : group
      )
  }
}

/** 折叠 / 展开。 */
export function toggleCollapse(layout: SidebarLayout, id: string): SidebarLayout {
  return {
    groups: layout.groups.map((group) =>
      group.id === id ? { ...group, collapsed: !group.collapsed } : group
    )
  }
}

/**
 * 组的上下移动（只在内置组之后那一段里换位置）。
 *
 * 内置组固定在前，自定义组在它后面互相排序 —— 把自定义组挪到「汽车标准件」
 * 前面会让程序本体看起来像是用户装的东西。
 */
export function shiftGroup(layout: SidebarLayout, id: string, delta: number): SidebarLayout {
  const customs = layout.groups.filter((group) => !group.builtin)
  const at = customs.findIndex((group) => group.id === id)
  if (at < 0) return layout
  const to = at + delta
  if (to < 0 || to >= customs.length) return layout
  const [moved] = customs.splice(at, 1)
  customs.splice(to, 0, moved)
  const front = layout.groups.filter(
    (group) => group.builtin && group.id !== GROUP_UNGROUPED_ID
  )
  const ungrouped = layout.groups.find((group) => group.id === GROUP_UNGROUPED_ID)
  return { groups: [...front, ...customs, ...(ungrouped ? [ungrouped] : [])] }
}

// ---------------------------------------------------------------------------
// 侧栏宽度三档
// ---------------------------------------------------------------------------

/**
 * 侧栏的三档宽度。
 *
 * - `full`：190px，图标 + 文字（默认）
 * - `mini`：56px，只留单字图标，还能一键切页
 * - `hidden`：0，完全让出宽度给内容（回路图 / 宽表格用）
 *
 * 为什么不是两档：`mini` 是唯一「还看得出侧栏存在」的形态，全隐藏适合专心画图，
 * 但全隐藏时既没有文字也没有图标，恢复只能靠左边缘那条把手或快捷键。
 */
export type SidebarMode = 'full' | 'mini' | 'hidden'

/** 按这个顺序循环（底部按钮与 Ctrl+\ 都走它）。 */
export const SIDEBAR_MODES: SidebarMode[] = ['full', 'mini', 'hidden']

/** 下一档：展开 → 图标 → 隐藏 → 展开。 */
export function nextSidebarMode(mode: SidebarMode): SidebarMode {
  const at = SIDEBAR_MODES.indexOf(mode)
  return SIDEBAR_MODES[(at + 1) % SIDEBAR_MODES.length]
}

/**
 * 启动时把磁盘上的值收成一个合法的档位。
 *
 * **`hidden` 降级成 `mini`**：上次是「全隐藏」的，这次开机不能一片空白 ——
 * 侧栏不见了的第一反应是「程序坏了」，而不是「想起来了，我上次收起来了」。
 * 留 `mini` 既保住了宽度，又留着切页入口，收起来只是一次点击的事。
 *
 * 认不出的值（老配置文件 / 手工改坏）一律回 `full`。
 */
export function restoreSidebarMode(raw: unknown): SidebarMode {
  if (raw === 'hidden') return 'mini'
  return raw === 'mini' ? 'mini' : 'full'
}
