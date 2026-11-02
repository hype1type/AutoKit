<script setup lang="ts">
/**
 * 侧栏：两个一级目录 + 工具项 + 折叠。
 *
 * 操作对齐旧版 sidebar_nav：
 *  - 点一项切工具；
 *  - **数据页工具项右键菜单**：打开 / 改名… / 导出 JSON… / 导入 JSON… / 删除这一页…
 *    （旧版 page_menu.rs，菜单位置跟鼠标走）
 *  - 折叠后只留图标，鼠标悬停出提示。
 */
import { computed, ref } from 'vue'
import { save as saveDialog, open as openDialog } from '@tauri-apps/plugin-dialog'
import {
  Collection,
  Delete,
  Files,
  Grid,
  Picture,
  Plus,
  Reading,
  Search,
  Setting,
  Top
} from '@element-plus/icons-vue'

import { useAppStore } from '../stores/app'
import { PAGE_PREFIX, bottomTools, toolGroups, type ToolDef } from '../views/registry'
import { deletePage, exportPageJsonFile, importPageFile, renamePage } from '../api/pages'
import NewPageWizard from './pages/NewPageWizard.vue'
import { confirmAction, promptText, toastError, toastOk } from '../ui/feedback'

const app = useAppStore()
const groups = computed(() => toolGroups())
/** 侧栏最下面的全局入口：设置 / 回收站（不再当普通工具混在分组里）。 */
const bottom = computed(() => bottomTools())
const mini = computed(() => app.sidebarMini)

/** 内置工具用 Element Plus 图标，数据页用「页」图标（旧版是页标题首字）。 */
const ICONS: Record<string, unknown> = {
  parser: Reading,
  quicklook: Search,
  catalog: Collection,
  coverage: Picture,
  template: Grid,
  settings: Setting,
  recycle: Delete
}

function iconOf(tool: ToolDef) {
  return ICONS[tool.id] ?? Files
}

// ---- 右键菜单（旧版 page_menu.rs） ----
const menu = ref<{ tool: ToolDef; x: number; y: number } | null>(null)

function onContextMenu(tool: ToolDef, event: MouseEvent) {
  if (!tool.id.startsWith(PAGE_PREFIX)) return
  menu.value = { tool, x: event.clientX, y: event.clientY }
}

function pageNameOf(tool: ToolDef): string {
  return (tool.props?.pageName as string) ?? tool.id.slice(PAGE_PREFIX.length)
}

function closeMenu() {
  menu.value = null
}

