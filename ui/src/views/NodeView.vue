<script setup lang="ts">
/**
 * 节点模块（电气组一级入口）。
 *
 * 统一入口、不合并数据：
 * - 拓扑节点：走向树里的分支点 / 过孔 / 固定点，走 `harnessTree` / `saveHarnessTree`；
 * - 并接点：`WireDoc.splices`，走 `saveHarnessSplices`，从导线模块迁到这里；
 * - 接插件节点不在这里编辑，只在线束清单维护；
 * - 搭铁点、图纸「出线口」不进入节点表。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import {
  harnessWires,
  listHarness,
  loadHarness,
  saveHarnessSplices,
  type HarnessDoc,
  type HarnessRow
} from '../api/harness'
import SplicePanel from '../components/harness/SplicePanel.vue'
import NodeTopologyPanel from '../components/nodes/NodeTopologyPanel.vue'
import { useWireTable } from '../composables/useWireTable'
import type { TopologyViewMode } from '../ui/nodeTopologyViews'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'

type NodeTab = 'topology' | 'splices'

const app = useAppStore()

const harnesses = ref<HarnessRow[]>([])
const harnessId = ref('')
const doc = ref<HarnessDoc | null>(null)
const loading = ref(false)
const wireBusy = ref(false)

const tab = ref<NodeTab>('topology')
const topoView = ref<TopologyViewMode>('list')
const topologyDirty = ref(false)
const topoCount = ref(0)
const allowMultiWindow = computed(() => app.capabilities?.multiWindow !== false)
const harnessTitle = computed(() =>
  doc.value ? `${doc.value.code} ${doc.value.name}`.trim() : ''
)

const wires = useWireTable()

const harnessOptions = computed(() =>
  harnesses.value.map((item) => ({
    value: item.id,
    label: [item.code, item.name].filter(Boolean).join(' ').trim() || item.id
  }))
)
const anyDirty = computed(() => topologyDirty.value || wires.dirty.value)
const activeDirty = computed(() => (tab.value === 'topology' ? topologyDirty.value : wires.dirty.value))

let loadSeq = 0

async function loadHarnessList(): Promise<void> {
  try {
    harnesses.value = await listHarness()
  } catch (err) {
    toastError(err, '读线束清单')
  }
}

async function loadHarnessData(id: string): Promise<void> {
  if (!id) return
  const seq = ++loadSeq
  loading.value = true
  try {
    const [next, wireDoc] = await Promise.all([loadHarness(id), harnessWires(id)])
    if (seq !== loadSeq) return
    doc.value = next
    wires.load(wireDoc.wires, wireDoc.splices, wireDoc.stats, wireDoc.history)
  } catch (err) {
    if (seq !== loadSeq) return
    toastError(err, '读线束节点')
    doc.value = null
    wires.load([], [], null, [])
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function pickHarness(value: string | undefined): Promise<void> {
  const id = typeof value === 'string' ? value : ''
  if (!id || id === harnessId.value) return
  if (anyDirty.value) {
    const ok = await confirmAction('当前线束的节点有未保存的改动，切换线束就丢了。继续吗？', {
      danger: true,
      confirmText: '放弃修改'
    })
    if (!ok) return
  }
  harnessId.value = id
  await loadHarnessData(id)
}

async function saveSplices(): Promise<void> {
  if (!harnessId.value || wireBusy.value) return
  wireBusy.value = true
  try {
    const next = await saveHarnessSplices(harnessId.value, wires.splices.value)
    wires.commit(next.wires, next.splices, next.stats, next.history)
    toastOk(`并接点已保存（${next.splices.length} 个）`)
  } catch (err) {
    toastError(err, '保存并接点')
  } finally {
    wireBusy.value = false
  }
}

function openHarnessTool(): void {
  void app.setTool('harness')
}

function openHarnessPins(): void {
  if (!harnessId.value) {
    openHarnessTool()
    return
  }
  void app.requestNav({ tool: 'harness', harnessId: harnessId.value, tab: 'pins' })
}

/**
 * 消费跨页跳转：`tab=splices` 落到并接点，其余落到拓扑节点。
 * 已在节点模块内被再次指向另一条线束时，也先过未保存确认。
 */
async function applyNav(): Promise<void> {
  const intent = app.consumeNav('nodes')
  if (!intent) return
  const wants: NodeTab = intent.tab === 'splices' ? 'splices' : 'topology'
  const targetId = (intent.harnessId ?? '').trim()
  if (
    targetId &&
    targetId !== harnessId.value &&
    harnesses.value.some((item) => item.id === targetId)
  ) {
    if (harnessId.value && anyDirty.value) {
      const ok = await confirmAction('当前线束的节点有未保存的改动，切换线束就丢了。继续吗？', {
        danger: true,
        confirmText: '放弃修改'
      })
      if (!ok) return
    }
    harnessId.value = targetId
    await loadHarnessData(targetId)
  }
  tab.value = wants
  if (wants === 'topology') {
    topoView.value = intent.tab === 'route' || intent.tab === 'tree' ? 'route' : 'list'
  }
}

