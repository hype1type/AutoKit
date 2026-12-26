<script setup lang="ts">
/**
 * 接插件代号大选择器的左栏：按线束分类的固定列表（纯展示，只 emit）。
 * 状态（当前选中哪个分类）仍由 `ConnectorCodePicker.vue` 持有。
 */
import type { ConnectorCodeGroup } from '../../ui/connectorCode'

defineProps<{
  groups: ConnectorCodeGroup[]
  activePrefix: string
}>()

const emit = defineEmits<{
  pick: [prefix: string]
}>()
</script>

<template>
  <aside class="picker-groups">
    <button
      v-for="group in groups"
      :key="group.prefix"
      type="button"
      class="group-item"
      :class="{ active: group.prefix === activePrefix }"
      :title="group.label"
      @click="emit('pick', group.prefix)"
    >
      <span class="g-code" :class="{ other: group.prefix === '其他', custom: group.custom }">
        {{ group.prefix === '其他' ? '—' : group.prefix }}
      </span>
      <span v-if="group.name" class="g-name">{{ group.name }}</span>
      <span class="g-count">{{ group.entries.length }}</span>
    </button>
  </aside>
</template>

<style scoped>
.picker-groups {
  border-right: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
  padding: 6px;
  overflow-y: auto;
}

.group-item {
  width: 100%;
  height: 36px;
  padding: 0 8px;
  display: flex;
  align-items: center;
  gap: 6px;
  border: none;
  border-radius: var(--radius-control);
  background: transparent;
  color: inherit;
  font: inherit;
  text-align: left;
  cursor: pointer;
  user-select: none;
}

.group-item:hover {
  background: var(--color-row-hover);
}

.group-item.active {
  background: var(--color-accent-soft);
}

.g-code {
  flex: none;
  width: 26px;
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  color: var(--color-accent-soft-fg);
}

.g-code.other {
  width: auto;
}

.g-code.custom {
  width: auto;
  max-width: 108px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.g-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
}

.g-count {
  flex: none;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
}

.picker-groups::-webkit-scrollbar {
  width: 8px;
  height: 8px;
}

.picker-groups::-webkit-scrollbar-thumb {
  border: 2px solid transparent;
  border-radius: var(--radius-panel);
  background: var(--color-border);
  background-clip: content-box;
}
</style>