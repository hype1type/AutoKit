<script setup lang="ts">
/**
 * 原理图**独立窗口**的根组件（和线束图 / PDF 取图 / 看大图一个路数）。
 *
 * 窗口里的页面是新的 JS 上下文：先问后端拿「项目 + 线束 + 标题 + 当前子视图」，
 * 把当前项目设回 `api/harness.ts`，再挂 `SchematicView` 并锁到这条线束。
 * 主窗口再点一次「独立窗口」时后端广播 `carre:schematic-open`，这里换上下文
 * （项目 / 线束 / 模式一起换），不另开窗口。
 *
 * 窗口重新获得焦点时只 +1 `reloadKey` 让视图重读当前数据，不重建组件（缩放与
 * 当前子视图都保留）。
 */
import { computed, defineAsyncComponent, onBeforeUnmount, onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { listen } from '@tauri-apps/api/event'

import {
  schematicWindowContext,
  type SchematicWindowContext,
  type SchematicWindowMode
} from './api/boardWindow'
import { setHarnessProject } from './api/harness'
import { uiState } from './api/settings'
import { loadDomainColors } from './ui/domainColors'
import { reportError } from './ui/errors'

// 原理图工作台很大，异步加载：别因为独立窗口入口把它塞进主 chunk，
// 只有真正开这个窗口时才去取。
const SchematicView = defineAsyncComponent(() =>
  import('./views/SchematicView.vue').then((m) => m.default)
)

const ctx = ref<SchematicWindowContext | null>(null)
/** 换线束 / 换模式 / 再次从主窗口打开：递增后按 key 重建视图（读取新上下文）。 */
const sessionKey = ref(0)
/** 窗口重新获得焦点：只让视图重读当前板块的数据。 */
const reloadKey = ref(0)

function normalizeMode(value: string): SchematicWindowMode {
  if (value === 'device' || value === 'functional' || value === 'lanes' || value === 'wire') return value
  return 'sheet'
}

const initialMode = computed<SchematicWindowMode>(() =>
  ctx.value === null ? 'sheet' : normalizeMode(ctx.value.mode)
)

function adopt(next: SchematicWindowContext): void {
  setHarnessProject(next.project)
  ctx.value = next
  sessionKey.value += 1
}

let unlisten: (() => void) | null = null
let unlistenFocus: (() => void) | null = null

onMounted(async () => {
  try {
    const ui = await uiState()
    document.documentElement.dataset.theme = ui.themeDark ? 'dark' : ''
    document.documentElement.classList.toggle('dark', ui.themeDark)
    document.documentElement.dataset.scheme = ui.colorScheme || 'blue'
  } catch {
    /* 读不到主题就用默认亮色 */
  }
  await loadDomainColors().catch(() => undefined)

  try {
    adopt(await schematicWindowContext())
  } catch (err) {
    reportError(err, '读取原理图窗口上下文失败')
  }

  try {
    unlisten = await listen<SchematicWindowContext>('carre:schematic-open', (event) =>
      adopt(event.payload)
    )
  } catch {
    /* 监听不上就退化成「窗口里显示建窗时那条线束」 */
  }

  try {
    unlistenFocus = await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused && ctx.value !== null) {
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
  <div class="window-root">
    <SchematicView
      v-if="ctx !== null"
      :key="`${ctx.harness}|${initialMode}|${sessionKey}`"
      :initial-harness="ctx.harness"
      :initial-mode="initialMode"
      :reload-key="reloadKey"
      standalone
    />
  </div>
</template>

<style scoped>
.window-root {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--bg);
}
.window-root > :first-child {
  flex: 1 1 auto;
  min-height: 0;
}
</style>