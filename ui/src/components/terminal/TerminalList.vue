<script setup lang="ts">
/**
 * 端子查询中栏（332px）：搜索 + 按组分类的代号清单。
 *
 * 空查询词时按分组归段（组头吸顶）；有查询词时平铺命中结果，
 * 别名命中会带「别名 xxx」标签。纯展示：选中的代号由父组件持有，点击只 emit。
 */
import { computed } from 'vue'
import { Close, Search } from '@element-plus/icons-vue'

import type { EntryHit } from '../../ui/terminalBook'
import {
  groupToneOf,
  sectionHits,
  type GroupStat
} from '../../ui/terminalQuery'

const props = defineProps<{
  hits: EntryHit[]
  /** 这一册一共几条（右上角计数用）。 */
  total: number
  /** 套分组 / 类型筛选之前的命中数：用来区分「筛选筛没了」和「这一册真查不到」。 */
  unfilteredCount: number
  groups: GroupStat[]
  query: string
  activeCode: string
  otherBookId?: string
  otherBookName?: string
}>()

const emit = defineEmits<{
  (e: 'update:query', value: string): void
  (e: 'pick', code: string): void
  (e: 'reset'): void
  (e: 'switch-book', id: string): void
}>()

const sections = computed(() => sectionHits(props.hits, props.groups))
const grouped = computed(() => !props.query.trim())
const hasQuery = computed(() => props.query.trim().length > 0)

function toneClass(name: string): string {
  return `gt-${groupToneOf(name, props.groups)}`
}

function onInput(event: Event) {
  emit('update:query', (event.target as HTMLInputElement).value)
}
</script>

<template>
  <section class="term-list">
    <div class="list-head">
      <div class="searchbox">
        <el-icon class="sb-ico"><Search /></el-icon>
        <input
          :value="query"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="代号 / 别名 / 功能名，如 30、KL30、常电"
          @input="onInput"
        />
        <button
          v-if="query"
          type="button"
          class="sb-clear"
          title="清空搜索"
          @click="emit('update:query', '')"
        >
          <el-icon><Close /></el-icon>
        </button>
      </div>
      <span class="count-pill">{{ hits.length }}<span class="of"> / {{ total }}</span></span>
    </div>

    <div class="list-scroll">
      <template v-if="hits.length">
        <template v-if="grouped">
          <template v-for="section in sections" :key="section.name">
            <div class="group-head">
              <span class="gh-name">
                <i class="rail-dot" :class="toneClass(section.name)" />
                {{ section.name }}
              </span>
              <span class="gh-count">{{ section.hits.length }}</span>
              <span class="gh-line" />
            </div>
            <button
              v-for="hit in section.hits"
              :key="hit.entry.code"
              type="button"
              class="list-row"
              :class="{ on: hit.entry.code === activeCode }"
              @click="emit('pick', hit.entry.code)"
            >
              <span class="row-code">{{ hit.entry.code }}</span>
              <span class="row-name">{{ hit.entry.name || '（没写名称）' }}</span>
            </button>
          </template>
        </template>
        <template v-else>
          <button
            v-for="hit in hits"
            :key="hit.entry.code"
            type="button"
            class="list-row"
            :class="{ on: hit.entry.code === activeCode }"
            @click="emit('pick', hit.entry.code)"
          >
            <span class="row-code">{{ hit.entry.code }}</span>
            <span class="row-name">{{ hit.entry.name || '（没写名称）' }}</span>
            <span v-if="hit.how === 'alias'" class="row-alias">别名 {{ hit.hit }}</span>
          </button>
        </template>
      </template>

      <div v-else-if="unfilteredCount > 0" class="empty">
        <span class="empty-ico"><el-icon><Search /></el-icon></span>
        <b>当前筛选条件下没有代号</b>
        <p>换一个分组 / 类型，或者重置筛选看全部。</p>
        <div class="empty-actions">
          <button type="button" class="mini-btn" @click="emit('reset')">重置筛选</button>
        </div>
      </div>

      <div v-else class="empty">
        <span class="empty-ico"><el-icon><Search /></el-icon></span>
        <template v-if="hasQuery">
          <b>这一册里查不到「{{ query.trim() }}」</b>
          <p>
            换个写法试试（<code>KL30</code> = <code>30</code>，<code>CAN-H</code> = <code>CAN_H</code>），
            或者换一册；确实没有就进「设置 → 端子代号」补一条。
          </p>
          <div class="empty-actions">
            <button
              v-if="otherBookId"
              type="button"
              class="mini-btn"
              @click="emit('switch-book', otherBookId)"
            >
              换到 {{ otherBookName }}
            </button>
            <button type="button" class="mini-btn" @click="emit('update:query', '')">清空搜索</button>
          </div>
        </template>
        <template v-else>
          <b>这一册还没有代号</b>
          <p>可以进「设置 → 端子代号」补一条，或者换一册。</p>
        </template>
      </div>
    </div>
  </section>
