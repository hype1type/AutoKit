<script setup lang="ts">
/**
 * 原理图分区切页条（2.3）：接插件上填了 `所在图页`（`图号/页次`）时才出现。
 *
 * 只有一页（整束未分页）时完全不渲染，避免给普通线束多出一排没用的按钮。
 * 选中某一页后，右侧列出跨页导线的接续引用（`W0001 → P2`），对应传统电气图
 * 页边的接续箭头。
 */
import { computed } from 'vue'

import type { BoardPageIndex } from '../../ui/schematicPaging'
import { refsForPage } from '../../ui/schematicPaging'

const props = defineProps<{
  index: BoardPageIndex
  active: string
  /** 按线号查节点短名，用在跨页引用里（`W0001 → C03.1`）。 */
  nodeLabel?: (key: string, pin: string) => string
}>()

const emit = defineEmits<{ (e: 'pick', key: string): void }>()

const multi = computed(() => props.index.pages.length > 1)
const refs = computed(() => refsForPage(props.index, props.active))
const current = computed(() => props.index.pages.find((page) => page.key === props.active) ?? null)

function refText(item: ReturnType<typeof refsForPage>[number]): string {
  const near = props.nodeLabel ? props.nodeLabel(item.nodeKey, item.pin) : item.nodeKey
  return `${item.no}（${near}）→ ${item.targetShort}`
}
</script>

<template>
  <div v-if="multi" class="page-bar" data-testid="schematic-pages">
    <div class="pages" role="group" aria-label="原理图分区页">
      <button
        type="button"
        class="pg-btn"
        :class="{ active: active === '' }"
        title="显示整束全部元件与导线"
        @click="emit('pick', '')"
      >全部</button>
      <button
        v-for="page in index.pages"
        :key="page.key"
        type="button"
        class="pg-btn"
        :class="{ active: active === page.key }"
        :title="`${page.label} · ${page.nodes.length} 个节点`"
        @click="emit('pick', page.key)"
      >
        {{ page.short }}
        <span class="cnt">{{ page.nodes.length }}</span>
      </button>
    </div>
    <div v-if="active && current" class="xrefs">
      <span class="xref-title">{{ current.label }} 跨页引用</span>
      <span v-if="refs.length === 0" class="xref-empty">本页无跨页导线</span>
      <span
        v-for="item in refs.slice(0, 6)"
        :key="`${item.wireId}:${item.nodeKey}`"
        class="xref-chip"
        :title="`${item.no} 从本页连到 ${item.targetKey}`"
      >{{ refText(item) }}</span>
      <span v-if="refs.length > 6" class="xref-more">+{{ refs.length - 6 }}</span>
    </div>
  </div>
</template>

<style scoped>
.page-bar {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  flex-wrap: wrap;
}
.pages {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel-alt, var(--bg));
}
.pg-btn {
  height: 22px;
  padding: 0 8px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--muted, #6b7280);
  font-size: var(--font-size-xs);
  font-family: inherit;
  cursor: pointer;
  white-space: nowrap;
}
.pg-btn:hover {
  color: var(--text, #1f2937);
}
.pg-btn.active {
  background: var(--panel, #fff);
  color: var(--accent, #4a69bd);
  font-weight: var(--font-weight-bold);
  box-shadow: var(--shadow-sm);
}
.cnt {
  margin-left: 3px;
  font-size: var(--font-size-2xs);
  opacity: 0.65;
}
.xrefs {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
  max-width: 520px;
  overflow: hidden;
}
.xref-title {
  font-size: var(--font-size-xs);
  color: var(--muted, #6b7280);
  white-space: nowrap;
}
.xref-empty {
  font-size: var(--font-size-xs);
  color: var(--color-text-faint, #9ca3af);
  white-space: nowrap;
}
.xref-chip {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 6px;
  border: 1px solid var(--border, #d1d5db);
  border-radius: var(--radius-control);
  background: var(--panel, #fff);
  color: var(--text, #1f2937);
  font-size: var(--font-size-2xs);
  font-family: var(--font-mono, ui-monospace, Consolas, monospace);
  white-space: nowrap;
}
.xref-more {
  font-size: var(--font-size-2xs);
  color: var(--muted, #6b7280);
}
</style>