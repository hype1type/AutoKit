<script setup lang="ts">
/**
 * 走向（结构编辑）**独立窗口**的根组件。
 *
 * 走向编辑器要接插件清单（节点要指过去），窗口里先读一次 `loadHarness`，再挂
 * `TreeEditor`。主窗口再次点「独立窗口」由 `carre:tree-open` 换线束，不另开窗口；
 * 窗口切回焦点时同时重读接插件清单与走向树（主窗口可能刚改完保存）。
 */
import { defineAsyncComponent, onBeforeUnmount, onMounted, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { listen } from '@tauri-apps/api/event'

import { treeWindowContext, type TreeWindowContext } from './api/boardWindow'
import { loadHarness, setHarnessProject, type ConnectorRow } from './api/harness'
import { uiState } from './api/settings'
import { reportError } from './ui/errors'

// 走向编辑器（含结构画布）异步加载，别因独立窗口入口塞进主 chunk。
const TreeEditor = defineAsyncComponent(() =>
  import('./components/harness/TreeEditor.vue').then((m) => m.default)
)

const ctx = ref<TreeWindowContext | null>(null)
const connectors = ref<ConnectorRow[] | null>(null)
/** 换线束 / 再次从主窗口打开：重建编辑器。 */
const sessionKey = ref(0)
/** 窗口重新获得焦点：接插件清单与走向树都重读。 */
const reloadKey = ref(0)
let loadSeq = 0

async function loadConnectors(): Promise<void> {
  const current = ctx.value
  if (current === null) return
  const seq = ++loadSeq
  try {
    const doc = await loadHarness(current.harness)
    if (seq === loadSeq) connectors.value = doc.connectors
  } catch (err) {
    if (seq === loadSeq) connectors.value = []
    reportError(err, '读取走向窗口的接插件失败')
  }
}

function adopt(next: TreeWindowContext): void {
  setHarnessProject(next.project)
  ctx.value = next
  connectors.value = null
  sessionKey.value += 1
  void loadConnectors()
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

  try {
    adopt(await treeWindowContext())
  } catch (err) {
    reportError(err, '读取走向窗口上下文失败')
  }

  try {
    unlisten = await listen<TreeWindowContext>('carre:tree-open', (event) => adopt(event.payload))
  } catch {
    /* 监听不上就退化成「窗口里显示建窗时那条线束」 */
  }

  try {
    unlistenFocus = await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (!focused || ctx.value === null) return
      reloadKey.value += 1
      void loadConnectors()
    })
  } catch {
    /* 拿不到窗口焦点事件就不自动重读，不影响编辑 */
  }
})

onBeforeUnmount(() => {
  unlisten?.()
  unlistenFocus?.()
})
</script>

<template>
  <div class="tree-window">
    <template v-if="ctx !== null">
      <TreeEditor
        v-if="connectors !== null"
        :key="`${ctx.harness}|${sessionKey}`"
        :harness-id="ctx.harness"
        :title="ctx.title"
        :connectors="connectors"
        :reload-key="reloadKey"
        :active="true"
        standalone
      />
      <p v-else class="state">正在读取走向…</p>
    </template>
    <p v-else class="state">正在打开走向窗口…</p>
  </div>
</template>

<style scoped>
.tree-window {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--bg);
}
.tree-window > :first-child {
  flex: 1 1 auto;
  min-height: 0;
}
.state {
  margin: 0;
  padding: 32px 20px;
  color: var(--muted);
  font-size: var(--font-size-md);
}
</style>