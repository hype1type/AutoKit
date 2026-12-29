<script setup lang="ts">
/**
 * 显式逻辑导线单行卡片：编号 / 起点 / 终点 / 备注 / 校验与跳转器件。
 *
 * 纯展示 + 发事件，数据由 `LogicalWirePanel` 持有（草稿只有一份）。
 */
import { computed } from 'vue'

import type { LogicalWireRow } from '../../api/harness'
import {
  isBlankLogicalWire,
  logicalDeviceOptions,
  logicalPortOptions,
  type LogicalDeviceLike
} from '../../ui/logicalWires'
import {
  logicalWirePathSummary,
  type LogicalWirePath
} from '../../ui/logicalWirePath'

const props = defineProps<{
  wire: LogicalWireRow
  index: number
  issues: string[]
  status: { text: string; tone: 'warn' | 'bad' | 'ok' }
  devices: readonly LogicalDeviceLike[]
  /** 按已保存的物理图推导出的实现路径；加载中或未传时不显示。 */
  path?: LogicalWirePath
}>()

const emit = defineEmits<{
  patch: [index: number, value: Partial<LogicalWireRow>]
  remove: [index: number]
  jump: [deviceId: string]
}>()

const knownDeviceIds = computed(() => new Set(props.devices.map((item) => item.id)))
const showPath = computed(() => Boolean(props.path) && !isBlankLogicalWire(props.wire))
const pathSummary = computed(() => (props.path ? logicalWirePathSummary(props.path) : ''))

function onDevice(index: number, side: 'from' | 'to', value: string): void {
  if (side === 'from') {
    emit('patch', index, { fromDevice: value, fromPort: '' })
  } else {
    emit('patch', index, { toDevice: value, toPort: '' })
  }
}
</script>

<template>
  <article class="lw-card" :class="{ bad: issues.length > 0 }">
    <div class="lw-card-top">
      <span class="lw-index">#{{ index + 1 }}</span>
      <el-input
        v-model="wire.code"
        size="small"
        placeholder="编号，如 W01（留空自动用内部 id）"
        class="lw-code"
      />
      <span class="lw-status" :class="status.tone">{{ status.text }}</span>
      <button type="button" class="lw-del" title="删除这条导线" @click="emit('remove', index)">
        删除
      </button>
    </div>

    <div class="lw-pair">
      <div class="lw-end">
        <span class="lw-tag">起点</span>
        <el-select
          :model-value="wire.fromDevice"
          size="small"
          filterable
          placeholder="选择器件"
          class="lw-device"
          @update:model-value="(value: string) => onDevice(index, 'from', value)"
        >
          <el-option
            v-for="option in logicalDeviceOptions(devices, wire.fromDevice)"
            :key="option.value"
            :label="option.label"
            :value="option.value"
          />
        </el-select>
        <el-select
          :model-value="wire.fromPort"
          size="small"
          filterable
          placeholder="选择端口"
          class="lw-port"
          :disabled="!wire.fromDevice"
          @update:model-value="(value: string) => emit('patch', index, { fromPort: value })"
        >
          <el-option
            v-for="option in logicalPortOptions(devices, wire.fromDevice, wire.fromPort)"
            :key="option.value"
            :label="option.label"
            :value="option.value"
          />
        </el-select>
        <button
          type="button"
          class="lw-jump"
          title="打开起点器件"
          :disabled="!knownDeviceIds.has(wire.fromDevice)"
          @click="emit('jump', wire.fromDevice)"
        >
          ↗
        </button>
      </div>

      <span class="lw-arrow" aria-hidden="true">→</span>

      <div class="lw-end">
        <span class="lw-tag">终点</span>
        <el-select
          :model-value="wire.toDevice"
          size="small"
          filterable
          placeholder="选择器件"
          class="lw-device"
          @update:model-value="(value: string) => onDevice(index, 'to', value)"
        >
          <el-option
            v-for="option in logicalDeviceOptions(devices, wire.toDevice)"
            :key="option.value"
            :label="option.label"
            :value="option.value"
          />
        </el-select>
        <el-select
          :model-value="wire.toPort"
          size="small"
          filterable
          placeholder="选择端口"
          class="lw-port"
          :disabled="!wire.toDevice"
          @update:model-value="(value: string) => emit('patch', index, { toPort: value })"
        >
          <el-option
            v-for="option in logicalPortOptions(devices, wire.toDevice, wire.toPort)"
            :key="option.value"
            :label="option.label"
            :value="option.value"
          />
        </el-select>
        <button
          type="button"
          class="lw-jump"
          title="打开终点器件"
          :disabled="!knownDeviceIds.has(wire.toDevice)"
          @click="emit('jump', wire.toDevice)"
        >
          ↗
        </button>
      </div>
    </div>

    <div class="lw-remark-row">
      <el-input
        v-model="wire.remark"
        size="small"
        placeholder="备注，如 常电 → 保险丝输入"
        class="lw-remark"
      />
      <div v-if="issues.length" class="lw-issues">
        <span v-for="(message, at) in issues" :key="at">{{ message }}</span>
      </div>
    </div>

    <div v-if="showPath && path" class="lw-path" :class="path.status">
      <div class="lw-path-head">
        <span class="lw-path-title">物理实现路径</span>
        <span class="lw-path-summary">{{ pathSummary }}</span>
      </div>
      <div v-if="path.steps.length" class="lw-path-chain">
        <template v-for="(step, at) in path.steps" :key="`${step.key}-${at}`">
          <span v-if="at" class="lw-path-arrow" aria-hidden="true">→</span>
          <span class="lw-path-step" :class="`kind-${step.kind}`" :title="step.detail">
            {{ step.label }}
          </span>
        </template>
      </div>
      <ul v-if="path.notes.length" class="lw-path-notes">
        <li v-for="(note, at) in path.notes" :key="at">{{ note }}</li>
      </ul>
    </div>
  </article>
