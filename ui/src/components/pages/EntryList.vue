<script setup lang="ts">
/**
 * 数据页的左栏：条目清单（含嵌套分组、多选条、拖拽高亮）。
 *
 * 分组树的递归渲染在 `components/common/GroupTreeNode.vue`：一个节点画「标题 + 条目 + 子组」，
 * 折叠就是「不渲染 children」，不用在父层拍平算缩进。
 *
 * 这里只管**画**：勾选、建组、拖拽的判定全部 emit 回视图，因为那些动作都要和
 * 草稿、落盘打交道（`PageView` 才拿得到）。
 *
 * 拖拽高亮的四个状态（`dragId` / `dragOverId` / `dragAfter` / `dragOverGroup`）
 * 原样传下去：落点判定在 `useEntryDrag` 里，靠的是 DOM 上的
 * `.entry[data-id]` 与 `.group-head[data-group]`，所以这两个 class 不能改名字。
 */
import type { Entry } from '../../api/pages'
import type { GroupTreeNode } from '../../ui/groupTree'
import { computed, onMounted, ref } from 'vue'
import { DArrowLeft, DArrowRight, Sort } from '@element-plus/icons-vue'
import { filterTree, sortTreeByTitle } from '../../ui/groupTree'
import { useAppStore } from '../../stores/app'
import { useEntrySort } from '../../composables/useEntrySort'
import { useHotkeys } from '../../ui/hotkeys'
import GroupTreeNodeView from '../common/GroupTreeNode.vue'
import TreeFilterBar from '../common/TreeFilterBar.vue'

const props = defineProps<{
  /** 页面名：排序偏好按页存（`entryGroupsSort:<页名>`）。 */
  pageName: string
  entries: Entry[]
  /** 分组树（未分组是 id 为空的最后一项）。 */
  groups: GroupTreeNode<Entry>[]
  activeId: string
  /** 有没保存的改动。 */
  dirty: boolean
  multiMode: boolean
  selected: Set<string>
  /** 当前页是不是全勾上了（空列表算没勾，见 `ui/entrySelect.allPicked`）。 */
  allPicked: boolean
  /** 哪个组收起来了（按组 id）。 */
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
  /** 点在空白处：视图借此收起右键菜单。 */
  (e: 'click-blank'): void
}>()

/** 侧栏搜索词（只在本地筛，不动落盘的分组）。 */
const keyword = ref('')

const app = useAppStore()
/** 整栏收起：状态在 store 里，切页重建这个组件时不会弹回来。 */
const mini = computed(() => app.entryListMini)

/**
 * 组内条目排序（按页存）。**排的是树里每个节点的 entries**，不动节点顺序 ——
 * 组的先后是用户手建的，按组名重排会把它打乱。
 */
const entrySort = useEntrySort(() => `entryGroupsSort:${props.pageName}`)
const sortMode = computed(() => entrySort.mode.value)
onMounted(() => void entrySort.load())

/** 收起/展开（Ctrl+B）。注册在组件里：条目栏只在数据页存在。 */
useHotkeys(() => [
  { key: 'b', ctrl: true, inEditable: true, handler: () => app.toggleEntryList() }
])

/** 搜「组名命中整组、条目命中留祖先」的规则在 `filterTree` 里。 */
const shown = computed(() => {
  // 先筛后排：被筛掉的条目没必要参与排序
  const filtered = filterTree(props.groups, keyword.value, (item, kw) =>
    ((item as Entry).标题 || '').toLowerCase().includes(kw)
  )
  return sortMode.value === 'name'
    ? sortTreeByTitle(filtered, (item) => (item as Entry).标题 || '')
    : filtered
})

const searching = computed(() => keyword.value.trim() !== '')
const noHit = computed(() => searching.value && shown.value.length === 0)

const rowState = computed(() => ({
  activeId: props.activeId,
  multiMode: props.multiMode,
  selected: props.selected,
  collapsed: props.collapsed,
  dragId: props.dragId,
  dragOverId: props.dragOverId,
  dragAfter: props.dragAfter,
  dragOverGroup: props.dragOverGroup,
  // 搜索时全部展开：命中的条目要是藏在收起的组里，等于没搜到
  forceOpen: searching.value
}))
</script>

