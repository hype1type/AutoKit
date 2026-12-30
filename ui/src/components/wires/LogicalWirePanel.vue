<script setup lang="ts">
/**
 * 显式逻辑导线页（导线模块的「显式逻辑导线」页签）。
 *
 * 和物理导线不同：这里管理的是**项目级**的器件功能端口连接
 * （`deviceId + portId`），不挂在线束下，也不进 BOM。保存仍走
 * `harness_save_logical_wires`，最终校验在后端 `logical_wire_problems`；
 * 本页只把同一套规则提前显示出来，并支持按器件 / 关键字筛选与跳转器件。
 */
import { computed, onMounted, ref, shallowRef, watch } from 'vue'

import {
  harnessLogicalWires,
  harnessPower,
  harnessWires,
  listDevices,
  listHarness,
  loadHarness,
  saveHarnessLogicalWires,
  type DeviceRow,
  type LogicalWireRow
} from '../../api/harness'
import { errorText } from '../../api/ipc'
import { mcpEventMatchesProject, useMcpRefresh } from '../../composables/useMcpRefresh'
import { useAppStore } from '../../stores/app'
import { confirmAction, toastError, toastOk } from '../../ui/feedback'
import {
  filterLogicalWires,
  isBlankLogicalWire,
  logicalDeviceOptions,
  logicalWireIssues,
  logicalWireLabel
} from '../../ui/logicalWires'
import {
  buildPhysicalPathGraph,
  deriveLogicalWirePaths,
  type PhysicalPathGraph,
  type PhysicalPathHarness
} from '../../ui/logicalWirePath'
import LogicalWireCard from './LogicalWireCard.vue'

const app = useAppStore()

const props = defineProps<{
  /** 外部入口（如器件页）带来的器件过滤；由 focusKey 触发重新应用。 */
  focusDeviceId?: string
  focusKey?: number
}>()

const emit = defineEmits<{
  'update:dirty': [value: boolean]
  'update:count': [count: number]
  'open-device': [deviceId: string]
  saved: [wires: LogicalWireRow[]]
}>()

const devices = ref<DeviceRow[]>([])
const draft = ref<LogicalWireRow[]>([])
const pathGraph = shallowRef<PhysicalPathGraph | null>(null)
const loading = ref(true)
const busy = ref(false)
const dirty = ref(false)
const error = ref('')

const query = ref('')
const deviceFilter = ref('')
const onlyIssues = ref(false)

let baseline = ''

function clone(wires: readonly LogicalWireRow[]): LogicalWireRow[] {
  return wires.map((wire) => ({ ...wire }))
}

watch(
  draft,
  () => {
    dirty.value = JSON.stringify(draft.value) !== baseline
  },
  { deep: true }
)

watch(
  dirty,
  (value) => emit('update:dirty', value),
  { immediate: true }
)

watch(
  () => draft.value.length,
  (count) => emit('update:count', count),
  { immediate: true }
)

watch(
  [() => props.focusKey, () => props.focusDeviceId],
  ([, deviceId]) => {
    deviceFilter.value = deviceId ?? ''
    query.value = ''
    onlyIssues.value = false
  },
  { immediate: true }
)

async function load(): Promise<void> {
  loading.value = true
  try {
    const [deviceRows, wires, power] = await Promise.all([
      listDevices(),
      harnessLogicalWires(),
      harnessPower().catch(() => null)
    ])
    // 路径推导只读已保存的物理数据。先保证主数据（器件 / 显式逻辑导线）能显示：
    // 物理侧任何一块读不出来（线束列表、单束、电源主数据）就把整张物理图置空，不拿残缺图硬推
    // 「完整 / 仅逻辑连接」的结论；下次重读会重新拉取。
    let physicalOk = power !== null
    let harnessRows: Awaited<ReturnType<typeof listHarness>> = []
    try {
      harnessRows = await listHarness()
    } catch {
      physicalOk = false
    }
    const loaded = await Promise.all(
      (physicalOk ? harnessRows : []).map(async (row): Promise<PhysicalPathHarness | null> => {
        try {
          const [harness, wireDoc] = await Promise.all([loadHarness(row.id), harnessWires(row.id)])
          return { harness, wires: wireDoc }
        } catch {
          physicalOk = false
          return null
        }
      })
    )
    const harnessInputs = loaded.filter((item): item is PhysicalPathHarness => item !== null)
    devices.value = deviceRows
    pathGraph.value =
      physicalOk && power !== null
        ? buildPhysicalPathGraph({ devices: deviceRows, harnesses: harnessInputs, power })
        : null
    baseline = JSON.stringify(wires)
    draft.value = clone(wires)
    error.value = ''
  } catch (err) {
    error.value = errorText(err)
    toastError(err, '读显式逻辑导线')
  } finally {
    loading.value = false
  }
}

