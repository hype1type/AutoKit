<script setup lang="ts">
/**
 * 器件页（电气组）：项目级、跨线束的用电设备管理。
 *
 * 方案 A+：左边器件目录，右边按页签组织 —— 概览（就绪卡 / 基本属性 / 符号 /
 * 关联接插件）、引脚与连接（符号映射图 + 绑定明细联动）、功能定义、使用位置。
 * 器件符号优先使用符号库（内置 + 自定义）；绑定 / 解绑仍在线束孔位表里做。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { Delete, Plus, Refresh } from '@element-plus/icons-vue'

import {
  harnessDeviceDoc,
  harnessImpact,
  removeDevice,
  saveDevice,
  type DeviceConnRow,
  type DeviceDoc,
  type DeviceRow,
  type MateRow
} from '../api/harness'
import { listCustomSymbols } from '../api/symbols'
import ListPane from '../components/common/ListPane.vue'
import SymbolGlyph from '../components/symbols/SymbolGlyph.vue'
import DeviceFunctionalPanel from '../components/devices/DeviceFunctionalPanel.vue'
import DeviceList from '../components/devices/DeviceList.vue'
import DeviceOverviewPanel from '../components/devices/DeviceOverviewPanel.vue'
import DevicePinsPanel from '../components/devices/DevicePinsPanel.vue'
import DeviceUsagePanel from '../components/devices/DeviceUsagePanel.vue'
import { useAppStore } from '../stores/app'
import { deviceToDraft, emptyDevice } from '../ui/deviceList'
import { buildPinRows, pinCounts } from '../ui/devicePins'
import { resolveDeviceSymbol } from '../ui/deviceSymbols'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { impactMessage, needsImpactConfirm } from '../ui/harnessImpact'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'
import { BUILTIN_SYMBOLS, mergeSymbols, type SymbolDef } from '../ui/symbolLibrary'

type DeviceTab = 'overview' | 'pins' | 'functional' | 'usage'

const app = useAppStore()

const doc = ref<DeviceDoc | null>(null)
const rows = computed(() => doc.value?.devices ?? [])
const problems = computed(() => doc.value?.problems ?? [])
const orphanRows = computed(() => doc.value?.orphans ?? [])
const connectorTotal = computed(() =>
  rows.value.reduce((sum, item) => sum + item.connectors.length, 0)
)

const symbols = ref<SymbolDef[]>(BUILTIN_SYMBOLS)

const activeTab = ref<DeviceTab>('overview')
const activeId = ref('')
const draft = ref<DeviceRow>(emptyDevice())
const baseline = ref<DeviceRow>(emptyDevice())
const isNew = ref(false)
const busy = ref(false)

const dirty = computed(() => JSON.stringify(draft.value) !== JSON.stringify(baseline.value))
const canSave = computed(() => !busy.value && dirty.value)
const activeRow = computed(() => rows.value.find((item) => item.id === activeId.value) ?? null)
const activeConnectors = computed(() => activeRow.value?.connectors ?? [])
const headResolution = computed(() =>
  resolveDeviceSymbol(draft.value.symbolId, draft.value, symbols.value)
)
const livePinCounts = computed(() =>
  pinCounts(buildPinRows(draft.value.functional, activeRow.value?.bindings))
)
/** 新器件还没有保存：给引脚面板一份当前草稿形状的空壳（没有绑定）。 */
const panelDevice = computed<DeviceConnRow>(() => {
  if (activeRow.value) return activeRow.value
  const row = draft.value
  return {
    id: '',
    tag: row.tag,
    name: row.name,
    category: row.category,
    systemTag: row.systemTag,
    location: row.location,
    coord: row.coord,
    functional: row.functional,
    symbolId: row.symbolId,
    remark: row.remark,
    connectors: [],
    bindings: []
  }
})

async function loadSymbols(): Promise<void> {
  try {
    const custom = await listCustomSymbols()
    symbols.value = mergeSymbols(BUILTIN_SYMBOLS, custom)
  } catch {
    symbols.value = BUILTIN_SYMBOLS
  }
}

