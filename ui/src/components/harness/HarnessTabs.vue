<script setup lang="ts">
/**
 * 线束详情的分区标签条（自绘；右侧可带一个跳转动作，例如「管理导线」）。
 *
 * 为什么不用 `el-tabs`：这一版标签条上多了**计数角标**，而角标的颜色要表达
 * 「这个分区里有没有事」（`warn` = 能往下走但缺东西、`bad` = 挡事）。
 * Element Plus 的标签只收一段文字，塞不进这个语义；而计数是「哪里要看一眼」
 * 的唯一指示灯，不能省。
 *
 * 条高 44px、选中是一颗浅色胶囊（方案 A）：标签是目录，不是工具栏，视线最终要落在
 * 下面的表上；胶囊只做轻量分组提示，不抢主按钮的视觉权重。
 */
const props = defineProps<{
  tabs: { id: string; label: string; count: number | null; tone: string; hint?: string }[]
  active: string
  /** 标签条右侧的跳转动作（如「管理导线 →」）；不传就不显示。 */
  actionLabel?: string
}>()

const emit = defineEmits<{ pick: [id: string]; action: [] }>()
</script>

<template>
  <div class="tabbar">
    <nav class="tabs">
      <button
        v-for="item in tabs"
        :key="item.id"
        type="button"
        class="tab"
        :class="{ active: item.id === active }"
        :title="item.hint ?? (item.count !== null ? `${item.label}：${item.count} 项` : item.label)"
        @click="emit('pick', item.id)"
      >
        {{ item.label }}
        <i v-if="item.count !== null" class="cnt" :class="item.tone">{{ item.count }}</i>
      </button>
    </nav>
    <button
      v-if="props.actionLabel"
      type="button"
      class="tab-action"
      :title="props.actionLabel"
      @click="emit('action')"
    >
      {{ props.actionLabel }} →
    </button>
  </div>
</template>

<style scoped>
/* 方案 A：胶囊式分区标签（保留计数角标语义），选中整颗浅色底，不再只画下划线 */
.tabbar {
  flex: 0 0 44px;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 0 12px;
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface);
}

.tabs {
  flex: 1;
  min-width: 0;
  height: 100%;
  display: flex;
  align-items: center;
  gap: 4px;
  /* 分区变多后窄窗口里横向滚动，而不是把标签挤成两行字或裁掉 */
  overflow-x: auto;
  overflow-y: hidden;
  scrollbar-width: none;
}

.tab-action {
  flex: none;
  height: 32px;
  padding: 0 11px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font: inherit;
  font-size: var(--font-size-md);
  white-space: nowrap;
  cursor: pointer;
}

.tab-action:hover {
  color: var(--color-text);
  border-color: var(--color-border);
  background: var(--color-surface);
}

.tabs::-webkit-scrollbar {
  display: none;
}

.tab {
  position: relative;
  flex: 0 0 auto;
  height: 32px;
  white-space: nowrap;
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 0 11px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  font: inherit;
  font-size: var(--font-size-md);
  color: var(--color-text-muted);
  cursor: pointer;
}

.tab:hover {
  background: var(--color-surface-hover);
  color: var(--color-text);
}

.tab.active {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
}

.cnt {
  min-width: 17px;
  height: 16px;
  padding: 0 5px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  font-style: normal;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-variant-numeric: tabular-nums;
}

.tab.active .cnt {
  background: var(--color-surface);
  color: var(--color-accent-soft-fg);
}

/* 角标是「哪里有事」的指示灯：黄 = 缺东西但存得下，红 = 挡事 */
.cnt.warn {
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
}

.cnt.bad {
  background: var(--card-bg-error);
  color: var(--danger);
}

html.is-android .tabbar {
  flex-basis: 48px;
  padding: 0 8px;
  gap: 3px;
}

html.is-android .tab-action {
  height: 36px;
  padding: 0 12px;
  font-size: var(--font-size-md);
}

html.is-android .tab {
  height: 36px;
  padding: 0 12px;
  font-size: var(--font-size-md);
}
</style>
