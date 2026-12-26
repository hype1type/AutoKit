<script setup lang="ts">
/**
 * 设置里的一行：左边名称（可带状态标签）+ 一句说明，右边控件。
 *
 * 两种版面：
 * - 默认左右分栏，控件区固定宽度 —— 一列滑杆的右边缘才能对齐；
 * - `block` 上下排，控件占满整行 —— 路径输入框配一串按钮时用，挤在右边会被压扁。
 */
defineProps<{
  label: string
  /** 说明这一项影响什么 / 什么时候需要改。一句话，别写成段落。 */
  desc?: string
  block?: boolean
}>()
</script>

<template>
  <!-- 不叫 .row：全局有一个 .row 工具类（§AGENTS.md / base.css），这里用 s-row 避免串样式 -->
  <div class="s-row" :class="{ block }">
    <div class="meta">
      <div class="label-line">
        <span class="label">{{ label }}</span>
        <slot name="tag" />
      </div>
      <p v-if="desc" class="desc">{{ desc }}</p>
    </div>
    <div class="control">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.s-row {
  display: flex;
  align-items: center;
  gap: 18px;
  padding: 12px 16px;
  font-size: var(--font-size-sm);
}

.s-row + .s-row {
  border-top: 1px solid var(--color-border-subtle);
}

.meta {
  flex: 1;
  min-width: 0;
}

.label-line {
  display: flex;
  align-items: center;
  gap: 7px;
  flex-wrap: wrap;
}

.label {
  color: var(--color-text);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-medium);
}

.desc {
  margin: 3px 0 0;
  font-size: var(--font-size-sm);
  line-height: 1.6;
  color: var(--color-text-muted);
}

.desc :deep(code) {
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
}

.control {
  flex: none;
  display: flex;
  align-items: center;
  gap: 7px;
}

/* 上下排：控件占满整行，说明还在上面 */
.s-row.block {
  flex-direction: column;
  align-items: stretch;
  gap: 8px;
}

.s-row.block .control {
  width: 100%;
  flex: 1;
}
</style>