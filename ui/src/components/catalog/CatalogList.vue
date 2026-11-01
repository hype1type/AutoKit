<script setup lang="ts">
/**
 * 目录左栏：勾选框 + 编号 + 名称 + 挂图标记（与旧版 list.rs 的行结构一致）。
 *
 * 过滤全在前端做「纯展示筛选」：数据已经在手里（321 条），筛选条件是用户
 * 勾的 chip，没有业务规则 —— 检索规则仍然只在 core。
 */
import { computed, ref } from 'vue'

import type { CatalogRow } from '../../api/catalog'

const props = defineProps<{
  rows: CatalogRow[]
  slotNames: string[]
  active: string
  picks: string[]
}>()

const emit = defineEmits<{
  (e: 'select', code: string): void
  (e: 'toggle-pick', code: string): void
}>()

type Filter = 'all' | 'missing' | 'picked'
const filter = ref<Filter>('all')

const shown = computed(() => {
  if (filter.value === 'missing') return props.rows.filter((row) => row.slots.some((on) => !on))
  if (filter.value === 'picked') return props.rows.filter((row) => props.picks.includes(row.code))
  return props.rows
})

const pickSet = computed(() => new Set(props.picks))

const counts = computed(() => ({
  all: props.rows.length,
  missing: props.rows.filter((row) => row.slots.some((on) => !on)).length,
  picked: props.picks.length
}))

function togglePick(code: string) {
  emit('toggle-pick', code)
}

function toggleAllVisible() {
  const allPicked = shown.value.every((row) => pickSet.value.has(row.code))
  for (const row of shown.value) {
    const has = pickSet.value.has(row.code)
    if (allPicked ? has : !has) togglePick(row.code)
  }
}
</script>

<template>
  <div class="list">
    <div class="chips">
      <button class="chip" :class="{ on: filter === 'all' }" @click="filter = 'all'">
        全部 {{ counts.all }}
      </button>
      <button class="chip" :class="{ on: filter === 'missing' }" @click="filter = 'missing'">
        缺图 {{ counts.missing }}
      </button>
      <button class="chip" :class="{ on: filter === 'picked' }" @click="filter = 'picked'">
        选型 {{ counts.picked }}
      </button>
      <span class="fill" />
      <button class="chip ghost" title="把当前列表里没勾的全勾上 / 全取消" @click="toggleAllVisible">
        全选
      </button>
    </div>
    <div class="head">
      <span class="col-check" />
      <span class="col-code">编号</span>
      <span class="col-name">产品名称</span>
      <span class="col-dots">
        <i v-for="slot in slotNames" :key="slot" class="dot-title" :title="slot">{{ slot.slice(0, 1) }}</i>
      </span>
    </div>
    <div class="scroll">
      <div
        v-for="row in shown"
        :key="row.code"
        class="row"
        :class="{ active: row.code === active, picked: pickSet.has(row.code) }"
        @click="emit('select', row.code)"
      >
        <span class="col-check" @click.stop="togglePick(row.code)">
          <input type="checkbox" :checked="pickSet.has(row.code)" />
        </span>
        <span class="col-code mono">{{ row.code }}</span>
        <span class="col-name">{{ row.name }}</span>
        <span class="col-dots">
          <i
            v-for="(slot, i) in slotNames"
            :key="slot"
            class="dot"
            :class="{ on: row.slots[i] }"
            :title="`${slot}：${row.slots[i] ? '已挂图' : '缺图'}`"
          />
        </span>
      </div>
      <div v-if="shown.length === 0" class="empty hint">没有符合筛选的编号</div>
    </div>
  </div>
</template>

<style scoped>
.list {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-width: 0;
  background: var(--panel);
  border-right: 1px solid var(--border);
}

.chips {
  flex: none;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

.chip {
  font-size: 11px;
  padding: 2px 8px;
  border-radius: 10px;
  background: transparent;
  border: 1px solid var(--border);
  color: var(--muted);
}

.chip.on {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent-deep);
}

.chip.ghost {
  border-style: dashed;
}

.head,
.row {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 8px;
  font-size: 12px;
}

.head {
  flex: none;
  height: 22px;
  color: var(--muted);
  font-size: 11px;
  border-bottom: 1px solid var(--border);
}

.scroll {
  flex: 1;
  overflow: auto;
  padding-bottom: 8px;
}

.row {
  height: 24px;
  cursor: default;
}

.row:hover {
  background: var(--row-hover);
}

.row.active {
  background: var(--accent-soft);
}

.row.picked .col-code {
  color: var(--spec-ok);
}

.col-check {
  width: 16px;
  flex: none;
  display: flex;
  align-items: center;
}

.col-check input {
  width: 12px;
  height: 12px;
  margin: 0;
  padding: 0;
  cursor: pointer;
}

.col-code {
  width: 62px;
  flex: none;
  color: var(--accent-deep);
  font-weight: 600;
}

.col-name {
  flex: 1;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.col-dots {
  width: 52px;
  flex: none;
  display: flex;
  gap: 4px;
  align-items: center;
  justify-content: flex-end;
}

.dot-title {
  font-style: normal;
  font-size: 10px;
  color: var(--hint-text);
  line-height: 1;
}

.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--border);
  display: inline-block;
}

.dot.on {
  background: var(--spec-ok);
}

.empty {
  padding: 20px;
  text-align: center;
}

.fill {
  flex: 1;
}
</style>
