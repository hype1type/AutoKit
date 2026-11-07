<script setup lang="ts">
/**
 * 设置页的一块：标题 + 一句说明 + 若干行（`SettingRow`），右侧可放动作按钮。
 *
 * 拆出来的理由不是行数，是版面一致性：标题字号、说明颜色、行间距、动作区位置
 * 这四处散在视图里，改一块就会有一块对不齐。现在全页共用这一份。
 */
defineProps<{
  title: string
  /** 一句话说清这块管什么（不是操作步骤，步骤写在行里）。 */
  desc?: string
}>()
</script>

<template>
  <section class="group">
    <header class="head">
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
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 11px 14px 12px;
}

.head {
  display: flex;
  align-items: flex-start;
  gap: 10px;
}

.titles {
  flex: 1;
  min-width: 0;
}

.title {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  color: var(--text);
}

.desc {
  margin: 3px 0 0;
  font-size: 12px;
  line-height: 1.6;
  color: var(--muted);
}

.actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding-top: 1px;
}

.body {
  margin-top: 9px;
  border-top: 1px solid var(--border);
}

.foot {
  margin-top: 9px;
  font-size: 12px;
  line-height: 1.75;
  color: var(--hint-text);
}

.foot :deep(code) {
  font-family: var(--font-mono);
  font-size: 11.5px;
  color: var(--muted);
}
</style>
