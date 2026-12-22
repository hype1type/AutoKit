<script setup lang="ts">
/**
 * 右侧停靠的「数据工具台」（方案 B）。
 *
 * 主侧栏只留「汽车标准件 / 电气」，所有数据工具统一搬到这里：
 * 固定入口（数据模板）、自建工具页（按分组折叠 / 拖拽 / 右键管理）、搜索、
 * 新建工具页。展开时占 300px、与主内容并排，
 * 折叠后留 46px 竖条，展开状态记在 `app.dataBenchOpen`。
 *
 * 布局与分组规则仍走 `ui/sidebarLayout.ts`（存 `ui_extra.sidebarLayout`）；
 * 旧布局里挂在「汽车标准件 / 电气 / 数据工具」下的页在展示时并入「未分组」，
 * 不会因为搬了家就消失。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { save as saveDialog, open as openDialog } from '@tauri-apps/plugin-dialog'
import {
  ArrowLeft,
  ArrowRight,
  Bottom,
  Close,
  Delete,
  Download,
  EditPen,
  Expand,
  Fold,
  FolderOpened,
  Plus,
  Search,
  Top,
  Upload
} from '@element-plus/icons-vue'

import { useAppStore } from '../stores/app'
import {
  PAGE_PREFIX,
  findTool,
  pageToolIds,
  pageTools,
  type ToolDef
} from '../views/registry'
import { deletePage, exportPageJsonFile, importPageFile, renamePage } from '../api/pages'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { useSidebarDrag } from '../composables/useSidebarDrag'
import type { ContextMenuRow } from '../ui/contextMenu'
import { confirmAction, promptText, toastError, toastOk } from '../ui/feedback'
import {
  GROUP_DATA_ID,
  GROUP_ELEC_ID,
  GROUP_PARTS_ID,
  GROUP_UNGROUPED_ID,
  acceptsPages,
  addGroup,
  defaultLayout,
  movePage,
  normalizeLayout,
  removeGroup,
  renameGroup,
  shiftGroup,
  toggleCollapse,
  type SidebarGroupNode,
  type SidebarLayout
} from '../ui/sidebarLayout'
import NewPageWizard from './pages/NewPageWizard.vue'
import ContextMenu from './common/ContextMenu.vue'
import ToolBenchGroup from './data-tools/ToolBenchGroup.vue'
import ToolBenchRow from './data-tools/ToolBenchRow.vue'

const app = useAppStore()
const open = computed(() => app.dataBenchOpen)
const query = ref('')

/** 工具台按「字体大小 → 数据工具台」那一项缩放；外层仍占满 300px 停靠位。 */
const benchStyle = computed(() => ({ zoom: app.benchZoom }))

const templateTool = findTool('template')!

const totalTools = computed(() => 1 + pageTools.value.length)
const noPages = computed(() => app.ready && pageTools.value.length === 0)

// ---- 布局 ----

const LAYOUT_KEY = 'sidebarLayout'
const layout = ref<SidebarLayout>(defaultLayout())
/** 磁盘布局读回来之前不写盘：否则「读」还没回来、「写」已经用默认值把用户的布局盖了。 */
const loaded = ref(false)

const pageById = computed(() => new Map(pageTools.value.map((tool) => [tool.id, tool])))

/** 主侧栏的三个旧内置组（汽车标准件 / 电气 / 数据工具）不再属于工具台。 */
function isSidebarBuiltin(id: string): boolean {
  return id === GROUP_PARTS_ID || id === GROUP_ELEC_ID || id === GROUP_DATA_ID
}

interface BenchRow {
  node: SidebarGroupNode
  pages: ToolDef[]
}

/** 工具台展示的分组：自定义组 + 未分组；旧布局里挂在内置组下的页并进未分组。 */
const rows = computed<BenchRow[]>(() => {
  const orphans: string[] = []
  const out: BenchRow[] = []
  for (const node of layout.value.groups) {
    if (isSidebarBuiltin(node.id)) {
      orphans.push(...node.pages)
      continue
    }
    const pages = node.pages
      .map((id) => pageById.value.get(id))
      .filter((tool): tool is ToolDef => Boolean(tool))
    out.push({ node, pages })
  }
  if (orphans.length) {
    const ungrouped = out.find((row) => row.node.id === GROUP_UNGROUPED_ID)
    if (ungrouped) {
      const known = new Set(ungrouped.pages.map((tool) => tool.id))
      const moved = orphans
        .filter((id) => !known.has(id))
        .map((id) => pageById.value.get(id))
        .filter((tool): tool is ToolDef => Boolean(tool))
      ungrouped.pages = [...moved, ...ungrouped.pages]
    }
  }
  return out
})

