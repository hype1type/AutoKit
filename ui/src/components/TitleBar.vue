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
    <!-- 品牌已收进侧栏顶部，顶栏只留项目切换、拖动提示与窗口控制 -->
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
  background: var(--color-titlebar-bg);
  border-bottom: 1px solid var(--color-sidebar-sep);
  padding-left: 14px;
  user-select: none;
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
  align-items: center;
  gap: 2px;
  height: 100%;
  padding: 6px 6px 6px 0;
}

.ctl {
  width: 34px;
  height: 30px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 8px;
  background: transparent;
  color: var(--color-sidebar-fg);
  opacity: 0.72;
  cursor: pointer;
  transition: background-color var(--transition-fast), color var(--transition-fast), opacity var(--transition-fast);
}

.ctl:hover {
  background: var(--color-sidebar-hover);
  opacity: 1;
}

.ctl:focus-visible {
  outline: 2px solid color-mix(in srgb, var(--color-accent) 40%, transparent);
  outline-offset: -2px;
}

.ctl.close:hover {
  background: var(--color-danger);
  color: var(--color-text-on-accent);
  opacity: 1;
}
</style>
