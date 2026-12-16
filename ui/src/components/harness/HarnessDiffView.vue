<script setup lang="ts">
/**
 * 整束版本差异展示：只负责把后端 `HarnessDiff` 画清楚。
 *
 * 方向固定为 A（基准/历史）→ B（对比目标）：新增 = 仅 B 有，删除 = 仅 A 有，
 * 修改字段分两列标出 A 值和 B 值；规则由后端算，这里不重新判定。
 */
import type { HarnessDiff } from '../../api/harness'

defineProps<{
  diff: HarnessDiff | null
  leftCaption: string
  rightCaption: string
  loading: boolean
  hasActive: boolean
}>()

function changeText(change: string): string {
  if (change === 'added') return '仅 B 有 · 新增'
  if (change === 'removed') return '仅 A 有 · 删除'
  return 'A → B 修改'
}
</script>

<template>
  <div class="diff-legend">
    <span class="legend-title">差异方向：A（{{ leftCaption }}） → B（{{ rightCaption }}）</span>
    <span class="legend-item add"><i />仅 B 有 · 新增</span>
    <span class="legend-item del"><i />仅 A 有 · 删除</span>
    <span class="legend-item mod"><i />A → B 字段修改</span>
  </div>

  <div class="diff-scroll" v-loading="loading">
    <div v-if="!hasActive" class="empty-tip">左边选一份历史版本开始对比。</div>
    <template v-else-if="diff">
      <div v-if="!diff.sections.length" class="same-box">
        这两个版本内容一致，没有需要恢复的差异。
      </div>
      <section v-for="section in diff.sections" :key="section.key" class="diff-section">
        <header class="sec-head">
          <span class="sec-title">{{ section.title }}</span>
          <span class="sec-counts">
            <span v-if="section.added" class="chip add">仅 B 有 +{{ section.added }}</span>
            <span v-if="section.removed" class="chip del">仅 A 有 -{{ section.removed }}</span>
            <span v-if="section.changed" class="chip mod">修改 {{ section.changed }}</span>
          </span>
        </header>
        <div
          v-for="(row, index) in section.rows"
          :key="`${section.key}-${row.label}-${index}`"
          class="diff-row"
          :class="row.change"
        >
          <div class="row-head">
            <span class="badge" :class="row.change">{{ changeText(row.change) }}</span>
            <span class="row-label">{{ row.label }}</span>
            <span v-if="row.note" class="row-note">{{ row.note }}</span>
          </div>
          <div v-if="row.fields.length" class="row-fields">
            <div class="field-head">
              <span>字段</span>
              <span class="col-a">A · 基准（{{ leftCaption }}）</span>
              <span class="col-b">B · 对比（{{ rightCaption }}）</span>
            </div>
            <div v-for="field in row.fields" :key="field.field" class="field-line">
              <span class="f-name">{{ field.field }}</span>
              <span class="f-before" title="A 基准版本的值">{{ field.before || '（空）' }}</span>
              <span class="f-after" title="B 对比版本的值">{{ field.after || '（空）' }}</span>
            </div>
          </div>
        </div>
      </section>
    </template>
  </div>
</template>

<style scoped>
.diff-legend {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 14px;
  padding: 7px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: 11.5px;
  color: var(--muted);
}

.legend-title {
  font-weight: 600;
  color: var(--text);
}

.legend-item {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  white-space: nowrap;
}

.legend-item i {
  width: 9px;
  height: 9px;
  border-radius: 2px;
  display: inline-block;
}

.legend-item.add i {
  background: var(--ok);
}

.legend-item.del i {
  background: var(--danger);
}

.legend-item.mod i {
  background: var(--card-title-warn);
}

.diff-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px;
}

.empty-tip {
  padding: 10px 6px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--muted);
}

.same-box {
  padding: 18px;
  border: 1px dashed var(--border);
  border-radius: 6px;
  text-align: center;
  font-size: 12.5px;
  color: var(--ok);
}

.diff-section + .diff-section {
  margin-top: 14px;
}

.sec-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 2px 6px;
  border-bottom: 1px solid var(--border);
}

.sec-title {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text);
}

.sec-counts {
  display: flex;
  gap: 5px;
  margin-left: auto;
}

.chip {
  padding: 0 6px;
  border-radius: 3px;
  font-size: 10.5px;
  line-height: 18px;
}

.chip.add {
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 12%, transparent);
}

.chip.del {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 12%, transparent);
}

.chip.mod {
  color: var(--card-title-warn);
  background: color-mix(in srgb, var(--card-title-warn) 14%, transparent);
}

.diff-row {
  margin-top: 6px;
  padding: 8px 10px;
  border: 1px solid transparent;
  border-left: 3px solid transparent;
  border-radius: 4px;
  background: color-mix(in srgb, var(--toolbar-bg) 55%, transparent);
}

.diff-row.added {
  border-left-color: var(--ok);
  background: color-mix(in srgb, var(--ok) 10%, transparent);
}

.diff-row.removed {
  border-left-color: var(--danger);
  background: color-mix(in srgb, var(--danger) 10%, transparent);
}

.diff-row.changed {
  border-left-color: var(--card-title-warn);
  background: color-mix(in srgb, var(--card-title-warn) 8%, transparent);
}

.row-head {
  display: flex;
  align-items: baseline;
  gap: 7px;
  min-width: 0;
}

.badge {
  flex: 0 0 auto;
  padding: 1px 6px;
  border-radius: 3px;
  font-size: 10.5px;
  font-weight: 600;
  line-height: 17px;
}

.badge.added {
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 16%, transparent);
  border: 1px solid color-mix(in srgb, var(--ok) 55%, transparent);
}

.badge.removed {
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 16%, transparent);
  border: 1px solid color-mix(in srgb, var(--danger) 55%, transparent);
}

.badge.changed {
  color: var(--card-title-warn);
  background: color-mix(in srgb, var(--card-title-warn) 16%, transparent);
  border: 1px solid color-mix(in srgb, var(--card-title-warn) 55%, transparent);
}

.row-label {
  font-size: 12px;
  color: var(--text);
  word-break: break-all;
}

.row-note {
  font-size: 11.5px;
  color: var(--muted);
  word-break: break-all;
}

.row-fields {
  margin: 6px 0 0;
  padding: 5px 8px;
  border: 1px solid var(--border);
  border-radius: 4px;
  background: color-mix(in srgb, var(--panel) 72%, transparent);
}

.field-head,
.field-line {
  display: grid;
  grid-template-columns: 78px minmax(0, 1fr) minmax(0, 1fr);
  align-items: baseline;
  gap: 8px;
}

.field-head {
  padding: 1px 0 4px;
  margin-bottom: 3px;
  border-bottom: 1px dashed var(--border);
  font-size: 10.5px;
  font-weight: 600;
}

.field-head .col-a {
  color: var(--danger);
}

.field-head .col-b {
  color: var(--ok);
}

.field-line {
  padding: 3px 0;
  font-size: 11.5px;
}

.f-name {
  color: var(--muted);
}

.f-before {
  padding: 1px 5px;
  border-radius: 3px;
  color: var(--danger);
  background: color-mix(in srgb, var(--danger) 10%, transparent);
  word-break: break-all;
}

.f-after {
  padding: 1px 5px;
  border-radius: 3px;
  color: var(--ok);
  background: color-mix(in srgb, var(--ok) 10%, transparent);
  word-break: break-all;
}
</style>