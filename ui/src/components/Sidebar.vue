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
        <div class="item ui-nav-item" :aria-label="`收起侧栏：${sidebarHint}`" @click.stop="toggleSidebar()">
          <el-icon class="icon"><Grid /></el-icon>
          <span v-if="android && drawerOpen" class="foot-label">收起</span>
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
  color: var(--and-ink);
  background: var(--and-rail);
  border: 1px solid var(--and-panel-edge);
  border-radius: var(--radius-float);
  box-shadow: var(--and-rail-shadow);
  backdrop-filter: blur(22px) saturate(1.14);
  -webkit-backdrop-filter: blur(22px) saturate(1.14);
  /* 抽屉是 fixed 浮层、窄轨是 52px 常驻轨：两端宽度切换不能走桌面那套 width 过渡，
     否则抽屉收起回到文档流时宽度从 286→52 动画会带动主内容左缘闪动一下 */
  transition: none;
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

html.is-android .sidebar.mini {
  width: 52px;
  height: calc(100% - 14px);
  margin: 7px 0 7px 7px;
  border-radius: var(--radius-float);
}

html.is-android .sidebar.drawer {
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
  animation: and-drawer-in 0.28s cubic-bezier(0.32, 0.72, 0, 1);
}

@keyframes and-drawer-in {
  from {
    opacity: 0.65;
    transform: translateX(-16px);
  }
  to {
    opacity: 1;
    transform: none;
  }
}

html.is-android .side-brand {
  height: 49px;
  padding: 0 13px;
  gap: 9px;
  border-bottom: 1px solid var(--and-line);
}

html.is-android .brand-logo {
  width: 29px;
  height: 29px;
  border-radius: var(--radius-control);
}

html.is-android .brand-name {
  font-size: 14px;
  letter-spacing: 0.15px;
  color: var(--and-ink);
}

html.is-android .brand-sub {
  font-size: 10px;
  letter-spacing: 0.25px;
  color: var(--and-muted);
}

html.is-android .brand-ver {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--radius-pill);
  background: var(--and-surface-2);
  color: var(--and-muted);
  font-size: 10px;
  font-weight: var(--font-weight-semibold);
}

html.is-android .mini .side-brand {
  height: 40px;
  padding: 0;
  justify-content: center;
  border-bottom: 0;
}

html.is-android .mini .brand-logo {
  width: 25px;
  height: 25px;
  border-radius: var(--radius-control);
}

html.is-android .nav {
  padding: 6px 8px 4px;
  overscroll-behavior: contain;
  scrollbar-width: none;
}

html.is-android .nav::-webkit-scrollbar {
  display: none;
}

html.is-android .mini .nav {
  padding: 3px 5px 2px;
}

/* 抽屉底部：三颗带文字的轻量按钮（设置 / 主题 / 收起），窄轨里仍是纯图标 */
html.is-android .footer {
  flex: none;
  height: 47px;
  gap: 3px;
  margin: 0;
  padding: 5px 7px 6px;
  border-top: 1px solid var(--and-line);
}

html.is-android .footer .item {
  flex: 1;
  height: 36px;
  min-height: 36px;
  gap: 5px;
  padding: 0;
  border-radius: var(--radius-panel);
  background: transparent;
  color: var(--and-muted);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

html.is-android .footer .item:hover {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

html.is-android .footer .item .icon {
  color: var(--and-icon-ink);
}

html.is-android .footer .item:hover .icon {
  color: var(--and-ink);
}

html.is-android .footer .item.on {
  background: var(--and-accent-soft);
  color: var(--and-accent-ink);
}

html.is-android .footer .item.on .icon {
  color: var(--and-accent);
}

html.is-android .footer .item:last-child {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

html.is-android .footer .item:last-child:hover {
  background: var(--and-accent-soft);
  color: var(--and-accent);
}

html.is-android .footer .item:last-child:hover .icon {
  color: var(--and-accent);
}

html.is-android .foot-label {
  white-space: nowrap;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

html.is-android .mini .footer {
  flex-direction: column;
  gap: 1px;
  height: auto;
  margin: 0 5px 4px;
  padding: 3px 0 0;
  border-top: 1px solid var(--and-line);
}

html.is-android .mini .footer .item {
  flex: none;
  width: 40px;
  height: 34px;
  min-height: 34px;
  margin: 0 auto;
  border-radius: var(--radius-panel);
  background: transparent;
  color: var(--and-icon-ink);
}

html.is-android .mini .footer .item:hover {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

html.is-android .mini .footer .item.on {
  background: var(--and-accent-soft);
  color: var(--and-accent);
}

html.is-android .mini .footer .item:last-child {
  background: transparent;
  color: var(--and-icon-ink);
}

html.is-android .mini .footer .item:last-child:hover {
  background: var(--and-accent-soft);
  color: var(--and-accent);
}
</style>