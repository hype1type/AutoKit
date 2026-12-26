<template>
  <div class="arrange-bar" @pointerdown.stop>
    <span class="ab-count">已选 {{ count }}</span>
    <span class="ab-sep" />
    <button class="ab-btn" title="左对齐" @click="emit('align', 'left')">左</button>
    <button class="ab-btn" title="水平居中（按选区中线）" @click="emit('align', 'hcenter')">中</button>
    <button class="ab-btn" title="右对齐" @click="emit('align', 'right')">右</button>
    <span class="ab-sep" />
    <button class="ab-btn" title="顶对齐" @click="emit('align', 'top')">顶</button>
    <button class="ab-btn" title="垂直居中（按选区中线）" @click="emit('align', 'vcenter')">中</button>
    <button class="ab-btn" title="底对齐" @click="emit('align', 'bottom')">底</button>
    <span class="ab-sep" />
    <button class="ab-btn" :disabled="count < 3" title="水平等距（至少 3 个）" @click="emit('distribute', 'h')">水平等距</button>
    <button class="ab-btn" :disabled="count < 3" title="垂直等距（至少 3 个）" @click="emit('distribute', 'v')">垂直等距</button>
    <span class="ab-sep" />
    <button class="ab-btn ab-close" title="取消选择（Esc）" @click="emit('clear')">取消选择</button>
  </div>
</template>

<script setup lang="ts">
import type { AlignMode, DistributeAxis } from '../../ui/boardArrange'

defineProps<{ count: number }>()
const emit = defineEmits<{
  (e: 'align', mode: AlignMode): void
  (e: 'distribute', axis: DistributeAxis): void
  (e: 'clear'): void
}>()
</script>

<style scoped>
.arrange-bar {
  position: absolute;
  top: 10px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 8;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 7px;
  border-radius: var(--radius-control);
  border: 1px solid var(--border, #3a4655);
  background: color-mix(in srgb, var(--panel, #1e242c) 94%, transparent);
  box-shadow: var(--shadow-overlay);
  backdrop-filter: blur(6px);
  font-size: var(--font-size-xs);
  white-space: nowrap;
}
.ab-count {
  color: var(--accent, #4c9aff);
  font-variant-numeric: tabular-nums;
  padding: 0 3px;
}
.ab-sep {
  width: 1px;
  height: 14px;
  background: var(--border, #3a4655);
  margin: 0 2px;
}
.ab-btn {
  height: 23px;
  padding: 0 7px;
  border-radius: var(--radius-control);
  border: 1px solid transparent;
  background: transparent;
  color: var(--text, #dce3ec);
  font-size: var(--font-size-xs);
  cursor: pointer;
}
.ab-btn:hover:not(:disabled) {
  background: color-mix(in srgb, var(--accent, #4c9aff) 18%, transparent);
  border-color: color-mix(in srgb, var(--accent, #4c9aff) 45%, transparent);
}
.ab-btn:disabled {
  opacity: 0.35;
  cursor: default;
}
.ab-close {
  color: var(--muted, #8b98a8);
}
</style>