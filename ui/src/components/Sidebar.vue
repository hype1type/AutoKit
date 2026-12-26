<script setup lang="ts">
/**
 * 主侧栏：汽车标准件 + 电气 + 底部全局入口。
 *
 * 数据模板、自建工具页和分组管理已经整体搬到右侧停靠的「数据工具台」
 * （`components/DataToolsBench.vue`），这里不再混入任何数据工具逻辑。
 *
 * 底部五项仍是纯图标（设置 / 回收站 / 主题 / 置顶 / 收起侧栏），三档宽度
 * （展开 → 图标 → 隐藏）的行为不变。
 */
import { computed, reactive } from 'vue'
import { Grid, Moon, Sunny, Top } from '@element-plus/icons-vue'

import { useAppStore } from '../stores/app'
import { bottomTools, builtinGroups, type ToolDef } from '../views/registry'
import { iconOf } from '../ui/toolIcons'
import { isAndroidClient } from '../ui/platform'
import SidebarGroup from './sidebar/SidebarGroup.vue'

const app = useAppStore()
const android = isAndroidClient()
const mini = computed(() => app.sidebarMini)
// 展开态底部是一横排，提示放右侧会盖住旁边的按钮；改成向上显示（收起态是竖排，仍放右侧）
const footerTipPlacement = computed(() => (mini.value ? 'right' : 'top'))
const bottom = computed(() => bottomTools(app.capabilities))

/** 主侧栏只有两个程序内置组；折叠状态留在这个组件里（切页不卸载）。 */
const collapsed = reactive<Record<string, boolean>>({})

const groups = computed(() =>
  builtinGroups().map((group) => ({
    id: group.id,
    title: group.title,
    tools: group.tools,
    node: {
      id: group.id,
      title: group.title,
      collapsed: Boolean(collapsed[group.id]),
      builtin: true,
      pages: [] as string[]
    }
  }))
)

/**
 * 侧栏宽度按钮的说明文字。
 *
 * 三档是**循环**的（展开 → 图标 → 隐藏 → 展开），所以文案要说清「下一档是什么」，
 * 只说「折叠」会让人以为点一下到底、结果先到图标栏再点到全隐藏。
 */
const sidebarHint = computed(() => {
  if (android) {
    return app.sidebarMode === 'full' ? '关闭侧栏抽屉' : '展开侧栏抽屉'
  }
  if (app.sidebarMode === 'full') return '收起一档：图标栏（Ctrl+\）'
  return '展开侧栏（Ctrl+\）· 再收一档就全隐藏'
})

/** Android：展开态是覆盖在内容上的抽屉，点完工具就收起，不继续挤占主区。 */
const drawerOpen = computed(() => android && app.sidebarMode === 'full')

function openTool(tool: ToolDef) {
  void app.setTool(tool.id)
  if (drawerOpen.value) void app.setSidebarMode('mini')
}

function pickBottom(id: string) {
  void app.setTool(id)
  if (drawerOpen.value) void app.setSidebarMode('mini')
}

/** 桌面保留「展开 → 图标 → 隐藏」三档；Android 只在抽屉和图标窄轨之间切换。 */
function toggleSidebar() {
  if (!android) {
    void app.toggleSidebar()
    return
  }
  void app.setSidebarMode(drawerOpen.value ? 'mini' : 'full')
}
</script>