const leaveGuard = async (): Promise<boolean> => {
  if (!anyDirty.value) return true
  return confirmAction('节点有未保存的改动，离开就丢了。继续吗？', { danger: true })
}

onMounted(async () => {
  setLeaveGuard(leaveGuard)
  await loadHarnessList()
  await applyNav()
  if (!harnessId.value && harnesses.value.length) {
    harnessId.value = harnesses.value[0].id
    await loadHarnessData(harnessId.value)
  }
})

onBeforeUnmount(() => clearLeaveGuard(leaveGuard))

watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'nodes') void applyNav()
  }
)
</script>

<template>
  <div class="node-page">
    <header class="np-head">
      <div class="np-head-main">
        <div class="np-title">
          <h2>节点</h2>
          <p>分支点 / 过孔 / 固定点按走向树管理，并接点按线束压接点管理。</p>
        </div>
        <span class="fill" />
        <span v-if="activeDirty" class="np-chip warn">未保存</span>
        <div class="np-tabs" role="tablist" aria-label="节点类型">
          <button
            type="button"
            role="tab"
            class="np-tab"
            :class="{ active: tab === 'topology' }"
            :aria-selected="tab === 'topology'"
            @click="tab = 'topology'"
          >
            拓扑节点
            <i class="np-badge">{{ topoCount }}</i>
          </button>
          <button
            type="button"
            role="tab"
            class="np-tab"
            :class="{ active: tab === 'splices' }"
            :aria-selected="tab === 'splices'"
            @click="tab = 'splices'"
          >
            并接点
            <i class="np-badge">{{ wires.splices.value.length }}</i>
          </button>
        </div>
      </div>

      <div class="np-toolbar">
        <span class="np-label">线束</span>
        <el-select
          :model-value="harnessId"
          filterable
          size="small"
          placeholder="选择线束"
          class="np-harness-select"
          :disabled="!harnesses.length"
          @update:model-value="pickHarness"
        >
          <el-option
            v-for="item in harnessOptions"
            :key="item.value"
            :label="item.label"
            :value="item.value"
          />
        </el-select>
        <span v-if="doc" class="np-meta">
          {{ doc.connectors.length }} 接插件 · {{ wires.rows.value.length }} 根导线 ·
          {{ wires.splices.value.length }} 个并接点
        </span>
      </div>
    </header>

    <div class="np-body">
      <section class="np-pane" aria-label="节点">
        <template v-if="doc">
          <div v-show="tab === 'topology'" class="np-panel">
            <NodeTopologyPanel
              :harness-id="harnessId"
              :connectors="doc.connectors"
              :view-mode="topoView"
              :allow-multi-window="allowMultiWindow"
              :title="harnessTitle"
              :active="app.activeTool === 'nodes' && tab === 'topology'"
              @update:view-mode="topoView = $event"
              @update:dirty="topologyDirty = $event"
              @update:count="topoCount = $event"
              @open-harness="openHarnessPins"
            />
          </div>

          <div v-show="tab === 'splices'" class="np-panel">
            <SplicePanel
              :splices="wires.splices.value"
              :wires="wires.rows.value"
              :connectors="doc.connectors"
              :dirty="wires.dirty.value"
              :busy="wireBusy"
              @add="wires.addSplice()"
              @remove="wires.removeSplice($event)"
              @dirty="wires.touch()"
              @checkpoint="wires.checkpoint()"
              @save="saveSplices"
            />
          </div>
        </template>

        <div v-else-if="loading" class="np-empty">正在读取线束节点…</div>

        <div v-else class="np-empty">
          <el-empty
            description="还没有线束：先到「线束清单」建立线束与接插件，再回来管理节点。"
            :image-size="72"
          />
          <button type="button" class="ui-btn ui-btn--sm ui-btn--primary" @click="openHarnessTool">
            去线束清单
          </button>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
/* 节点页：Apple HIG 的「分组背景 + 内容卡片 + 胶囊分段控件」。
 * 内容层用不透明表面，只有选中态 / 主操作使用强调色，避免整页堆叠边框。 */
.node-page {
  --node-page-gap: var(--space-3);
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: var(--node-page-gap);
  padding: var(--space-5) var(--space-6);
  background: var(--color-bg);
  box-sizing: border-box;
  font-family: var(--font-ui);
}