async function persist() {
  if (!loaded.value) return
  try {
    await uiExtraSet(LAYOUT_KEY, layout.value)
  } catch (err) {
    toastError(err, '保存工具台分组失败')
  }
}

async function loadLayout() {
  try {
    const raw = await uiExtraGet<unknown>(LAYOUT_KEY)
    layout.value = normalizeLayout(raw, pageToolIds())
  } catch {
    layout.value = normalizeLayout(null, pageToolIds())
  } finally {
    loaded.value = true
  }
}

onMounted(() => void loadLayout())

// 数据页是异步扫出来的：建一页 / 删一页之后布局要跟着修一遍
watch(
  () => pageToolIds(),
  () => {
    if (!loaded.value) return
    const next = normalizeLayout(layout.value, pageToolIds())
    if (JSON.stringify(next) === JSON.stringify(layout.value)) return
    layout.value = next
    void persist()
  }
)

// ---- 搜索 ----

const q = computed(() => query.value.trim().toLowerCase())

function subtitleOf(tool: ToolDef): string {
  const pageName = tool.props?.pageName
  return typeof pageName === 'string' && pageName !== tool.title ? `工具页 · ${pageName}` : ''
}

function matchesTool(tool: ToolDef, keyword: string): boolean {
  if (!keyword) return true
  return `${tool.title} ${tool.id} ${subtitleOf(tool)}`.toLowerCase().includes(keyword)
}

const hitTemplate = computed(() => matchesTool(templateTool, q.value))

const visibleRows = computed(() =>
  rows.value
    .map((row) => ({
      node: row.node,
      pages: q.value ? row.pages.filter((tool) => matchesTool(tool, q.value)) : row.pages
    }))
    .filter((row) => {
      if (q.value) return row.pages.length > 0
      if (row.node.id === GROUP_UNGROUPED_ID) {
        return row.pages.length > 0 || Boolean(dragId.value)
      }
      return true
    })
)

const noMatch = computed(
  () =>
    Boolean(q.value) &&
    !hitTemplate.value &&
    visibleRows.value.every((row) => row.pages.length === 0)
)

// ---- 拖动 ----

const { dragId, dropTarget, blockedGroupId, clickSuppressed, startDrag } = useSidebarDrag({
  canDrag: (toolId) => toolId.startsWith(PAGE_PREFIX),
  canDropInto: (groupId) => {
    if (isSidebarBuiltin(groupId)) return false
    const group = layout.value.groups.find((node) => node.id === groupId)
    return Boolean(group && acceptsPages(group))
  },
  onDrop: (toolId, target) => {
    layout.value = movePage(layout.value, toolId, target.groupId, target.beforeId)
    void persist()
  }
})

function openTool(tool: ToolDef) {
  // 拖完之后紧跟着的那次 click 不该把工具打开
  if (clickSuppressed()) return
  void app.setTool(tool.id)
}

function openTemplate() {
  void app.setTool(templateTool.id)
}

// ---- 分组操作 ----

function toggle(groupId: string) {
  // 搜索期间组强制展开，点折叠看不出效果，直接忽略
  if (q.value) return
  layout.value = toggleCollapse(layout.value, groupId)
  void persist()
}

function newGroup() {
  void (async () => {
    const title = await promptText('分组名', '', { title: '新建分组' })
    if (!title?.trim()) return
    const id = `g-${Date.now().toString(36)}`
    layout.value = addGroup(layout.value, id, title)
    void persist()
  })()
}

function rename(group: SidebarGroupNode) {
  void (async () => {
    const next = await promptText('分组名', group.title, { title: '重命名分组' })
    if (!next?.trim() || next.trim() === group.title) return
    layout.value = renameGroup(layout.value, group.id, next)
    void persist()
  })()
}

function move(group: SidebarGroupNode, delta: number) {
  layout.value = shiftGroup(layout.value, group.id, delta)
  void persist()
}

function drop(group: SidebarGroupNode) {
  void (async () => {
    const ok = await confirmAction(
      `删除分组「${group.title}」？\n组里的工具页会回到「未分组」，不会被删掉。`,
      { title: '删除分组', danger: true, confirmText: '删除分组' }
    )
    if (!ok) return
    layout.value = removeGroup(layout.value, group.id)
    void persist()
  })()
}

// ---- 右键菜单 ----

type Menu =
  | { kind: 'tool'; tool: ToolDef; x: number; y: number }
  | { kind: 'group'; group: SidebarGroupNode; x: number; y: number }
  | { kind: 'blank'; x: number; y: number }

const menu = ref<Menu | null>(null)

function onToolMenu(tool: ToolDef, event: MouseEvent) {
  if (!tool.id.startsWith(PAGE_PREFIX)) return
  menu.value = { kind: 'tool', tool, x: event.clientX, y: event.clientY }
}

