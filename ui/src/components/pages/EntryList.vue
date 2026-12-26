<script setup lang="ts">
/**
 * 数据页左栏：条目库卡片（方案 A）。
 *
 * 分组树 / 多选 / 拖拽 / 排序都保留；DOM 契约 `.entry[data-id]` 与
 * `.group-head[data-group]` 由 GroupTreeNode 渲染，不改名。
 */
import type { Entry } from '../../api/pages'
import type { GroupTreeNode } from '../../ui/groupTree'
import { computed, onMounted, ref } from 'vue'
import {
  DArrowLeft,
  DArrowRight,
  Expand,
  Fold,
  FolderAdd,
  Search,
  Select,
  Sort
} from '@element-plus/icons-vue'
import { filterTree, sortTreeByTitle } from '../../ui/groupTree'
import { useAppStore } from '../../stores/app'
import { useEntrySort } from '../../composables/useEntrySort'
import { useHotkeys } from '../../ui/hotkeys'
import GroupTreeNodeView from '../common/GroupTreeNode.vue'

const props = defineProps<{
  pageName: string
  entries: Entry[]
  groups: GroupTreeNode<Entry>[]
  activeId: string
  dirty: boolean
  multiMode: boolean
  selected: Set<string>
  allPicked: boolean
  collapsed: Record<string, boolean>
  dragId: string
  dragOverId: string
  dragAfter: boolean
  dragOverGroup: string | null
  hasTemplate: boolean
}>()

const emit = defineEmits<{
  (e: 'add-group'): void
  (e: 'toggle-multi'): void
  (e: 'toggle-all', on: boolean): void
  (e: 'delete-selected'): void
  (e: 'toggle-pick', entry: Entry, on: boolean): void
  (e: 'toggle-collapse', id: string): void
  (e: 'expand-all'): void
  (e: 'collapse-all'): void
  (e: 'rename-group', id: string): void
  (e: 'remove-group', id: string): void
  (e: 'add-subgroup', id: string): void
  (e: 'open', entry: Entry, event: MouseEvent): void
  (e: 'context', entry: Entry, event: MouseEvent): void
  (e: 'drag-start', entry: Entry, event: PointerEvent): void
  (e: 'click-blank'): void
}>()

const keyword = ref('')
const pickFilter = ref<'all' | 'grouped' | 'loose'>('all')

const app = useAppStore()
const mini = computed(() => app.entryListMini)

const entrySort = useEntrySort(() => `entryGroupsSort:${props.pageName}`)
const sortMode = computed(() => entrySort.mode.value)
onMounted(() => void entrySort.load())

useHotkeys(() => [
  { key: 'b', ctrl: true, inEditable: true, handler: () => app.toggleEntryList() }
])

/** 每个条目所在的组 id（未分组 = ''）。 */
const groupOfEntry = computed(() => {
  const map = new Map<string, string>()
  function walk(nodes: GroupTreeNode<Entry>[]) {
    for (const node of nodes) {
      for (const entry of node.entries) map.set(entry.id, node.id)
      walk(node.children)
    }
  }
  walk(props.groups)
  return map
})

const groupCount = computed(() => props.groups.filter((node) => node.id !== '').length)
const groupedCount = computed(
  () => props.entries.filter((entry) => (groupOfEntry.value.get(entry.id) ?? '') !== '').length
)

const searched = computed(() => {
  const filtered = filterTree(props.groups, keyword.value, (item, kw) =>
    ((item as Entry).标题 || '').toLowerCase().includes(kw)
  )
  return sortMode.value === 'name'
    ? sortTreeByTitle(filtered, (item) => (item as Entry).标题 || '')
    : filtered
})

function keptByChip(entry: Entry): boolean {
  const group = groupOfEntry.value.get(entry.id) ?? ''
  if (pickFilter.value === 'grouped') return group !== ''
  if (pickFilter.value === 'loose') return group === ''
  return true
}

