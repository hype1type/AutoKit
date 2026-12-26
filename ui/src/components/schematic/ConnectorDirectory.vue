<script setup lang="ts">
/** 左侧接插件选择栏：搜索 / 只看有问题 / 健康度概览与孔位点阵，点击切换接线图。 */
import { computed, ref } from 'vue'

import type { ConnectorOutlineRow } from '../../api/schematic'
import { filterOutline, roleInfo } from '../../ui/schematic'

const props = defineProps<{
  outline: ConnectorOutlineRow[]
  current: string
  loading?: boolean
}>()

const emit = defineEmits<{
  pick: [id: string]
}>()

const query = ref('')
const issueOnly = ref(false)
const visible = computed(() => filterOutline(props.outline, query.value, issueOnly.value))
const issueCount = computed(() => props.outline.filter((item) => (item.issues ?? 0) > 0).length)
const wiredConnectors = computed(() => props.outline.filter((item) => item.wired > 0).length)

function ratio(item: ConnectorOutlineRow): number {
  if (item.cavities <= 0) return 0
  return Math.max(0, Math.min(100, Math.round((item.used / item.cavities) * 100)))
}

function roleClass(role: string | undefined): string {
  return `role-${roleInfo(role).cls}`
}

/** 由孔位状态计数派生的小点阵：蓝=有线，红=悬空，黄=备用，灰=空置。最多画 48 点。 */
function dots(item: ConnectorOutlineRow): string[] {
  const cap = Math.min(Math.max(item.cavities, 0), 48)
  const wired = Math.min(Math.max(item.wired, 0), cap)
  const dangling = Math.min(Math.max(item.dangling ?? 0, 0), cap - wired)
  const spare = Math.min(Math.max(item.spare ?? 0, 0), cap - wired - dangling)
  const empty = Math.max(0, cap - wired - dangling - spare)
  const out: string[] = []
  for (let i = 0; i < wired; i += 1) out.push('used')
  for (let i = 0; i < dangling; i += 1) out.push('err')
  for (let i = 0; i < spare; i += 1) out.push('warn')
  for (let i = 0; i < empty; i += 1) out.push('')
  return out
}
</script>

<template>
  <aside class="directory">
    <div class="dir-head">
      <div>
        <div class="dir-title">接插件</div>
        <div class="dir-sub">{{ outline.length }} 只 · {{ wiredConnectors }} 只有线 · {{ issueCount }} 只有问题</div>
      </div>
      <span v-if="loading" class="dir-loading">读取中…</span>
    </div>

    <div class="dir-summary">
      <div class="dir-sum">
        <b>{{ outline.length }}</b>
        <span>接插件</span>
      </div>
      <div class="dir-sum">
        <b>{{ wiredConnectors }}</b>
        <span>有线</span>
      </div>
      <div class="dir-sum" :class="{ bad: issueCount > 0 }">
        <b>{{ issueCount }}</b>
        <span>待处理</span>
      </div>
    </div>

    <div class="dir-search">
      <span class="search-ico" aria-hidden="true">⌕</span>
      <input v-model="query" class="dir-search-input" type="search" placeholder="筛选编号 / 名称 / 型号…" aria-label="搜索接插件目录" />
    </div>
    <div class="dir-chips">
      <button class="chip" :class="{ active: !issueOnly }" type="button" @click="issueOnly = false">
        全部 <span>{{ outline.length }}</span>
      </button>
      <button class="chip danger" :class="{ active: issueOnly }" type="button" @click="issueOnly = true">
        有问题 <span>{{ issueCount }}</span>
      </button>
    </div>

    <div class="dir-list">
      <button
        v-for="item in visible"
        :key="item.id"
        class="dir-item"
        :class="{ active: item.id === current }"
        type="button"
        @click="emit('pick', item.id)"
      >
        <div class="item-top">
          <span class="item-code">{{ item.code || '未编号' }}</span>
          <span class="item-role" :class="roleClass(item.role)">{{ roleInfo(item.role).gender }}</span>
          <span v-if="(item.issues ?? 0) > 0" class="item-issues">{{ item.issues }} 问题</span>
        </div>
        <div class="item-name">{{ item.name || '未填名称' }}</div>
        <div class="item-model">{{ item.model || '未填型号' }}</div>
        <div class="item-meter">
          <div class="meter-track"><div class="meter-fill" :style="{ width: `${ratio(item)}%` }" /></div>
          <span class="meter-text">{{ item.used }}/{{ item.cavities }} 孔</span>
        </div>
        <div
          class="item-dots"
          :aria-label="`有线 ${item.wired}，备用 ${item.spare ?? 0}，空置 ${item.empty ?? 0}，悬空 ${item.dangling ?? 0}`"
        >
          <i v-for="(dot, i) in dots(item)" :key="i" :class="dot" />
          <span v-if="item.cavities > 48" class="dots-more">+{{ item.cavities - 48 }}</span>
        </div>
        <div class="item-meta">
          <span>有线 {{ item.wired }}</span>
          <span v-if="(item.spare ?? 0) > 0">备用 {{ item.spare }}</span>
          <span v-if="(item.empty ?? 0) > 0">空置 {{ item.empty }}</span>
          <span v-if="(item.dangling ?? 0) > 0" class="warn-text">悬空 {{ item.dangling }}</span>
        </div>
      </button>
      <div v-if="visible.length === 0" class="dir-empty">
        {{ outline.length === 0 ? '这条线束还没有接插件' : '没有匹配的接插件' }}
      </div>
    </div>
  </aside>
</template>

