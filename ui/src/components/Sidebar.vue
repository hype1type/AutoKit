<script setup lang="ts">
/**
 * 侧栏：分组 + 工具项 + 折叠 + 底部全局入口。
 *
 * 分组有两类（详见 `ui/sidebarLayout.ts`）：
 *
 * - **内置组**「汽车标准件 / 数据工具」：成员写死在 `views/registry.ts`，
 *   顺序固定在最前面，不参与拖动。它们是程序本体。
 * - **自定义组**：用户右键「新建分组」建的，里面只装**数据页**。
 *   数据页可以在组之间拖、在组内排序；组能折叠、改名、上下移、删除。
 * - **未分组**：没归进任何自定义组的数据页统一落在末尾的内置虚拟组里。
 *
 * 布局存 `carre/data/ui_extra.json` 的 `sidebarLayout` 键 —— 那是前端自己的界面
 * 状态，`storage::UiState` 的字段是固定的，走 `saveUi` 会被丢掉。
 *
 * DOM 约定（拖拽靠它找落点，改名会让拖动失效）：
 * `.sb-group[data-group]`、`.sb-item[data-tool]`、`.sb-group-head`。
 */
import { computed, onMounted, ref, watch } from 'vue'
import { save as saveDialog, open as openDialog } from '@tauri-apps/plugin-dialog'
import { Grid, Moon, Plus, Sunny, Top } from '@element-plus/icons-vue'

