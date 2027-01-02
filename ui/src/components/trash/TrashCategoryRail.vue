<script setup lang="ts">
/**
 * 回收站左侧分类栏（方案 A）。
 *
 * 只负责把各类回收站按用途分组画出来并转发选中事件；数量由父组件按当前数据算好传进来，
 * 这里不读盘、不复制任何状态。
 */
import { computed, type Component } from 'vue'
import { Box, Collection, Document, DocumentChecked, Files, Folder, InfoFilled, List, Notebook, Picture, Refresh, Timer } from '@element-plus/icons-vue'

import type { TrashTab } from '../../composables/useTrashActions'

interface RailItem {
  id: TrashTab
  label: string
  count: number
}

const props = defineProps<{
  groups: { title: string; items: RailItem[] }[]
  active: TrashTab
  total: number
}>()

const kindCount = computed(() => props.groups.reduce((sum, group) => sum + group.items.length, 0))

const emit = defineEmits<{ (e: 'select', id: TrashTab): void }>()

const ICONS: Record<TrashTab, Component> = {
  harnesses: Box,
  projects: Folder,
  images: Picture,
  pages: Document,
  schematics: Document,
  templates: Files,
  entries: List,
  history: Timer,
  sync: Refresh,
  leftovers: Files,
  codebooks: Notebook,
  checks: DocumentChecked,
  records: Collection
}
</script>

<template>
  <aside class="cat-rail" aria-label="回收站分类">
    <div class="rail-head">
      <div class="rail-title">回收站</div>
      <div class="rail-sub">{{ kindCount }} 类本地回收站，按来源分类查看与清理</div>
    </div>

    <div class="rail-total">
      <div class="big">{{ total }}<small>项</small></div>
      <div class="size">共 {{ kindCount }} 类</div>
    </div>

    <div v-for="group in groups" :key="group.title" class="rail-group">
      <div class="rail-label">{{ group.title }}</div>
      <button
        v-for="item in group.items"
        :key="item.id"
        class="rail-item"
        :class="{ active: active === item.id, zero: item.count === 0 }"
        type="button"
        :data-tab="item.id"
        @click="emit('select', item.id)"
      >
        <el-icon class="rail-ico"><component :is="ICONS[item.id]" /></el-icon>
        <span class="rail-name">{{ item.label }}</span>
        <span class="count">{{ item.count }}</span>
      </button>
    </div>

    <div class="rail-note">
      <el-icon class="rail-note-ico"><InfoFilled /></el-icon>
      <span>除「历史遗留」外均可还原；「清空这一栏」不可恢复，会先弹窗确认。</span>
    </div>
  </aside>
</template>

<style scoped>
.cat-rail {
  width: 194px;
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 11px;
  padding: 14px 10px 12px;
  background: var(--color-surface);
  border-right: 1px solid var(--color-border-subtle);
  overflow: auto;
}

.rail-head {
  padding: 1px 6px 0;
}

.rail-title {
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-bold);
  color: var(--color-text);
}

.rail-sub {
  margin-top: 3px;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  line-height: 1.5;
}

.rail-total {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle);
  box-shadow: var(--shadow-sm);
}

.rail-total .big {
  font-size: var(--font-size-2xl);
  font-weight: var(--font-weight-bold);
  line-height: 1;
  color: var(--color-text);
  font-variant-numeric: tabular-nums;
}

.rail-total .big small {
  margin-left: 3px;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-normal);
  color: var(--color-text-muted);
}

.rail-total .size {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
  white-space: nowrap;
}

.rail-group {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.rail-label {
  padding: 2px 8px 3px;
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
  letter-spacing: 0.3px;
}

.rail-item {
  width: 100%;
  height: 30px;
  padding: 0 8px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-secondary);
  font: inherit;
  font-size: var(--font-size-sm);
  display: flex;
  align-items: center;
  gap: 7px;
  cursor: pointer;
  text-align: left;
  transition: background var(--transition-fast), color var(--transition-fast);
}

.rail-item:hover {
  background: var(--color-surface-hover);
}

.rail-ico {
  flex: none;
  font-size: var(--font-size-lg);
  color: var(--color-text-faint);
}

.rail-name {
  min-width: 0;
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rail-item .count {
  margin-left: auto;
  min-width: 19px;
  height: 17px;
  padding: 0 5px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  line-height: 17px;
  text-align: center;
  font-variant-numeric: tabular-nums;
}

.rail-item.active {
  background: var(--color-accent-soft-subtle);
  /* 深色主题里 --color-accent-deep 是 hover 背景用的深色，浅底上的字要用 soft-fg */
  color: var(--color-accent-soft-fg);
  font-weight: var(--font-weight-semibold);
  box-shadow: inset 3px 0 0 var(--color-accent);
}

.rail-item.active .rail-ico {
  color: var(--color-accent);
}

.rail-item.active .count {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.rail-item.zero .count {
  border: 1px solid var(--color-border-subtle);
  background: transparent;
  color: var(--color-text-faint);
}

.rail-note {
  margin-top: auto;
  display: flex;
  gap: 7px;
  padding: 9px;
  border: 1px solid var(--color-border-subtle);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle);
  color: var(--color-text-muted);
  font-size: var(--font-size-xs);
  line-height: 1.55;
}

.rail-note-ico {
  flex: none;
  margin-top: 2px;
  font-size: var(--font-size-md);
  color: var(--color-accent);
}
</style>
