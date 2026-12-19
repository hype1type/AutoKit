<script setup lang="ts">
/**
 * 线束图**独立窗口**的根组件（和 PDF 取图 / 看大图一个路数：单独一个系统窗口）。
 *
 * 窗口里的页面是新的 JS 上下文：先问后端拿「项目 + 线束 + 标题」，把当前项目
 * 设回 `api/harness.ts`，再挂 `BoardCanvas` 读图。主窗口再点一次「独立窗口」时
 * 后端广播 `carre:board-open`，这里换上下文（项目也跟着换），不另开窗口。
 *
 * 窗口重新获得焦点时重读一次数据：主窗口里改完保存，切回来就能看到新图。
 */
import { defineAsyncComponent, onBeforeUnmount, onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { listen } from '@tauri-apps/api/event'

import { boardWindowContext, type BoardWindowContext } from './api/boardWindow'
import { setHarnessProject } from './api/harness'
import { uiState } from './api/settings'
import { loadDomainColors } from './ui/domainColors'
import { reportError } from './ui/errors'

// 画板（连同绘制层）很大，异步加载：别因为独立窗口的入口把它塞进主 chunk，
// 只有真正开这个窗口时才去取。
const BoardCanvas = defineAsyncComponent(() =>
  import('./components/harness/BoardCanvas.vue').then((m) => m.default)
)

const ctx = ref<BoardWindowContext | null>(null)
/** 重读计数：换线束、窗口重新获得焦点都要让画板重读数据。 */
const reloadKey = ref(0)

function adopt(next: BoardWindowContext): void {
  setHarnessProject(next.project)
  ctx.value = next
  reloadKey.value += 1
}

let unlisten: (() => void) | null = null
let unlistenFocus: (() => void) | null = null

onMounted(async () => {
  // 跟主窗口一个主题（PDF 取图 / 看大图窗口也是这么做的）
  try {
    const ui = await uiState()
    document.documentElement.dataset.theme = ui.themeDark ? 'dark' : ''
    document.documentElement.classList.toggle('dark', ui.themeDark)
    document.documentElement.dataset.scheme = ui.colorScheme || 'blue'
  } catch {
    /* 读不到主题就用默认亮色 */
  }
  // 独立窗口是新 JS 上下文：领域颜色也要自己读一次
  await loadDomainColors().catch(() => undefined)

  try {
    adopt(await boardWindowContext())
  } catch (err) {
    reportError(err, '读取线束图窗口上下文失败')
  }

  // 主窗口又点了一次「独立窗口」：换线束不换窗口
  try {
    unlisten = await listen<BoardWindowContext>('carre:board-open', (event) => adopt(event.payload))
  } catch {
    /* 监听不上就退化成「窗口里显示建窗时那条线束」 */
  }

  try {
    unlistenFocus = await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused && ctx.value !== null) {
        // 切回窗口时顺带重读领域颜色：主窗口刚在设置里改完，不用重开窗口
        void loadDomainColors(true)
          .catch(() => undefined)
          .then(() => {
            if (ctx.value !== null) reloadKey.value += 1
          })
      }
    })
  } catch {
    /* 拿不到窗口焦点事件就不自动重读，不影响看图 */
  }
})

onBeforeUnmount(() => {
  unlisten?.()
  unlistenFocus?.()
})
</script>

<template>
  <div class="board-window">
    <BoardCanvas
      v-if="ctx !== null"
      :harness-id="ctx.harness"
      :title="ctx.title"
      :reload-key="reloadKey"
      standalone
    />
  </div>
</template>

<style scoped>
.board-window {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--color-surface-subtle);
}
</style>