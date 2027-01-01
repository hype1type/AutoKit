<script setup lang="ts">
/** 侧边栏「置顶」按钮：置顶后点画布/遮罩不再收起，可继续看图操作。 */
import HigIcon from './HigIcon.vue'

defineProps<{ pinned: boolean }>()
const emit = defineEmits<{ (e: 'toggle'): void }>()
</script>

<template>
  <button
    type="button"
    class="drawer-pin-btn"
    :class="{ on: pinned }"
    :aria-pressed="pinned"
    :title="pinned ? '取消置顶侧栏' : '置顶侧栏，点画布也不收起'"
    :aria-label="pinned ? '取消置顶侧栏' : '置顶侧栏'"
    @click.stop="emit('toggle')"
  >
    <HigIcon name="pin" :size="15" />
    <span>置顶</span>
  </button>
</template>

<style scoped>
.drawer-pin-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
  gap: var(--space-1);
  height: var(--control-h-lg);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border-strong);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-muted);
  font-size: var(--font-size-sm);
  font-family: inherit;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
}

.drawer-pin-btn.on {
  border-color: var(--color-accent-border);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}
</style>
