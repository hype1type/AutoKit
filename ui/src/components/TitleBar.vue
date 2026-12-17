<script setup lang="ts">
/**
 * 自绘标题栏（Tauri 无边框窗口必需）。
 *
 * 旧版是 Win32 的 install_frame_hook 补丁；这里靠 `decorations: false` +
 * `data-tauri-drag-region`。拖动区只打在外层空白条上：按钮上不能再打，
 * 否则点按钮会被当成拖窗口。
 */
import { onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { Close, FullScreen, Minus } from '@element-plus/icons-vue'

import { useAppStore } from '../stores/app'
import ProjectPicker from './ProjectPicker.vue'

const app = useAppStore()
const win = getCurrentWindow()
const maximized = ref(false)

async function refresh() {
  maximized.value = await win.isMaximized()
}

onMounted(() => {
  void refresh()
  void win.onResized(() => void refresh())
})
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
      <span class="logo">CR</span>
      <span class="name">{{ app.info?.title ?? 'CarRe 汽车标准件工具箱' }}</span>
      <span v-if="app.info" class="ver">v{{ app.info.version }}</span>
    </div>

    <!-- 项目切换器：电气数据按项目隔离，当前在看谁的库要一直在眼前 -->
    <ProjectPicker />

    <div class="spacer" data-tauri-drag-region>
      <span class="tip" data-tauri-drag-region>
        {{ app.topmost ? '已置顶 · Ctrl+T 取消' : 'Ctrl+T 置顶 · Ctrl+, 设置 · F1 快捷键' }}
      </span>
    </div>

    <div class="controls">
      <button class="ctl" title="最小化" @click="win.minimize()">
        <el-icon><Minus /></el-icon>
      </button>
      <button class="ctl" :title="maximized ? '还原' : '最大化'" @click="win.toggleMaximize()">
        <el-icon><FullScreen /></el-icon>
      </button>
      <button class="ctl close" title="关闭" @click="win.close()">
        <el-icon><Close /></el-icon>
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  height: var(--titlebar-h);
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  background: var(--color-sidebar-bg);
  border-bottom: 1px solid var(--color-border);
  padding-left: 12px;
  user-select: none;
}

.brand {
  display: flex;
  align-items: center;
  gap: 8px;
  pointer-events: none;
}

.logo {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: 5px;
  background: linear-gradient(135deg, var(--color-accent), var(--color-accent-deep));
  color: var(--color-text-on-accent);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.3px;
}

.name {
  font-size: 12px;
  font-weight: 600;
  color: var(--color-sidebar-fg);
}

.ver {
  font-size: 10px;
  color: var(--color-text-faint);
}

.spacer {
  flex: 1;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.tip {
  font-size: 11px;
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.controls {
  display: flex;
  height: 100%;
}

.ctl {
  width: 46px;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 0;
  background: transparent;
  color: var(--color-sidebar-fg);
  cursor: pointer;
  transition: background-color var(--transition-fast), color var(--transition-fast);
}

.ctl:hover {
  background: var(--color-sidebar-hover);
}

.ctl:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--color-accent) 40%, transparent);
  outline-offset: -2px;
}

.ctl.close:hover {
  background: var(--color-danger);
  color: var(--color-text-on-accent);
}
</style>
