<script setup lang="ts">
/**
 * 设置页的一块：标题 + 一句说明 + 若干行（`SettingRow`），右侧可放动作按钮。
 *
 * 版面统一成白色圆角卡片：可选 `#icon` 图标、标题区、动作区、内容区、底部说明区。
 * 标题字号、说明颜色、内边距都在这里，各页不再各写一套。
 */
defineProps<{
  title: string
  /** 一句话说清这块管什么（不是操作步骤，步骤写在行里）。 */
  desc?: string
}>()
</script>

<template>
  <section class="group s-card">
    <header class="head">
      <span v-if="$slots.icon" class="head-ico">
        <slot name="icon" />
      </span>
      <div class="titles">
        <h3 class="title">{{ title }}</h3>
        <p v-if="desc" class="desc">{{ desc }}</p>
      </div>
      <div v-if="$slots.actions" class="actions">
        <slot name="actions" />
      </div>
    </header>
    <div class="body">
      <slot />
    </div>
    <div v-if="$slots.foot" class="foot">
      <slot name="foot" />
    </div>
  </section>
</template>

<style scoped>
.group {
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
  overflow: hidden;
}

.head {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 13px 16px 11px;
}

.head-ico {
  width: 28px;
  height: 28px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-control);
  background: var(--color-accent-soft-subtle);
  color: var(--color-accent);
}

.head-ico :deep(svg) {
  width: 15px;
  height: 15px;
}

.titles {
  flex: 1;
  min-width: 0;
}

.title {
  margin: 0;
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  line-height: 1.45;
  color: var(--color-text);
}

.desc {
  margin: 2px 0 0;
  font-size: var(--font-size-sm);
  line-height: 1.55;
  color: var(--color-text-muted);
}

.actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding-top: 1px;
}

.actions :deep(.el-button + .el-button) {
  margin-left: 0;
}

.body {
  border-top: 1px solid var(--color-border-subtle);
}

.foot {
  padding: 10px 16px 12px;
  border-top: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
  font-size: var(--font-size-sm);
  line-height: 1.7;
  color: var(--color-text-muted);
}

.foot :deep(code) {
  padding: 1px 4px;
  border-radius: var(--radius-micro);
  background: var(--color-surface-muted);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}
</style>