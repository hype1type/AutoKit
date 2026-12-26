<script setup lang="ts">
/**
 * 资料进度左栏（202px）：三栏完成度圆环 + 三栏进度条 + 筛选清单。
 * 纯展示：筛选条件由父组件持有，点击只 emit。
 */
import { computed } from 'vue'
import type { CoverageBoard } from '../../api/parser'
import type { CoverageCounts, CoverageFilter, CoverageSummary } from '../../ui/coverage'

const props = defineProps<{
  board: CoverageBoard
  summary: CoverageSummary
  counts: CoverageCounts
  filter: CoverageFilter
}>()

const emit = defineEmits<{ (e: 'filter', value: CoverageFilter): void }>()

const ringStyle = computed(() => ({
  background: `conic-gradient(var(--color-accent) 0 ${props.summary.percent}%, var(--color-surface-muted) ${props.summary.percent}% 100%)`
}))

const slots = computed(() =>
  props.board.slotNames.map((name, i) => {
    const have = props.board.slotHave[i] ?? 0
    const pct = props.board.total > 0 ? Math.round((have / props.board.total) * 100) : 0
    return { name, have, pct }
  })
)

const items = computed<{ value: CoverageFilter; label: string; tone: string; n: number }[]>(() => [
  { value: 'all', label: '全部分组', tone: 'ok', n: props.counts.all },
  { value: 'partial', label: '待补齐', tone: 'warn', n: props.counts.partial },
  { value: 'tech', label: '缺技术条件', tone: 'warn', n: props.counts.tech },
  { value: 'spec', label: '缺规格', tone: 'warn', n: props.counts.spec },
  { value: 'part', label: '缺标准件图', tone: 'warn', n: props.counts.part },
  { value: 'empty', label: '一张都没挂', tone: 'bad', n: props.counts.empty }
])
</script>

<template>
  <aside class="cov-left">
    <div class="panel ov">
      <div class="ring" :style="ringStyle">
        <div class="ring-in"><b>{{ summary.percent }}%</b></div>
      </div>
      <div class="ov-t">
        <b>三栏完成度</b>
        <span>{{ board.total }} 编号 · {{ board.groups.length }} 分组</span>
      </div>
    </div>

    <div class="panel slots">
      <div v-for="slot in slots" :key="slot.name" class="ds">
        <div class="ds-top">
          <span>{{ slot.name }}</span>
          <b>{{ slot.have }} / {{ board.total }}</b>
        </div>
        <div class="track"><i :class="{ warn: slot.pct < 100 }" :style="{ width: slot.pct + '%' }" /></div>
      </div>
    </div>

    <div class="panel filter">
      <div class="df-h">筛选</div>
      <button
        v-for="item in items"
        :key="item.value"
        class="df-item"
        :class="{ on: filter === item.value }"
        @click="emit('filter', item.value)"
      >
        <span class="dot" :class="item.tone" />
        <span class="df-label">{{ item.label }}</span>
        <span class="n">{{ item.n }}</span>
      </button>
    </div>
  </aside>
</template>

<style scoped>
.cov-left {
  width: 202px;
  flex: none;
  min-height: 0;
  overflow: auto;
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.panel {
  flex: none;
  background: var(--color-surface);
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.ov {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 11px 12px;
}

.ring {
  position: relative;
  width: 58px;
  height: 58px;
  flex: none;
  border-radius: 50%;
  display: grid;
  place-items: center;
}

.ring::after {
  content: '';
  position: absolute;
  inset: 5px;
  border-radius: 50%;
  background: var(--color-surface);
}

.ring-in {
  position: relative;
  z-index: 1;
  line-height: 1;
}

.ring-in b {
  font-family: var(--font-mono);
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-bold);
  color: var(--color-text);
  letter-spacing: -0.3px;
}

.ov-t {
  min-width: 0;
}

.ov-t b {
  display: block;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
}

.ov-t span {
  display: block;
  margin-top: 3px;
  font-size: var(--font-size-xs);
  line-height: 1.35;
  color: var(--color-text-muted);
}

.slots {
  padding: 9px 11px 10px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.ds-top {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  margin-bottom: 3px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.ds-top b {
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-medium);
}

.track {
  height: 5px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  overflow: hidden;
}

.track > i {
  display: block;
  height: 100%;
  border-radius: var(--radius-pill);
  background: var(--color-success);
}

.track > i.warn {
  background: var(--color-warning);
}

.filter {
  padding: 5px;
}

.df-h {
  padding: 5px 7px 4px;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-faint);
}

.df-item {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 7px;
  height: 29px;
  padding: 0 8px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  text-align: left;
}

.df-item:hover {
  background: var(--color-surface-hover);
}

.df-item.on {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
}

.dot {
  width: 6px;
  height: 6px;
  flex: none;
  border-radius: 50%;
  background: var(--color-text-faint);
}

.dot.ok {
  background: var(--color-success);
}

.dot.warn {
  background: var(--color-warning);
}

.dot.bad {
  background: var(--color-danger);
}

.df-label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.n {
  margin-left: auto;
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.df-item.on .n {
  color: var(--color-accent-soft-fg);
}

@media (max-width: 1180px) {
  .cov-left {
    width: 182px;
  }
}
</style>