<script setup lang="ts">
/**
 * 导线模块（电气组一级入口）。
 *
 * 两个页签对应两套**不同数据模型**，只统一入口，不合并存储：
 * - 物理导线：挂在单条线束下（`WireDoc`），端点是接插件孔位 / 并接点，参与 BOM、
 *   线径与保险丝校核、长度对账和三维走向；原线束清单里的「导线 / 并接点 / 线组」搬到这里。
 * - 显式逻辑导线：项目级（`LogicalWire`），端点是器件功能端口，用于器件原理图、
 *   电气连通模型与 A3 / 泳道逻辑连接，不进 BOM。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import {
  harnessGroups,
  harnessTree,
  harnessWires,
  listHarness,
  loadHarness,
  restoreHarnessWires,
  saveHarnessSplices,
  saveHarnessWires,
  type HarnessDoc,
  type HarnessRow,
  type TreeDoc,
  type WireGroupRow
} from '../api/harness'
import GroupPanel from '../components/harness/GroupPanel.vue'
import SplicePanel from '../components/harness/SplicePanel.vue'
import WireTable from '../components/harness/WireTable.vue'
import LogicalWirePanel from '../components/wires/LogicalWirePanel.vue'
import { usePowerOptions } from '../composables/usePowerOptions'
import { useWireEndpoints } from '../composables/useWireEndpoints'
import { useWireTable } from '../composables/useWireTable'
import { useAppStore } from '../stores/app'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import { isAndroidClient } from '../ui/platform'

type TopTab = 'physical' | 'logical'
type PhysicalTab = 'wires' | 'splices' | 'groups'

const app = useAppStore()
const tablet = isAndroidClient()

const topTab = ref<TopTab>('physical')
const physicalTab = ref<PhysicalTab>('wires')

const harnesses = ref<HarnessRow[]>([])
const harnessId = ref('')
const doc = ref<HarnessDoc | null>(null)
const treeDoc = ref<TreeDoc | null>(null)
const groupRows = ref<WireGroupRow[]>([])
const loading = ref(false)
const wireBusy = ref(false)
/** 导线 / 线组变更后让 GroupPanel 重读成员数。 */
const reloadKey = ref(0)

const logicalDirty = ref(false)
const logicalCount = ref(0)
const logicalFocusDevice = ref('')
const logicalFocusKey = ref(0)

/** 物理导线跨页定位（原理图「去导线修改」等带 `wireId` 跳过来）。 */
const wireFocusId = ref('')
const wireFocusKey = ref(0)

const wires = useWireTable()
const power = usePowerOptions()

const harnessOptions = computed(() =>
  harnesses.value.map((item) => ({
    value: item.id,
    label: [item.code, item.name].filter(Boolean).join(' ').trim() || item.id
  }))
)

const wireView = useWireEndpoints(
  () => doc.value?.connectors ?? [],
  () => doc.value?.pins ?? [],
  () => wires.splices.value,
  () => wires.rows.value,
  () => treeDoc.value,
  () => power.grounds.value
)
const endpointGroupList = wireView.groups
const endpointList = wireView.options
const wireIssues = wireView.issues
const wireRowIssues = wireView.rowIssues
const wireStat = wireView.stats

const anyDirty = computed(() => wires.dirty.value || logicalDirty.value)

let loadSeq = 0

async function loadHarnessList(): Promise<void> {
  try {
    harnesses.value = await listHarness()
  } catch (err) {
    toastError(err, '读线束清单')
  }
}

async function loadWireDoc(id: string): Promise<void> {
  try {
    const next = await harnessWires(id)
    wires.load(next.wires, next.splices, next.stats, next.history)
  } catch (err) {
    toastError(err, '读导线')
  }
}

async function loadGroups(id: string): Promise<void> {
  try {
    groupRows.value = (await harnessGroups(id)).groups
  } catch (err) {
    toastError(err, '读线组')
  }
}

