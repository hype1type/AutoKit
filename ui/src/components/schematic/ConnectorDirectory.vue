<script setup lang="ts">
/** 左侧接插件目录：搜索 / 只看有问题 / 健康度一览，点击切换回路图。 */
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
const wiredCount = computed(() => props.outline.filter((item) => item.wired > 0).length)

function ratio(item: ConnectorOutlineRow): number {
  if (item.cavities <= 0) return 0
  return Math.max(0, Math.min(100, Math.round((item.used / item.cavities) * 100)))
}

function roleClass(role: string | undefined): string {
  return `role-${roleInfo(role).cls}`
}
</script>

<template>
  <aside class="directory">
    <div class="dir-head">
      <div>
        <div class="dir-title">接插件目录</div>
        <div class="dir-sub">{{ outline.length }} 只 · {{ wiredCount }} 只有线 · {{ issueCount }} 只有问题</div>
      </div>
      <span v-if="loading" class="dir-loading">读取中…</span>
    </div>
    <div class="dir-search">
      <span class="search-ico" aria-hidden="true">⌕</span>
      <input v-model="query" class="dir-search-input" type="search" placeholder="搜索编号 / 名称 / 型号…" aria-label="搜索接插件目录" />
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
  background: var(--sidebar-bg, var(--panel));
}
.dir-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
  padding: 12px 12px 8px;
}
.dir-title {
  font-size: 13px;
  font-weight: 700;
  color: var(--text);
}
.dir-sub {
  margin-top: 3px;
  font-size: 10.5px;
  color: var(--muted);
}
.dir-loading {
  font-size: 10.5px;
  color: var(--accent);
  white-space: nowrap;
}
.dir-search {
  display: flex;
  align-items: center;
  gap: 4px;
  margin: 0 12px;
  height: 30px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: 7px;
  background: var(--panel);
}
.dir-search-input {
  flex: 1 1 auto;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 12px;
  font-family: inherit;
}
.search-ico {
  color: var(--muted);
  font-size: 14px;
  line-height: 1;
}
.dir-chips {
  display: flex;
  gap: 6px;
  padding: 8px 12px 6px;
}
.chip {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  height: 24px;
  padding: 0 9px;
  border: 1px solid var(--border);
  border-radius: 12px;
  background: transparent;
  color: var(--muted);
  font-size: 11px;
  cursor: pointer;
  font-family: inherit;
}
.chip span {
  font-family: var(--font-mono);
  font-size: 10.5px;
}
.chip.active {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent);
  font-weight: 600;
}
.chip.danger.active {
  background: var(--error-soft, rgba(217, 59, 48, 0.12));
  border-color: var(--danger);
  color: var(--danger);
}
.dir-list {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding: 4px 8px 12px;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
.dir-item {
  display: block;
  width: 100%;
  text-align: left;
  border: 1px solid transparent;
  border-left: 3px solid transparent;
  border-radius: 7px;
  background: transparent;
  padding: 8px 9px;
  cursor: pointer;
  color: var(--text);
  font-family: inherit;
  transition: background 0.12s ease, border-color 0.12s ease;
}
.dir-item:hover {
  background: var(--row-hover);
}
.dir-item.active {
  background: var(--panel);
  border-color: var(--border);
  border-left-color: var(--accent);
  box-shadow: 0 1px 6px var(--shadow);
}
.item-top {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.item-code {
  font-size: 12.5px;
  font-weight: 700;
  font-family: var(--font-mono);
  color: var(--text);
}
.item-role {
  font-size: 9.5px;
  line-height: 16px;
  padding: 0 6px;
  border-radius: 8px;
  border: 1px solid var(--border);
  color: var(--muted);
  background: var(--panel-alt, var(--toolbar-bg));
}
.item-role.role-male {
  color: var(--accent);
  border-color: var(--accent-border, var(--accent));
  background: var(--accent-soft);
}
.item-role.role-female {
  color: var(--guide, #00897b);
  border-color: color-mix(in srgb, var(--guide, #00897b) 45%, transparent);
  background: color-mix(in srgb, var(--guide, #00897b) 10%, transparent);
}
.item-issues {
  margin-left: auto;
  font-size: 10px;
  font-weight: 600;
  color: var(--danger);
  white-space: nowrap;
}
.item-name {
  margin-top: 4px;
  font-size: 11.5px;
  color: var(--text);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.item-model {
  margin-top: 2px;
  font-size: 10px;
  color: var(--muted);
  font-family: var(--font-mono);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.item-meter {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 7px;
}
.meter-track {
  flex: 1 1 auto;
  height: 4px;
  border-radius: 2px;
  background: var(--border);
  overflow: hidden;
}
.meter-fill {
  height: 100%;
  border-radius: 2px;
  background: var(--accent);
}
.meter-text {
  font-size: 10px;
  color: var(--muted);
  font-family: var(--font-mono);
  white-space: nowrap;
}
.item-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 8px;
  margin-top: 6px;
  font-size: 10px;
  color: var(--muted);
}
.warn-text {
  color: var(--danger);
  font-weight: 600;
}
.dir-empty {
  padding: 24px 8px;
  text-align: center;
  color: var(--muted);
  font-size: 12px;
}
</style>