<style scoped>
.directory {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  border-right: 1px solid var(--border);
  background: var(--color-surface-subtle, var(--panel));
}
.dir-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
  padding: 11px 11px 7px;
}
.dir-title {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-bold);
  color: var(--text);
}
.dir-sub {
  margin-top: 2px;
  font-size: var(--font-size-2xs);
  color: var(--muted);
}
.dir-loading {
  font-size: var(--font-size-2xs);
  color: var(--accent);
  white-space: nowrap;
}
.dir-summary {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 5px;
  padding: 0 10px 8px;
}
.dir-sum {
  padding: 5px 7px;
  border: 1px solid var(--color-border-soft, var(--border));
  border-radius: var(--radius-control);
  background: var(--panel);
}
.dir-sum b {
  display: block;
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  line-height: 1.15;
  font-weight: var(--font-weight-semibold);
  color: var(--text);
}
.dir-sum span {
  display: block;
  margin-top: 2px;
  font-size: 9px;
  color: var(--muted);
}
.dir-sum.bad b {
  color: var(--danger);
}
.dir-search {
  display: flex;
  align-items: center;
  gap: 5px;
  margin: 0 10px 7px;
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
}
.dir-search:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 12%, transparent);
}
.dir-search-input {
  flex: 1 1 auto;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: var(--font-size-xs);
  font-family: inherit;
}
.dir-search-input::placeholder {
  color: var(--color-text-faint, var(--muted));
}
.search-ico {
  color: var(--color-text-faint, var(--muted));
  font-size: var(--font-size-md);
  line-height: 1;
}
.dir-chips {
  display: flex;
  gap: 5px;
  padding: 0 10px 7px;
}
.chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 22px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-pill);
  background: var(--panel);
  color: var(--muted);
  font-size: var(--font-size-2xs);
  cursor: pointer;
  font-family: inherit;
}
.chip span {
  font-family: var(--font-mono);
  font-size: 9.5px;
  font-weight: var(--font-weight-semibold);
}
.chip.active {
  background: var(--accent-soft);
  border-color: var(--accent-border, var(--accent));
  color: var(--accent-deep, var(--accent));
  font-weight: var(--font-weight-semibold);
}
.chip.danger.active {
  background: var(--color-danger-soft, var(--danger-soft));
  border-color: var(--danger);
  color: var(--danger);
}
.dir-list {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding: 0 7px 10px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.dir-item {
  position: relative;
  display: block;
  width: 100%;
  text-align: left;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  padding: 8px 9px 7px 11px;
  cursor: pointer;
  color: var(--text);
  font-family: inherit;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}
.dir-item:hover {
  background: var(--panel);
  border-color: var(--color-border-soft, var(--border));
}
.dir-item.active {
  background: var(--panel);
  border-color: var(--accent-border, var(--accent));
  box-shadow: var(--shadow-sm);
}
.dir-item.active::before {
  content: '';
  position: absolute;
  left: 0;
  top: 9px;
  bottom: 9px;
  width: 2.5px;
  border-radius: 0 var(--radius-micro) var(--radius-micro) 0;
  background: var(--accent);
}
.item-top {
  display: flex;
  align-items: center;
  gap: 5px;
  min-width: 0;
}
.item-code {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  font-family: var(--font-mono);
  color: var(--text);
  letter-spacing: 0.2px;
}
.item-role {
  display: inline-flex;
  align-items: center;
  height: 17px;
  padding: 0 5px;
  border-radius: var(--radius-micro);
  font-size: 9px;
  font-weight: var(--font-weight-semibold);
  line-height: 1;
  border: 1px solid var(--border);
  color: var(--muted);
  background: var(--panel-alt, var(--toolbar-bg));
}
.item-role.role-male {
  color: var(--accent-deep, var(--accent));
  border-color: var(--accent-border, var(--accent));
  background: var(--accent-soft);
}
.item-role.role-female {
  color: var(--color-guide, var(--accent));
  border-color: color-mix(in srgb, var(--color-guide, var(--accent)) 45%, transparent);
  background: color-mix(in srgb, var(--color-guide, var(--accent)) 10%, transparent);
}
.item-issues {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  font-size: 9px;
  font-weight: var(--font-weight-semibold);
  color: var(--danger);
  white-space: nowrap;
}
.item-issues::before {
  content: '';
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--danger);
}
.item-name {
  margin-top: 3px;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.item-model {
  margin-top: 1px;
  font-size: 9px;
  color: var(--color-text-faint, var(--muted));
  font-family: var(--font-mono);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.item-meter {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 6px;
}
.meter-track {
  flex: 1 1 auto;
  height: 3px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted, var(--border));
  overflow: hidden;
}
.meter-fill {
  height: 100%;
  border-radius: var(--radius-pill);
  background: var(--accent);
}
.meter-text {
  font-size: 9px;
  color: var(--muted);
  font-family: var(--font-mono);
  white-space: nowrap;
}
.item-dots {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 2px;
  margin-top: 5px;
}
.item-dots i {
  display: block;
  width: 4.5px;
  height: 4.5px;
  border-radius: 50%;
  background: var(--border);
}
.item-dots i.used {
  background: color-mix(in srgb, var(--accent) 58%, transparent);
}
.item-dots i.warn {
  background: var(--warning, #d9a548);
}
.item-dots i.err {
  background: var(--danger);
}
.dots-more {
  font-family: var(--font-mono);
  font-size: 8px;
  color: var(--muted);
  margin-left: 2px;
}
.item-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 3px 7px;
  margin-top: 5px;
  font-size: 9px;
  color: var(--muted);
}
.warn-text {
  color: var(--danger);
  font-weight: var(--font-weight-semibold);
}
.dir-empty {
  padding: 24px 8px;
  text-align: center;
  color: var(--muted);
  font-size: var(--font-size-sm);
}
</style>