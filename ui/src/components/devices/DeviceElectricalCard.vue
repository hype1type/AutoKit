<script setup lang="ts">
/**
 * 器件概览的「电气信息」卡片：展示由现有绑定关系自动推导的
 * 供电方式 / 功率电流 / 接地位置 / 通信协议，并带上基本信息里的安装位置。
 */
import { computed } from 'vue'

import type { DeviceElectricalInfo, DeviceFunctional } from '../../api/harness'
import { buildElectricalCells } from '../../ui/deviceElectrical'
import CalcDeviceBadge from '../power/CalcDeviceBadge.vue'

const props = defineProps<{
  info: DeviceElectricalInfo | null
  location: string
  ready: boolean
  functional?: DeviceFunctional
}>()

const cells = computed(() => buildElectricalCells(props.info, props.location, props.ready))
</script>

<template>
  <section class="section-card electrical-card">
    <div class="section-head">
      <b>电气信息</b>
      <span class="note">由端口绑定 · 逻辑连接 · 保险丝 · 接地点 · 信号名自动推导</span>
      <span class="push">
        <CalcDeviceBadge
          :fuse-id="functional?.fuseId"
          :box-id="functional?.boxId"
          :ground-id="functional?.groundId"
        />
        <span class="pill accent">自动</span>
      </span>
    </div>
    <div class="rows">
      <div v-for="cell in cells" :key="cell.key" class="row" :class="cell.tone">
        <span class="label">{{ cell.label }}</span>
        <div class="body">
          <div class="head">
            <span class="value" :title="cell.value">{{ cell.value }}</span>
            <span class="hint" :title="cell.hint">{{ cell.hint }}</span>
          </div>
          <div v-for="(line, index) in cell.lines" :key="index" class="line" :title="line">
            {{ line }}
          </div>
        </div>
      </div>
    </div>
    <div v-if="info && info.notes.length" class="notes">
      <div v-for="(note, index) in info.notes" :key="index">{{ note }}</div>
    </div>
  </section>
</template>

<style scoped>
.section-card {
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  overflow: hidden;
}

.section-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 9px 12px;
  border-bottom: 1px solid var(--color-border-lighter);
  background: var(--color-surface-subtle);
  font-size: var(--font-size-sm);
}

.section-head b {
  font-weight: 650;
}

.section-head .note {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.section-head .push {
  margin-left: auto;
}

.pill {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border: 1px solid transparent;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  line-height: 1;
  white-space: nowrap;
}

.pill.accent {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  border-color: var(--color-accent-border);
  font-weight: 550;
}

.rows {
  display: flex;
  flex-direction: column;
}

.row {
  display: grid;
  grid-template-columns: 82px minmax(0, 1fr);
  gap: 10px;
  padding: 9px 12px;
  border-top: 1px solid var(--color-border-lighter);
}

.row:first-child {
  border-top: none;
}

.label {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
}

.body {
  min-width: 0;
}

.head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 6px 8px;
}

.value {
  font-size: var(--font-size-md);
  font-weight: 650;
  color: var(--color-text);
  overflow-wrap: anywhere;
}

.row.muted .value {
  color: var(--color-text-muted);
  font-weight: 550;
}

.row.warn .value {
  color: var(--color-warning);
}

.hint {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.line {
  margin-top: 3px;
  font-size: var(--font-size-xs);
  line-height: 1.5;
  color: var(--color-text-secondary);
  overflow-wrap: anywhere;
}

.notes {
  padding: 8px 12px;
  border-top: 1px solid var(--color-border-lighter);
  background: var(--color-warning-soft);
  color: var(--color-warning);
  font-size: var(--font-size-xs);
  line-height: 1.55;
}
</style>