function filterChipTree(nodes: GroupTreeNode<Entry>[]): GroupTreeNode<Entry>[] {
  if (pickFilter.value === 'all') return nodes
  const out: GroupTreeNode<Entry>[] = []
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
const searching = computed(() => keyword.value.trim() !== '')
const noHit = computed(
  () => (searching.value || pickFilter.value !== 'all') && shown.value.length === 0
)

const rowState = computed(() => ({
  activeId: props.activeId,
  multiMode: props.multiMode,
  selected: props.selected,
  collapsed: props.collapsed,
  dragId: props.dragId,
  dragOverId: props.dragOverId,
  dragAfter: props.dragAfter,
  dragOverGroup: props.dragOverGroup,
  forceOpen: searching.value || pickFilter.value !== 'all'
}))

function shortTime(text: string): string {
  if (!text) return ''
  const match = text.match(/\d{4}-(\d{2}-\d{2})[ T]?(\d{2}:\d{2})?/)
  if (match) return `${match[1]}${match[2] ? ` ${match[2]}` : ''}`
  return text.length > 16 ? `${text.slice(0, 16)}…` : text
}
</script>

<template>
  <!-- 收起态：只留一条窄边，点它或 Ctrl+B 再展开 -->
  <aside
    v-if="mini"
    class="entry-list mini"
    :title="`条目 ${entries.length}（点击展开）`"
    @click="app.toggleEntryList()"
  >
    <button
      type="button"
      class="mini-btn"
      title="展开条目栏（Ctrl+B）"
      @click.stop="app.toggleEntryList()"
    >
      <DArrowRight />
    </button>
    <span class="mini-count">{{ entries.length }}</span>
  </aside>

  <aside v-else class="dw-lib entry-list" @click="emit('click-blank')">
    <div class="dw-lib-head list-head">
      <div class="dw-lib-title">
        <b>条目库</b>
        <small>{{ entries.length }} 条条目 · {{ groupCount }} 个分组</small>
      </div>
      <span v-if="dirty" class="head-badge">未保存</span>
      <button
        type="button"
        class="dw-lib-mini tool"
        title="收起条目栏（Ctrl+B）"
        @click.stop="app.toggleEntryList()"
      >
        <DArrowLeft />
      </button>
    </div>

    <div class="dw-lib-search filter-bar">
      <div class="dw-search">
        <Search />
        <input v-model="keyword" type="search" placeholder="搜索条目…" />
      </div>
      <button
        type="button"
        class="tool"
        title="全部展开"
        @click="emit('expand-all')"
      >
        <Expand />
      </button>
      <button
        type="button"
        class="tool"
        title="全部收起"
        @click="emit('collapse-all')"
      >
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
        :class="{ on: pickFilter === 'grouped' }"
        @click="pickFilter = 'grouped'"
      >
        已分组 {{ groupedCount }}
      </button>
      <button
        type="button"
        class="dw-lib-chip"
        :class="{ on: pickFilter === 'loose' }"
        @click="pickFilter = 'loose'"
      >
        未分组 {{ entries.length - groupedCount }}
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

    <div class="dw-lib-scroll entry-scroll">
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
        @row-click="(item, event) => emit('open', item as Entry, event)"
        @row-context="(item, event) => emit('context', item as Entry, event)"
        @row-pointerdown="(item, event) => emit('drag-start', item as Entry, event)"
      >
        <template #row="{ item }">
          <div
            class="dw-row entry-row"
            :class="{ on: !multiMode && (item as Entry).id === activeId }"
            :title="(item as Entry).标题 || '（无标题）'"
          >
            <button
              v-if="multiMode"
              type="button"
              class="dw-chk pick"
              :class="{ on: selected.has((item as Entry).id) }"
              @click.stop="
                emit('toggle-pick', item as Entry, !selected.has((item as Entry).id))
              "
            >
              {{ selected.has((item as Entry).id) ? '✓' : '' }}
            </button>
            <span
              class="dw-row-ico"
              :class="
                (item as Entry).id === activeId
                  ? 't-blue'
                  : pickFilter === 'all'
                    ? 't-teal'
                    : 't-blue'
              "
            >
              {{ ((item as Entry).标题 || '·').slice(0, 1) }}
            </span>
            <div class="dw-row-main entry-main">
              <b class="title">{{ (item as Entry).标题 || '（无标题）' }}</b>
              <small class="time hint">更新于 {{ shortTime((item as Entry).更新时间) || '—' }}</small>
            </div>
            <span
              v-if="!multiMode && (item as Entry).id === activeId"
              class="dw-row-dot"
              :class="dirty ? 'warn' : 'ok'"
            />
          </div>
        </template>
      </GroupTreeNodeView>

      <div v-if="noHit" class="dw-lib-empty">没有匹配的条目<br />换个关键词或筛选试试</div>
      <div v-else-if="entries.length === 0" class="dw-lib-empty">
        {{ hasTemplate ? '还没有条目' : '先给它指定一个模板' }}<br />
        {{ hasTemplate ? '点右上角「新建条目」开始' : '到数据模板里选好模板再来' }}
      </div>
    </div>

    <div class="dw-lib-foot list-actions">
      <button
        type="button"
        class="dw-btn ghost"
        title="新建分组"
        :disabled="entries.length === 0"
        @click="emit('add-group')"
      >
        <FolderAdd />
        <span>分组</span>
      </button>
      <button
        type="button"
        class="dw-btn ghost"
        :class="{ primary: multiMode }"
        :title="multiMode ? '退出多选' : '多选'"
        :disabled="entries.length === 0"
        @click="emit('toggle-multi')"
      >
        <Select />
        <span>{{ multiMode ? '退出' : '多选' }}</span>
      </button>
      <button
        type="button"
        class="dw-btn ghost icon tool"
        :class="{ on: sortMode === 'name', primary: sortMode === 'name' }"
        :title="sortMode === 'name' ? '正在按名称排序（点一下回到默认顺序）' : '按名称排序'"
        @click.stop="void entrySort.toggle()"
      >
        <Sort />
      </button>
    </div>
  </aside>
</template>

<style scoped>
.entry-list.mini {
  flex: none;
  width: 26px;
  min-height: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-top: 6px;
  gap: 7px;
  cursor: pointer;
  user-select: none;
  background: var(--dw-panel);
  border: 1px solid var(--dw-line-soft);
  border-radius: var(--radius-panel);
  box-shadow: var(--dw-shadow-sm);
  color: var(--dw-muted);
}

.entry-list.mini:hover {
  background: var(--dw-hover);
  color: var(--dw-text);
}

.mini-btn {
  width: 22px;
  height: 22px;
  padding: 0;
  border: none;
  border-radius: var(--radius-control);
  background: transparent;
  color: inherit;
  display: grid;
  place-items: center;
}

.mini-btn svg {
  width: 13px;
  height: 13px;
}

.mini-count {
  writing-mode: vertical-rl;
  font-size: var(--font-size-2xs);
  line-height: 1;
  color: inherit;
  letter-spacing: 1px;
}

.entry-scroll :deep(.entry-row) {
  min-height: 41px;
  padding: 5px 6px;
}

.entry-scroll :deep(.entry .dw-row) {
  padding: 4px 5px;
}

.head-badge {
  flex: none;
  align-self: center;
  padding: 1px 5px;
  border-radius: var(--radius-control);
  border: 1px solid var(--dw-warn-border);
  background: var(--dw-warn-soft);
  color: var(--dw-warn);
  font-size: 8.6px;
  font-weight: var(--font-weight-semibold);
  white-space: nowrap;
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
</style>