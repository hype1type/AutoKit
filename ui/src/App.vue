<script setup lang="ts">
/**
 * 应用外壳：标题栏 + 侧栏 + 当前工具页 + 状态栏。
 *
 * 这里挂**外壳级快捷键**（旧版 state/keys.rs 的第一层）：
 *   Ctrl+T 置顶 · Ctrl+, 设置 · F1 帮助 · Ctrl+Shift+F 跨库搜索 · Ctrl+\ 侧栏三档。
 * 各工具自己的快捷键在各自视图里用 `useHotkeys` 注册。
 */
import { computed, onMounted, ref } from 'vue'

import DataToolsBench from './components/DataToolsBench.vue'
import FindDialog from './components/FindDialog.vue'
import HelpDialog from './components/HelpDialog.vue'
import JobBar from './components/JobBar.vue'
import ProjectPicker from './components/ProjectPicker.vue'
import ProjectWelcome from './components/ProjectWelcome.vue'
import Sidebar from './components/Sidebar.vue'
import SidebarHandle from './components/sidebar/SidebarHandle.vue'
import TitleBar from './components/TitleBar.vue'
import { useAppStore } from './stores/app'
import { reloadConnectorCodes } from './composables/useConnectorCodes'
import { reloadHarnessCodes } from './composables/useHarnessCodes'
import { useMcpRefresh } from './composables/useMcpRefresh'
import { useReadonlyGuard } from './composables/useReadonlyGuard'
import { reloadTerminalBooks } from './composables/useTerminalBooks'
import { useHotkeys } from './ui/hotkeys'
import { isAndroidClient } from './ui/platform'
import { findTool } from './views/registry'

const app = useAppStore()
useReadonlyGuard()

// 代号册是三套模块级缓存（设置页 / 接插件弹窗 / 孔位表共用）：MCP 改了代号册后
// 必须让缓存失效，否则下次打开弹窗仍读到旧册。
useMcpRefresh((event) => {
  if (event.scope !== 'codebook') return
  void Promise.all([reloadConnectorCodes(), reloadHarnessCodes(), reloadTerminalBooks()])
})
const readOnlyText = computed(() =>
  app.license?.hint === '注册码跟这台机器对不上'
    ? '注册码跟这台机器对不上，当前为只读模式：可以查看、搜索和导出，不能编辑或保存。'
    : '尚未注册，当前为只读模式：可以查看、搜索和导出，不能编辑或保存。'
)
const current = computed(() => findTool(app.activeTool, app.capabilities) ?? null)
const showHelp = ref(false)
const showFind = ref(false)

/**
 * 这一页要用项目、但现在一个都没选 —— 换成引导页。
 *
 * 电气数据按项目分目录存，「没有项目」= 还没有任何一套数据，
 * 这时显示空表格会让人以为数据丢了。
 */
const awaitingProject = computed(() => Boolean(current.value?.needsProject) && !app.projectId)

/**
 * 视图的 key。
 *
 * 电气页把项目也算进去：换项目必须**重挂**（里面缓存的是上一条线束、上一个器件表），
 * 只换数据源不重挂，界面会留着 A 项目的条目去点 B 项目的保存。
 * 数据页 / 工具页不带项目 —— 它们跟项目无关，带上就会在切项目时把草稿一起清掉。
 */
const viewKey = computed(() =>
  current.value?.needsProject ? `${app.activeTool}@${app.projectId}` : app.activeTool
)

/**
 * 页面内容区按设置里的字号缩放。
 *
 * 各页样式基本是固定 px，所以用 zoom 等比缩放整页。Chromium 的 zoom 会缩放元素
 * 内部布局，但外层 100% 宽高仍按容器算 —— 所以只设 zoom，宽度/高度保持 100%
 * 就能正好铺满内容区（反向除 zoom 反而会缩成不到一屏，已在无头 Chrome 验过）。
 */
const viewHostStyle = computed(() => ({ zoom: app.contentZoom }))

/** 侧栏全隐藏了：左边缘留一条把手，状态栏也给一句话，否则就是「侧栏不见了」。 */
const sidebarHidden = computed(() => app.sidebarMode === 'hidden')
/** Android 平板：没有 Ctrl 组合键和 F1，状态栏提示改成触屏能看懂的写法。 */
const android = isAndroidClient()