useMcpRefresh(async (event) => {
  const scope = event.scope ?? ''
  if (!['harness', 'device', 'power'].includes(scope)) return
  if (!mcpEventMatchesProject(event, app.projectId)) return
  if (busy.value) return
  if (dirty.value) {
    toastOk('MCP 已修改器件 / 线束 / 电源数据；当前有未保存改动，草稿已保留')
    return
  }
  await load()
  toastOk('MCP 已修改数据，显式逻辑导线已刷新')
})

onMounted(() => void load())

const issues = computed(() => logicalWireIssues(draft.value, devices.value))
const paths = computed(() => {
  const graph = pathGraph.value
  return graph ? deriveLogicalWirePaths(draft.value, graph) : []
})
const problemCount = computed(() => issues.value.reduce((sum, list) => sum + list.length, 0))
const filterOptions = computed(() => logicalDeviceOptions(devices.value, deviceFilter.value))
const filtered = computed(() =>
  filterLogicalWires(draft.value, devices.value, issues.value, {
    query: query.value,
    deviceId: deviceFilter.value,
    onlyIssues: onlyIssues.value
  })
)

const hasFilter = computed(
  () => query.value.trim() !== '' || deviceFilter.value !== '' || onlyIssues.value
)

function clearFilters(): void {
  query.value = ''
  deviceFilter.value = ''
  onlyIssues.value = false
}

function onDeviceFilter(value: unknown): void {
  deviceFilter.value = typeof value === 'string' ? value : ''
}

function addWire(): void {
  draft.value.push({
    id: '',
    code: '',
    fromDevice: '',
    fromPort: '',
    toDevice: '',
    toPort: '',
    remark: ''
  })
  clearFilters()
}

async function removeWire(index: number): Promise<void> {
  const row = draft.value[index]
  if (!row) return
  if (!isBlankLogicalWire(row)) {
    const ok = await confirmAction(`删除逻辑导线「${logicalWireLabel(row, index)}」？`, {
      title: '删除逻辑导线',
      danger: true,
      confirmText: '删除'
    })
    if (!ok) return
  }
  draft.value.splice(index, 1)
}

function patch(index: number, value: Partial<LogicalWireRow>): void {
  const row = draft.value[index]
  if (row) Object.assign(row, value)
}

function jump(deviceId: string): void {
  if (deviceId) emit('open-device', deviceId)
}

function statusOf(
  wire: LogicalWireRow,
  rowIssues: string[]
): { text: string; tone: 'warn' | 'bad' | 'ok' } {
  if (isBlankLogicalWire(wire)) return { text: '待填写', tone: 'warn' }
  if (rowIssues.length) return { text: '校验异常', tone: 'bad' }
  if (dirty.value) return { text: '待保存', tone: 'warn' }
  if (wire.id) return { text: '已用于原理图', tone: 'ok' }
  return { text: '待保存', tone: 'warn' }
}

async function discard(): Promise<void> {
  if (busy.value || !dirty.value) return
  const ok = await confirmAction('放弃未保存的显式逻辑导线改动？', {
    danger: true,
    confirmText: '放弃修改'
  })
  if (!ok) return
  await load()
}

