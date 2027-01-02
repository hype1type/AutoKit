<script setup lang="ts">
/**
 * 器件页（电气组）：项目级、跨线束的用电设备管理。
 *
 * 方案 A+：左边器件目录，右边按页签组织 —— 概览（就绪卡 / 基本属性 / 符号 /
 * 关联接插件）、引脚与连接（符号映射图 + 绑定明细联动）、功能定义、使用位置。
 * 器件符号优先使用符号库（内置 + 自定义）；绑定 / 解绑仍在线束孔位表里做。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { DArrowLeft, Delete, Refresh } from '@element-plus/icons-vue'

import {
  harnessDeviceDoc,
  harnessImpact,
  harnessPower,
  removeDevice,
  saveDevice,
  type BoxRow,
  type DeviceConnRow,
  type DeviceDoc,
  type DeviceRow,
  type FuseRow,
  type GroundRow,
  type MateRow
} from '../api/harness'
import { listCustomSymbols } from '../api/symbols'
import DeviceFunctionalPanel from '../components/devices/DeviceFunctionalPanel.vue'
import DeviceList from '../components/devices/DeviceList.vue'
import DeviceOverviewPanel from '../components/devices/DeviceOverviewPanel.vue'
import DevicePinsPanel from '../components/devices/DevicePinsPanel.vue'
import DeviceUsagePanel from '../components/devices/DeviceUsagePanel.vue'
import { mcpEventMatchesProject, useMcpRefresh } from '../composables/useMcpRefresh'
import { useAppStore } from '../stores/app'
import { deviceStatusOf, deviceToDraft, emptyDevice } from '../ui/deviceList'
import { nextDeviceTag } from '../ui/deviceFunctional'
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
/** 显式逻辑导线入口：跳到「导线 → 显式逻辑导线」，并带上当前器件过滤。 */
function openLogicalWires(): void {
  void app.requestNav({
    tool: 'wires',
    tab: 'logical',
    deviceId: activeId.value
  })
}
const problems = computed(() => doc.value?.problems ?? [])
const orphanRows = computed(() => doc.value?.orphans ?? [])
const connectorTotal = computed(() =>
  rows.value.reduce((sum, item) => sum + item.connectors.length, 0)
)

const symbols = ref<SymbolDef[]>(BUILTIN_SYMBOLS)
/** 电源分配页的配电盒（`fuseBox` 器件绑定下拉用）。 */
const powerBoxes = ref<BoxRow[]>([])
/** 电源分配页的真实保险丝（`fuse` 器件绑定下拉用）。 */
const powerFuses = ref<FuseRow[]>([])
/** 电源分配页的真实接地点（`ground` 器件绑定下拉用）。 */
const powerGrounds = ref<GroundRow[]>([])
/** boxId → 占用它的器件 id（一只盒最多一台器件绑定）。 */
const boxOwners = computed<Record<string, string>>(() => {
  const out: Record<string, string> = {}
  for (const row of rows.value) {
    const boxId = (row.functional?.boxId ?? '').trim()
    if (boxId) out[boxId] = row.id
  }
  return out
})
/** fuseId → 占用它的器件 id（一条保险丝最多一台保险丝器件绑定）。 */
const fuseOwners = computed<Record<string, string>>(() => {
  const out: Record<string, string> = {}
  for (const row of rows.value) {
    if ((row.functional?.kind ?? '').trim() !== 'fuse') continue
    const fuseId = (row.functional?.fuseId ?? '').trim()
    if (fuseId) out[fuseId] = row.id
  }
  return out
})
/** groundId → 占用它的器件 id（一个接地点最多一台搭铁器件绑定）。 */
const groundOwners = computed<Record<string, string>>(() => {
  const out: Record<string, string> = {}
  for (const row of rows.value) {
    if ((row.functional?.kind ?? '').trim() !== 'ground') continue
    const groundId = (row.functional?.groundId ?? '').trim()
    if (groundId) out[groundId] = row.id
  }
  return out
})