async function act(kind: 'open' | 'rename' | 'export' | 'import' | 'delete') {
  const target = menu.value
  menu.value = null
  if (!target) return
  const name = pageNameOf(target.tool)
  if (kind === 'open') {
    app.setTool(target.tool.id)
    return
  }
  if (kind === 'rename') {
    const next = await promptText('新的页面名（同时改文件名）', name, { title: '页面改名' })
    if (!next || next === name) return
    try {
      const landed = await renamePage(name, next)
      await app.loadPageTools()
      app.setTool(`${PAGE_PREFIX}${landed}`)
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
      app.setTool(`${PAGE_PREFIX}${landed}`)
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
    if (app.activeTool === target.tool.id) app.setTool('parser')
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
  <aside class="sidebar" :class="{ mini }" @click="closeMenu">
    <div class="nav scroll">
      <div v-for="group in groups" :key="group.title" class="group">
        <div class="group-title">
          <span v-if="!mini">{{ group.title }}</span>
          <span v-else class="group-dash" />
        </div>
        <el-tooltip
          v-for="tool in group.tools"
          :key="tool.id"
          :content="tool.title"
          placement="right"
          :disabled="!mini"
          :show-after="300"
        >
          <div
            class="item"
            :class="{ active: app.activeTool === tool.id }"
            @click.stop="app.setTool(tool.id)"
            @contextmenu.prevent.stop="onContextMenu(tool, $event)"
          >
            <el-icon class="icon"><component :is="iconOf(tool)" /></el-icon>
            <span v-if="!mini" class="label">{{ tool.title }}</span>
          </div>
        </el-tooltip>
      </div>

      <el-tooltip content="新建工具页" placement="right" :disabled="!mini">
        <div class="item new-page" @click.stop="newToolPage">
          <el-icon class="icon"><Plus /></el-icon>
          <span v-if="!mini" class="label">新建工具页</span>
        </div>
      </el-tooltip>
    </div>

    <div class="footer">
      <el-tooltip
        v-for="tool in bottom"
        :key="tool.id"
        :content="tool.title"
        placement="right"
        :disabled="!mini"
        :show-after="300"
      >
        <div
          class="item"
          :class="{ active: app.activeTool === tool.id }"
          @click.stop="app.setTool(tool.id)"
        >
          <el-icon class="icon"><component :is="iconOf(tool)" /></el-icon>
          <span v-if="!mini" class="label">{{ tool.title }}</span>
        </div>
      </el-tooltip>
      <el-tooltip :content="`窗口置顶（Ctrl+T）· 现在${app.topmost ? '已置顶' : '不置顶'}`" placement="right" :disabled="!mini">
        <div class="item" :class="{ active: app.topmost }" @click.stop="app.toggleTopmost()">
          <el-icon class="icon"><Top /></el-icon>
          <span v-if="!mini" class="label">窗口置顶</span>
        </div>
      </el-tooltip>
      <el-tooltip :content="mini ? '展开侧栏' : '折叠侧栏'" placement="right" :disabled="!mini">
        <div class="item" @click.stop="app.toggleSidebar()">
          <el-icon class="icon"><Grid /></el-icon>
          <span v-if="!mini" class="label">折叠侧栏</span>
        </div>
      </el-tooltip>
    </div>

    <teleport to="body">
      <div v-if="menu" class="ctx-mask" @click="closeMenu" @contextmenu.prevent="closeMenu" />
      <ul v-if="menu" class="ctx" :style="{ left: `${menu.x}px`, top: `${menu.y}px` }">
        <li @click="act('open')">打开</li>
        <li @click="act('rename')">改名…</li>
        <li class="sep" />
        <li @click="act('export')">导出 JSON…</li>
        <li @click="act('import')">导入 JSON…</li>
        <li class="sep" />
        <li class="danger" @click="act('delete')">删除这一页…</li>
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
  background: var(--sidebar-bg);
  border-right: 1px solid var(--border);
  color: var(--sidebar-fg);
  transition: width 0.14s ease;
  min-height: 0;
}

.sidebar.mini {
  width: var(--sidebar-w-mini);
}

.nav {
  flex: 1;
  padding: 8px 8px 4px;
  min-height: 0;
}

.group + .group {
  margin-top: 10px;
}

.group-title {
  padding: 4px 8px;
  font-size: 11px;
  color: var(--sidebar-muted);
  letter-spacing: 0.3px;
  height: 24px;
  display: flex;
  align-items: center;
}

.mini .group-title {
  justify-content: center;
  padding: 4px 0;
}

.group-dash {
  width: 16px;
  height: 1px;
  background: var(--sidebar-sep);
  display: block;
}

.item {
  display: flex;
  align-items: center;
  gap: 9px;
  height: 30px;
  padding: 0 9px;
  margin: 1px 0;
  border-radius: var(--radius-sm);
  color: var(--sidebar-fg);
  font-size: 12.5px;
  cursor: pointer;
  overflow: hidden;
  white-space: nowrap;
}

.item:hover {
  background: var(--sidebar-hover);
}

.item.active {
  background: var(--sidebar-active-bg);
  color: var(--sidebar-active-fg);
  font-weight: 600;
}

.item.active .icon {
  color: var(--accent);
}

.mini .item {
  justify-content: center;
  padding: 0;
  gap: 0;
}

.icon {
  width: 18px;
  flex: none;
  font-size: 15px;
  display: flex;
  justify-content: center;
}

.label {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.new-page {
  margin-top: 4px;
  border: 1px dashed var(--sidebar-sep);
  color: var(--sidebar-muted);
  font-size: 12px;
}

.footer {
  padding: 6px 8px;
  border-top: 1px solid var(--sidebar-sep);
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
  background: var(--el-bg-color-overlay);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  box-shadow: var(--el-box-shadow);
  font-size: 12.5px;
}

.ctx li {
  padding: 6px 10px;
  border-radius: 3px;
  cursor: pointer;
  color: var(--text);
}

.ctx li:hover {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.ctx li.sep {
  height: 1px;
  padding: 0;
  margin: 3px 6px;
  background: var(--border);
  cursor: default;
}

.ctx li.danger {
  color: var(--danger);
}

.ctx li.danger:hover {
  background: var(--card-bg-duplicate);
}
</style>
