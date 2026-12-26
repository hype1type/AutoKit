<script setup lang="ts">
/**
 * 侧栏全隐藏之后，左边缘那条「把手」。
 *
 * 只在 `sidebarMode === 'hidden'` 时挂载（见 `App.vue`）。平时几乎看不见 ——
 * 鼠标移到屏幕最左侧 8px 才浮出一条竖线和「侧栏」两个字，点一下回到图标档。
 *
 * 为什么不做成一直可见的按钮：全隐藏的目的就是把宽度全给内容（回路图 / 宽表格），
 * 常驻一个按钮等于又把那点宽度还回去了。代价是发现性差，所以：
 *
 * - 全隐藏时状态栏会显示一句提示（见 `App.vue`）；
 * - `Ctrl+\` 也能叫回来；
 * - hover 时给 `title`，鼠标停一下就知道能点。
 *
 * 点一下回到 **`mini`** 而不是 `full`：把手是「先叫出一点」，用户接下来要看什么还
 * 不一定；一下把 190px 全还回去，正画着的图会立刻被挤窄。要全展开再点一次就行。
 *
 * 把手宽 8px 是折中：更窄不好点，更宽会挡住内容最左一列的点击。
 */
import { useAppStore } from '../../stores/app'

const app = useAppStore()

function reveal() {
  void app.setSidebarMode('mini')
}
</script>

<template>
  <div class="handle" title="展开侧栏（Ctrl+\）" @click="reveal">
    <span class="bar" />
    <span class="hint">侧栏</span>
  </div>
</template>

<style scoped>
.handle {
  position: fixed;
  left: 0;
  top: var(--shell-pad);
  bottom: var(--shell-pad);
  width: 8px;
  z-index: 900;
  display: flex;
  align-items: center;
  cursor: pointer;
}

/* 平时完全透明：只有鼠标真的压到边上才出现 */
.bar {
  width: 3px;
  height: 100%;
  background: var(--color-accent);
  opacity: 0;
  transition: opacity var(--transition-fast);
}

.handle:hover .bar {
  opacity: 0.55;
}

.hint {
  position: absolute;
  left: 8px;
  padding: 3px 8px;
  font-size: var(--font-size-xs);
  white-space: nowrap;
  color: var(--color-text);
  background: var(--color-popover);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  box-shadow: var(--shadow-md);
  opacity: 0;
  pointer-events: none;
  transition: opacity var(--transition-fast);
}

.handle:hover .hint {
  opacity: 1;
}

/* Android 平板没有 hover：把手常显并加宽，否则「全隐藏」后触摸屏上找不回来 */
html.is-android .handle {
  width: 40px;
}

html.is-android .bar {
  width: 5px;
  opacity: 0.7;
}

html.is-android .hint {
  left: 40px;
  opacity: 1;
  font-size: var(--font-size-sm);
  padding: 6px 10px;
}
</style>
