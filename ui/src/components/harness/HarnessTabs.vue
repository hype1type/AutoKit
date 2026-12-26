<script setup lang="ts">
/**
 * 线束详情的六个分区（一条自绘的标签条）。
 *
 * 为什么不用 `el-tabs`：这一版标签条上多了**计数角标**，而角标的颜色要表达
 * 「这个分区里有没有事」（`warn` = 能往下走但缺东西、`bad` = 挡事）。
 * Element Plus 的标签只收一段文字，塞不进这个语义；而计数是「哪里要看一眼」
 * 的唯一指示灯，不能省。
 *
 * 条高 35px、选中只加一条 2px 下划线：标签是目录，不是工具栏，视线最终要落在
 * 下面的表上（`el-tabs` 默认 40px + 主题色粗条，像一排按钮）。
 */
defineProps<{
  tabs: { id: string; label: string; count: number | null; tone: string; hint?: string }[]
  active: string
}>()

const emit = defineEmits<{ pick: [id: string] }>()
</script>

<template>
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
</template>

<style scoped>
.tabs {
  flex: 0 0 35px;
  display: flex;
  align-items: stretch;
  gap: 2px;
  padding: 0 10px;
  border-bottom: 1px solid var(--border);
  background: var(--panel);
  /* 分区变多后窄窗口里横向滚动，而不是把标签挤成两行字或裁掉 */
  overflow-x: auto;
  overflow-y: hidden;
  scrollbar-width: none;
}

.tabs::-webkit-scrollbar {
  display: none;
}

.tab {
  position: relative;
  flex: 0 0 auto;
  white-space: nowrap;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 12px;
  border: 0;
  background: transparent;
  font: inherit;
  font-size: var(--font-size-md);
  color: var(--muted);
  cursor: pointer;
}

.tab:hover {
  color: var(--text);
}

.tab.active {
  color: var(--text);
  font-weight: var(--font-weight-semibold);
}

.tab.active::after {
  content: '';
  position: absolute;
  left: 10px;
  right: 10px;
  bottom: -1px;
  height: 2px;
  border-radius: var(--radius-micro) var(--radius-micro) 0 0;
  background: var(--accent);
}

.cnt {
  min-width: 16px;
  height: 15px;
  padding: 0 4px;
  border-radius: var(--radius-control);
  background: var(--row-hover);
  color: var(--muted);
  font-size: var(--font-size-xs);
  font-style: normal;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-variant-numeric: tabular-nums;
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

html.is-android .tabs {
  flex-basis: 44px;
  padding: 0 6px;
}

html.is-android .tab {
  padding: 0 13px;
  font-size: var(--font-size-md);
}
</style>