function onGroupMenu(group: SidebarGroupNode, event: MouseEvent) {
  menu.value = { kind: 'group', group, x: event.clientX, y: event.clientY }
}

function onBlankMenu(event: MouseEvent) {
  menu.value = { kind: 'blank', x: event.clientX, y: event.clientY }
}

function closeMenu() {
  menu.value = null
}

const menuItems = computed<ContextMenuRow[]>(() => {
  const current = menu.value
  if (!current) return []
  if (current.kind === 'tool') {
    return [
      { kind: 'open', label: '打开', icon: FolderOpened },
      { kind: 'rename', label: '改名…', icon: EditPen },
      { separator: true },
      { kind: 'export', label: '导出 JSON…', icon: Download },
      { kind: 'import', label: '导入 JSON…', icon: Upload },
      { separator: true },
      { kind: 'delete', label: '删除这一页…', icon: Delete, danger: true }
    ]
  }
  if (current.kind === 'group') {
    const rows: ContextMenuRow[] = [{ kind: 'new', label: '新建分组…', icon: Plus }]
    if (!current.group.builtin) {
      rows.push(
        { kind: 'rename', label: '重命名分组…', icon: EditPen },
        { kind: 'up', label: '上移一位', icon: Top },
        { kind: 'down', label: '下移一位', icon: Bottom }
      )
    }
    rows.push({
      kind: 'collapse',
      label: current.group.collapsed ? '展开' : '折叠',
      icon: current.group.collapsed ? Expand : Fold
    })
    if (!current.group.builtin) {
      rows.push(
        { separator: true },
        { kind: 'drop', label: '删除分组…', icon: Delete, danger: true }
      )
    }
    return rows
  }
  return [{ kind: 'new', label: '新建分组…', icon: Plus }]
})

function onMenuPick(kind: string) {
  const current = menu.value
  if (!current) return
  if (current.kind === 'tool') {
    void act(kind as 'open' | 'rename' | 'export' | 'import' | 'delete')
  } else {
    actGroup(kind as 'new' | 'rename' | 'up' | 'down' | 'collapse' | 'drop')
  }
}

/**
 * 分组菜单的动作。
 *
 * **必须先取 `menu.value` 再关菜单**：模板里 `@click="actGroup('new')"` 由函数自己
 * 先保存 target 再置空；不要写成 `@click="closeMenu(); rename(menu.group)"`，那会
 * 在 `menu` 已置空后再读 `menu.group` 直接抛 TypeError。
 */
function actGroup(kind: 'new' | 'rename' | 'up' | 'down' | 'collapse' | 'drop') {
  const target = menu.value
  menu.value = null
  if (kind === 'new') {
    newGroup()
    return
  }
  if (!target || target.kind !== 'group') return
  const group = target.group
  if (kind === 'rename') rename(group)
  else if (kind === 'up') move(group, -1)
  else if (kind === 'down') move(group, 1)
  else if (kind === 'collapse') toggle(group.id)
  else drop(group)
}

function pageNameOf(tool: ToolDef): string {
  return (tool.props?.pageName as string) ?? tool.id.slice(PAGE_PREFIX.length)
}

async function act(kind: 'open' | 'rename' | 'export' | 'import' | 'delete') {
  const target = menu.value
  menu.value = null
  if (!target || target.kind !== 'tool') return
  const tool = target.tool
  const name = pageNameOf(tool)
  if (kind === 'open') {
    void app.setTool(tool.id)
    return
  }
  if (kind === 'rename') {
    const next = await promptText('新的页面名（同时改文件名）', name, { title: '页面改名' })
    if (!next || next === name) return
    try {
      const landed = await renamePage(name, next)
      await app.loadPageTools()
      void app.setTool(`${PAGE_PREFIX}${landed}`)
      toastOk(`已改名：${landed}`)
    } catch (err) {
      toastError(err, '改名失败')
    }
    return
  }
  if (kind === 'export') {
    try {
      const path = await saveDialog({
        defaultPath: `${name}.json`,
        filters: [{ name: 'JSON', extensions: ['json'] }]
      })
      if (!path) return
      await exportPageJsonFile(name, path)
      toastOk(`已导出：${path}`)
    } catch (err) {
      toastError(err, '导出失败')
    }
    return
  }
  if (kind === 'import') {
    try {
      const picked = await openDialog({
        multiple: false,
        filters: [{ name: '页面 JSON', extensions: ['json'] }]
      })
      if (!picked || Array.isArray(picked)) return
      const landed = await importPageFile(picked)
      await app.loadPageTools()
      void app.setTool(`${PAGE_PREFIX}${landed}`)
      toastOk(`已导入页面：${landed}`)
    } catch (err) {
      toastError(err, '导入失败')
    }
    return
  }
  const ok = await confirmAction(
    `删除整页「${name}」？\n页面文件、图片目录、随页锁定的模板都会进回收站。`,
    { title: '删除这一页', danger: true, confirmText: '删除' }
  )
  if (!ok) return
  try {
    const message = await deletePage(name)
    await app.loadPageTools()
    if (app.activeTool === tool.id) void app.setTool('parser')
    toastOk(message)
  } catch (err) {
    toastError(err, '删除页面失败')
  }
}

