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
      <div class="np-title">
        <h2>节点</h2>
        <p>分支点 / 过孔 / 固定点按走向树管理，并接点按线束压接点管理。</p>
      </div>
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
      <span class="fill" />
      <span v-if="activeDirty" class="np-chip warn">未保存</span>
    </header>

    <div class="np-body">
      <section class="np-pane" aria-label="节点">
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
.node-page {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  background: var(--color-bg);
  box-sizing: border-box;
}

.np-head {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.np-title {
  min-width: 0;
}

.np-title h2 {
  margin: 0;
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.np-title p {
  margin: 2px 0 0;
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
}

.np-tabs {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding: 2px;
  background: var(--color-surface-muted);
  border-radius: var(--radius-control);
}

.np-tab {
  height: var(--control-h-md);
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  padding: 0 var(--space-4);
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-sm);
  white-space: nowrap;
  cursor: pointer;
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

.np-badge {
  min-width: 18px;
  height: 16px;
  padding: 0 var(--space-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  font-style: normal;
  font-variant-numeric: tabular-nums;
}

.np-tab.active .np-badge {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.np-head .fill {
  flex: 1;
}

.np-chip {
  display: inline-flex;
  align-items: center;
  height: var(--control-h-sm);
  padding: 0 var(--space-3);
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.np-chip.warn {
  background: var(--color-warning-soft);
  color: var(--color-warning);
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
  padding: var(--space-3) var(--space-4);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.np-label {
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.np-harness-select {
  width: min(280px, 100%);
}

.np-meta {
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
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
  gap: var(--space-3);
  padding: var(--space-8);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
}

@media (max-width: 900px) {
  .node-page {
    padding: var(--space-2);
    gap: var(--space-2);
  }

  .np-head {
    padding: var(--space-3);
    gap: var(--space-2);
  }

  .np-title {
    flex: 1 1 100%;
  }

  .np-title p {
    display: none;
  }

  .np-toolbar {
    padding: var(--space-3);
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
</style>
