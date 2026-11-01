/**
 * 自绘标题栏（旧版是 Win32 的 install_frame_hook 补丁，这里靠 Tauri 的
 * `decorations: false` + `data-tauri-drag-region`）。
 *
 * 拖动区只打在最外层的空白条上：按钮上不能再打，否则点按钮会被当成拖窗口。
 */

<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'

const win = getCurrentWindow()
const maximized = ref(false)

async function refresh() {
  maximized.value = await win.isMaximized()
}

onMounted(() => {
  void refresh()
  // 最大化状态会随双击标题栏 / 贴边分屏变化，跟着刷新图标
  void win.onResized(() => void refresh())
})

const minimize = () => void win.minimize()
const toggleMax = () => void win.toggleMaximize()
const close = () => void win.close()
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
      <span class="logo">CR</span>
      <span class="name">CarRe 汽车标准件工具箱</span>
    </div>
    <div class="spacer" data-tauri-drag-region />
    <div class="controls">
      <button class="ctl" title="最小化" @click="minimize">—</button>
      <button class="ctl" :title="maximized ? '还原' : '最大化'" @click="toggleMax">
        {{ maximized ? '❒' : '□' }}
      </button>
      <button class="ctl close" title="关闭" @click="close">✕</button>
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
  background: var(--sidebar-bg);
  border-bottom: 1px solid var(--border);
  padding-left: 10px;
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
  width: 20px;
  height: 20px;
  border-radius: 4px;
  background: var(--accent);
  color: var(--text-on-accent);
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.2px;
}

.name {
  font-size: 12px;
  color: var(--sidebar-fg);
}

.spacer {
  flex: 1;
  height: 100%;
}

.controls {
  display: flex;
  height: 100%;
}

.ctl {
  width: 44px;
  height: 100%;
  border: none;
  border-radius: 0;
  background: transparent;
  color: var(--sidebar-fg);
  font-size: 13px;
  line-height: 1;
}

.ctl:hover {
  background: var(--sidebar-hover);
}

.ctl.close:hover {
  background: var(--danger);
  color: #fff;
}
</style>
