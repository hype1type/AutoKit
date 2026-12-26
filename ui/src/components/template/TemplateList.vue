<script setup lang="ts">
/**
 * 数据模板页左栏：模板库卡片（方案 A）。
 *
 * 结构 / 交互照旧：嵌套分组、搜索、多选、拖拽归类都保留；只是外观换成 Demo A 的
 * 圆角模板库。`GroupTreeNodeView` 的 `.entry[data-id]` / `.group-head[data-group]`
 * 与拖拽 class 一个都不改名。
 */
import { computed, ref } from 'vue'
import { Expand, Fold, FolderAdd, Plus, Search, Select } from '@element-plus/icons-vue'

import type { TemplateMeta } from '../../api/pages'
import { filterTree } from '../../ui/groupTree'
import type { GroupTreeNode } from '../../ui/groupTree'
import GroupTreeNodeView from '../common/GroupTreeNode.vue'

const props = defineProps<{
  metas: TemplateMeta[]
  groups: GroupTreeNode<TemplateMeta>[]
  activeName: string
  dirty: boolean
  multiMode: boolean
  selected: Set<string>
  allPicked: boolean
  collapsed: Record<string, boolean>
  dragId: string
  dragOverId: string
  dragAfter: boolean
  dragOverGroup: string | null
}>()

const emit = defineEmits<{
  (e: 'open', name: string): void
  (e: 'create'): void
  (e: 'add-group'): void
  (e: 'add-subgroup', id: string): void
  (e: 'toggle-multi'): void
  (e: 'toggle-all', on: boolean): void
  (e: 'delete-selected'): void
  (e: 'toggle-pick', name: string, on: boolean): void
  (e: 'toggle-collapse', id: string): void
  (e: 'expand-all'): void
  (e: 'collapse-all'): void
  (e: 'rename-group', id: string): void
  (e: 'remove-group', id: string): void
  (e: 'drag-start', name: string, event: PointerEvent): void
}>()

const keyword = ref('')
const pickFilter = ref<'all' | 'table' | 'locked'>('all')

const searching = computed(() => keyword.value.trim() !== '')

/** 搜索结果（按分组树筛，保留命中的祖先组）。 */
const searched = computed(() =>
  filterTree(props.groups, keyword.value, (item, kw) => {
    const meta = item as TemplateMeta
    return `${meta.name} ${meta.title ?? ''} ${meta.note ?? ''}`.toLowerCase().includes(kw)
  })
)

function keptByChip(meta: TemplateMeta): boolean {
  if (pickFilter.value === 'table') return meta.hasTable
  if (pickFilter.value === 'locked') return meta.locked
  return true
}

/** 第二道筛选：分组树里只留满足筛选的模板。 */
function filterChipTree(nodes: GroupTreeNode<TemplateMeta>[]): GroupTreeNode<TemplateMeta>[] {
  if (pickFilter.value === 'all') return nodes
  const out: GroupTreeNode<TemplateMeta>[] = []
  for (const node of nodes) {
    const entries = node.entries.filter(keptByChip)
    const children = filterChipTree(node.children)
    const total = entries.length + children.reduce((sum, child) => sum + child.total, 0)
    if (entries.length === 0 && children.length === 0 && node.id !== '') continue
    out.push({ ...node, entries, children, total })
  }
  return out
}

const shown = computed(() => filterChipTree(searched.value))
const noHit = computed(() => (searching.value || pickFilter.value !== 'all') && shown.value.length === 0)

const usedCount = computed(() => props.metas.filter((m) => m.hasTable).length)
const lockedCount = computed(() => props.metas.filter((m) => m.locked).length)

const rowState = computed(() => ({
  activeId: props.activeName,
  multiMode: props.multiMode,
  selected: props.selected,
  collapsed: props.collapsed,
  dragId: props.dragId,
  dragOverId: props.dragOverId,
  dragAfter: props.dragAfter,
  dragOverGroup: props.dragOverGroup,
  forceOpen: searching.value || pickFilter.value !== 'all'
}))

function metaLine(meta: TemplateMeta): string {
  if (meta.error) return `读不出来：${meta.error}`
  const parts = [`${meta.blocks} 个字段`]
  if (meta.hasTable) parts.push('带表')
  if (meta.locked) parts.push('随页锁定')
  return parts.join(' · ')
}

function rowTone(meta: TemplateMeta): string {
  if (meta.error) return 't-amber'
  if (meta.locked) return 't-purple'
  if (meta.hasTable) return 't-teal'
  return 't-blue'
}

function rowGlyph(meta: TemplateMeta): string {
  if (meta.error) return '!'
  if (meta.locked) return '锁'
  if (meta.hasTable) return '表'
  return '模'
}
</script>

