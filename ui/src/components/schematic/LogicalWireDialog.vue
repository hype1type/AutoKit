<script setup lang="ts">
/**
 * 原理图显式逻辑导线管理弹窗。
 *
 * 一条导线 = 起点器件端口 → 终点器件端口；保存走 `harness_save_logical_wires`
 * （后端校验器件 / 端口是否存在、不能自己连自己、不能重复连接同一对端口）。
 * 只画 + 保存，成功后 `saved` 把后端补好 id 的结果交回父页刷新。
 */
import { computed, ref, watch } from 'vue'

import {
  saveHarnessLogicalWires,
  type DeviceRow,
  type LogicalWireRow
} from '../../api/harness'

const props = defineProps<{
  modelValue: boolean
  devices: DeviceRow[]
  wires: LogicalWireRow[]
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  saved: [wires: LogicalWireRow[]]
}>()

const draft = ref<LogicalWireRow[]>([])
const busy = ref(false)
const error = ref('')
/** 弹窗挂到 body 且遮罩 z-index 为 4000，下拉必须显式用 fixed 策略并抬高 z-index。 */
const selectPopperOptions = { strategy: 'fixed' as const }

watch(
  () => props.modelValue,
  (open) => {
    if (!open) return
    error.value = ''
    draft.value = props.wires.map((wire) => ({ ...wire }))
  },
  { immediate: true }
)

const sortedDevices = computed(() =>
  [...props.devices].sort((a, b) => (a.tag || a.id).localeCompare(b.tag || b.id, 'zh-Hans-CN'))
)

function deviceOptions(current: string): Array<{ value: string; label: string }> {
  const out = sortedDevices.value.map((device) => ({
    value: device.id,
    label: `${device.tag || device.id}${device.name ? ` · ${device.name}` : ''}`
  }))
  if (current && !out.some((item) => item.value === current)) {
    out.unshift({ value: current, label: `${current}（已不存在）` })
  }
  return out
}

function portsOf(deviceId: string): Array<{ id: string; name: string; role: string }> {
  const device = props.devices.find((item) => item.id === deviceId)
  return (device?.functional?.ports ?? []).map((port) => ({
    id: port.id,
    name: port.name || port.id,
    role: port.role || ''
  }))
}

function portOptions(deviceId: string, current: string): Array<{ value: string; label: string }> {
  const out = portsOf(deviceId).map((port) => ({
    value: port.id,
    label: `${port.id}${port.name && port.name !== port.id ? ` · ${port.name}` : ''}`
  }))
  if (current && !out.some((item) => item.value === current)) {
    out.unshift({ value: current, label: `${current}（端口不存在）` })
  }
  if (!deviceId) return current ? [{ value: current, label: current }] : []
  return out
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
}

function removeWire(index: number): void {
  draft.value.splice(index, 1)
}

function patch(index: number, patch: Partial<LogicalWireRow>): void {
  const row = draft.value[index]
  if (row) Object.assign(row, patch)
}

function close(): void {
  if (busy.value) return
  emit('update:modelValue', false)
}

