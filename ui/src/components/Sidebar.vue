<script setup lang="ts">
/**
 * 主侧栏：汽车标准件 + 电气 + 底部全局入口。
 *
 * 数据模板、自建工具页和分组管理已经整体搬到右侧停靠的「数据工具台」
 * （`components/DataToolsBench.vue`），这里不再混入任何数据工具逻辑。
 *
 * 双端统一成「图标窄轨 + 覆盖式抽屉」两态：窄轨常驻文档流，点底部切换、点工具、
 * 点抽屉外或 Ctrl+\ 在两者间切换。底部五项仍是纯图标（设置 / 回收站 / 主题 / 置顶 / 收起侧栏）。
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
 * 侧栏切换按钮的说明文字。
 *
 * 两态来回切（覆盖式抽屉 ↔ 图标窄轨），文案直接说「下一档是什么」；
 * Windows 带快捷键提示，Android 没有 Ctrl 组合键。
 */
const sidebarHint = computed(() => {
  const shortcut = android ? '' : '（Ctrl+\\）'
  return app.sidebarMode === 'full' ? `关闭侧栏抽屉${shortcut}` : `展开侧栏抽屉${shortcut}`
})

/** 双端一致：展开态是覆盖在内容上的抽屉，点完工具就收起，不继续挤占主区。 */
const drawerOpen = computed(() => app.sidebarMode === 'full')

function openTool(tool: ToolDef) {
  void app.setTool(tool.id)
  if (drawerOpen.value) app.setSidebarMode('mini')
}

function pickBottom(id: string) {
  void app.setTool(id)
  if (drawerOpen.value) app.setSidebarMode('mini')
}

function toggleSidebar() {
  app.setSidebarMode(drawerOpen.value ? 'mini' : 'full')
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
          <span v-if="android && drawerOpen" class="foot-label">{{ tool.title }}</span>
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
          <span v-if="android && drawerOpen" class="foot-label">{{ app.dark ? '浅色' : '深色' }}</span>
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
        <div class="item ui-nav-item" :aria-label="sidebarHint" @click.stop="toggleSidebar()">
          <el-icon class="icon"><Grid /></el-icon>
          <span v-if="android && drawerOpen" class="foot-label">收起</span>
        </div>
      </el-tooltip>
    </div>
  </aside>
</template>

<style scoped>
/* 双端共用同一套侧栏结构：图标窄轨（文档流）+ 覆盖式抽屉（fixed 浮层）。
   --and-* 在 Windows 下映射到全局语义令牌，Android 在下方覆盖成暖白玻璃色值。 */
.sidebar {
  --and-ink: var(--color-sidebar-active-fg);
  --and-muted: var(--color-sidebar-muted);
  --and-faint: var(--color-sidebar-count);
  --and-line: var(--color-sidebar-sep);
  --and-line-strong: var(--color-sidebar-scroll);
  --and-panel: color-mix(in srgb, var(--color-sidebar-bg) 94%, transparent);
  --and-panel-edge: var(--color-sidebar-sep);
  --and-rail: color-mix(in srgb, var(--color-sidebar-bg) 90%, transparent);
  --and-surface-2: var(--color-sidebar-group);
  --and-icon-bg: var(--color-sidebar-group);
  --and-icon-ink: var(--color-sidebar-icon);
  /* 强调色跟随全局配色方案（SettingsView 的 data-scheme），中性表面跟随主题令牌 */
  --and-accent: var(--color-accent);
  --and-accent-ink: var(--color-accent-soft-fg);
  --and-accent-soft: color-mix(in srgb, var(--color-accent) 10.5%, transparent);
  --and-accent-soft-strong: color-mix(in srgb, var(--color-accent) 15%, transparent);
  --and-accent-line: color-mix(in srgb, var(--color-accent) 24%, transparent);
  --and-drawer-shadow: 0 22px 56px rgba(20, 26, 36, 0.18), 0 2px 8px rgba(20, 26, 36, 0.08);
  --and-rail-shadow: var(--shadow-sidebar);

  display: flex;
  flex-direction: column;
  width: var(--sidebar-w-mini);
  flex: none;
  min-height: 0;
  overflow: hidden;
  color: var(--and-ink);
  background: var(--and-rail);
  border: 1px solid var(--and-panel-edge);
  border-radius: var(--radius-float);
  box-shadow: var(--and-rail-shadow);
  backdrop-filter: blur(22px) saturate(1.14);
  -webkit-backdrop-filter: blur(22px) saturate(1.14);
}

.sidebar.mini {
  width: var(--sidebar-w-mini);
}

/* 抽屉：双端一致的 286px 覆盖浮层，不参与主内容排版 */
.sidebar.drawer {
  position: fixed;
  top: 8px;
  left: 8px;
  bottom: 8px;
  z-index: 1400;
  width: min(78vw, 286px);
  height: auto;
  margin: 0;
  border: 1px solid var(--and-panel-edge);
  border-radius: var(--radius-float);
  background: var(--and-panel);
  box-shadow: var(--and-drawer-shadow);
  backdrop-filter: blur(26px) saturate(1.16);
  -webkit-backdrop-filter: blur(26px) saturate(1.16);
  animation: sidebar-drawer-in 0.28s cubic-bezier(0.32, 0.72, 0, 1);
}

@keyframes sidebar-drawer-in {
  from {
    opacity: 0.65;
    transform: translateX(-16px);
  }
  to {
    opacity: 1;
    transform: none;
  }
}

/* 品牌收进侧栏顶部：左 logo、双行品牌名、右侧版本胶囊 */
.side-brand {
  flex: none;
  height: 49px;
  padding: 0 13px;
  display: flex;
  align-items: center;
  gap: 9px;
  overflow: hidden;
  border-bottom: 1px solid var(--and-line);
}

.brand-logo {
  width: 29px;
  height: 29px;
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
  font-size: 14px;
  font-weight: var(--font-weight-bold);
  line-height: 1.15;
  letter-spacing: 0.15px;
  color: var(--and-ink);
}

.brand-sub {
  font-size: 10px;
  line-height: 1.2;
  letter-spacing: 0.25px;
  color: var(--and-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.brand-ver {
  margin-left: auto;
  flex: none;
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--radius-pill);
  background: var(--and-surface-2);
  color: var(--and-muted);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-semibold);
  font-variant-numeric: tabular-nums;
}

.nav {
  flex: 1;
  padding: 6px 8px 4px;
  min-height: 0;
  overscroll-behavior: contain;
}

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
  background-color: var(--and-line-strong);
}