<template>
  <aside class="dw-lib narrow tpl-side">
    <div class="dw-lib-head">
      <div class="dw-lib-title">
        <b>模板库</b>
        <small>{{ metas.length }} 份模板 · {{ groups.length }} 个分组</small>
      </div>
      <button type="button" class="dw-lib-mini" title="新建模板" @click="emit('create')">
        <Plus />
      </button>
    </div>

    <div class="dw-lib-search filter-bar">
      <div class="dw-search">
        <Search />
        <input v-model="keyword" type="search" placeholder="搜索模板…" />
      </div>
      <button type="button" class="tool" title="全部展开" @click="emit('expand-all')">
        <Expand />
      </button>
      <button type="button" class="tool" title="全部收起" @click="emit('collapse-all')">
        <Fold />
      </button>
    </div>

    <div class="dw-lib-filters">
      <button
        type="button"
        class="dw-lib-chip"
        :class="{ on: pickFilter === 'all' }"
        @click="pickFilter = 'all'"
      >
        全部
      </button>
      <button
        type="button"
        class="dw-lib-chip"
        :class="{ on: pickFilter === 'table' }"
        @click="pickFilter = 'table'"
      >
        带表 {{ usedCount }}
      </button>
      <button
        type="button"
        class="dw-lib-chip"
        :class="{ on: pickFilter === 'locked' }"
        @click="pickFilter = 'locked'"
      >
        锁定 {{ lockedCount }}
      </button>
    </div>

    <div v-if="multiMode" class="dw-multi-bar multi-bar">
      <button
        type="button"
        class="dw-chk"
        :class="{ on: allPicked }"
        title="全选 / 取消全选"
        @click="emit('toggle-all', !allPicked)"
      >
        {{ allPicked ? '✓' : '' }}
      </button>
      <b>已选 {{ selected.size }}</b>
      <span class="fill" />
      <button
        type="button"
        class="dw-btn danger-ghost sm"
        :disabled="selected.size === 0"
        @click="emit('delete-selected')"
      >
        删除所选
      </button>
    </div>

    <div class="dw-lib-scroll">
      <GroupTreeNodeView
        v-for="node in shown"
        :key="node.id || '__none'"
        :node="node"
        :state="rowState"
        :nested="true"
        @toggle-collapse="emit('toggle-collapse', $event)"
        @rename-group="emit('rename-group', $event)"
        @remove-group="emit('remove-group', $event)"
        @add-subgroup="emit('add-subgroup', $event)"
        @row-click="(item) => emit('open', (item as TemplateMeta).name)"
        @row-pointerdown="(item, event) => emit('drag-start', (item as TemplateMeta).name, event)"
      >
        <template #row="{ item }">
          <div
            class="dw-row entry-row"
            :class="{ on: !multiMode && (item as TemplateMeta).name === activeName }"
            :title="
              (item as TemplateMeta).error
                ? `读不出来：${(item as TemplateMeta).error}`
                : (item as TemplateMeta).note || (item as TemplateMeta).name
            "
          >
            <button
              v-if="multiMode"
              type="button"
              class="dw-chk pick"
              :class="{ on: selected.has(item.id) }"
              @click.stop="emit('toggle-pick', (item as TemplateMeta).name, !selected.has(item.id))"
            >
              {{ selected.has(item.id) ? '✓' : '' }}
            </button>
            <span class="dw-row-ico" :class="rowTone(item as TemplateMeta)">
              {{ rowGlyph(item as TemplateMeta) }}
            </span>
            <div class="dw-row-main entry-main">
              <b
                class="name"
                :class="{ broken: Boolean((item as TemplateMeta).error) }"
              >{{ (item as TemplateMeta).title }}</b>
              <small class="meta">{{ metaLine(item as TemplateMeta) }}</small>
            </div>
            <div class="dw-row-side">
              <span
                v-if="(item as TemplateMeta).name === activeName && dirty"
                class="dirtypin"
                title="有未保存改动"
              />
              <span
                v-else
                class="dot"
                :class="{
                  on: !(item as TemplateMeta).error && !(item as TemplateMeta).locked,
                  warn: (item as TemplateMeta).locked || Boolean((item as TemplateMeta).error)
                }"
              />
              <em>{{ (item as TemplateMeta).name === activeName ? '当前' : '' }}</em>
            </div>
          </div>
        </template>
      </GroupTreeNodeView>

      <div v-if="noHit" class="dw-lib-empty">没有匹配的模板<br />换个关键词或筛选试试</div>
      <div v-else-if="metas.length === 0" class="dw-lib-empty">
        还没有模板<br />点下面「新建模板」开始
      </div>
    </div>

    <div class="dw-lib-foot">
      <button type="button" class="dw-lib-new" @click="emit('create')">
        <Plus />
        <span>新建模板</span>
      </button>
      <button
        type="button"
        class="dw-btn ghost icon"
        title="新建分组"
        :disabled="metas.length === 0"
        @click="emit('add-group')"
      >
        <FolderAdd />
      </button>
      <button
        type="button"
        class="dw-btn ghost icon"
        :class="{ primary: multiMode }"
        title="多选 / 退出多选"
        :disabled="metas.length === 0"
        @click="emit('toggle-multi')"
      >
        <Select />
      </button>
    </div>
  </aside>
</template>

<style scoped>
.dw-lib-scroll :deep(.dw-row) {
  min-height: 39px;
}

.dw-lib-scroll :deep(.entry .dw-row) {
  padding: 4px 5px;
}

.dw-lib-search {
  display: flex;
  align-items: center;
  gap: 4px;
}

.dw-lib-search .dw-search {
  flex: 1;
}

.dw-lib-search .tool {
  flex: none;
  width: 24px;
  height: 24px;
  padding: 0;
  display: grid;
  place-items: center;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--dw-muted);
}

.dw-lib-search .tool:hover {
  background: var(--dw-hover);
  border-color: var(--dw-line-soft);
  color: var(--dw-text);
}

.dw-lib-search .tool svg {
  width: 12px;
  height: 12px;
}

.entry-main .name.broken {
  color: var(--dw-danger);
}
</style>