async function save(): Promise<void> {
  if (busy.value) return
  busy.value = true
  error.value = ''
  try {
    const saved = await saveHarnessLogicalWires(draft.value.map((wire) => ({ ...wire })))
    emit('saved', saved)
    emit('update:modelValue', false)
  } catch (err) {
    error.value = String(err ?? '保存逻辑导线失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <Teleport to="body">
    <div v-if="modelValue" class="lw-mask" @click.self="close">
      <section class="lw-dialog" role="dialog" aria-label="显式逻辑导线">
        <header class="lw-head">
          <div>
            <h3>显式逻辑导线</h3>
            <p>在器件功能端口之间直接建立原理图连接，例如 电源 B+ → 保险丝 IN、保险丝 OUT → 开关 1。</p>
          </div>
          <button type="button" class="lw-close" :disabled="busy" @click="close">×</button>
        </header>

        <div class="lw-body">
          <div v-if="!draft.length" class="lw-empty">
            还没有显式导线。点「添加一条」选择起点 / 终点器件端口；保存后器件原理图会立即出现「显式导线」连接并把这些端口并网。
          </div>
          <div v-for="(wire, index) in draft" :key="wire.id || `new-${index}`" class="lw-card">
            <div class="lw-card-top">
              <el-input
                v-model="wire.code"
                size="small"
                placeholder="编号，如 W01（留空自动用内部 id）"
                class="lw-code"
              />
              <el-input
                v-model="wire.remark"
                size="small"
                placeholder="备注，如 常电 → 保险丝输入"
                class="lw-remark"
              />
              <button type="button" class="lw-del" title="删除这条导线" @click="removeWire(index)">删除</button>
            </div>
            <div class="lw-pair">
              <div class="lw-end">
                <span class="lw-tag">起点</span>
                <el-select
                  :model-value="wire.fromDevice"
                  size="small"
                  filterable
                  :teleported="true"
                  :popper-options="selectPopperOptions"
                  popper-class="lw-select-popper"
                  placeholder="选择器件"
                  class="lw-device"
                  @update:model-value="(value: string) => patch(index, { fromDevice: value, fromPort: '' })"
                >
                  <el-option
                    v-for="item in deviceOptions(wire.fromDevice)"
                    :key="item.value"
                    :label="item.label"
                    :value="item.value"
                  />
                </el-select>
                <el-select
                  :model-value="wire.fromPort"
                  size="small"
                  filterable
                  :teleported="true"
                  :popper-options="selectPopperOptions"
                  popper-class="lw-select-popper"
                  placeholder="选择端口"
                  class="lw-port"
                  :disabled="!wire.fromDevice"
                  @update:model-value="(value: string) => patch(index, { fromPort: value })"
                >
                  <el-option
                    v-for="item in portOptions(wire.fromDevice, wire.fromPort)"
                    :key="item.value"
                    :label="item.label"
                    :value="item.value"
                  />
                </el-select>
              </div>
              <span class="lw-arrow">→</span>
              <div class="lw-end">
                <span class="lw-tag">终点</span>
                <el-select
                  :model-value="wire.toDevice"
                  size="small"
                  filterable
                  :teleported="true"
                  :popper-options="selectPopperOptions"
                  popper-class="lw-select-popper"
                  placeholder="选择器件"
                  class="lw-device"
                  @update:model-value="(value: string) => patch(index, { toDevice: value, toPort: '' })"
                >
                  <el-option
                    v-for="item in deviceOptions(wire.toDevice)"
                    :key="item.value"
                    :label="item.label"
                    :value="item.value"
                  />
                </el-select>
                <el-select
                  :model-value="wire.toPort"
                  size="small"
                  filterable
                  :teleported="true"
                  :popper-options="selectPopperOptions"
                  popper-class="lw-select-popper"
                  placeholder="选择端口"
                  class="lw-port"
                  :disabled="!wire.toDevice"
                  @update:model-value="(value: string) => patch(index, { toPort: value })"
                >
                  <el-option
                    v-for="item in portOptions(wire.toDevice, wire.toPort)"
                    :key="item.value"
                    :label="item.label"
                    :value="item.value"
                  />
                </el-select>
              </div>
            </div>
          </div>
        </div>

        <footer class="lw-foot">
          <p v-if="error" class="lw-error">{{ error }}</p>
          <span class="fill" />
          <button type="button" class="lw-add" :disabled="busy" @click="addWire">+ 添加一条</button>
          <button type="button" class="lw-cancel" :disabled="busy" @click="close">取消</button>
          <button type="button" class="lw-save" :disabled="busy" @click="save">
            {{ busy ? '保存中…' : `保存并重绘（${draft.length}）` }}
          </button>
        </footer>
      </section>
    </div>
  </Teleport>
</template>

<style scoped>
.lw-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
  background: rgba(15, 23, 42, 0.45);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
}

.lw-dialog {
  width: min(860px, 96vw);
  max-height: 86vh;
  display: flex;
  flex-direction: column;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-lg);
  overflow: hidden;
}

.lw-head {
  display: flex;
  align-items: flex-start;
  gap: 12px;
  padding: 14px 16px 12px;
  border-bottom: 1px solid var(--color-border-subtle);
}

.lw-head h3 {
  margin: 0;
  font-size: 15px;
}

.lw-head p {
  margin: 4px 0 0;
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
  line-height: 1.6;
}

.lw-close {
  margin-left: auto;
  border: none;
  background: transparent;
  color: var(--color-text-secondary);
  font-size: var(--font-size-2xl);
  line-height: 1;
  cursor: pointer;
  padding: 0 4px;
}

.lw-body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px 16px;
  display: flex;
  flex-direction: column;
  gap: 9px;
}

.lw-empty {
  padding: 20px 14px;
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-control);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  line-height: 1.7;
  text-align: center;
}

.lw-card {
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
  padding: 8px 10px 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.lw-card-top {
  display: grid;
  grid-template-columns: 200px minmax(0, 1fr) auto;
  gap: 6px;
  align-items: center;
}

.lw-del {
  height: 24px;
  padding: 0 8px;
  border-radius: var(--radius-control);
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-danger);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.lw-pair {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 18px minmax(0, 1fr);
  gap: 8px;
  align-items: center;
}

.lw-end {
  display: grid;
  grid-template-columns: 32px minmax(0, 1.1fr) minmax(0, 1fr);
  gap: 5px;
  align-items: center;
}

.lw-tag {
  font-size: var(--font-size-2xs);
  color: var(--color-text-secondary);
}

.lw-arrow {
  text-align: center;
  color: var(--color-text-secondary);
  font-size: var(--font-size-lg);
}

.lw-foot {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 16px;
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.lw-foot .fill {
  flex: 1;
}

.lw-error {
  margin: 0;
  color: var(--color-danger);
  font-size: var(--font-size-xs);
  line-height: 1.5;
  max-width: 55%;
  white-space: pre-wrap;
}

.lw-add,
.lw-cancel,
.lw-save {
  height: 28px;
  padding: 0 12px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
  cursor: pointer;
  border: 1px solid var(--color-border);
  background: var(--color-surface);
  color: var(--color-text);
}

.lw-add {
  color: #6d28d9;
  border-color: #c4b5fd;
  background: #f5f3ff;
}

.lw-save {
  border-color: var(--color-accent);
  background: var(--color-accent);
  color: #fff;
}

.lw-add:disabled,
.lw-cancel:disabled,
.lw-save:disabled,
.lw-del:disabled {
  opacity: 0.55;
  cursor: default;
}
</style>

<style>
/* Teleport 到 body 的下拉浮层默认 z-index 从 3000 起，会落在 4000 的弹窗遮罩下面。 */
.lw-select-popper {
  z-index: 5000 !important;
}
</style>