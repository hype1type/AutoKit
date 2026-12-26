<script setup lang="ts">
/**
 * 上下级思维导图的一层节点：递归画下级，连线用 CSS 折线。
 * 只收纯数据 `MindmapNode`，不持有状态。
 */
import type { MindmapNode } from '../../ui/harnessMindmap'

defineProps<{ node: MindmapNode }>()

function relationLabel(relation: MindmapNode['relation']): string {
  if (relation === 'ancestor') return '上级'
  if (relation === 'current') return '当前'
  if (relation === 'sibling') return '同级'
  return ''
}
</script>

<template>
  <div class="mm-item" :class="`is-${node.relation}`">
    <div class="mm-row">
      <span class="mm-dot" />
      <span class="mm-label" :title="node.label">{{ node.label }}</span>
      <span class="mm-kind">{{ node.kind }}</span>
      <span v-if="node.relation !== 'descendant'" class="mm-rel">{{ relationLabel(node.relation) }}</span>
    </div>
    <div v-if="node.children.length > 0" class="mm-children">
      <HarnessMindmapNode v-for="child in node.children" :key="child.id" :node="child" />
    </div>
  </div>
</template>

<style scoped>
.mm-item {
  position: relative;
  min-width: 0;
}

.mm-row {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
  min-height: 24px;
  padding: 3px 5px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, var(--bg));
}

.mm-item.is-current > .mm-row {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--border));
  background: color-mix(in srgb, var(--accent) 12%, var(--color-surface-subtle, var(--bg)));
  font-weight: var(--font-weight-bold);
}

.mm-dot {
  flex: none;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--muted);
}

.mm-item.is-current > .mm-row .mm-dot {
  background: var(--accent);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 20%, transparent);
}

.mm-item.is-sibling > .mm-row .mm-dot {
  background: var(--border-strong, var(--muted));
}

.mm-item.is-sibling > .mm-row .mm-rel {
  background: color-mix(in srgb, var(--muted) 12%, transparent);
  color: var(--muted);
}

.mm-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-2xs);
  color: var(--text);
}

.mm-kind {
  flex: none;
  max-width: 36px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 8.5px;
  color: var(--muted);
}

.mm-rel {
  flex: none;
  padding: 1px 4px;
  border-radius: var(--radius-micro);
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  font-size: 8.5px;
  font-weight: var(--font-weight-semibold);
  color: var(--accent);
}

.mm-children {
  display: flex;
  flex-direction: column;
  gap: 3px;
  margin-top: 3px;
  margin-left: 5px;
  padding-left: 7px;
  border-left: 1px solid var(--border);
}

.mm-children > .mm-item::before {
  content: '';
  position: absolute;
  left: -7px;
  top: 50%;
  width: 7px;
  border-top: 1px solid var(--border);
}
</style>