<template>
  <!-- 收起态：只留一条窄边，点它或按 Ctrl+B 再展开 -->
  <aside
    v-if="mini"
    class="entry-list mini"
    :title="`条目 ${entries.length}（点击展开）`"
    @click="app.toggleEntryList()"
  >
    <button type="button" class="tool" title="展开条目栏（Ctrl+B）"
      @click.stop="app.toggleEntryList()">
      <el-icon><DArrowRight /></el-icon>
    </button>
    <span class="mini-count">{{ entries.length }}</span>
  </aside>

  <aside v-else class="entry-list" @click="emit('click-blank')">
    <div class="list-head">
      <span class="head-count">条目 {{ entries.length }}</span>
      <el-tag v-if="dirty" size="small" type="warning" effect="plain">未保存</el-tag>
      <span class="fill" />
      <button type="button" class="tool" title="收起条目栏（Ctrl+B）"
        @click.stop="app.toggleEntryList()">
        <el-icon><DArrowLeft /></el-icon>
      </button>
    </div>

    <!-- 分组 / 多选 / 排序单独一行：215px 塞进标题行会挤掉「未保存」 -->
    <div class="list-actions">
      <el-button size="small" type="primary" plain @click="emit('add-group')">分组</el-button>
      <el-button size="small" :type="multiMode ? 'danger' : 'default'" plain
        @click="emit('toggle-multi')">
        {{ multiMode ? '退出多选' : '多选' }}
      </el-button>
      <span class="fill" />
      <button type="button" class="tool" :class="{ on: sortMode === 'name' }"
        :title="sortMode === 'name' ? '正在按名称排序（点一下回到默认顺序）' : '按名称排序'"
        @click.stop="void entrySort.toggle()">
        <el-icon><Sort /></el-icon>
      </button>
    </div>

    <TreeFilterBar
      v-model:keyword="keyword"
      placeholder="搜索条目"
      @expand-all="emit('expand-all')"
      @collapse-all="emit('collapse-all')"
    />

    <div v-if="multiMode" class="multi-bar">
      <el-checkbox :model-value="allPicked" size="small"
        @change="emit('toggle-all', Boolean($event))">
        全选
      </el-checkbox>
      <span class="hint">已选 {{ selected.size }}</span>
      <span class="fill" />
      <el-button size="small" type="danger" :disabled="selected.size === 0"
        @click="emit('delete-selected')">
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
        @row-click="(item, event) => emit('open', item as Entry, event)"
        @row-context="(item, event) => emit('context', item as Entry, event)"
        @row-pointerdown="(item, event) => emit('drag-start', item as Entry, event)"
      >
        <template #row="{ item }">
          <div class="entry-main">
            <el-checkbox
              v-if="multiMode"
              :model-value="selected.has(item.id)"
              size="small"
              class="pick"
              @click.stop
              @change="emit('toggle-pick', item as Entry, Boolean($event))"
            />
            <div class="entry-text">
              <span class="title" :title="(item as Entry).标题 || '（无标题）'">
                {{ (item as Entry).标题 || '（无标题）' }}
              </span>
              <span class="time hint">{{ (item as Entry).更新时间 }}</span>
            </div>
          </div>
        </template>
      </GroupTreeNodeView>
      <el-empty v-if="noHit" description="没有匹配的条目" :image-size="56" />
      <el-empty
        v-else-if="entries.length === 0"
        :description="hasTemplate ? '还没有条目，点「新建条目」开始' : '先给它指定一个模板'"
        :image-size="56"
      />
    </div>
  </aside>
</template>

<style scoped>
.entry-list {
  width: 215px;
  flex: none;
  display: flex;
  flex-direction: column;
  background: var(--panel);
  border-right: 1px solid var(--border);
  min-height: 0;
}

/* 收起后只占一条窄边：正文变宽，但仍然点得到「展开」 */
.entry-list.mini {
  width: 24px;
  align-items: center;
  padding-top: 3px;
  gap: 6px;
  cursor: pointer;
  user-select: none;
}

.entry-list.mini:hover {
  background: var(--hover, rgba(0, 0, 0, 0.04));
}

/* 竖排的条数：横着排会占两行宽，竖着只占一列 */
.mini-count {
  writing-mode: vertical-rl;
  font-size: 11px;
  line-height: 1;
  color: var(--muted);
  letter-spacing: 1px;
}

.list-head {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 8px;
  font-size: 11px;
  color: var(--muted);
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
}

/* 条数字可以被压缩：窄栏里它比按钮更能让位 */
.head-count {
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.list-actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 4px 8px;
  border-bottom: 1px solid var(--border);
}

/* 纯图标按钮（收起箭头 / 排序）：和 TreeFilterBar 里那对保持一致 */
.tool {
  flex: none;
  width: 22px;
  height: 22px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--muted);
  font-size: 13px;
  cursor: pointer;
}

.tool:hover {
  background: var(--hover, rgba(0, 0, 0, 0.06));
  color: var(--text);
}

/* 排序生效时点亮：不然分不清现在看到的是哪种顺序 */
.tool.on {
  background: color-mix(in srgb, var(--accent, #4070f4) 14%, transparent);
  color: var(--accent, #4070f4);
}

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 4px;
}

.fill {
  flex: 1;
}

.multi-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  background: color-mix(in srgb, var(--danger, #d93b30) 8%, transparent);
  border-bottom: 1px solid var(--border);
}

/* 条目内容：勾选框（多选时）+ 标题 / 时间竖排；外壳与缩进在 `GroupTreeNode` */
.entry-main {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.entry-main .pick {
  flex: none;
}

.entry-text {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
  flex: 1;
}

.entry-main .title {
  font-size: 12px;
  min-width: 0;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.entry-main .time {
  font-size: 10px;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
</style>