async function loadHarnessData(id: string): Promise<void> {
  const seq = ++loadSeq
  loading.value = true
  try {
    const [next, wireDoc, tree, groupDoc] = await Promise.all([
      loadHarness(id),
      harnessWires(id),
      harnessTree(id).catch(() => null),
      harnessGroups(id).catch(() => null)
    ])
    if (seq !== loadSeq) return
    doc.value = next
    treeDoc.value = tree
    groupRows.value = groupDoc?.groups ?? []
    wires.load(wireDoc.wires, wireDoc.splices, wireDoc.stats, wireDoc.history)
    reloadKey.value += 1
  } catch (err) {
    if (seq !== loadSeq) return
    toastError(err, '读线束导线')
    doc.value = null
    treeDoc.value = null
    groupRows.value = []
    wires.load([], [], null, [])
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

async function pickHarness(value: string | undefined): Promise<void> {
  const id = typeof value === 'string' ? value : ''
  if (!id || id === harnessId.value) return
  if (wires.dirty.value) {
    const ok = await confirmAction('当前线束的导线有未保存的改动，切换线束就丢了。继续吗？', {
      danger: true,
      confirmText: '放弃修改'
    })
    if (!ok) return
  }
  harnessId.value = id
  wireFocusId.value = ''
  await loadHarnessData(id)
}

async function saveWires(): Promise<void> {
  if (!harnessId.value || wireBusy.value) return
  if (wireIssues.value.length) {
    toastError(wireIssues.value[0], `导线有 ${wireIssues.value.length} 处问题`)
    return
  }
  wireBusy.value = true
  try {
    const next = await saveHarnessWires(harnessId.value, wires.rows.value, wires.splices.value)
    wires.commit(next.wires, next.splices, next.stats, next.history)
    reloadKey.value += 1
    toastOk(`导线已保存（${next.wires.length} 根）`)
  } catch (err) {
    toastError(err, '保存导线')
  } finally {
    wireBusy.value = false
  }
}

async function saveSplices(): Promise<void> {
  if (!harnessId.value || wireBusy.value) return
  wireBusy.value = true
  try {
    const next = await saveHarnessSplices(harnessId.value, wires.splices.value)
    if (wires.dirty.value) {
      wires.adoptSplices(next.splices, next.stats, next.history)
    } else {
      wires.commit(next.wires, next.splices, next.stats, next.history)
    }
    reloadKey.value += 1
    toastOk(`并接点已保存（${next.splices.length} 个）`)
  } catch (err) {
    toastError(err, '保存并接点')
  } finally {
    wireBusy.value = false
  }
}

async function restoreWires(stamp: string): Promise<void> {
  if (!harnessId.value || wireBusy.value) return
  const ok = await confirmAction(
    '把导线恢复到这个时间点？当前内容会先存成一份新的历史，不会丢。',
    { danger: true, confirmText: '恢复' }
  )
  if (!ok) return
  wireBusy.value = true
  try {
    const next = await restoreHarnessWires(harnessId.value, stamp)
    wires.commit(next.wires, next.splices, next.stats, next.history)
    reloadKey.value += 1
    toastOk(`已恢复（${next.wires.length} 根）`)
  } catch (err) {
    toastError(err, '恢复导线')
  } finally {
    wireBusy.value = false
  }
}

async function onGroupsSaved(): Promise<void> {
  const id = harnessId.value
  if (!id) return
  await loadGroups(id)
  if (!wires.dirty.value) {
    await loadWireDoc(id)
    return
  }
  const alive = new Set(groupRows.value.map((item) => item.id))
  for (const row of wires.rows.value) {
    if (row.group && !alive.has(row.group)) row.group = ''
  }
  wires.touch()
}

function openDevice(deviceId: string): void {
  if (!deviceId) return
  void app.requestNav({ tool: 'devices', deviceId })
}

function openHarnessTool(): void {
  void app.setTool('harness')
}

/**
 * 消费跨页跳转：`tab=logical` 进入显式逻辑导线（可带 `deviceId` 过滤），
 * 其余页签落到物理导线并选中目标线束；带 `wireId` 时定位并高亮那一根线。
 */
async function applyNav(): Promise<void> {
  const intent = app.consumeNav('wires')
  if (!intent) return
  if (intent.tab === 'logical') {
    topTab.value = 'logical'
    logicalFocusDevice.value = intent.deviceId ?? ''
    logicalFocusKey.value += 1
    return
  }
  if (
    intent.harnessId &&
    intent.harnessId !== harnessId.value &&
    harnesses.value.some((item) => item.id === intent.harnessId)
  ) {
    harnessId.value = intent.harnessId
    await loadHarnessData(intent.harnessId)
  }
  topTab.value = 'physical'
  if (intent.tab === 'wires' || intent.tab === 'splices' || intent.tab === 'groups') {
    physicalTab.value = intent.tab
  }
  const focusWire = (intent.wireId ?? '').trim()
  wireFocusId.value = focusWire
  if (focusWire) wireFocusKey.value += 1
}

const leaveGuard = async (): Promise<boolean> => {
  if (!anyDirty.value) return true
  return confirmAction('导线有未保存的改动，离开就丢了。继续吗？', { danger: true })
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
    if (intent?.tool === 'wires') void applyNav()
  }
)
</script>

<template>
  <div class="wire-page" :class="{ tablet }">
    <header class="wp-head">
      <div class="wp-title">
        <h2>导线</h2>
        <p>物理导线按线束管理，显式逻辑导线按项目连接器件功能端口。</p>
      </div>
      <div class="wp-tabs" role="tablist" aria-label="导线类型">
        <button
          type="button"
          role="tab"
          class="wp-tab"
          :class="{ active: topTab === 'physical' }"
          :aria-selected="topTab === 'physical'"
          @click="topTab = 'physical'"
        >
          物理导线
          <i v-if="harnessId" class="wp-badge">{{ wires.rows.value.length }}</i>
        </button>
        <button
          type="button"
          role="tab"
          class="wp-tab"
          :class="{ active: topTab === 'logical' }"
          :aria-selected="topTab === 'logical'"
          @click="topTab = 'logical'"
        >
          显式逻辑导线
          <i class="wp-badge">{{ logicalCount }}</i>
        </button>
      </div>
      <span class="fill" />
      <span v-if="topTab === 'physical' && wires.dirty.value" class="wp-chip warn">未保存</span>
      <span v-else-if="topTab === 'logical' && logicalDirty" class="wp-chip warn">未保存</span>
    </header>

    <div class="wp-body">
      <section v-show="topTab === 'physical'" class="wp-pane" aria-label="物理导线">
        <div class="wp-toolbar">
          <span class="wp-label">线束</span>
          <el-select
            :model-value="harnessId"
            filterable
            size="small"
            placeholder="选择线束"
            class="wp-harness-select"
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
          <span v-if="doc" class="wp-meta">
            {{ doc.connectors.length }} 接插件 · {{ wires.rows.value.length }} 根导线
          </span>
          <span class="fill" />
          <div class="wp-subtabs" role="tablist" aria-label="物理导线分区">
            <button
              type="button"
              role="tab"
              class="wp-subtab"
              :class="{ active: physicalTab === 'wires' }"
              @click="physicalTab = 'wires'"
            >
              导线
              <i>{{ wires.rows.value.length }}</i>
            </button>
            <button
              type="button"
              role="tab"
              class="wp-subtab"
              :class="{ active: physicalTab === 'splices' }"
              @click="physicalTab = 'splices'"
            >
              并接点
              <i>{{ wires.splices.value.length }}</i>
            </button>
            <button
              type="button"
              role="tab"
              class="wp-subtab"
              :class="{ active: physicalTab === 'groups' }"
              @click="physicalTab = 'groups'"
            >
              线组
              <i>{{ groupRows.length }}</i>
            </button>
          </div>
        </div>

        <template v-if="doc">
          <div v-show="physicalTab === 'wires'" class="wp-panel">
            <WireTable
              :rows="wires.rows.value"
              :splices="wires.splices.value"
              :groups="endpointGroupList"
              :wire-groups="groupRows"
              :options="endpointList"
              :history="wires.history.value"
              :issues="wireIssues"
              :row-issues="wireRowIssues"
              :stats="wireStat"
              :busy="wireBusy"
              :dirty="wires.dirty.value"
              :can-undo="wires.canUndo.value"
              :can-redo="wires.canRedo.value"
              :focus-wire-id="wireFocusId"
              :focus-key="wireFocusKey"
              @checkpoint="wires.checkpoint()"
              @dirty="wires.touch()"
              @add="wires.add()"
              @remove="wires.remove($event)"
              @add-splice="wires.addSplice()"
              @remove-splice="wires.removeSplice($event)"
              @undo="wires.undo()"
              @redo="wires.redo()"
              @save="saveWires"
              @restore="restoreWires"
              @groups="physicalTab = 'groups'"
              @splices="physicalTab = 'splices'"
            />
          </div>

          <div v-show="physicalTab === 'splices'" class="wp-panel">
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

          <div v-show="physicalTab === 'groups'" class="wp-panel">
            <GroupPanel
              :harness-id="doc.id"
              :connectors="doc.connectors"
              :reload-key="reloadKey"
              @saved="onGroupsSaved"
            />
          </div>
        </template>

        <div v-else-if="loading" class="wp-empty">正在读取线束导线…</div>

        <div v-else class="wp-empty">
          <el-empty
            description="还没有线束：先到「线束清单」建立接插件和孔位，再回来录导线。"
            :image-size="72"
          />
          <button type="button" class="ui-btn ui-btn--sm ui-btn--primary" @click="openHarnessTool">
            去线束清单
          </button>
        </div>
      </section>

      <section v-show="topTab === 'logical'" class="wp-pane" aria-label="显式逻辑导线">
        <LogicalWirePanel
          :focus-device-id="logicalFocusDevice"
          :focus-key="logicalFocusKey"
          @update:dirty="logicalDirty = $event"
          @update:count="logicalCount = $event"
          @open-device="openDevice"
        />
      </section>
    </div>
  </div>
</template>

<style scoped>
.wire-page {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  background: var(--color-bg);
  box-sizing: border-box;
}

.wp-head {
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

.wp-title {
  min-width: 0;
}

.wp-title h2 {
  margin: 0;
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.wp-title p {
  margin: 2px 0 0;
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
}

.wp-tabs {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  padding: 2px;
  background: var(--color-surface-muted);
  border-radius: var(--radius-control);
}

.wp-tab {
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

.wp-tab:hover {
  color: var(--color-text);
}

.wp-tab.active {
  background: var(--color-surface);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
  box-shadow: var(--shadow-sm);
}

.wp-badge,
.wp-subtab i {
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

.wp-tab.active .wp-badge {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.wp-head .fill,
.wp-toolbar .fill {
  flex: 1;
}

.wp-chip {
  display: inline-flex;
  align-items: center;
  height: var(--control-h-sm);
  padding: 0 var(--space-3);
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.wp-chip.warn {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.wp-body {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: stretch;
  gap: var(--space-3);
}

.wp-pane {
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

.wp-toolbar {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-4);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.wp-label {
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.wp-harness-select {
  width: min(280px, 100%);
}

.wp-meta {
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.wp-subtabs {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}

.wp-subtab {
  height: var(--control-h-sm);
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  padding: 0 var(--space-3);
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-sm);
  white-space: nowrap;
  cursor: pointer;
}

.wp-subtab:hover {
  background: var(--color-surface);
  color: var(--color-text);
}

.wp-subtab.active {
  border-color: var(--color-border-subtle);
  background: var(--color-surface);
  color: var(--color-text);
  font-weight: var(--font-weight-semibold);
}

.wp-panel {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}

.wp-empty {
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
  .wire-page {
    padding: var(--space-2);
    gap: var(--space-2);
  }

  .wp-head {
    padding: var(--space-3);
    gap: var(--space-2);
  }

  .wp-title {
    flex: 1 1 100%;
  }

  .wp-title p {
    display: none;
  }

  .wp-toolbar {
    padding: var(--space-3);
    gap: var(--space-2);
  }

  .wp-harness-select {
    flex: 1 1 200px;
    width: auto;
  }

  .wp-meta {
    flex: 1 1 100%;
  }

  .wp-subtabs {
    width: 100%;
  }
}
</style>