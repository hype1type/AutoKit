<script setup lang="ts">
/** 回路图工具栏：行内搜索 / 类型 / 仅看问题、缩放、导出。 */
import { computed } from 'vue'

import type { SchematicFilters } from '../../ui/schematic'

const props = defineProps<{
  zoom: number
  exporting: boolean
  issueTotal: number
  filtersActive: boolean
}>()

const emit = defineEmits<{
  'zoom-in': []
  'zoom-out': []
  fit: []
  actual: []
  'export-svg': []
  'export-png': []
  clear: []
}>()

const filters = defineModel<SchematicFilters>('filters', { required: true })

const query = computed({
  get: () => filters.value.query,
  set: (value: string) => {
    filters.value = { ...filters.value, query: value }
  }
})

const kindOptions = [
  { value: '', label: '全部类型' },
  { value: '信号', label: '信号' },
  { value: '电源', label: '电源' },
  { value: '接地', label: '接地' },
  { value: 'splice', label: '并接点' }
]

function setKind(event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  filters.value = { ...filters.value, kind: value }
}

function toggleIssues(): void {
  filters.value = { ...filters.value, issueOnly: !filters.value.issueOnly }
}
</script>

<template>
  <div class="canvas-toolbar">
    <div class="search-box">
      <span class="search-ico" aria-hidden="true">⌕</span>
      <input
        v-model="query"
        class="search-input"
        type="search"
        placeholder="当前图内筛选线号 / 孔号 / 端子代号…"
        aria-label="搜索当前回路图"
      />
    </div>
    <select class="kind-select" :value="filters.kind" aria-label="按信号类型筛选" @change="setKind">
      <option v-for="opt in kindOptions" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
    </select>
    <button
      class="tool-btn toggle"
      :class="{ active: filters.issueOnly }"
      type="button"
      :disabled="issueTotal === 0"
      @click="toggleIssues"
    >
      仅看问题 <span v-if="issueTotal > 0" class="badge">{{ issueTotal }}</span>
    </button>
    <button v-if="filtersActive" class="tool-btn ghost" type="button" @click="emit('clear')">清除筛选</button>
    <span class="spacer" />
    <div class="zoom-group">
      <button class="tool-btn icon" type="button" title="缩小（-）" aria-label="缩小" @click="emit('zoom-out')">−</button>
      <span class="zoom-label">{{ Math.round(zoom * 100) }}%</span>
      <button class="tool-btn icon" type="button" title="放大（+）" aria-label="放大" @click="emit('zoom-in')">+</button>
      <button class="tool-btn" type="button" title="适应窗口（0）" @click="emit('fit')">适应</button>
      <button class="tool-btn" type="button" title="原始大小 100%（1）" @click="emit('actual')">100%</button>
    </div>
    <button class="tool-btn" type="button" :disabled="exporting" @click="emit('export-svg')">导出 SVG</button>
    <button class="tool-btn primary" type="button" :disabled="exporting" @click="emit('export-png')">导出 PNG</button>
  </div>
</template>

<style scoped>
.canvas-toolbar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  flex-wrap: wrap;
}
.search-box {
  display: flex;
  align-items: center;
  gap: 4px;
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  min-width: 190px;
  flex: 1 1 220px;
  max-width: 320px;
}
.search-ico {
  color: var(--muted);
  font-size: 14px;
  line-height: 1;
}
.search-input {
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 12px;
  width: 100%;
  font-family: inherit;
}
.kind-select {
  height: 28px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  color: var(--text);
  font-size: 12px;
  padding: 0 6px;
  font-family: inherit;
}
.tool-btn {
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--panel);
  color: var(--text);
  font-size: 12px;
  cursor: pointer;
  white-space: nowrap;
  font-family: inherit;
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.tool-btn:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--accent);
}
.tool-btn:disabled {
  opacity: 0.45;
  cursor: default;
}
.tool-btn.active {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent);
  font-weight: 600;
}
.tool-btn.ghost {
  border-style: dashed;
  color: var(--muted);
}
.tool-btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--color-text-on-accent);
}
.tool-btn.primary:hover:not(:disabled) {
  color: var(--color-text-on-accent);
  background: var(--accent-deep);
}
.tool-btn.icon {
  width: 28px;
  padding: 0;
  justify-content: center;
  font-size: 15px;
}
.badge {
  min-width: 16px;
  height: 16px;
  padding: 0 4px;
  border-radius: 8px;
  background: var(--danger);
  color: var(--color-text-on-accent);
  font-size: 10px;
  line-height: 16px;
  text-align: center;
}
.spacer {
  flex: 1 1 auto;
}
.zoom-group {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.zoom-label {
  min-width: 42px;
  text-align: center;
  font-size: 11.5px;
  color: var(--muted);
  font-family: var(--font-mono);
}
</style>