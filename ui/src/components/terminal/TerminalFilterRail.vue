<script setup lang="ts">
/**
 * 端子查询左栏（178px）：按分组 / 类型筛选。
 * 纯展示：筛选条件由父组件持有，点击只 emit。
 */
import { ALL, GROUP_TONES, type GroupStat, type KindStat } from '../../ui/terminalQuery'

defineProps<{
  groups: GroupStat[]
  kinds: KindStat[]
  total: number
  group: string
  kind: string
  hasFilter: boolean
}>()

const emit = defineEmits<{
  (e: 'pick-group', value: string): void
  (e: 'pick-kind', value: string): void
  (e: 'reset'): void
}>()
</script>

<template>
  <aside class="term-rail">
    <div class="rail-head">
      <span>按分组筛选</span>
      <span v-if="hasFilter" class="rail-on">已筛选</span>
    </div>
    <div class="rail-scroll">
      <button
        type="button"
        class="rail-item"
        :class="{ on: group === ALL }"
        @click="emit('pick-group', ALL)"
      >
        <i class="rail-dot" :class="`gt-${0 % GROUP_TONES}`" />
        <span class="rn">全部</span>
        <span class="n">{{ total }}</span>
      </button>

      <button
        v-for="(item, index) in groups"
        :key="item.name"
        type="button"
        class="rail-item"
        :class="{ on: group === item.name }"
        @click="emit('pick-group', item.name)"
      >
        <i class="rail-dot" :class="`gt-${index % GROUP_TONES}`" />
        <span class="rn" :title="item.name">{{ item.name }}</span>
        <span class="n">{{ item.count }}</span>
      </button>

      <template v-if="kinds.length">
        <div class="rail-sec">按类型</div>
        <div class="type-grid">
          <button
            type="button"
            class="type-btn"
            :class="{ on: kind === ALL }"
            @click="emit('pick-kind', ALL)"
          >
            全部
          </button>
          <button
            v-for="item in kinds"
            :key="item.name"
            type="button"
            class="type-btn"
            :class="{ on: kind === item.name }"
            :title="`${item.name} · ${item.count} 条`"
            @click="emit('pick-kind', item.name)"
          >
            {{ item.name }}
          </button>
        </div>
      </template>
      <div v-else class="rail-tip">这一册没有填写「类型」字段，可按分组浏览。</div>

      <button v-if="hasFilter" type="button" class="rail-reset" @click="emit('reset')">
        重置全部筛选
      </button>
    </div>
  </aside>
</template>

<style scoped>
.term-rail {
  min-width: 0;
  min-height: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-sm);
}

.rail-head {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 11px 12px 7px;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  color: var(--color-text-muted);
  letter-spacing: 0.04em;
}

.rail-on {
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0;
}

.rail-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 2px 7px 10px;
}

.rail-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 7px 8px;
  margin-bottom: 2px;
  border: 0;
  border-radius: var(--radius-md);
  background: transparent;
  cursor: pointer;
  color: var(--color-text-secondary);
  font: 500 12px/1.3 var(--font-ui);
  text-align: left;
}

.rail-item:hover {
  background: var(--color-row-hover);
}

.rail-item.on {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-bold);
}

.rail-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex: none;
  display: inline-block;
}

.gt-0 {
  background: var(--tag-tone-0-fg);
}
.gt-1 {
  background: var(--tag-tone-1-fg);
}
.gt-2 {
  background: var(--tag-tone-2-fg);
}
.gt-3 {
  background: var(--tag-tone-3-fg);
}
.gt-4 {
  background: var(--tag-tone-4-fg);
}

.rail-item .rn {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rail-item .n {
  flex: none;
  min-width: 22px;
  height: 18px;
  padding: 0 5px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-variant-numeric: tabular-nums;
}

.rail-item.on .n {
  background: var(--color-surface);
  color: var(--color-accent-soft-fg);
}

.rail-sec {
  margin: 9px 7px 6px;
  padding-top: 10px;
  border-top: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  color: var(--color-text-faint);
  letter-spacing: 0.05em;
}

.type-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 5px;
  padding: 0 7px;
}

.type-btn {
  height: 25px;
  border: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
  border-radius: var(--radius-md);
  font: 500 11.5px/1 var(--font-ui);
  color: var(--color-text-secondary);
  cursor: pointer;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 4px;
  white-space: nowrap;
}

.type-btn:hover {
  background: var(--color-surface-hover);
}

.type-btn.on {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-bold);
}

.rail-tip {
  padding: 8px 12px 0;
  font-size: var(--font-size-xs);
  line-height: 1.6;
  color: var(--color-text-faint);
}

.rail-reset {
  margin: 10px 7px 0;
  width: calc(100% - 14px);
  height: 26px;
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-md);
  background: transparent;
  color: var(--color-text-muted);
  font: 500 11.5px/1 var(--font-ui);
  cursor: pointer;
}

.rail-reset:hover {
  border-color: var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  background: var(--color-accent-soft-subtle);
}
</style>