</template>

<style scoped>
.term-list {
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

.list-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 9px;
  border-bottom: 1px solid var(--color-border-subtle);
  background: var(--color-surface-subtle);
}

.searchbox {
  display: flex;
  align-items: center;
  gap: 7px;
  height: 30px;
  padding: 0 9px;
  min-width: 0;
  flex: 1;
  background: var(--color-surface);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  transition: border-color var(--transition-fast), box-shadow var(--transition-fast);
}

.searchbox:focus-within {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 3px var(--color-accent-soft);
}

.sb-ico {
  flex: none;
  font-size: var(--font-size-lg);
  color: var(--color-text-muted);
}

.searchbox input {
  flex: 1;
  min-width: 0;
  height: 100%;
  padding: 0;
  border: 0;
  outline: 0;
  background: transparent;
  color: var(--color-text);
  font: 12.5px/1 var(--font-ui);
}

.searchbox input::placeholder {
  color: var(--color-text-placeholder);
}

.sb-clear {
  flex: none;
  width: 18px;
  height: 18px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--color-text-muted);
  display: grid;
  place-items: center;
  cursor: pointer;
  font-size: var(--font-size-xs);
}

.sb-clear:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.count-pill {
  flex: none;
  height: 22px;
  padding: 0 8px;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.count-pill .of {
  color: var(--color-text-muted);
  font-weight: var(--font-weight-medium);
}

.list-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 3px 6px 10px;
}

.group-head {
  position: sticky;
  top: 0;
  z-index: 2;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 9px 8px 5px;
  background: var(--color-surface);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  color: var(--color-text-muted);
  letter-spacing: 0.03em;
}

.gh-name {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  white-space: nowrap;
}

.gh-count {
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-faint);
  font-variant-numeric: tabular-nums;
}

.gh-line {
  flex: 1;
  height: 1px;
  background: var(--color-border-subtle);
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

.list-row {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 7px 8px;
  border: 0;
  border-radius: var(--radius-md);
  background: transparent;
  text-align: left;
  cursor: pointer;
  color: var(--color-text);
}

.list-row:hover {
  background: var(--color-row-hover);
}

.list-row.on {
  background: var(--color-accent-soft);
}

.list-row.on::before {
  content: '';
  position: absolute;
  left: 0;
  top: 8px;
  bottom: 8px;
  width: 3px;
  border-radius: var(--radius-micro);
  background: var(--color-accent);
}

.row-code {
  flex: none;
  min-width: 56px;
  max-width: 86px;
  font: 700 12.5px/1.35 var(--font-mono);
  color: var(--color-accent-soft-fg);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.row-name {
  flex: 1;
  min-width: 0;
  font-size: var(--font-size-md);
  color: var(--color-text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.row-alias {
  flex: none;
  padding: 2px 5px;
  border-radius: var(--radius-sm);
  background: var(--color-accent-soft);
  border: 1px solid var(--color-accent-border);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  white-space: nowrap;
}

.empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  text-align: center;
  gap: 7px;
  padding: 34px 18px;
  color: var(--color-text-muted);
}

.empty-ico {
  width: 40px;
  height: 40px;
  border-radius: var(--radius-xl);
  background: var(--color-surface-muted);
  color: var(--color-text-faint);
  display: grid;
  place-items: center;
  font-size: 19px;
  margin-bottom: 2px;
}

.empty b {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text);
}

.empty p {
  margin: 0;
  max-width: 290px;
  font-size: var(--font-size-sm);
  line-height: 1.75;
  color: var(--color-text-muted);
}

.empty code {
  padding: 1px 4px;
  border-radius: var(--radius-xs);
  background: var(--color-surface-muted);
  color: var(--color-text-secondary);
  font-family: var(--font-mono);
  font-size: var(--font-size-xs);
}

.empty-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 6px;
  margin-top: 7px;
}

.mini-btn {
  height: 25px;
  padding: 0 8px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font: 600 11.5px/1 var(--font-ui);
  cursor: pointer;
  white-space: nowrap;
}

.mini-btn:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
  color: var(--color-text);
}
</style>