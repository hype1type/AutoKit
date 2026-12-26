<script setup lang="ts">
/**
 * 数据工具台里的一个分组：组头（折叠 / 右键）+ 组内工具页 + 拖动落点线。
 *
 * 只画 + emit，不持状态。DOM 沿用侧栏拖动的约定：
 * `.sb-group[data-group]`、`.sb-item[data-tool]`、`.sb-group-head`，
 * 这样 `useSidebarDrag` 不用再写一套。
 */
import { computed } from 'vue'
import { ArrowDown, ArrowRight } from '@element-plus/icons-vue'

import type { ToolDef } from '../../views/registry'
import type { SidebarGroupNode } from '../../ui/sidebarLayout'
import ToolBenchRow from './ToolBenchRow.vue'

const props = defineProps<{
  group: SidebarGroupNode
  /** 已按 `group.pages` 顺序排好、并经过搜索过滤的工具页。 */
  pages: ToolDef[]
  activeTool: string
  dragId: string
  dropHere: boolean
  dropBefore: string | null
  dropBlocked: boolean
  /** 搜索中：忽略折叠状态，命中的条目不能被藏在收起组里。 */
  searching: boolean
}>()

const emit = defineEmits<{
  toggle: []
  open: [tool: ToolDef]
  context: [tool: ToolDef, event: MouseEvent]
  groupContext: [event: MouseEvent]
  dragStart: [tool: ToolDef, event: PointerEvent]
}>()

const open = computed(() => props.searching || !props.group.collapsed)

function subtitleOf(tool: ToolDef): string {
  const pageName = (tool.props?.pageName as string | undefined) ?? ''
  return pageName && pageName !== tool.title ? `自建工具页 · ${pageName}` : '自建工具页'
}
</script>

<template>
  <div class="sb-group bench-group" :data-group="group.id" :class="{ blocked: dropBlocked }">
    <button
      type="button"
      class="grp-head sb-group-head"
      :title="group.title"
      @click="emit('toggle')"
      @contextmenu.prevent.stop="emit('groupContext', $event)"
    >
      <el-icon class="caret"><component :is="open ? ArrowDown : ArrowRight" /></el-icon>
      <span class="grp-title">{{ group.title }}</span>
      <em>{{ pages.length }}</em>
    </button>

    <template v-if="open">
      <template v-for="tool in pages" :key="tool.id">
        <div v-if="dropHere && dropBefore === tool.id" class="drop-line" />
        <ToolBenchRow
          :tool="tool"
          :subtitle="subtitleOf(tool)"
          :active="activeTool === tool.id"
          :dragging="dragId === tool.id"
          @open="emit('open', tool)"
          @context="(event) => emit('context', tool, event)"
          @drag-start="(event) => emit('dragStart', tool, event)"
        />
      </template>
      <div v-if="dropHere && dropBefore === null" class="drop-line" />
      <div v-if="!pages.length" class="group-empty">空组：把工具页拖进来</div>
    </template>
  </div>
</template>

<style scoped>
.bench-group {
  padding: 0;
}

.bench-group + .bench-group {
  margin-top: 2px;
}

.grp-head {
  width: 100%;
  border: none;
  background: transparent;
  display: flex;
  align-items: center;
  gap: 6px;
  height: 26px;
  padding: 0 4px;
  margin-top: 4px;
  border-radius: var(--radius-control);
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  letter-spacing: 0.3px;
  text-align: left;
  cursor: pointer;
}

.grp-head:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.caret {
  width: 11px;
  height: 11px;
  flex: none;
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
}

.grp-title {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.grp-head em {
  margin-left: auto;
  font-style: normal;
  font-weight: var(--font-weight-medium);
  font-family: var(--font-mono);
  font-size: 9.5px;
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
}

.group-empty {
  padding: 7px 8px;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.drop-line {
  height: 2px;
  margin: 1px 4px 3px;
  border-radius: var(--radius-micro);
  background: var(--color-accent);
}

.bench-group.blocked {
  outline: 1px dashed var(--color-danger);
  outline-offset: 1px;
  border-radius: var(--radius-control);
}
</style>