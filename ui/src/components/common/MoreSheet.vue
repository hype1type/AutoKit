<script setup lang="ts">
/**
 * 平板端画板工具栏的「更多」底部面板。
 *
 * 把长尾动作（导出、显示开关、版面模板等）收进一张大按钮网格里，点一个动作先收起面板再执行；
 * 点遮罩或「关闭」直接收起。只负责呈现，动作清单由各工具栏按自己的 props 现算。
 */
import type { ToolbarAction } from '../../ui/toolbarActions'

const props = withDefaults(
  defineProps<{
    open: boolean
    title?: string
    actions: ToolbarAction[]
    /** 图纸模块使用：平板端 HIG 玻璃材质外观（不影响其他页面的底部面板）。 */
    hig?: boolean
  }>(),
  { title: '更多操作' }
)

const emit = defineEmits<{
  (e: 'close'): void
}>()

function pick(action: ToolbarAction): void {
  if (action.disabled) return
  emit('close')
  action.run()
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="props.open"
      class="more-mask"
      :class="{ 'is-hig': props.hig }"
      @click="emit('close')"
      @contextmenu.prevent="emit('close')"
    />
    <section
      v-if="props.open"
      class="more-sheet"
      :class="{ 'is-hig': props.hig }"
      role="dialog"
      aria-modal="true"
      :aria-label="props.title"
    >
      <header class="more-head">
        <strong>{{ props.title }}</strong>
        <button type="button" class="more-close" @click="emit('close')">关闭</button>
      </header>
      <div class="more-grid">
        <button
          v-for="action in props.actions"
          :key="action.key"
          type="button"
          class="more-btn"
          :class="{ active: action.active, danger: action.danger }"
          :disabled="action.disabled"
          :title="action.title"
          :aria-pressed="action.active === undefined ? undefined : action.active"
          @click="pick(action)"
        >{{ action.label }}</button>
      </div>
    </section>
  </Teleport>
</template>

<style scoped>
.more-mask {
  position: fixed;
  inset: 0;
  z-index: 4600;
  background: var(--color-backdrop-soft);
}
.more-sheet {
  position: fixed;
  left: 0;
  right: 0;
  bottom: 0;
  z-index: 4601;
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  max-height: 72vh;
  overflow: auto;
  padding: 10px 14px calc(14px + env(safe-area-inset-bottom, 0px));
  box-sizing: border-box;
  border-top: 1px solid var(--border);
  border-radius: var(--radius-panel) var(--radius-panel) 0 0;
  background: var(--panel, var(--color-surface));
  color: var(--text);
  box-shadow: var(--shadow-sheet);
}
.more-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-4);
}
.more-head strong {
  font-size: var(--font-size-lg);
}
.more-close {
  min-height: 36px;
  padding: 0 14px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  color: var(--text);
  font: inherit;
  font-size: var(--font-size-md);
  cursor: pointer;
}
.more-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(148px, 1fr));
  gap: var(--space-3);
}
.more-btn {
  display: flex;
  align-items: center;
  min-height: 44px;
  padding: 0 var(--space-5);
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, var(--bg));
  color: var(--text);
  font: inherit;
  font-size: var(--font-size-md);
  text-align: left;
  cursor: pointer;
}
.more-btn.active {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent) 16%, transparent);
  color: var(--accent);
  font-weight: var(--font-weight-semibold);
}
.more-btn.danger {
  color: var(--danger);
}
.more-btn:disabled {
  opacity: 0.45;
  cursor: default;
}
</style>