</template>

<style scoped>
.lw-card {
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  box-shadow: var(--shadow-sm);
  padding: var(--space-3) var(--space-4);
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.lw-card.bad {
  border-color: var(--color-danger);
}

.lw-card-top {
  display: grid;
  grid-template-columns: auto minmax(140px, 220px) auto auto;
  gap: var(--space-2);
  align-items: center;
}

.lw-index {
  color: var(--color-text-faint);
  font-size: var(--font-size-xs);
  font-variant-numeric: tabular-nums;
}

.lw-status {
  display: inline-flex;
  align-items: center;
  height: var(--control-h-sm);
  padding: 0 var(--space-3);
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}

.lw-status.ok {
  background: var(--color-success-soft);
  color: var(--color-success);
}

.lw-status.warn {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.lw-status.bad {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.lw-del {
  height: var(--control-h-sm);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-danger);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.lw-pair {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 18px minmax(0, 1fr);
  gap: var(--space-3);
  align-items: center;
}

.lw-end {
  display: grid;
  grid-template-columns: 30px minmax(0, 1.15fr) minmax(0, 1fr) 26px;
  gap: var(--space-1);
  align-items: center;
}

.lw-tag {
  color: var(--color-text-secondary);
  font-size: var(--font-size-2xs);
  white-space: nowrap;
}

.lw-arrow {
  color: var(--color-text-secondary);
  font-size: var(--font-size-lg);
  text-align: center;
}

.lw-jump {
  width: 26px;
  height: var(--control-h-sm);
  padding: 0;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.lw-jump:disabled {
  opacity: 0.4;
  cursor: default;
}

.lw-remark-row {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.lw-remark {
  width: 100%;
}

.lw-issues {
  display: flex;
  flex-direction: column;
  gap: 2px;
  color: var(--color-danger);
  font-size: var(--font-size-xs);
  line-height: 1.5;
}

.lw-path {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding-top: var(--space-2);
  border-top: 1px dashed var(--color-border-subtle);
}

.lw-path-head {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-2);
}

.lw-path-title {
  color: var(--color-text-secondary);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
}

.lw-path-summary {
  display: inline-flex;
  align-items: center;
  min-height: 22px;
  padding: 0 var(--space-2);
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-2xs);
  font-variant-numeric: tabular-nums;
}

.lw-path.complete .lw-path-summary {
  background: var(--color-success-soft);
  color: var(--color-success);
}

.lw-path.partial .lw-path-summary {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.lw-path-chain {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px 6px;
  font-size: var(--font-size-xs);
  line-height: 1.5;
}

.lw-path-arrow {
  color: var(--color-text-faint);
  font-size: var(--font-size-2xs);
}

.lw-path-step {
  max-width: 100%;
  padding: 1px 6px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-pill);
  background: var(--color-surface-subtle);
  color: var(--color-text-secondary);
  overflow-wrap: anywhere;
}

.lw-path-step.kind-port {
  border-color: var(--color-border);
  color: var(--color-text);
  font-weight: var(--font-weight-medium);
}

.lw-path-step.kind-wire {
  background: var(--color-accent-soft);
  border-color: transparent;
  color: var(--color-accent-soft-fg);
}

.lw-path-step.kind-mate {
  background: var(--color-warning-soft);
  border-color: transparent;
  color: var(--color-warning);
}

.lw-path-step.kind-splice,
.lw-path-step.kind-fuse,
.lw-path-step.kind-ground {
  background: var(--color-surface);
  color: var(--color-text);
}

.lw-path-notes {
  margin: 0;
  padding-left: var(--space-4);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  line-height: 1.5;
}

.lw-path.partial .lw-path-notes {
  color: var(--color-warning);
}

@media (max-width: 900px) {
  .lw-pair {
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-1);
  }

  .lw-arrow {
    transform: rotate(90deg);
    justify-self: center;
  }

  .lw-card-top {
    grid-template-columns: auto minmax(0, 1fr) auto;
  }

  .lw-status {
    grid-column: 2 / 3;
    justify-self: start;
  }

  .lw-del {
    grid-column: 3 / 4;
    grid-row: 1;
  }
}
</style>