async function fetchAndSelect(keepId: string): Promise<void> {
  const next = await harnessDeviceDoc()
  doc.value = next
  const target = next.devices.find((item) => item.id === keepId) ?? next.devices[0]
  if (target) {
    isNew.value = false
    activeId.value = target.id
    draft.value = deviceToDraft(target)
    baseline.value = deviceToDraft(target)
  } else {
    isNew.value = false
    activeId.value = ''
    draft.value = emptyDevice()
    baseline.value = emptyDevice()
  }
}

async function refreshFromServer(keepId = activeId.value): Promise<void> {
  busy.value = true
  try {
    await Promise.all([fetchAndSelect(keepId), loadSymbols()])
  } catch (err) {
    toastError(err, '读器件')
  } finally {
    busy.value = false
  }
}

async function reload(): Promise<void> {
  if (busy.value) return
  if (dirty.value && !(await confirmAction('当前器件有未保存的改动，刷新就丢了。继续吗？', { danger: true }))) {
    return
  }
  await refreshFromServer(isNew.value ? '' : activeId.value)
}

async function pick(row: DeviceConnRow): Promise<void> {
  if (!isNew.value && row.id === activeId.value) return
  if (dirty.value && !(await confirmAction('当前器件有未保存的改动，换一台就丢了。继续吗？', { danger: true }))) {
    return
  }
  isNew.value = false
  activeId.value = row.id
  activeTab.value = 'overview'
  draft.value = deviceToDraft(row)
  baseline.value = deviceToDraft(row)
}

async function startNew(): Promise<void> {
  if (busy.value) return
  if (dirty.value && !(await confirmAction('当前器件有未保存的改动，新建会丢掉它。继续吗？', { danger: true }))) {
    return
  }
  isNew.value = true
  activeId.value = ''
  activeTab.value = 'overview'
  draft.value = emptyDevice()
  baseline.value = emptyDevice()
}

async function save(): Promise<void> {
  if (busy.value) return
  const tag = draft.value.tag.trim()
  if (!tag) {
    toastError('器件位号不能空（A1 / K3 / M12）', '保存器件')
    return
  }
  busy.value = true
  try {
    const saved = await saveDevice({
      ...draft.value,
      tag,
      name: draft.value.name.trim(),
      symbolId: draft.value.symbolId ?? ''
    })
    toastOk('已保存器件')
    isNew.value = false
    await fetchAndSelect(saved.id)
  } catch (err) {
    toastError(err, '保存器件')
  } finally {
    busy.value = false
  }
}

async function remove(): Promise<void> {
  if (busy.value || isNew.value || !activeId.value) return
  const target = activeRow.value
  const name = target ? target.tag || target.name || target.id : activeId.value
  const id = activeId.value
  const impact = await harnessImpact('device', id).catch(() => null)
  const warned = needsImpactConfirm(impact)
  const message = warned ? impactMessage(impact!, '删除器件') : `删除器件「${name}」？`
  if (
    !(await confirmAction(message, {
      danger: true,
      confirmText: '删除',
      preformatted: warned
    }))
  ) {
    return
  }
  busy.value = true
  try {
    const list = rows.value
    const at = list.findIndex((item) => item.id === id)
    const nextId = list[at + 1]?.id ?? list[at - 1]?.id ?? ''
    await removeDevice(id)
    toastOk('已删除器件')
    await fetchAndSelect(nextId)
  } catch (err) {
    toastError(err, '删除器件')
  } finally {
    busy.value = false
  }
}

function openConnector(item: MateRow): void {
  void app.requestNav({ tool: 'harness', harnessId: item.harnessId, connector: item.id })
}

function openSymbolLibrary(): void {
  void app.setTool('symbols')
}

async function applyNav(): Promise<void> {
  const intent = app.consumeNav('devices')
  if (!intent?.deviceId) return
  const row = rows.value.find((item) => item.id === intent.deviceId)
  if (row) {
    activeTab.value = 'overview'
    await pick(row)
  }
}