const activeTab = ref<DeviceTab>('overview')
const activeId = ref('')
/** Android：左侧器件目录可收成窄轨，把宽度让给编辑区。桌面端隐藏折叠按钮。 */
const railFolded = ref(false)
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
  pinCounts(buildPinRows(draft.value.functional, activeRow.value?.bindings, activeRow.value?.links))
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
    bindings: [],
    links: []
  }
})
const headStatus = computed(() =>
  deviceStatusOf({
    ...panelDevice.value,
    connectors: activeConnectors.value,
    bindings: activeRow.value?.bindings ?? [],
    links: activeRow.value?.links ?? []
  } as DeviceConnRow)
)
const headStatusIcon = computed(() =>
  headStatus.value.status === 'ok' ? '●' : headStatus.value.status === 'warn' ? '▲' : '⚠'
)
const connectorBadge = computed(() => {
  const list = activeConnectors.value
  if (!list.length) return ''
  const codes = list
    .slice(0, 2)
    .map((item) => item.code || item.id)
    .join(' · ')
  const more = list.length > 2 ? ` +${list.length - 2}` : ''
  const harnesses = [...new Set(list.map((item) => item.harnessCode).filter(Boolean))]
  return harnesses.length ? `${codes}${more} · ${harnesses.slice(0, 2).join(' / ')}` : `${codes}${more}`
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

async function loadPowerRefs(): Promise<void> {
  try {
    const doc = await harnessPower()
    powerBoxes.value = doc.boxes ?? []
    powerFuses.value = (doc.fuses ?? []).map((item) => item.fuse)
    powerGrounds.value = (doc.grounds ?? []).map((item) => item.ground)
  } catch {
    powerBoxes.value = []
    powerFuses.value = []
    powerGrounds.value = []
  }
}

async function refreshFromServer(keepId = activeId.value): Promise<void> {
  busy.value = true
  try {
    await Promise.all([fetchAndSelect(keepId), loadSymbols(), loadPowerRefs()])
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
  tagTouched.value = false
}

async function save(): Promise<void> {
  if (busy.value) return
  const tag =
    draft.value.tag.trim() ||
    nextDeviceTag(
      draft.value.functional?.kind ?? '',
      rows.value.map((item) => item.tag)
    )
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
  const message = warned
    ? `${impactMessage(impact!, '删除器件')}\n\n删掉的器件会进回收站「资料库」（可还原）。`
    : `删除器件「${name}」？\n删掉的器件会进回收站「资料库」（可还原）。`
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
    toastOk('已删除器件，可在回收站「资料库」还原')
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

function openPowerPage(): void {
  void app.requestNav({ tool: 'power' })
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

/** 新建器件时位号随功能类型自动建议；用户手改后不再覆盖；保存空位号时由后端同口径兜底。 */
const tagTouched = ref(false)
let autoTagging = false
watch(
  () => draft.value.tag,
  () => {
    if (!autoTagging && isNew.value) tagTouched.value = true
  },
  { flush: 'sync' }
)
watch(
  () => draft.value.functional?.kind ?? '',
  (kind) => {
    if (!isNew.value || tagTouched.value) return
    autoTagging = true
    draft.value.tag = nextDeviceTag(
      kind,
      rows.value.map((item) => item.tag)
    )
    autoTagging = false
  },
  { flush: 'sync' }
)

const leaveGuard = async (): Promise<boolean> => {
  if (!dirty.value) return true
  return confirmAction('当前器件有未保存的改动，离开就丢了。继续吗？', { danger: true })
}

useMcpRefresh(async (event) => {
  if (event.scope === 'symbol') {
    await loadSymbols()
    return
  }
  if (event.scope !== 'device' || !mcpEventMatchesProject(event, app.projectId)) return
  if (busy.value) return
  if (dirty.value || isNew.value) {
    toastOk('MCP 已修改器件；当前有未保存内容，草稿已保留')
    return
  }
  await refreshFromServer(activeId.value)
  toastOk('MCP 已修改器件，已刷新')
})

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
  <div class="sa" :class="{ 'rail-folded': railFolded }">
    <aside class="sa-rail">
      <template v-if="!railFolded">
        <div class="sa-rail-head">
          <h3>器件</h3>
          <span>{{ rows.length }} 个器件 · {{ connectorTotal }} 个关联接插件</span>
          <button
            type="button"
            class="sa-rail-fold"
            title="收起器件列表"
            aria-label="收起器件列表"
            @click="railFolded = true"
          >
            <el-icon><DArrowLeft /></el-icon>
          </button>
        </div>
        <DeviceList
          :rows="rows"
          :orphans="orphanRows"
          :active-id="activeId"
          @pick="pick"
          @new="startNew"
          @open-connector="openConnector"
        />
      </template>
      <button
        v-else
        type="button"
        class="sa-rail-restore"
        title="展开器件列表"
        aria-label="展开器件列表"
        @click="railFolded = false"
      >
        <span class="sa-rail-arrow">›</span>
        <span class="sa-rail-title">器件</span>
        <span class="sa-rail-count">{{ rows.length }}</span>
      </button>
    </aside>

    <main class="sa-main">
      <template v-if="isNew || activeId">
        <header class="sa-head">
          <div class="sa-head-top">
            <div class="sa-title">
              <span class="tag-big">{{ isNew ? '新器件' : draft.tag || activeId }}</span>
              <h2>{{ draft.name.trim() || '未命名器件' }}</h2>
              <span class="pill" :class="headStatus.status">
                {{ headStatusIcon }} {{ headStatus.text }}
              </span>
              <span v-if="dirty" class="pill warn">未保存</span>
            </div>
            <div class="sa-head-actions">
              <button
                type="button"
                class="btn sm ghost"
                title="在器件功能端口之间建立显式逻辑导线"
                data-act="logical-wires"
                :disabled="busy"
                @click="openLogicalWires"
              >
                显式逻辑导线
              </button>
              <button
                type="button"
                class="btn sm ghost icon-btn"
                title="刷新器件"
                :disabled="busy"
                @click="reload"
              >
                <el-icon><Refresh /></el-icon>
              </button>
              <button
                type="button"
                class="btn sm danger-ghost icon-btn"
                title="删除器件"
                data-act="delete"
                :disabled="busy || isNew || !activeId"
                @click="remove"
              >
                <el-icon><Delete /></el-icon>
                <span class="sr-only">删除</span>
              </button>
              <button type="button" class="btn sm primary" :disabled="!canSave" @click="save">
                保存
              </button>
            </div>
          </div>
          <div class="sa-badges">
            <span>{{ draft.category || '未分类' }}</span>
            <span class="sep">/</span>
            <span>{{ draft.systemTag || '未填系统' }}</span>
            <template v-if="draft.location">
              <span class="sep">·</span>
              <span>{{ draft.location }}</span>
            </template>
            <span v-if="connectorBadge" class="pill accent">{{ connectorBadge }}</span>
            <span v-else-if="(activeRow?.links?.length ?? 0) > 0" class="pill muted">
              {{ activeRow?.links?.length }} 条逻辑连接
            </span>
            <span v-else class="pill muted">未关联接插件（可选）</span>
          </div>
          <nav class="sa-tabs" role="tablist" aria-label="器件详情页签">
            <button
              type="button"
              role="tab"
              class="sa-tab"
              :class="{ active: activeTab === 'overview' }"
              :aria-selected="activeTab === 'overview'"
              @click="activeTab = 'overview'"
            >
              概览
            </button>
            <button
              type="button"
              role="tab"
              class="sa-tab"
              :class="{ active: activeTab === 'pins' }"
              :aria-selected="activeTab === 'pins'"
              @click="activeTab = 'pins'"
            >
              引脚与连接
              <span class="cnt">{{ livePinCounts.bound }}/{{ livePinCounts.total }}</span>
              <span
                v-if="livePinCounts.total > 0 && livePinCounts.unbound > 0"
                class="tab-dot"
                :title="`${livePinCounts.unbound} 个端口未连接`"
              />
            </button>
            <button
              type="button"
              role="tab"
              class="sa-tab"
              :class="{ active: activeTab === 'functional' }"
              :aria-selected="activeTab === 'functional'"
              @click="activeTab = 'functional'"
            >
              功能定义
              <span class="cnt">{{ (draft.functional?.ports ?? []).length }}</span>
            </button>
            <button
              type="button"
              role="tab"
              class="sa-tab"
              :class="{ active: activeTab === 'usage' }"
              :aria-selected="activeTab === 'usage'"
              @click="activeTab = 'usage'"
            >
              使用位置
              <span class="cnt">{{ activeConnectors.length }}</span>
            </button>
          </nav>
        </header>

        <div class="sa-content">
          <div v-if="problems.length && activeTab === 'overview'" class="a-alert danger">
            <b>器件引用有问题：</b>
            <div>
              <div v-for="(text, index) in problems" :key="index">· {{ text }}</div>
            </div>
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

          <DeviceFunctionalPanel
            v-else-if="activeTab === 'functional'"
            v-model="draft.functional"
            :symbol="headResolution.symbol"
            :symbol-label="headResolution.symbol?.name ?? '自动匹配'"
            :device-tag="isNew ? '新器件' : draft.tag || activeId"
            :device-name="draft.name.trim() || '未命名器件'"
            :boxes="powerBoxes"
            :box-owners="boxOwners"
            :fuses="powerFuses"
            :fuse-owners="fuseOwners"
            :grounds="powerGrounds"
            :ground-owners="groundOwners"
            :device-id="draft.id"
            @open-power="openPowerPage"
          />

          <DeviceUsagePanel
            v-else
            :connectors="activeConnectors"
            :is-new="isNew"
            :links="activeRow?.links ?? []"
            @open-connector="openConnector"
            @go-pins="activeTab = 'pins'"
          />
        </div>
      </template>

      <div v-else class="sa-empty-main">
        <p>左边选一台器件，或者点左下角「新增器件」</p>
        <div class="sa-empty-actions">
          <button type="button" class="btn sm" :disabled="busy" @click="reload">刷新</button>
          <button type="button" class="btn sm primary" :disabled="busy" @click="startNew">
            ＋ 新增器件
          </button>
        </div>
      </div>
    </main>
  </div>
</template>

<style scoped>
/* 方案 A+：满幅双栏。视觉值对齐 docs/device-page-demo-a-plus.html，
   颜色全部走应用令牌，深色主题自动跟随。 */
.sa {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 286px minmax(0, 1fr);
  background: var(--color-bg);
  color: var(--color-text);
  font-size: var(--font-size-sm);
}

.sa-rail {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface-subtle);
  border-right: 1px solid var(--color-border-subtle);
}

.sa-rail-head {
  padding: 14px 14px 8px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.sa-rail-head h3 {
  margin: 0;
  font-size: var(--font-size-md);
  font-weight: 650;
}

.sa-rail-head span {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
}

.sa-main {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
}

.sa-head {
  flex: none;
  padding: 13px 18px 0;
  border-bottom: 1px solid var(--color-border-lighter);
}

.sa-head-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px;
}

.sa-title {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex-wrap: wrap;
}

.tag-big {
  font-family: var(--font-mono);
  font-size: 19px;
  font-weight: var(--font-weight-bold);
  color: var(--color-accent-soft-fg);
  line-height: 1.2;
}

.sa-title h2 {
  margin: 0;
  font-size: 16px;
  font-weight: 650;
  letter-spacing: 0.1px;
  line-height: 1.35;
}

.sa-head-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: none;
}

.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: 29px;
  padding: 0 11px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  font-family: inherit;
  cursor: pointer;
  white-space: nowrap;
  transition: background var(--transition-fast), border-color var(--transition-fast), color var(--transition-fast);
}

.btn:hover {
  border-color: var(--color-border);
  color: var(--color-text);
}

.btn.sm {
  height: 25px;
  padding: 0 9px;
  font-size: var(--font-size-sm);
  border-radius: var(--radius-control);
}

.btn.primary {
  border-color: var(--color-accent);
  background: var(--color-accent);
  color: var(--color-text-on-accent);
}

.btn.primary:hover:not(:disabled) {
  border-color: var(--color-accent-deep);
  background: var(--color-accent-deep);
  color: var(--color-text-on-accent);
}

.btn.ghost {
  border-color: transparent;
  background: transparent;
  color: var(--color-text-muted);
}

.btn.ghost:hover {
  border-color: transparent;
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.btn.danger-ghost {
  border-color: transparent;
  background: transparent;
  color: var(--color-text-faint);
}

.btn.danger-ghost:hover:not(:disabled) {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.btn.icon-btn {
  width: 25px;
  padding: 0;
}

.btn:disabled {
  opacity: 0.42;
  cursor: not-allowed;
}

.pill {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 20px;
  padding: 0 7px;
  border: 1px solid transparent;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  line-height: 1;
  white-space: nowrap;
}

.pill.ok {
  background: var(--color-success-soft);
  color: var(--color-success);
  border-color: color-mix(in srgb, var(--color-success) 25%, transparent);
  font-weight: var(--font-weight-semibold);
}

.pill.accent {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  border-color: var(--color-accent-border);
  font-weight: 550;
}

.pill.warn {
  background: var(--color-warning-soft);
  color: var(--color-warning);
  border-color: color-mix(in srgb, var(--color-warning) 25%, transparent);
  font-weight: var(--font-weight-semibold);
}

.pill.issue,
.pill.danger {
  background: var(--color-danger-soft);
  color: var(--color-danger);
  border-color: color-mix(in srgb, var(--color-danger) 25%, transparent);
  font-weight: var(--font-weight-semibold);
}

.sa-badges {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin: 8px 0 10px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.sa-badges .sep {
  color: var(--color-border);
}

.sa-tabs {
  display: flex;
  align-items: center;
  gap: 2px;
  margin-bottom: -1px;
}

.sa-tab {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  padding: 0 12px;
  margin-bottom: -1px;
  border: none;
  border-bottom: 2px solid transparent;
  border-radius: var(--radius-control) var(--radius-control) 0 0;
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
  font-family: inherit;
  cursor: pointer;
  white-space: nowrap;
}

.sa-tab:hover {
  color: var(--color-text);
  background: var(--color-surface-hover);
}

.sa-tab.active {
  color: var(--color-accent-soft-fg);
  font-weight: 650;
  border-bottom-color: var(--color-accent);
}

.sa-tab .cnt {
  padding: 1px 5px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  font-family: var(--font-mono);
}

.sa-tab.active .cnt {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.tab-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--color-warning);
}

.sa-content {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 14px 18px 20px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.a-alert {
  display: flex;
  gap: 8px;
  align-items: flex-start;
  padding: 9px 11px;
  border: 1px solid color-mix(in srgb, var(--color-warning) 28%, transparent);
  border-radius: var(--radius-control);
  background: var(--color-warning-soft);
  color: var(--color-warning);
  font-size: var(--font-size-sm);
  line-height: 1.55;
}

.a-alert.danger {
  border-color: color-mix(in srgb, var(--color-danger) 28%, transparent);
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.a-alert b {
  font-weight: 650;
  white-space: nowrap;
}

.sa-empty-main {
  flex: 1;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 12px;
  color: var(--color-text-faint);
  font-size: var(--font-size-sm);
}

.sa-empty-main p {
  margin: 0;
}

.sa-empty-actions {
  display: flex;
  gap: 6px;
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
}

/* 折叠入口只在 Android 显示，桌面端保持原来的固定左栏。 */
.sa-rail-fold,
.sa-rail-restore {
  display: none;
}

html.is-android .sa {
  grid-template-columns: 248px minmax(0, 1fr);
}

html.is-android .sa.rail-folded {
  grid-template-columns: 44px minmax(0, 1fr);
}

html.is-android .sa-rail-head {
  justify-content: flex-start;
  padding: 10px 8px 8px 12px;
}

html.is-android .sa-rail-head > span {
  margin-left: auto;
}

html.is-android .sa-rail-fold {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  flex: none;
  margin-left: 2px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-size: var(--font-size-md);
  cursor: pointer;
}

html.is-android .sa-rail-restore {
  display: flex;
  flex: 1;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 10px 0;
  border: 0;
  background: transparent;
  color: var(--color-text-muted);
  cursor: pointer;
}

html.is-android .sa-rail-arrow {
  font-size: var(--font-size-xl);
  line-height: 1;
}

html.is-android .sa-rail-title {
  writing-mode: vertical-rl;
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  letter-spacing: 3px;
}

html.is-android .sa-rail-count {
  writing-mode: vertical-rl;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

html.is-android .sa-head {
  padding: 10px 12px 0;
}

html.is-android .sa-head-top {
  flex-wrap: wrap;
  gap: 8px;
}

html.is-android .sa-head-actions {
  flex-wrap: wrap;
  gap: 6px;
}

html.is-android .btn,
html.is-android .btn.sm {
  height: 36px;
  padding: 0 12px;
  font-size: var(--font-size-md);
}

html.is-android .sa-tabs {
  overflow-x: auto;
  scrollbar-width: none;
}

html.is-android .sa-tabs::-webkit-scrollbar {
  display: none;
}

html.is-android .sa-tab {
  height: 42px;
  padding: 0 14px;
  font-size: var(--font-size-md);
}

html.is-android .sa-content {
  padding: 12px;
}
</style>