useHotkeys(() => [
  {
    key: 't',
    ctrl: true,
    inEditable: true,
    handler: () => {
      if (app.capabilities.desktopWindow) void app.toggleTopmost()
    }
  },
  {
    key: 'comma',
    ctrl: true,
    inEditable: true,
    handler: () => app.setTool('settings')
  },
  {
    key: 'f1',
    inEditable: true,
    handler: () => {
      showHelp.value = !showHelp.value
    }
  },
  {
    key: 'f',
    ctrl: true,
    shift: true,
    inEditable: true,
    handler: () => {
      showFind.value = !showFind.value
    }
  },
  {
    // Ctrl+B 已经被「条目栏」占了（`PageView`），侧栏走反斜杠
    key: '\\',
    ctrl: true,
    inEditable: true,
    handler: () => app.toggleSidebar()
  }
])

onMounted(() => void app.boot())
</script>

<template>
  <div
    class="shell"
    :class="{
      'is-readonly': app.readOnly,
      'is-board-full': app.boardFullscreen,
      'sidebar-drawer-open': android && app.sidebarMode === 'full' && !app.boardFullscreen
    }"
  >
    <template v-if="app.booted">
      <!-- 用 v-show 不用 v-if：侧栏的分组布局是组件内状态（从 ui_extra 读回来），
           卸载一次就要重读一次，收起来再展开会先闪一下默认布局 -->
      <Sidebar v-show="!sidebarHidden && !app.boardFullscreen" />
      <div
        v-if="android && app.sidebarMode === 'full' && !app.boardFullscreen"
        class="sidebar-backdrop"
        aria-hidden="true"
        @click="app.setSidebarMode('mini')"
      />
      <SidebarHandle v-if="sidebarHidden && !app.boardFullscreen" />

      <div class="main-col">
        <TitleBar v-if="!android && !app.boardFullscreen" />
        <div v-if="app.readOnly && !app.boardFullscreen" class="ro-banner" role="status">
          <span class="ro-badge">只读</span>
          <span class="ro-text">{{ readOnlyText }}</span>
          <span class="fill" />
          <button type="button" class="ro-link" @click="app.setTool('settings')">
            去「设置 → 注册」
          </button>
        </div>
        <div class="workspace-row">
          <main class="content">
            <div class="view-host" :style="viewHostStyle">
              <template v-if="current">
                <ProjectWelcome v-if="awaitingProject" />
                <component
                  v-else
                  :is="current.component"
                  :key="viewKey"
                  v-bind="current.props ?? {}"
                />
              </template>
              <el-empty v-else description="这个工具还没实现" />
            </div>
          </main>
          <!-- 数据工具台停靠在主内容右侧（方案 B）：标题栏仍在它上面，状态栏仍在它下面 -->
          <DataToolsBench v-if="app.capabilities.dataTools && !app.boardFullscreen" />
        </div>
        <footer v-if="!app.boardFullscreen" class="statusbar" :class="app.statusKind">
          <ProjectPicker v-if="android" variant="status" />
          <span class="text" :title="app.status">{{ app.status }}</span>
          <span class="fill" />
          <span v-if="sidebarHidden" class="tip">{{ android ? '侧栏已隐藏 · 点左侧「侧栏」把手展开' : '侧栏已隐藏 · Ctrl+\\ 展开' }}</span>
          <button v-if="android" type="button" class="tip tip-btn" @click="showHelp = true">帮助</button>
          <span v-else class="tip">F1 快捷键</span>
          <span v-if="app.info" class="tip mono" :title="app.info.dataDir">
            {{ app.info.dataDir }}
          </span>
        </footer>
      </div>

      <!-- 长任务进度（备份 / 还原 / 扫孤儿）挂在外壳上：
           任务跑的时候用户可能已经切到别的页面了 -->
      <JobBar />

      <HelpDialog v-model="showHelp" />
      <FindDialog v-model="showFind" />
    </template>
    <div v-else class="boot-mask" role="status">正在加载…</div>
  </div>
</template>

<style scoped>
.shell {
  display: flex;
  height: 100%;
  padding: var(--shell-pad);
  gap: var(--shell-gap);
  background: var(--color-shell-bg);
  /* Win10 没有系统级窗口圆角：主窗口设为透明窗口，由外壳自己裁出圆角 */
  border-radius: var(--radius-window);
  overflow: hidden;
}

/* 画板全屏：外壳去掉边距与卡片边框，只留当前画板铺满整屏 */
.shell.is-board-full {
  padding: 0;
  gap: 0;
  border-radius: 0;
}