const leaveGuard = async (): Promise<boolean> => {
  if (!dirty.value) return true
  return confirmAction('当前器件有未保存的改动，离开就丢了。继续吗？', { danger: true })
}

onMounted(async () => {
  setLeaveGuard(leaveGuard)
  await refreshFromServer('')
  await applyNav()
})

onBeforeUnmount(() => clearLeaveGuard(leaveGuard))

watch(
  () => app.pendingNav,
  (intent) => {
    if (intent?.tool === 'devices') void applyNav()
  }
)
</script>

<template>
  <div class="view">
    <div class="toolbar">
      <span class="summary">{{ rows.length }} 个器件 · {{ connectorTotal }} 个关联接插件</span>
      <span class="fill" />
      <el-button size="small" :icon="Refresh" :loading="busy" @click="reload">刷新</el-button>
      <el-button size="small" :icon="Plus" :disabled="busy" @click="startNew">新增</el-button>
      <el-button size="small" type="primary" :disabled="!canSave" @click="save">保存</el-button>
      <el-button
        size="small"
        type="danger"
        plain
        :icon="Delete"
        :disabled="busy || isNew || !activeId"
        @click="remove"
      >
        删除
      </el-button>
    </div>

    <div class="body">
      <ListPane
        class="list-pane"
        tool-id="devices"
        title="器件"
        :count="rows.length"
        :note="`${rows.length} 个 · ${connectorTotal} 个关联接插件`"
      >
        <DeviceList
          :rows="rows"
          :orphans="orphanRows"
          :active-id="activeId"
          @pick="pick"
          @new="startNew"
          @open-connector="openConnector"
        />
      </ListPane>

      <section class="pane detail-pane">
        <template v-if="isNew || activeId">
          <header class="pane-head">
            <div class="head-avatar">
              <SymbolGlyph
                v-if="headResolution.symbol"
                :sym="headResolution.symbol"
                :size="22"
                :x="2"
                :y="2"
              />
            </div>
            <div class="head-main">
              <div class="head-line">
                <span class="pane-title mono">{{ isNew ? '新增器件' : draft.tag || activeId }}</span>
                <span v-if="draft.name" class="sub-name">{{ draft.name }}</span>
                <span v-if="dirty" class="dirty">未保存</span>
              </div>
              <div class="head-sub">
                <span>{{ draft.category || '未分类' }}</span>
                <span v-if="draft.systemTag">· {{ draft.systemTag }}</span>
                <span>· {{ activeConnectors.length }} 个接插件</span>
              </div>
            </div>
            <span class="fill" />
            <span v-if="!isNew" class="id mono">{{ activeId }}</span>
          </header>

          <nav class="tabs" role="tablist" aria-label="器件详情页签">
            <button
              type="button"
              role="tab"
              class="tab"
              :class="{ active: activeTab === 'overview' }"
              :aria-selected="activeTab === 'overview'"
              @click="activeTab = 'overview'"
            >
              概览
            </button>
            <button
              type="button"
              role="tab"
              class="tab"
              :class="{ active: activeTab === 'pins' }"
              :aria-selected="activeTab === 'pins'"
              @click="activeTab = 'pins'"
            >
              引脚与连接
              <span class="tab-count">{{ livePinCounts.bound }}/{{ livePinCounts.total }}</span>
              <span
                v-if="livePinCounts.total > 0 && livePinCounts.unbound > 0"
                class="tab-dot"
                :title="`${livePinCounts.unbound} 个端口未绑定`"
              />
            </button>
            <button
              type="button"
              role="tab"
              class="tab"
              :class="{ active: activeTab === 'functional' }"
              :aria-selected="activeTab === 'functional'"
              @click="activeTab = 'functional'"
            >
              功能定义
              <span class="tab-count">{{ (draft.functional?.ports ?? []).length }}</span>
            </button>
            <button
              type="button"
              role="tab"
              class="tab"
              :class="{ active: activeTab === 'usage' }"
              :aria-selected="activeTab === 'usage'"
              @click="activeTab = 'usage'"
            >
              使用位置
              <span class="tab-count">{{ activeConnectors.length }}</span>
            </button>
          </nav>

          <div class="detail scroll">
            <div v-if="problems.length && activeTab === 'overview'" class="problems">
              <b>器件引用有问题：</b>
              <ul>
                <li v-for="(text, index) in problems" :key="index">{{ text }}</li>
              </ul>
            </div>

            <DeviceOverviewPanel
              v-if="activeTab === 'overview'"
              :draft="draft"
              :saved="activeRow"
              :connectors="activeConnectors"
              :symbols="symbols"
              :is-new="isNew"
              @open-library="openSymbolLibrary"
              @open-connector="openConnector"
              @go-pins="activeTab = 'pins'"
              @go-functional="activeTab = 'functional'"
            />

            <DevicePinsPanel
              v-else-if="activeTab === 'pins'"
              :device="panelDevice"
              :functional="draft.functional"
              :connectors="activeConnectors"
              :symbols="symbols"
              :symbol-id="draft.symbolId ?? ''"
              @open-connector="openConnector"
              @go-functional="activeTab = 'functional'"
            />

            <section v-else-if="activeTab === 'functional'" class="panel-block">
              <DeviceFunctionalPanel v-model="draft.functional" />
            </section>

            <DeviceUsagePanel
              v-else
              :connectors="activeConnectors"
              :is-new="isNew"
              @open-connector="openConnector"
              @go-pins="activeTab = 'pins'"
            />
          </div>
        </template>

        <el-empty v-else description="左边选一台器件，或者点右上角「新增」" :image-size="80" />
      </section>
    </div>
  </div>