import { useAppStore } from '../stores/app'
import {
  PAGE_PREFIX,
  bottomTools,
  builtinGroups,
  pageToolIds,
  pageTools,
  type ToolDef
} from '../views/registry'
import { deletePage, exportPageJsonFile, importPageFile, renamePage } from '../api/pages'
import { uiExtraGet, uiExtraSet } from '../api/uiExtra'
import { useSidebarDrag } from '../composables/useSidebarDrag'
import { placeMenu } from '../ui/contextMenu'
import { confirmAction, promptText, toastError, toastOk } from '../ui/feedback'
import {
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
import { iconOf } from '../ui/toolIcons'
import NewPageWizard from './pages/NewPageWizard.vue'
import SidebarGroup from './sidebar/SidebarGroup.vue'

const app = useAppStore()
const mini = computed(() => app.sidebarMini)
// 展开态底部是一横排，提示放右侧会盖住旁边的按钮；改成向上显示（收起态是竖排，仍放右侧）
const footerTipPlacement = computed(() => (mini.value ? 'right' : 'top'))
const bottom = computed(() => bottomTools())

/**
 * 侧栏宽度按钮的说明文字。
 *
 * 三档是**循环**的（展开 → 图标 → 隐藏 → 展开），所以文案要说清「下一档是什么」，
 * 只说「折叠」会让人以为点一下到底、结果先到图标栏再点到全隐藏。
 */
const sidebarHint = computed(() => {
  if (app.sidebarMode === 'full') return '收起一档：图标栏（Ctrl+\）'
  return '展开侧栏（Ctrl+\）· 再收一档就全隐藏'
})

/** 布局（组顺序 / 折叠 / 数据页归属）。挂载后从 `ui_extra` 读回来。 */
const layout = ref<SidebarLayout>(defaultLayout())
/** 磁盘布局读回来之前不写盘：否则「读」还没回来、「写」已经用默认值把用户的布局盖了。 */
const loaded = ref(false)

const pageById = computed(() => new Map(pageTools.value.map((tool) => [tool.id, tool])))
const builtinById = computed(() => new Map(builtinGroups().map((group) => [group.id, group])))

/** 渲染用的每一行：内置成员 + 已经排好序的数据页。 */
const rows = computed(() =>
  layout.value.groups.map((node) => ({
    node,
    tools: builtinById.value.get(node.id)?.tools ?? [],
    pages: node.pages
      .map((id) => pageById.value.get(id))
      .filter((tool): tool is ToolDef => Boolean(tool))
  }))
)

// ---- 持久化 ----

const LAYOUT_KEY = 'sidebarLayout'

async function persist() {
  // 还没读到磁盘布局就写 = 用默认值把用户的布局盖了
  if (!loaded.value) return
  try {
    await uiExtraSet(LAYOUT_KEY, layout.value)
  } catch (err) {
    toastError(err, '保存侧栏分组失败')
  }
}

/** 拿到当前磁盘布局：结构坏了回默认，认不出的页剔掉，新页补进「数据工具」。 */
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

// 数据页是异步扫出来的（`app.boot()`）：建一页 / 删一页之后布局要跟着修一遍，
// 否则新建的页不显示（用户以为建失败），删掉的页留一个点不开的空项。
watch(
  () => pageToolIds(),
  () => {
    if (!loaded.value) return
    const next = normalizeLayout(layout.value, pageToolIds())
    // 没有实质变化就别写盘（每建一页都写一次太吵）
    if (JSON.stringify(next) === JSON.stringify(layout.value)) return
    layout.value = next
    void persist()
  }
)

// ---- 拖动 ----

const { dragId, dropTarget, blockedGroupId, clickSuppressed, startDrag } = useSidebarDrag({
  canDrag: (toolId) => toolId.startsWith(PAGE_PREFIX),
  canDropInto: (groupId) => {
    const group = layout.value.groups.find((node) => node.id === groupId)
    return Boolean(group && acceptsPages(group))
  },
  onDrop: (toolId, target) => {
    layout.value = movePage(layout.value, toolId, target.groupId, target.beforeId)
    void persist()
  }
})

/** 「未分组」在有空页或有拖拽时才显示（拖出最后一页后不留空壳）。 */
const visibleRows = computed(() =>
  rows.value.filter(
    (row) =>
      row.node.id !== GROUP_UNGROUPED_ID || row.pages.length > 0 || Boolean(dragId)
  )
)

function openTool(tool: ToolDef) {
  // 拖完之后紧跟着的那次 click 不该把工具打开
  if (clickSuppressed()) return
  void app.setTool(tool.id)
}

// ---- 组操作 ----

function toggle(groupId: string) {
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

/**
 * 分组菜单的动作。
 *
 * **必须先取 `menu.value` 再关菜单**：以前模板里写的是
 * `@click="closeMenu(); rename(menu.group)"` —— `closeMenu()` 把 `menu` 置空后
 * 再读 `menu.group` 直接抛 TypeError，于是除「新建分组」（不读 menu）以外的
 * 每一项都点了没反应。和工具菜单的 `act()` 保持同一种写法。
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

/** 菜单尺寸估一个，交给 `placeMenu` 决定往哪边翻（贴底边不会被裁）。 */
const menuStyle = computed(() => {
  const current = menu.value
  if (!current) return {}
  const items = current.kind === 'tool' ? 6 : current.kind === 'group' ? 5 : 1
  const at = placeMenu(
    { x: current.x, y: current.y },
    { width: 186, height: items * 28 + 20 },
    { width: window.innerWidth, height: window.innerHeight }
  )
  return { left: `${at.x}px`, top: `${at.y}px` }
})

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
  <aside class="sidebar" :class="{ mini, dragging: Boolean(dragId) }" @click="closeMenu">
    <div class="side-brand">
      <span class="brand-logo">CR</span>
      <div v-if="!mini" class="brand-copy">
        <span class="brand-name">CarRe</span>
        <span class="brand-sub">汽车标准件工具箱</span>
      </div>
      <span v-if="!mini && app.info" class="brand-ver">v{{ app.info.version }}</span>
    </div>

    <div class="nav scroll" @contextmenu.self.prevent="onBlankMenu">
      <SidebarGroup
        v-for="row in visibleRows"
        :key="row.node.id"
        :group="row.node"
        :tools="row.tools"
        :pages="row.pages"
        :mini="mini"
        :active-tool="app.activeTool"
        :drag-id="dragId"
        :drop-here="dropTarget?.groupId === row.node.id"
        :drop-before="dropTarget?.groupId === row.node.id ? dropTarget.beforeId : null"
        :drop-blocked="blockedGroupId === row.node.id"
        :locked="!app.projectId"
        @toggle="toggle(row.node.id)"
        @open="openTool"
        @context="onToolMenu"
        @group-context="onGroupMenu(row.node, $event)"
        @drag-start="(tool, event) => startDrag(tool.id, event)"
      />

      <el-tooltip content="新建工具页" placement="right" :disabled="!mini">
        <div class="item ui-nav-item new-page" @click.stop="newToolPage">
          <el-icon class="icon"><Plus /></el-icon>
          <span v-if="!mini" class="label">新建工具页</span>
        </div>
      </el-tooltip>
    </div>

    <!-- 底部五项全成图标（B2，48px 高）。工具提示改成**常开**：文字没了，
         悬停是唯一的说明；`aria-label` 同时给读屏和测试一个稳定的抓手。 -->
    <div class="footer">
      <el-tooltip
        v-for="tool in bottom"
        :key="tool.id"
        :content="tool.title"
        :placement="footerTipPlacement"
        popper-class="sidebar-tip"
        :show-after="300"
      >
        <div
          class="item ui-nav-item"
          :class="{ on: app.activeTool === tool.id }"
          :aria-label="tool.title"
          @click.stop="app.setTool(tool.id)"
        >
          <el-icon class="icon"><component :is="iconOf(tool)" /></el-icon>
        </div>
      </el-tooltip>
      <el-tooltip
        :content="`主题：现在${app.dark ? '深色' : '浅色'}，点了切过去`"
        :placement="footerTipPlacement"
        popper-class="sidebar-tip"
        :show-after="300"
      >
        <div
          class="item ui-nav-item"
          :class="{ on: app.dark }"
          aria-label="切换深色 / 浅色主题"
          @click.stop="app.toggleDark()"
        >
          <el-icon class="icon"><component :is="app.dark ? Sunny : Moon" /></el-icon>
        </div>
      </el-tooltip>
      <el-tooltip
        :content="`窗口置顶（Ctrl+T）· 现在${app.topmost ? '已置顶' : '不置顶'}`"
        :placement="footerTipPlacement"
        popper-class="sidebar-tip"
        :show-after="300"
      >
        <div
          class="item ui-nav-item"
          :class="{ on: app.topmost }"
          aria-label="窗口置顶（Ctrl+T）"
          @click.stop="app.toggleTopmost()"
        >
          <el-icon class="icon"><Top /></el-icon>
        </div>
      </el-tooltip>
      <el-tooltip
        :content="sidebarHint"
        :placement="footerTipPlacement"
        popper-class="sidebar-tip"
        :show-after="300"
      >
        <div class="item ui-nav-item" :aria-label="`收起侧栏：${sidebarHint}`" @click.stop="app.toggleSidebar()">
          <el-icon class="icon"><Grid /></el-icon>
        </div>
      </el-tooltip>
    </div>

    <teleport to="body">
      <div v-if="menu" class="ctx-mask" @click="closeMenu" @contextmenu.prevent="closeMenu" />
      <ul v-if="menu" class="ctx" :style="menuStyle">
        <template v-if="menu.kind === 'tool'">
          <li @click="act('open')">打开</li>
          <li @click="act('rename')">改名…</li>
          <li class="sep" />
          <li @click="act('export')">导出 JSON…</li>
          <li @click="act('import')">导入 JSON…</li>
          <li class="sep" />
          <li class="danger" @click="act('delete')">删除这一页…</li>
        </template>
        <template v-else-if="menu.kind === 'group'">
          <li @click="actGroup('new')">新建分组…</li>
          <li v-if="!menu.group.builtin" @click="actGroup('rename')">重命名分组…</li>
          <li v-if="!menu.group.builtin" @click="actGroup('up')">上移一位</li>
          <li v-if="!menu.group.builtin" @click="actGroup('down')">下移一位</li>
          <li @click="actGroup('collapse')">{{ menu.group.collapsed ? '展开' : '折叠' }}</li>
          <li v-if="!menu.group.builtin" class="danger" @click="actGroup('drop')">
            删除分组…
          </li>
        </template>
        <template v-else>
          <li @click="actGroup('new')">新建分组…</li>
        </template>
      </ul>
    </teleport>

    <NewPageWizard v-model="showWizard" />
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  width: var(--sidebar-w);
  flex: none;
  min-height: 0;
  overflow: hidden;
  background: var(--color-sidebar-bg);
  border: 1px solid var(--color-sidebar-sep);
  border-radius: var(--radius-card);
  box-shadow: var(--shadow-sidebar);
  color: var(--color-sidebar-fg);
  transition: width var(--transition-base);
}

.sidebar.mini {
  width: var(--sidebar-w-mini);
}

/* 品牌收进侧栏顶部（方案 B）：左 logo、双行品牌名、右侧版本胶囊 */
.side-brand {
  flex: none;
  height: 56px;
  padding: 0 12px 0 14px;
  display: flex;
  align-items: center;
  gap: 9px;
  overflow: hidden;
  border-bottom: 1px solid var(--color-sidebar-sep);
}

.brand-logo {
  width: 28px;
  height: 28px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: 8px;
  background: var(--color-sidebar-brand-bg);
  color: var(--color-sidebar-brand-fg);
  font-size: 11px;
  font-weight: 800;
  letter-spacing: 0.4px;
}

.brand-copy {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.brand-name {
  font-size: 13px;
  font-weight: 700;
  line-height: 1.15;
  letter-spacing: 0.1px;
  color: var(--color-sidebar-active-fg);
}

.brand-sub {
  font-size: 9.5px;
  line-height: 1.2;
  color: var(--color-sidebar-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.brand-ver {
  margin-left: auto;
  flex: none;
  padding: 1px 5px;
  border-radius: 5px;
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-mark);
  font-size: 9.5px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.mini .side-brand {
  justify-content: center;
  padding: 0;
}

/* 拖动时整栏用禁止光标打底，落到不收数据页的组上也能看出「这里不行」 */
.sidebar.dragging {
  cursor: grabbing;
  user-select: none;
}

.nav {
  flex: 1;
  padding: 8px 9px 4px;
  min-height: 0;
}

.mini .nav {
  padding: 8px 5px 4px;
}

/* 滚动条：WebView 默认 10px 槽 + 6px 视觉，在 190 宽的侧栏里比内容还显眼。
   这里收到槽 6 / 条 4，颜色只比底深一档，鼠标进列表才加深。
   注意**不能**再写 `scrollbar-width: thin`：标准属性一旦出现，Chrome 会忽略
   下面这套 `::-webkit-scrollbar`，样式全失效（本地验证过的坑）。 */
.nav::-webkit-scrollbar {
  width: 6px;
  height: 6px;
}

.nav::-webkit-scrollbar-track {
  background: transparent;
}

.nav::-webkit-scrollbar-thumb {
  border: 1px solid transparent;
  border-radius: 6px;
  background-clip: content-box;
  background-color: var(--color-sidebar-scroll);
}

.nav:hover::-webkit-scrollbar-thumb {
  background-color: var(--color-sidebar-scroll-hover);
}

.mini .item {
  justify-content: center;
  padding: 0;
  gap: 0;
}

.icon {
  width: 16px;
  flex: none;
  font-size: 16px;
  display: flex;
  justify-content: center;
  color: var(--color-sidebar-icon);
  transition: color var(--transition-fast);
}

.item:hover .icon {
  color: var(--color-sidebar-fg);
}

.label {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.new-page {
  margin-top: 10px;
  padding: 0 10px;
  border: 1px dashed var(--color-sidebar-sep);
  border-radius: 9px;
  color: var(--color-sidebar-muted);
  font-size: 12px;
}

.new-page:hover {
  background: var(--color-sidebar-hover);
  color: var(--color-sidebar-fg);
}

/* 底部工具入口：留白 + 细线，五个纯图标一排，开启态与页面选中同一套灰蓝填充 */
.footer {
  display: flex;
  gap: 2px;
  margin: 0 9px 9px;
  padding: 6px 2px 0;
  border-top: 1px solid var(--color-sidebar-sep);
}

.footer .item {
  flex: 1;
  justify-content: center;
  gap: 0;
  height: 32px;
  padding: 0;
  border-radius: 8px;
}

.footer .item.on {
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-active-fg);
  box-shadow: none;
}

.footer .item.on .icon {
  color: var(--color-sidebar-mark);
}

.mini .footer {
  flex-direction: column;
  gap: 2px;
  margin: 0 5px 6px;
  padding: 6px 0 0;
}

.mini .footer .item {
  flex: none;
  width: 32px;
  margin: 0 auto;
}

/* 图标档只有 56 宽：滚动条一出来就吃掉 6px，把图标挤偏。这里彻底不画条
   （`scrollbar-width: none` 是标准属性，会盖掉上面的 `::-webkit-scrollbar`）。 */
.mini .nav {
  scrollbar-width: none;
}

/* 底部工具提示只做说明，不接收鼠标事件，避免挡住按钮点击 */
:global(.sidebar-tip) {
  pointer-events: none;
}

/* 右键菜单（自绘：位置跟鼠标，Element Plus 的下拉需要锚点元素） */
.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}

.ctx {
  position: fixed;
  z-index: 4001;
  margin: 0;
  padding: 4px;
  min-width: 168px;
  list-style: none;
  background: var(--color-popover);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  box-shadow: var(--shadow-overlay);
  font-size: 12.5px;
}

.ctx li {
  padding: 6px 10px;
  border-radius: 3px;
  cursor: pointer;
  color: var(--color-text);
}

.ctx li:hover {
  background: var(--color-accent-soft);
  color: var(--color-accent-deep);
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--color-border);
  cursor: default;
}

.ctx li.danger {
  color: var(--color-danger);
}

.ctx li.danger:hover {
  background: var(--color-danger-soft);
}
</style>