<template>
  <aside class="sidebar" :class="{ mini, drawer: drawerOpen }">
    <div class="side-brand">
      <svg class="brand-logo" viewBox="0 0 256 256" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
        <rect x="8" y="8" width="240" height="240" rx="54" fill="#111a23" />
        <rect x="8" y="8" width="240" height="240" rx="54" fill="none" stroke="#ffffff" stroke-opacity=".08" stroke-width="2" />
        <path d="M70 188 L106 68 L142 188" fill="none" stroke="#f5f8fa" stroke-width="20" stroke-linecap="round" stroke-linejoin="round" />
        <path d="M84 148 H128" fill="none" stroke="#f5f8fa" stroke-width="18" stroke-linecap="round" />
        <path d="M162 72 V188" fill="none" stroke="#f5f8fa" stroke-width="20" stroke-linecap="round" />
        <path d="M162 126 L204 74" fill="none" stroke="#39e0c6" stroke-width="20" stroke-linecap="round" />
        <path d="M174 134 L208 186" fill="none" stroke="#ff8a3a" stroke-width="20" stroke-linecap="round" />
        <circle cx="70" cy="188" r="8" fill="#ff8a3a" />
        <circle cx="204" cy="74" r="8" fill="#39e0c6" />
        <circle cx="208" cy="186" r="8" fill="#ff8a3a" />
      </svg>
      <div v-if="!mini" class="brand-copy">
        <span class="brand-name">汽车工具箱</span>
        <span class="brand-sub">AutoKit</span>
      </div>
      <span v-if="!mini && app.info" class="brand-ver">v{{ app.info.version }}</span>
    </div>

    <div class="nav scroll">
      <SidebarGroup
        v-for="group in groups"
        :key="group.id"
        :group="group.node"
        :tools="group.tools"
        :pages="[]"
        :mini="mini"
        :active-tool="app.activeTool"
        drag-id=""
        :drop-here="false"
        :drop-before="null"
        :drop-blocked="false"
        :locked="!app.projectId"
        @toggle="collapsed[group.id] = !collapsed[group.id]"
        @open="openTool"
      />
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
        :disabled="android"
      >
        <div
          class="item ui-nav-item"
          :class="{ on: app.activeTool === tool.id }"
          :aria-label="tool.title"
          @click.stop="pickBottom(tool.id)"
        >
          <el-icon class="icon"><component :is="iconOf(tool)" /></el-icon>
        </div>
      </el-tooltip>
      <el-tooltip
        :content="`主题：现在${app.dark ? '深色' : '浅色'}，点了切过去`"
        :placement="footerTipPlacement"
        popper-class="sidebar-tip"
        :show-after="300"
        :disabled="android"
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
        v-if="app.capabilities.desktopWindow"
        :content="`窗口置顶（Ctrl+T）· 现在${app.topmost ? '已置顶' : '不置顶'}`"
        :placement="footerTipPlacement"
        popper-class="sidebar-tip"
        :show-after="300"
        :disabled="android"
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
        :disabled="android"
      >
        <div class="item ui-nav-item" :aria-label="`收起侧栏：${sidebarHint}`" @click.stop="toggleSidebar()">
          <el-icon class="icon"><Grid /></el-icon>
        </div>
      </el-tooltip>
    </div>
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
  display: block;
  border-radius: var(--radius-control);
}

.brand-copy {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.brand-name {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-bold);
  line-height: 1.15;
  letter-spacing: 0.1px;
  color: var(--color-sidebar-active-fg);
}

.brand-sub {
  font-size: var(--font-size-2xs);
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
  border-radius: var(--radius-control);
  background: var(--color-sidebar-active-bg);
  color: var(--color-sidebar-mark);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  font-variant-numeric: tabular-nums;
}

.mini .side-brand {
  justify-content: center;
  padding: 0;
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
  border-radius: var(--radius-control);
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
  border-radius: var(--radius-control);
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
  padding: var(--space-2) 0 0;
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

/* ── Android 平板：窄轨常驻，展开态改覆盖式抽屉 ───────────────────────── */
html.is-android .sidebar {
  border: 0;
  border-radius: 0;
  box-shadow: none;
}

html.is-android .sidebar.drawer {
  position: fixed;
  top: 0;
  left: 0;
  bottom: 0;
  z-index: 1400;
  width: min(78vw, 272px);
  border-right: 1px solid var(--color-sidebar-sep);
  border-radius: 0 var(--radius-panel) var(--radius-panel) 0;
  box-shadow: var(--shadow-overlay);
}

html.is-android .side-brand {
  height: 48px;
}

html.is-android .nav {
  padding: 6px 6px 4px;
}

html.is-android .mini .nav {
  padding: 6px 4px 4px;
}

html.is-android .footer .item {
  height: 42px;
  min-height: 42px;
  border-radius: var(--radius-control);
}

html.is-android .footer {
  gap: 4px;
  margin: 0 6px 6px;
}

html.is-android .mini .footer {
  margin: 0 4px 6px;
}

html.is-android .mini .footer .item {
  width: 42px;
  height: 42px;
  margin: 0 auto;
}

html.is-android .drawer .footer .item {
  height: 44px;
  flex: 1;
}
</style>