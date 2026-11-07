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
  <div class="row" :class="{ block }">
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
.row {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 9px 0;
  font-size: 12px;
}

.row + .row {
  border-top: 1px solid var(--border);
}

.meta {
  flex: 1;
  min-width: 0;
}

.label-line {
  display: flex;
  align-items: center;
  gap: 6px;
}

.label {
  color: var(--text);
  font-weight: 500;
}

.desc {
  margin: 2px 0 0;
  font-size: 12px;
  line-height: 1.6;
  color: var(--hint-text);
}

.desc :deep(code) {
  font-family: var(--font-mono);
  font-size: 11.5px;
}

.control {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
}

/* 上下排：控件占满整行，说明还在上面 */
.row.block {
  flex-direction: column;
  align-items: stretch;
  gap: 6px;
}

.row.block .control {
  width: 100%;
}
</style>