.shell.is-board-full .main-col {
  border: 0;
  border-radius: 0;
  box-shadow: none;
}

/* Android 平板：内容区铺满屏幕，不再套桌面悬浮窗口的外边距和圆角。
   左侧常驻窄轨是悬浮玻璃胶囊：shell 留出暖灰底，抽屉打开时用 padding-left
   保持主区位置不变（不再因为抽屉 fixed 而整页重排）。 */
html.is-android .shell {
  padding: 0;
  gap: 5px;
  background: var(--color-and-shell-bg, #f2f0ec);
  border-radius: 0;
}

html.is-android[data-theme='dark'] .shell {
  background: var(--color-and-shell-bg, #1a1815);
}

html.is-android .shell.sidebar-drawer-open {
  padding-left: 64px;
}

html.is-android .shell.is-board-full {
  padding: 0;
  gap: 0;
}

html.is-android .main-col {
  border: 0;
  border-radius: 0;
  box-shadow: none;
}

/* 只做点击层（收起抽屉），不再整屏盖一层灰色蒙层。 */
.sidebar-backdrop {
  position: fixed;
  inset: 0;
  z-index: 1300;
  background: transparent;
}

/* 冷启动等后端 AppState 就绪时的占位：避免工具页抢跑调用带 State 的命令 */
.boot-mask {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  color: var(--color-text-muted, #8a8a8a);
  font-size: var(--font-size-md);
}

/* 右侧主卡片：标题栏 / 内容 / 状态栏收在同一张圆角卡片里，
   和左边独立的侧栏卡片并排悬浮在外壳底色上。 */
.main-col {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-shell-border);
  border-radius: var(--radius-card);
  box-shadow: var(--shadow-sidebar);
}

/* 内容区 + 右侧数据工具台并排；工具台展开时压主内容，不遮标题栏/状态栏 */
.workspace-row {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  overflow: hidden;
}

.content {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
}

/* 字号缩放层：只由 zoom 缩放内部字号，自身仍铺满内容区 */
.view-host {
  position: absolute;
  top: 0;
  left: 0;
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  transform-origin: 0 0;
}

/* 离线注册只读提示条：内容区顶部一条，切页时一直在 */
.ro-banner {
  flex: none;
  display: flex;
  align-items: center;
  gap: var(--space-3);
  min-height: 30px;
  padding: var(--space-1) var(--space-5);
  font-size: var(--font-size-sm);
  color: var(--color-warning);
  background: var(--color-warning-soft);
  border-bottom: 1px solid color-mix(in srgb, var(--color-warning) 30%, transparent);
}

.ro-badge {
  flex: none;
  padding: 1px 6px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  letter-spacing: 0.4px;
  color: var(--color-text-on-accent);
  background: var(--color-warning);
}

.ro-text {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.ro-link {
  flex: none;
  border: 1px solid color-mix(in srgb, var(--color-warning) 45%, transparent);
  background: var(--color-surface);
  color: var(--color-warning);
  border-radius: var(--radius-control);
  padding: 2px 9px;
  font-size: var(--font-size-sm);
  cursor: pointer;
}

.ro-link:hover {
  border-color: var(--color-warning);
}

.statusbar {
  height: var(--statusbar-h);
  flex: none;
  display: flex;
  align-items: center;
  gap: var(--space-5);
  padding: 0 var(--space-5);
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  background: var(--color-statusbar-bg);
  border-top: 1px solid var(--color-sidebar-sep);
}

.statusbar.ok .text {
  color: var(--color-spec-ok);
}

.statusbar.error .text {
  color: var(--color-danger);
}

.text {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  max-width: 70%;
}

.tip {
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  max-width: 45%;
}

/* Android 状态栏上的「帮助」：没有 F1 键，改成一个可点的入口 */
.tip-btn {
  border: none;
  background: transparent;
  padding: 2px 4px;
  font: inherit;
  cursor: pointer;
}

/* Android 平板：项目切换入口并入状态栏左侧，38px 顶栏整条去掉；
   状态文字与提示各自可收缩，项目胶囊始终完整显示。 */
html.is-android .statusbar {
  gap: 8px;
  padding: 0 10px;
}

html.is-android .statusbar .text {
  flex: 0 1 auto;
  min-width: 0;
  max-width: none;
}

html.is-android .statusbar .tip-btn {
  flex: none;
}

.fill {
  flex: 1;
}
</style>
