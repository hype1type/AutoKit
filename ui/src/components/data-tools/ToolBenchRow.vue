<script setup lang="ts">
/**
 * 数据工具台里的一行（固定入口「数据模板」和自建工具页共用）。
 *
 * 只负责外观与事件转发；拖拽判定在 `useSidebarDrag`，DOM 约定保留
 * `.sb-item[data-tool]`。
 */
import type { ToolDef } from '../../views/registry'

const props = defineProps<{
  tool: ToolDef
  subtitle: string
  active: boolean
  dragging?: boolean
  /** 固定入口（数据模板）：右侧挂「内置」，用强调色图标底。 */
  builtin?: boolean
}>()

const emit = defineEmits<{
  open: []
  context: [event: MouseEvent]
  dragStart: [event: PointerEvent]
}>()

function tintClass(tool: ToolDef): string {
  let hash = 0
  for (let i = 0; i < tool.id.length; i += 1) {
    hash = (hash * 33 + tool.id.charCodeAt(i)) % 5
  }
  return `t-${hash}`
}
</script>

<template>
  <div
    class="sb-item tool-row"
    :data-tool="tool.id"
    :class="{
      on: active,
      dragging: Boolean(dragging)
    }"
    @click.stop="emit('open')"
    @contextmenu.prevent.stop="emit('context', $event)"
    @pointerdown="emit('dragStart', $event)"
  >
    <span class="tool-ico" :class="builtin ? 't-0' : tintClass(tool)">{{ tool.icon }}</span>
    <span class="tool-main">
      <b :title="tool.title">{{ tool.title }}</b>
      <small :title="subtitle">{{ subtitle }}</small>
    </span>
    <span v-if="builtin" class="tool-side">
      <span class="pin">内置</span>
    </span>
  </div>
</template>

<style scoped>
.tool-row {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 7px;
  border-radius: var(--radius-control);
  border: 1px solid transparent;
  background: transparent;
  text-align: left;
  transition:
    background-color var(--transition-fast),
    border-color var(--transition-fast);
  min-width: 0;
  margin-bottom: 2px;
  cursor: pointer;
  user-select: none;
}

.tool-row:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border-subtle);
}

.tool-row.on {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--color-accent-border) 55%, transparent);
}

.tool-row.dragging {
  opacity: 0.45;
}

.tool-ico {
  width: 28px;
  height: 28px;
  border-radius: var(--radius-control);
  flex: none;
  display: grid;
  place-items: center;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  background: var(--color-chip-bg);
  color: var(--color-chip-text);
  border: 1px solid var(--color-border-subtle);
}

/* 五套柔和色（复用令牌里的 tag tone，深浅色自动跟着切） */
.tool-ico.t-0 {
  background: var(--tag-tone-0-bg);
  color: var(--tag-tone-0-fg);
}

.tool-ico.t-1 {
  background: var(--tag-tone-1-bg);
  color: var(--tag-tone-1-fg);
}

.tool-ico.t-2 {
  background: var(--tag-tone-2-bg);
  color: var(--tag-tone-2-fg);
}

.tool-ico.t-3 {
  background: var(--tag-tone-3-bg);
  color: var(--tag-tone-3-fg);
}

.tool-ico.t-4 {
  background: var(--tag-tone-4-bg);
  color: var(--tag-tone-4-fg);
}

.tool-main {
  min-width: 0;
  flex: 1;
}

.tool-main b {
  display: block;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  line-height: 1.35;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  color: var(--color-text);
}

.tool-main small {
  display: block;
  font-size: 9.8px;
  color: var(--color-text-muted);
  line-height: 1.4;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  margin-top: 1px;
}

.tool-row.on .tool-main b {
  color: var(--color-accent-soft-fg);
}

.tool-side {
  flex: none;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 2px;
}

.pin {
  font-size: 9px;
  color: var(--color-accent-soft-fg);
  background: var(--color-accent-soft);
  border: 1px solid var(--color-accent-border);
  border-radius: var(--radius-control);
  padding: 0 4px;
  line-height: 15px;
  white-space: nowrap;
}
</style>