.np-head {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  min-width: 0;
  padding: 0;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.np-head-main {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-4);
  padding: var(--space-5) var(--space-6);
}

.np-title {
  min-width: 0;
}

.np-title h2 {
  margin: 0;
  font-size: var(--font-size-2xl);
  font-weight: var(--font-weight-bold);
  line-height: 1.2;
  letter-spacing: -0.01em;
  color: var(--color-text);
}

.np-title p {
  margin: var(--space-2) 0 0;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
  line-height: var(--line-height-ui);
}

.np-head-main .fill {
  flex: 1;
  min-width: var(--space-2);
}

.np-tabs {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 3px;
  background: var(--color-surface-muted);
  border-radius: var(--radius-panel);
}

.np-tab {
  height: var(--control-h-xl);
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  padding: 0 var(--space-5);
  border: 0;
  border-radius: calc(var(--radius-panel) - 3px);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-sm);
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast), color var(--transition-fast), box-shadow var(--transition-fast);
}

.np-tab:hover {
  color: var(--color-text);
}

.np-tab.active {
  background: var(--color-surface);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.np-tab:focus-visible {
  outline: 2px solid var(--color-accent);
  outline-offset: 2px;
}

.np-badge {
  min-width: 20px;
  height: 18px;
  padding: 0 var(--space-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-pill);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  font-style: normal;
  font-variant-numeric: tabular-nums;
}

.np-tab.active .np-badge {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.np-chip {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  height: var(--control-h-lg);
  padding: 0 var(--space-4);
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.np-chip.warn {
  background: var(--color-warning-soft);
  color: var(--color-text);
  border: 1px solid color-mix(in srgb, var(--color-warning) 24%, transparent);
}

.np-chip.warn::before {
  content: '';
  width: 6px;
  height: 6px;
  border-radius: var(--radius-circle);
  background: var(--color-warning);
  flex: 0 0 auto;
}

.np-body {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: stretch;
  gap: var(--space-3);
}

.np-pane {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

.np-toolbar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  padding: var(--space-4) var(--space-6);
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.np-label {
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
}

.np-harness-select {
  width: min(300px, 100%);
}

.np-harness-select :deep(.el-select__wrapper) {
  min-height: var(--control-h-xl);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  box-shadow: 0 0 0 1px var(--color-border-subtle) inset;
}

.np-harness-select :deep(.el-select__wrapper.is-focused) {
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--color-accent) 45%, transparent) inset;
}

.np-meta {
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.np-panel {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.np-empty {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-4);
  padding: var(--space-8);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  text-align: center;
}

@media (max-width: 900px) {
  .node-page {
    padding: var(--space-3) var(--space-4);
    gap: var(--space-3);
  }

  .np-head-main {
    padding: var(--space-4) var(--space-4);
    gap: var(--space-3);
  }

  .np-title p {
    display: none;
  }

  .np-toolbar {
    padding: var(--space-3) var(--space-4);
    gap: var(--space-2);
  }

  .np-harness-select {
    flex: 1 1 200px;
    width: auto;
  }

  .np-meta {
    flex: 1 1 100%;
  }
}

@media (max-width: 560px) {
  .np-head-main {
    align-items: flex-start;
  }

  .np-head-main .fill {
    display: none;
  }

  .np-tabs {
    flex: 1 1 100%;
  }

  .np-tab {
    flex: 1;
    justify-content: center;
  }
}

/* Android 平板：与侧边工具页一致的暖灰画布 + 浮层卡片；触控目标不小于 44px。 */
:global(html.is-android .node-page) {
  padding: 7px 7px 3px 2px;
  gap: var(--and-page-gap, 8px);
  background: transparent;
}

:global(html.is-android .np-head),
:global(html.is-android .np-pane) {
  border-color: var(--and-card-line, var(--color-border-subtle));
  border-radius: var(--radius-and-card, var(--radius-panel));
  box-shadow: var(--and-card-shadow, var(--shadow-sm));
}

:global(html.is-android .np-head-main) {
  padding: 10px 12px;
  gap: 8px;
}

:global(html.is-android .np-title h2) {
  font-size: 20px;
}

:global(html.is-android .np-title p) {
  display: none;
}

:global(html.is-android .np-tab) {
  height: 44px;
  padding: 0 16px;
  font-size: var(--font-size-md);
}

:global(html.is-android .np-toolbar) {
  padding: 8px 12px;
  gap: 8px;
}

:global(html.is-android .np-harness-select .el-select__wrapper) {
  min-height: 44px;
  font-size: var(--font-size-md);
}

@media (prefers-reduced-motion: reduce) {
  .np-tab {
    transition: none;
  }
}
</style>
