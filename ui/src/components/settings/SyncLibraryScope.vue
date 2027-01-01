<script setup lang="ts">
/** 双端同步 · 资料库范围（含 library / 不含 library）：纯展示，选择回传给 SyncPullGroup。 */
import { computed } from 'vue'

import type { SyncMode } from '../../api/sync'

const props = defineProps<{
  mode: SyncMode
  includeLibrary: boolean
}>()

const emit = defineEmits<{
  (e: 'update:includeLibrary', value: boolean): void
}>()

const scopeTip = computed(() => {
  if (props.mode === 'overwrite') {
    return props.includeLibrary
      ? '覆盖同步会用共享端 data/library 替换本机资料库；本机独有的旧资料文件会移入回收站。'
      : '覆盖同步只替换基础数据；本机 data/library 资料库原样保留，不会被清空。'
  }
  return props.includeLibrary
    ? '增量同步会把 data/library 中新增或有变化的资料库文件一并下载；本机独有的资料库文件保留。'
    : '增量同步只同步有变化的基础文件；本机 data/library 不会被下载覆盖。'
})
</script>

<template>
  <div class="scope-block">
    <div class="scope-head">
      <b>资料库（data/library）</b>
      <small>图片 / 规格分片 / 标准件与接插件库；开始共享时不再整库复制，按需选择是否同步</small>
    </div>
    <div class="scope-grid" role="radiogroup" aria-label="资料库范围">
      <button
        type="button"
        class="mode-card"
        :class="{ active: !includeLibrary }"
        role="radio"
        :aria-checked="!includeLibrary"
        @click="emit('update:includeLibrary', false)"
      >
        <span class="mode-radio" aria-hidden="true" />
        <span class="mode-body">
          <span class="mode-title">不含 library <em class="mode-badge">快速</em></span>
          <span class="mode-desc">只同步数据库、页面模板、线束项目等基础数据；本机 data/library 保留不动。</span>
        </span>
      </button>
      <button
        type="button"
        class="mode-card"
        :class="{ active: includeLibrary }"
        role="radio"
        :aria-checked="includeLibrary"
        @click="emit('update:includeLibrary', true)"
      >
        <span class="mode-radio" aria-hidden="true" />
        <span class="mode-body">
          <span class="mode-title">含 library</span>
          <span class="mode-desc">连同规格图片、规格分片、标准件 / 接插件库一起同步；首次扫描后复用变化缓存。</span>
        </span>
      </button>
    </div>
    <p class="scope-tip">
      {{ scopeTip }}
      <template v-if="!includeLibrary">新设备可能出现记录存在但缺规格图片 / 分片的情况，可之后再选「含 library」补同步。</template>
    </p>
  </div>
</template>

<style scoped>
.scope-block {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding-top: 2px;
}
.scope-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 4px 10px;
}
.scope-head b {
  font-size: var(--font-size-sm);
  color: var(--color-text);
}
.scope-head small {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  line-height: 1.5;
}
.scope-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
}
.scope-tip {
  margin: 0;
  font-size: var(--font-size-xs);
  line-height: 1.65;
  color: var(--color-text-muted);
}
.mode-card {
  display: flex;
  align-items: flex-start;
  gap: 9px;
  padding: 11px 12px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text);
  text-align: left;
  font: inherit;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s, box-shadow 0.15s;
}
.mode-card:hover {
  border-color: var(--color-accent);
}
.mode-card.active {
  border-color: var(--color-accent);
  background: var(--color-accent-soft-subtle);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--color-accent) 14%, transparent);
}
.mode-radio {
  width: 15px;
  height: 15px;
  flex: none;
  margin-top: 2px;
  border-radius: 50%;
  border: 1.5px solid var(--color-text-faint);
  background: var(--color-surface);
  position: relative;
}
.mode-card.active .mode-radio {
  border-color: var(--color-accent);
}
.mode-card.active .mode-radio::after {
  content: '';
  position: absolute;
  inset: 3px;
  border-radius: 50%;
  background: var(--color-accent);
}
.mode-body {
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}
.mode-title {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}
.mode-badge {
  padding: 1px 6px;
  border-radius: var(--radius-pill);
  background: var(--color-success-soft);
  color: var(--color-success);
  font-size: var(--font-size-xs);
  font-style: normal;
  font-weight: var(--font-weight-medium);
}
.mode-desc {
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--color-text-muted);
}
@media (max-width: 720px) {
  .scope-grid {
    grid-template-columns: 1fr;
  }
}
</style>
