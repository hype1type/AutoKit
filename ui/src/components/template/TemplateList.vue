<script setup lang="ts">
/**
 * 数据模板页的左栏：模板清单（嵌套分组 / 多选 / 拖拽归类）。
 *
 * 和数据页的 `EntryList.vue` 共用 `components/common/GroupTreeNode.vue`（递归渲染
 * 分组树）与 `useEntryDrag` 的 DOM 约定：`.entry[data-id]` 与 `.group-head[data-group]`
 * 不能改名，否则拖拽会静默失效。
 *
 * 这里**只画**：建组、勾选、归组、删除全部 emit 回 `TemplateView` —— 那边才持有
 * 草稿、知道哪个模板被工具页锁着。模板用**名字**当 id。
 */
import { computed, ref } from 'vue'

import type { TemplateMeta } from '../../api/pages'
import { filterTree } from '../../ui/groupTree'
import type { GroupTreeNode } from '../../ui/groupTree'
import GroupTreeNodeView from '../common/GroupTreeNode.vue'
import TreeFilterBar from '../common/TreeFilterBar.vue'

const props = defineProps<{
  /** 全部模板（未分组时按名字排）。 */
  metas: TemplateMeta[]
  /** 分组树：'' = 未分组，永远最后。 */
  groups: GroupTreeNode<TemplateMeta>[]
  /** 当前打开的模板名（空串 = 没开）。 */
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

/** 侧栏搜索词（只在本地筛，不动落盘的分组）。 */
const keyword = ref('')

/** 模板没有标题字段，搜名字 + 备注。 */
const shown = computed(() =>
  filterTree(props.groups, keyword.value, (item, kw) => {
    const meta = item as TemplateMeta
    return `${meta.name} ${meta.note ?? ''}`.toLowerCase().includes(kw)
  })
)

const searching = computed(() => keyword.value.trim() !== '')
const noHit = computed(() => searching.value && shown.value.length === 0)

const rowState = computed(() => ({
  activeId: props.activeName,
  multiMode: props.multiMode,
  selected: props.selected,
  collapsed: props.collapsed,
  dragId: props.dragId,
  dragOverId: props.dragOverId,
  dragAfter: props.dragAfter,
  dragOverGroup: props.dragOverGroup,
  forceOpen: searching.value
}))

/** 一个模板的副标题：块数 / 带表 / 锁定 / 读不出来。 */
function metaLine(meta: TemplateMeta): string {
  if (meta.error) return `读不出来：${meta.error}`
  const parts = [`${meta.blocks} 块`]
  if (meta.hasTable) parts.push('带表')
  if (meta.locked) parts.push('随页锁定')
  return parts.join(' · ')
}
</script>

<template>
  <aside class="tpl-side">
    <div class="head">
      <span class="title">模板 {{ metas.length }}</span>
      <span class="fill" />
      <el-button size="small" type="primary" plain @click="emit('add-group')">分组</el-button>
      <el-button
        size="small"
        :type="multiMode ? 'danger' : 'default'"
        plain
        @click="emit('toggle-multi')"
      >
        {{ multiMode ? '退出多选' : '多选' }}
      </el-button>
    </div>

    <TreeFilterBar
      v-model:keyword="keyword"
      placeholder="搜索模板"
      @expand-all="emit('expand-all')"
      @collapse-all="emit('collapse-all')"
    />

    <div v-if="multiMode" class="multi-bar">
      <el-checkbox :model-value="allPicked" size="small" @change="emit('toggle-all', Boolean($event))">
        全选
      </el-checkbox>
      <span class="hint">已选 {{ selected.size }}</span>
      <span class="fill" />
      <el-button
        size="small"
        type="danger"
        :disabled="selected.size === 0"
        @click="emit('delete-selected')"
      >
        删除所选
      </el-button>
    </div>

    <div class="list scroll">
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
          <div class="entry-main" :title="(item as TemplateMeta).error
            ? `读不出来：${(item as TemplateMeta).error}`
            : (item as TemplateMeta).note || (item as TemplateMeta).name">
            <el-checkbox
              v-if="multiMode"
              :model-value="selected.has(item.id)"
              size="small"
              class="pick"
              @click.stop
              @change="emit('toggle-pick', (item as TemplateMeta).name, Boolean($event))"
            />
            <span class="tpl-text">
              <span class="name" :class="{ broken: Boolean((item as TemplateMeta).error) }">
                {{ (item as TemplateMeta).title }}
              </span>
              <span class="meta hint">{{ metaLine(item as TemplateMeta) }}</span>
            </span>
          </div>
        </template>
      </GroupTreeNodeView>

      <el-empty v-if="noHit" description="没有匹配的模板" :image-size="60" />
      <el-empty
        v-else-if="metas.length === 0"
        description="还没有模板，点右上角「新建」"
        :image-size="60"
      />
    </div>
  </aside>
</template>

<style scoped>
.tpl-side {
  flex: none;
  width: 230px;
  min-height: 0;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--border);
  background: var(--panel);
}

.head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 8px;
  border-bottom: 1px solid var(--border);
}

.head .title {
  font-size: 12px;
  font-weight: 600;
}

.fill {
  flex: 1;
}

.multi-bar {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  background: color-mix(in srgb, var(--danger, #d93b30) 8%, transparent);
  border-bottom: 1px solid var(--border);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 2px 0 8px;
}

/* 模板行：名字 + 副标题竖排；外壳（缩进 / 选中竖条 / 拖拽线）在通用树节点里 */
.entry-main {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.entry-main .pick {
  flex: none;
}

/* 名字 + 副标题竖排。
   类名**不能叫 `.row`**：`styles/base.css` 里有个全局工具类 `.row { display:flex;
   align-items:center }`，scoped 样式只覆盖 display 与 flex-direction 时
   `align-items: center` 会留下来 —— 结果是名字与副标题按内容宽居中、长名字不截断
   直接溢出侧栏。这里用独立类名 + 显式 stretch。 */
.tpl-text {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 1px;
  min-width: 0;
  flex: 1;
}

.name {
  font-size: 12px;
  min-width: 0;
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.name.broken {
  color: var(--danger, #d93b30);
}

.meta {
  font-size: 11px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
