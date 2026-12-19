<script setup lang="ts">
/**
 * 器件页（电气组）：项目级、跨线束的用电设备管理。
 *
 * 器件不属于某条线束（一个 ECU 的 A/B/C 三个插头可能分属三条线束），所以它不能
 * 塞进线束详情，也不挂在线束清单下面。这一页左边是器件目录，右边是属性 + 它挂接的
 * 全部接插件；接插件点击走 `requestNav` 跳到线束详情并选中它。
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
import ListPane from '../components/common/ListPane.vue'
import DeviceList from '../components/devices/DeviceList.vue'
import DeviceFunctionalPanel from '../components/devices/DeviceFunctionalPanel.vue'
import { useAppStore } from '../stores/app'
import {
  DEVICE_CATEGORIES,
  DEVICE_SYSTEMS,
  deviceToDraft,
  emptyDevice,
  groupConnectors
} from '../ui/deviceList'
import { confirmAction, toastError, toastOk } from '../ui/feedback'
import { impactMessage, needsImpactConfirm } from '../ui/harnessImpact'
import { clearLeaveGuard, setLeaveGuard } from '../ui/leaveGuard'

const app = useAppStore()

const doc = ref<DeviceDoc | null>(null)
const rows = computed(() => doc.value?.devices ?? [])
const problems = computed(() => doc.value?.problems ?? [])
const orphanRows = computed(() => doc.value?.orphans ?? [])
const connectorTotal = computed(() =>
  rows.value.reduce((sum, item) => sum + item.connectors.length, 0)
)

const activeId = ref('')
const draft = ref<DeviceRow>(emptyDevice())
const baseline = ref<DeviceRow>(emptyDevice())
const isNew = ref(false)
const busy = ref(false)

const dirty = computed(() => JSON.stringify(draft.value) !== JSON.stringify(baseline.value))
const canSave = computed(() => !busy.value && dirty.value)
const activeRow = computed(() => rows.value.find((item) => item.id === activeId.value) ?? null)
const connectorGroups = computed(() => groupConnectors(activeRow.value?.connectors ?? []))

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
    await fetchAndSelect(keepId)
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
    const saved = await saveDevice({ ...draft.value, tag, name: draft.value.name.trim() })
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

async function applyNav(): Promise<void> {
  const intent = app.consumeNav('devices')
  if (!intent?.deviceId) return
  const row = rows.value.find((item) => item.id === intent.deviceId)
  if (row) await pick(row)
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
      <ListPane class="list-pane" tool-id="devices" title="器件" :count="rows.length">
        <DeviceList
          :rows="rows"
          :orphans="orphanRows"
          :active-id="activeId"
          @pick="pick"
          @open-connector="openConnector"
        />
      </ListPane>

      <section class="pane detail-pane">
        <template v-if="isNew || activeId">
          <header class="pane-head">
            <span class="pane-title">{{ isNew ? '新增器件' : draft.tag || activeId }}</span>
            <span v-if="draft.name" class="sub-name">{{ draft.name }}</span>
            <span v-if="dirty" class="dirty">未保存</span>
            <span class="fill" />
            <span v-if="!isNew" class="id mono">{{ activeId }}</span>
          </header>

          <div class="detail scroll">
            <div v-if="problems.length" class="problems">
              <b>器件引用有问题：</b>
              <ul>
                <li v-for="(text, index) in problems" :key="index">{{ text }}</li>
              </ul>
            </div>

            <div class="grid">
              <label class="field">
                <span>位号</span>
                <el-input v-model="draft.tag" size="small" placeholder="A1 / K3 / M12" />
              </label>
              <label class="field">
                <span>名称</span>
                <el-input v-model="draft.name" size="small" placeholder="左前门升降器开关" />
              </label>
              <label class="field">
                <span>类别</span>
                <el-select
                  v-model="draft.category"
                  size="small"
                  clearable
                  filterable
                  allow-create
                  default-first-option
                  placeholder="开关 / 电机 / 传感器 / ECU …"
                >
                  <el-option v-for="item in DEVICE_CATEGORIES" :key="item" :label="item" :value="item" />
                </el-select>
              </label>
              <label class="field">
                <span>所属系统</span>
                <el-select
                  v-model="draft.systemTag"
                  size="small"
                  clearable
                  filterable
                  allow-create
                  default-first-option
                  placeholder="电源 / 灯光 / 信号 …"
                >
                  <el-option v-for="item in DEVICE_SYSTEMS" :key="item" :label="item" :value="item" />
                </el-select>
              </label>
              <label class="field">
                <span>安装位置</span>
                <el-input v-model="draft.location" size="small" placeholder="左前门内饰板后侧" />
              </label>
              <label class="field">
                <span>3D 坐标</span>
                <el-input v-model="draft.coord" size="small" placeholder="由 CATIA 宏回填，可空" />
              </label>
              <label class="field wide">
                <span>备注</span>
                <el-input v-model="draft.remark" size="small" type="textarea" :rows="3" />
              </label>
            </div>

            <DeviceFunctionalPanel v-model="draft.functional" />

            <section class="links">
              <header class="sec-head">
                <b>关联接插件</b>
                <span class="note">跨线束</span>
                <span class="fill" />
                <span class="cnt">{{ activeRow?.connectors.length ?? 0 }} 个</span>
              </header>

              <template v-if="connectorGroups.length">
                <div v-for="group in connectorGroups" :key="group.harnessId" class="cg">
                  <div class="cg-head">
                    <span class="code mono">{{ group.harnessCode }}</span>
                    <span class="h">{{ group.rows.length }} 个接插件</span>
                  </div>
                  <button
                    v-for="item in group.rows"
                    :key="item.key"
                    type="button"
                    class="conn"
                    :title="`在线束 ${item.harnessCode} 中选中 ${item.code || item.id}`"
                    @click="openConnector(item)"
                  >
                    <span class="ccode mono">{{ item.code || item.id }}</span>
                    <span class="cname" :class="{ empty: !item.name?.trim() }">
                      {{ item.name?.trim() || '未命名接插件' }}
                    </span>
                    <span class="pill">{{ item.role || '无线' }}</span>
                    <span class="h">{{ item.cavities }} 孔</span>
                    <span class="h model">{{ item.model || '未选型号' }}</span>
                    <span class="fill" />
                    <span class="go">打开 →</span>
                  </button>
                </div>
              </template>
              <p v-else-if="isNew" class="empty">
                先保存器件，再到线束详情的接插件属性里把「所属器件」选成它。
              </p>
              <p v-else class="empty">
                这个器件还没有挂接插件：到线束详情的接插件属性里把「所属器件」选成它。
              </p>
            </section>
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
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  min-height: 32px;
}

.pane-title {
  font-weight: 600;
  font-size: 13px;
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

.detail {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 14px;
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

.grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px 14px;
}

.field {
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-size: 11.5px;
  color: var(--muted);
}

.field.wide {
  grid-column: 1 / -1;
}

.links {
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  overflow: hidden;
}

.sec-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 6px 10px;
  background: var(--toolbar-bg);
  border-bottom: 1px solid var(--border);
  font-size: 12px;
}

.sec-head .note {
  font-size: 11px;
  color: var(--hint-text);
}

.sec-head .cnt {
  font-size: 11px;
  color: var(--muted);
}

.cg {
  padding: 6px 10px 8px;
  border-bottom: 1px solid var(--row-hover);
}

.cg:last-child {
  border-bottom: none;
}

.cg-head {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 2px 0 4px;
  font-size: 11px;
  color: var(--muted);
}

.code {
  font-weight: 600;
  color: var(--text);
}

.conn {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
  padding: 5px 6px;
  border: none;
  border-radius: var(--radius-sm);
  background: transparent;
  color: var(--text);
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}

.conn:hover {
  background: var(--row-hover);
}

.ccode {
  flex: none;
  font-weight: 600;
}

.cname {
  max-width: 180px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cname.empty {
  color: var(--hint-text);
}

.pill {
  flex: none;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--chip-bg, var(--row-hover));
  color: var(--muted);
  font-size: 10px;
  line-height: 17px;
}

.h {
  font-size: 11px;
  color: var(--muted);
  white-space: nowrap;
}

.model {
  max-width: 160px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.go {
  flex: none;
  font-size: 11px;
  color: var(--accent, var(--muted));
}

.empty {
  margin: 0;
  padding: 10px;
  font-size: 12px;
  color: var(--hint-text);
}
</style>