</template>

<style scoped>
.view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.summary {
  font-size: 12px;
  color: var(--muted);
}

.fill {
  flex: 1;
}

.mono {
  font-family: var(--font-mono);
}

.body {
  flex: 1;
  min-height: 0;
  display: flex;
  gap: 8px;
  padding: 8px;
}

.pane {
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.list-pane {
  width: 286px;
  flex: none;
}

.detail-pane {
  flex: 1;
  min-width: 0;
}

.pane-head {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
  min-height: 32px;
}

.head-avatar {
  flex: none;
  width: 36px;
  height: 36px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  background: var(--color-surface-subtle);
  color: var(--text);
}

.head-main {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.head-line {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.head-sub {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.pane-title {
  font-weight: 650;
  font-size: 14px;
}

.sub-name {
  font-size: 12px;
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.dirty {
  font-size: 11px;
  color: var(--card-title-warn);
  white-space: nowrap;
}

.id {
  font-size: 11px;
  color: var(--hint-text);
}

.tabs {
  display: flex;
  align-items: stretch;
  gap: 2px;
  padding: 0 10px;
  border-bottom: 1px solid var(--border);
  background: var(--panel);
}

.tab {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 7px 10px 6px;
  border: none;
  border-bottom: 2px solid transparent;
  background: transparent;
  color: var(--muted);
  font-size: 12px;
  font-family: inherit;
  cursor: pointer;
  white-space: nowrap;
}

.tab:hover {
  color: var(--text);
}

.tab.active {
  color: var(--accent);
  border-bottom-color: var(--accent);
  font-weight: 650;
}

.tab-count {
  padding: 0 5px;
  border-radius: 999px;
  background: var(--chip-bg, var(--row-hover));
  color: var(--muted);
  font-size: 10px;
  line-height: 16px;
  font-weight: 500;
}

.tab.active .tab-count {
  background: var(--color-accent-soft-subtle);
  color: var(--accent);
}

.tab-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-warning);
}

.detail {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.problems {
  padding: 7px 10px;
  border: 1px solid var(--card-bg-warn);
  border-radius: var(--radius-sm);
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
  font-size: 11.5px;
  line-height: 1.6;
}

.problems ul {
  margin: 3px 0 0;
  padding-left: 18px;
}

.panel-block {
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
  padding: 12px;
}
</style>