async function save(): Promise<void> {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    const saved = await saveHarnessLogicalWires(clone(draft.value))
    const next = clone(saved)
    baseline = JSON.stringify(next)
    draft.value = next
    dirty.value = false
    toastOk(`显式逻辑导线已保存（${next.length} 条）`)
    emit('saved', next)
  } catch (err) {
    error.value = errorText(err)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="lw-page">
    <header class="lw-head">
      <div class="lw-title">
        <b>显式逻辑导线</b>
        <span class="lw-sub">项目级 · 连器件功能端口 · 保存后进入器件原理图 / A3 图纸 / 泳道</span>
      </div>
      <div class="lw-meta">
        <span class="lw-chip">共 {{ draft.length }} 条</span>
        <span v-if="problemCount" class="lw-chip bad">校验 {{ problemCount }} 处</span>
        <span v-if="dirty" class="lw-chip warn">未保存</span>
      </div>
      <div class="lw-actions">
        <button
          type="button"
          class="ui-btn ui-btn--sm"
          :disabled="busy || !dirty"
          @click="discard"
        >
          放弃修改
        </button>
        <button type="button" class="ui-btn ui-btn--sm" :disabled="busy" @click="addWire">
          + 添加一条
        </button>
        <button
          type="button"
          class="ui-btn ui-btn--sm ui-btn--primary"
          :disabled="busy"
          @click="save"
        >
          {{ busy ? '保存中…' : `保存（${draft.length}）` }}
        </button>
      </div>
    </header>

    <div class="lw-filters">
      <el-input
        v-model="query"
        size="small"
        clearable
        placeholder="搜索编号 / 备注 / 器件 / 端口"
        class="lw-search"
      />
      <el-select
        :model-value="deviceFilter"
        size="small"
        clearable
        filterable
        placeholder="按器件筛选"
        class="lw-device-filter"
        @update:model-value="onDeviceFilter"
      >
        <el-option
          v-for="item in filterOptions"
          :key="item.value"
          :label="item.label"
          :value="item.value"
        />
      </el-select>
      <button
        type="button"
        class="lw-toggle"
        :class="{ on: onlyIssues }"
        :aria-pressed="onlyIssues"
        @click="onlyIssues = !onlyIssues"
      >
        只看异常
      </button>
      <span class="lw-count">显示 {{ filtered.length }} / {{ draft.length }} 条</span>
      <button v-if="hasFilter" type="button" class="lw-link" @click="clearFilters">
        清除筛选
      </button>
    </div>

    <p class="lw-note">
      一条导线 = 起点器件端口 → 终点器件端口；保存时由后端校验两端存在、不自己连自己、不重复连同一对端口。
      这里只维护逻辑连接，不会改动物理线束导线；卡片下方按已保存的物理数据推导中间经过的导线、并接点与配对件。
    </p>

    <p v-if="error" class="lw-error" role="alert">{{ error }}</p>

    <div class="lw-scroll">
      <div v-if="loading" class="lw-empty">正在读取器件、线束与显式逻辑导线…</div>
      <div v-else-if="!draft.length" class="lw-empty">
        还没有显式逻辑导线。点「+ 添加一条」选择起点 / 终点器件端口；保存后器件原理图、A3 图纸与泳道会立即出现连接。
      </div>
      <div v-else-if="!filtered.length" class="lw-empty">
        没有符合筛选条件的导线。
        <button type="button" class="lw-link" @click="clearFilters">清除筛选</button>
      </div>

      <LogicalWireCard
        v-for="item in filtered"
        :key="item.wire.id || `new-${item.index}`"
        :wire="item.wire"
        :index="item.index"
        :issues="item.issues"
        :status="statusOf(item.wire, item.issues)"
        :devices="devices"
        :path="paths[item.index]"
        @patch="patch"
        @remove="removeWire"
        @jump="jump"
      />
    </div>

    <footer class="lw-foot">
      <span>逻辑导线归属整个项目，不挂线束，也不进 BOM。</span>
      <span class="fill" />
      <span>保存前会按后端同一套规则逐行提示，最终以后端校验为准。</span>
    </footer>
  </div>
</template>

<style scoped>
.lw-page {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
}

.lw-head {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  padding: var(--space-4) var(--space-5);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface);
}

.lw-title {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: var(--space-3);
  min-width: 0;
}

.lw-title b {
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.lw-sub {
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}

.lw-meta {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.lw-chip {
  display: inline-flex;
  align-items: center;
  height: var(--control-h-sm);
  padding: 0 var(--space-3);
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.lw-chip.warn {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.lw-chip.bad {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.lw-actions {
  margin-left: auto;
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.lw-filters {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-3);
  padding: var(--space-3) var(--space-5);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.lw-search {
  width: min(300px, 100%);
}

.lw-device-filter {
  width: min(250px, 100%);
}

.lw-toggle {
  height: var(--control-h-sm);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.lw-toggle.on {
  border-color: var(--color-danger);
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.lw-count {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.lw-link {
  border: 0;
  padding: 0;
  background: transparent;
  color: var(--color-accent);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.lw-note {
  flex: 0 0 auto;
  margin: 0;
  padding: var(--space-2) var(--space-5);
  border-bottom: 1px solid var(--color-border-subtle);
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  line-height: 1.6;
}

.lw-error {
  flex: 0 0 auto;
  margin: 0;
  padding: var(--space-3) var(--space-5);
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-danger-soft);
  color: var(--color-danger);
  font-size: var(--font-size-sm);
  line-height: 1.6;
  white-space: pre-wrap;
}

.lw-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: var(--space-4) var(--space-5);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  background: var(--color-bg);
}

.lw-empty {
  padding: var(--space-8) var(--space-5);
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  line-height: 1.7;
  text-align: center;
}

.lw-foot {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-5);
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
}

.lw-foot .fill {
  flex: 1;
}

@media (max-width: 900px) {
  .lw-head,
  .lw-filters,
  .lw-note,
  .lw-error,
  .lw-foot {
    padding-left: var(--space-4);
    padding-right: var(--space-4);
  }

  .lw-actions {
    width: 100%;
    margin-left: 0;
  }

  .lw-foot {
    flex-wrap: wrap;
  }

  .lw-foot .fill {
    display: none;
  }
}
</style>