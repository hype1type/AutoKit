<script setup lang="ts">
/** 编号查询结果的结构化展示：编号分段色块 + 字段分组 + 规格核对标签。 */
import { computed } from 'vue'

import {
  isMonoField,
  isMutedValue,
  isStrongField,
  specStatusClass,
  type QuickGroup,
  type QuickSegment
} from '../../ui/quickLook'

const props = defineProps<{
  segments: QuickSegment[]
  groups: QuickGroup[]
}>()

const columns = computed(() => {
  const left = props.groups.filter((g) => g.col === 'left')
  const right = props.groups.filter((g) => g.col === 'right')
  return [left, right].filter((col) => col.length > 0)
})
</script>

<template>
  <div v-if="segments.length > 0" class="breakdown">
    <div class="breakdown-head">
      <span class="breakdown-title">编号结构</span>
      <span class="hint">按解析字段着色标注</span>
    </div>
    <div class="segments">
      <div v-for="(seg, index) in segments" :key="index" class="segment" :class="`seg-${seg.tone}`">
        <span class="seg-text">{{ seg.text }}</span>
        <span class="seg-cap">{{ seg.label }}</span>
      </div>
    </div>
  </div>

  <div class="groups" :class="{ single: columns.length === 1 }">
    <div v-for="(column, colIndex) in columns" :key="colIndex" class="col-stack">
      <section v-for="group in column" :key="group.title" class="field-group">
        <div class="group-head">
          <span class="group-title">{{ group.title }}</span>
          <span class="group-count">{{ group.items.length }} 项</span>
        </div>
        <div class="group-body">
          <div
            v-for="item in group.items"
            :key="item.label"
            class="kv"
            :class="[
              { wide: item.wide },
              item.label === '⚠ 告警' ? 'row-alert' : item.label === '✗ 错误' ? 'row-error' : ''
            ]"
          >
            <span class="kv-label">{{ item.label }}</span>
            <span v-if="item.label === '规格核对'" class="spec-badge" :class="specStatusClass(item.value)">
              {{ item.value }}
            </span>
            <span v-else-if="item.value === ''" class="kv-value muted">—</span>
            <span
              v-else
              class="kv-value"
              :class="{
                muted: isMutedValue(item.value),
                mono: isMonoField(item.label),
                strong: isStrongField(item.label)
              }"
            >
              {{ item.value }}
            </span>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.breakdown {
  padding: 14px 18px 4px;
}

.breakdown-head {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: 8px;
}

.breakdown-title {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
}

.segments {
  display: flex;
  align-items: stretch;
  gap: 4px;
  flex-wrap: wrap;
}

.segment {
  flex: 1 1 auto;
  min-width: 82px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 2px;
  padding: 7px 10px 6px;
  border-radius: var(--radius-control);
  background: var(--seg-bg);
  border: 1px solid var(--seg-bd);
  color: var(--seg-fg);
}

.segment .seg-text {
  font-family: var(--font-mono);
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-bold);
  line-height: 1.25;
}

.segment .seg-cap {
  font-size: var(--font-size-2xs);
  line-height: 1.2;
  opacity: 0.82;
  white-space: nowrap;
}

.seg-blue {
  --seg-bg: var(--tag-tone-0-bg);
  --seg-fg: var(--tag-tone-0-fg);
  --seg-bd: color-mix(in srgb, var(--tag-tone-0-fg) 16%, var(--tag-tone-0-bg));
}

.seg-teal {
  --seg-bg: var(--tag-tone-4-bg);
  --seg-fg: var(--tag-tone-4-fg);
  --seg-bd: color-mix(in srgb, var(--tag-tone-4-fg) 16%, var(--tag-tone-4-bg));
}

.seg-green {
  --seg-bg: var(--tag-tone-1-bg);
  --seg-fg: var(--tag-tone-1-fg);
  --seg-bd: color-mix(in srgb, var(--tag-tone-1-fg) 16%, var(--tag-tone-1-bg));
}

.seg-amber {
  --seg-bg: var(--tag-tone-2-bg);
  --seg-fg: var(--tag-tone-2-fg);
  --seg-bd: color-mix(in srgb, var(--tag-tone-2-fg) 16%, var(--tag-tone-2-bg));
}

.seg-purple {
  --seg-bg: var(--tag-tone-3-bg);
  --seg-fg: var(--tag-tone-3-fg);
  --seg-bd: color-mix(in srgb, var(--tag-tone-3-fg) 16%, var(--tag-tone-3-bg));
}

.seg-rose {
  --seg-bg: var(--tag-tone-5-bg);
  --seg-fg: var(--tag-tone-5-fg);
  --seg-bd: color-mix(in srgb, var(--tag-tone-5-fg) 16%, var(--tag-tone-5-bg));
}

.groups {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  gap: 10px;
  padding: 12px 18px 18px;
  align-items: start;
}

.groups.single {
  grid-template-columns: 1fr;
}

.col-stack {
  display: flex;
  flex-direction: column;
  gap: 10px;
  min-width: 0;
}

.field-group {
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface);
  overflow: hidden;
}

.group-head {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 8px 12px;
  background: var(--color-surface-subtle);
  border-bottom: 1px solid var(--color-border-subtle);
}

.group-title {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-secondary);
}

.group-count {
  margin-left: auto;
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
}

.group-body {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 0 14px;
  padding: 3px 12px 5px;
}

.kv {
  min-width: 0;
  padding: 7px 0;
  border-bottom: 1px dashed var(--color-border-lighter);
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.kv.wide {
  grid-column: 1 / -1;
}

.kv-label {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  line-height: 1.4;
}

.kv-value {
  font-size: var(--font-size-sm);
  color: var(--color-text);
  line-height: 1.55;
  word-break: break-word;
  user-select: text;
}

.kv-value.muted {
  color: var(--color-text-faint);
}

.kv-value.mono {
  font-family: var(--font-mono);
  letter-spacing: 0.2px;
}

.kv-value.strong {
  font-weight: var(--font-weight-semibold);
}

.kv.row-alert {
  grid-column: 1 / -1;
  margin: 6px -6px;
  padding: 7px 8px;
  border: 1px solid color-mix(in srgb, var(--color-warning) 35%, transparent);
  border-radius: var(--radius-md);
  background: var(--color-warning-soft);
}

.kv.row-alert .kv-label,
.kv.row-alert .kv-value {
  color: var(--color-warning);
}

.kv.row-error {
  grid-column: 1 / -1;
  margin: 6px -6px;
  padding: 7px 8px;
  border: 1px solid color-mix(in srgb, var(--color-danger) 35%, transparent);
  border-radius: var(--radius-md);
  background: var(--color-danger-soft);
}

.kv.row-error .kv-label,
.kv.row-error .kv-value {
  color: var(--color-danger);
}

.spec-badge {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  align-self: flex-start;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--radius-pill);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-medium);
}

.spec-badge::before {
  content: '';
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: currentColor;
}

.spec-badge.ok {
  background: var(--color-success-soft);
  color: var(--color-success);
}

.spec-badge.warn {
  background: var(--color-warning-soft);
  color: var(--color-warning);
}

.spec-badge.missing {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.spec-badge.plain {
  background: var(--color-chip-bg);
  color: var(--color-chip-text);
}

@media (max-width: 860px) {
  .groups {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 640px) {
  .group-body {
    grid-template-columns: 1fr;
  }
}
</style>