.nav:hover::-webkit-scrollbar-thumb {
  background-color: var(--and-muted);
}

/* 底部工具入口：抽屉里是带分隔线的浅色按钮，窄轨里收成纯图标竖排 */
.footer {
  display: flex;
  flex: none;
  height: 47px;
  gap: 3px;
  margin: 0;
  padding: 5px 7px 6px;
  border-top: 1px solid var(--and-line);
}

.footer .item {
  flex: 1;
  justify-content: center;
  gap: 5px;
  height: 36px;
  min-height: 36px;
  padding: 0;
  border-radius: var(--radius-panel);
  background: transparent;
  color: var(--and-muted);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

.footer .item:hover {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

.footer .item .icon {
  color: var(--and-icon-ink);
}

.footer .item:hover .icon {
  color: var(--and-ink);
}

.footer .item.on {
  background: var(--and-accent-soft);
  color: var(--and-accent-ink);
}

.footer .item.on .icon {
  color: var(--and-accent);
}

.footer .item:last-child {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

.footer .item:last-child:hover {
  background: var(--and-accent-soft);
  color: var(--and-accent);
}

.footer .item:last-child:hover .icon {
  color: var(--and-accent);
}

.foot-label {
  white-space: nowrap;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

.icon {
  width: 16px;
  flex: none;
  font-size: 16px;
  display: flex;
  justify-content: center;
  color: var(--and-icon-ink);
  transition: color var(--transition-fast);
}

.label {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

/* 图标窄轨：只留 logo、分组细分隔线与一枚图标站，滚动条不占宽度 */
.mini .side-brand {
  height: 40px;
  padding: 0;
  justify-content: center;
  border-bottom: 0;
}

.mini .brand-logo {
  width: 25px;
  height: 25px;
}

.mini .nav {
  padding: 3px 5px 2px;
  scrollbar-width: none;
}

.mini .nav::-webkit-scrollbar {
  display: none;
}

.mini .item {
  justify-content: center;
  padding: 0;
  gap: 0;
}

.mini .footer {
  flex-direction: column;
  gap: 1px;
  height: auto;
  margin: 0 5px 4px;
  padding: 3px 0 0;
  border-top: 1px solid var(--and-line);
}

.mini .footer .item {
  flex: none;
  width: 40px;
  height: 34px;
  min-height: 34px;
  margin: 0 auto;
  border-radius: var(--radius-panel);
  background: transparent;
  color: var(--and-icon-ink);
}

.mini .footer .item:hover {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

.mini .footer .item.on {
  background: var(--and-accent-soft);
  color: var(--and-accent);
}

.mini .footer .item:last-child {
  background: transparent;
  color: var(--and-icon-ink);
}

.mini .footer .item:last-child:hover {
  background: var(--and-accent-soft);
  color: var(--and-accent);
}

/* 底部工具提示只做说明，不接收鼠标事件，避免挡住按钮点击 */
:global(.sidebar-tip) {
  pointer-events: none;
}

/* ── Android 平板：暖白玻璃窄轨 + 覆盖式抽屉（图标沿用 Windows 同一套） ───── */
html.is-android .sidebar {
  --and-ink: #241f1a;
  --and-muted: #7d7469;
  --and-faint: #a69c90;
  --and-line: rgba(52, 39, 25, 0.095);
  --and-line-strong: rgba(52, 39, 25, 0.16);
  --and-panel: rgba(253, 252, 250, 0.93);
  --and-panel-edge: rgba(255, 255, 255, 0.82);
  --and-rail: rgba(252, 251, 249, 0.88);
  --and-surface-2: #f5f2ed;
  --and-icon-bg: #f0ece5;
  --and-icon-ink: #6e6458;
  /* 强调色跟随全局配色方案（SettingsView 的 data-scheme），中性表面仍保持暖白玻璃 */
  --and-accent: var(--color-accent);
  --and-accent-ink: var(--color-accent-soft-fg);
  --and-accent-soft: color-mix(in srgb, var(--color-accent) 10.5%, transparent);
  --and-accent-soft-strong: color-mix(in srgb, var(--color-accent) 15%, transparent);
  --and-accent-line: color-mix(in srgb, var(--color-accent) 24%, transparent);
  --and-drawer-shadow: 0 22px 56px rgba(46, 32, 17, 0.19), 0 2px 8px rgba(46, 32, 17, 0.09);
  --and-rail-shadow: 0 8px 26px rgba(45, 32, 17, 0.1), 0 1px 2px rgba(45, 32, 17, 0.07);
  height: calc(100% - 14px);
  margin: 7px 0 7px 7px;
}

html.is-android[data-theme='dark'] .sidebar {
  --and-ink: #f3eee6;
  --and-muted: #a89e91;
  --and-faint: #7b7267;
  --and-line: rgba(255, 255, 255, 0.085);
  --and-line-strong: rgba(255, 255, 255, 0.16);
  --and-panel: rgba(34, 31, 28, 0.94);
  --and-panel-edge: rgba(255, 255, 255, 0.09);
  --and-rail: rgba(31, 28, 25, 0.9);
  --and-surface-2: #24211d;
  --and-icon-bg: #312c27;
  --and-icon-ink: #c9bfb1;
  /* 深色下的透明度权重更重一点，色相仍由全局配色方案的 --color-accent 决定 */
  --and-accent-soft: color-mix(in srgb, var(--color-accent) 13%, transparent);
  --and-accent-soft-strong: color-mix(in srgb, var(--color-accent) 20%, transparent);
  --and-accent-line: color-mix(in srgb, var(--color-accent) 30%, transparent);
  --and-drawer-shadow: 0 26px 64px rgba(0, 0, 0, 0.5), 0 2px 8px rgba(0, 0, 0, 0.35);
  --and-rail-shadow: 0 10px 28px rgba(0, 0, 0, 0.45), 0 1px 2px rgba(0, 0, 0, 0.35);
}

html.is-android .sidebar.drawer {
  height: auto;
  margin: 0;
  background: var(--and-panel);
}

html.is-android .nav {
  scrollbar-width: none;
}

html.is-android .nav::-webkit-scrollbar {
  display: none;
}
</style>