const showWizard = ref(false)

function newToolPage() {
  showWizard.value = true
}
</script>

<template>
  <aside class="bench-dock" :class="{ collapsed: !open }" @click="closeMenu">
    <div v-if="open" class="bench" :style="benchStyle">
      <div class="bench-head">
        <div class="bench-head-main">
          <div class="bench-title-row">
            <span class="bench-title">数据工具台</span>
            <span class="bench-pill">停靠</span>
          </div>
          <div class="bench-sub">{{ totalTools }} 个工具 · 模板 + 自建页</div>
        </div>
        <button
          type="button"
          class="bench-icon-btn"
          title="新建工具页"
          aria-label="新建工具页"
          @click.stop="newToolPage"
        >
          <el-icon><Plus /></el-icon>
        </button>
        <button
          type="button"
          class="bench-icon-btn"
          title="折叠工具台"
          aria-label="折叠工具台"
          @click.stop="app.toggleDataBench()"
        >
          <el-icon><ArrowRight /></el-icon>
        </button>
      </div>

      <div class="bench-search-wrap">
        <label class="search" :class="{ 'has-value': Boolean(query) }">
          <el-icon class="search-ico"><Search /></el-icon>
          <input
            v-model="query"
            type="search"
            placeholder="搜索模板 / 工具页…"
            aria-label="搜索模板和工具页"
            autocomplete="off"
          />
          <button
            v-if="query"
            type="button"
            class="clear"
            title="清空搜索"
            aria-label="清空搜索"
            @click.stop="query = ''"
          >
            <el-icon><Close /></el-icon>
          </button>
        </label>
      </div>

      <div class="bench-scroll scroll" @contextmenu.self.prevent="onBlankMenu">
        <template v-if="hitTemplate">
          <div class="grp-head static">
            <el-icon class="caret"><ArrowRight class="caret-open" /></el-icon>
            <span class="grp-title">固定入口</span>
            <em>1</em>
          </div>
          <ToolBenchRow
            :tool="templateTool"
            subtitle="字段、表格与打印模板"
            :active="app.activeTool === templateTool.id"
            builtin
            @open="openTemplate"
          />
        </template>

        <ToolBenchGroup
          v-for="row in visibleRows"
          :key="row.node.id"
          :group="row.node"
          :pages="row.pages"
          :active-tool="app.activeTool"
          :drag-id="dragId"
          :drop-here="dropTarget?.groupId === row.node.id"
          :drop-before="dropTarget?.groupId === row.node.id ? dropTarget.beforeId : null"
          :drop-blocked="blockedGroupId === row.node.id"
          :searching="Boolean(q)"
          @toggle="toggle(row.node.id)"
          @open="openTool"
          @context="onToolMenu"
          @group-context="onGroupMenu(row.node, $event)"
          @drag-start="(tool, event) => startDrag(tool.id, event)"
        />

        <div v-if="noMatch" class="bench-empty">
          <b>没有匹配的工具页</b>
          换个关键词试试，或清空搜索。
        </div>
        <div v-else-if="!query && noPages" class="bench-empty">
          <b>还没有自建工具页</b>
          点右上角「+」新建一个，或先用数据模板。
        </div>

        <button type="button" class="bench-new" @click.stop="newToolPage">
          <el-icon><Plus /></el-icon>
          新建工具页
        </button>
      </div>
    </div>

    <button
      v-else
      type="button"
      class="dock-rail"
      title="展开数据工具台"
      aria-label="展开数据工具台"
      @click.stop="app.setDataBenchOpen(true)"
    >
      <span class="vtext">数据工具</span>
      <span class="cnt">{{ totalTools }}</span>
      <el-icon class="chev"><ArrowLeft /></el-icon>
    </button>

    <ContextMenu
      :open="Boolean(menu)"
      :x="menu?.x ?? 0"
      :y="menu?.y ?? 0"
      :items="menuItems"
      :width="206"
      @pick="onMenuPick"
      @close="closeMenu"
    />

    <NewPageWizard v-model="showWizard" />
  </aside>
</template>

<style scoped src="./data-tools/data-tools-bench.css"></style>
