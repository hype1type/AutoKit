<script setup lang="ts">
/**
 * 数据页的左栏：条目清单（含分组、多选条、拖拽高亮）。
 *
 * 从 `PageView.vue` 里提出来 —— 那一段光样式就有 280 行，把「条目表单 / 表格 /
 * 保存」挤到了视线以外。这里只管**画**：勾选、建组、拖拽的判定全部 emit 回视图，
 * 因为那些动作都要和草稿、落盘打交道（`PageView` 才拿得到）。
 *
 * 拖拽高亮的四个状态（`dragId` / `dragOverId` / `dragAfter` / `dragOverGroup`）
 * 原样传进来：落点判定在 `useEntryDrag` 里，靠的是 DOM 上的
 * `.entry[data-id]` 与 `.group-head[data-group]`，所以这两个 class 不能改名字。
 */
import type { Entry } from '../../api/pages'

const props = defineProps<{
  entries: Entry[]
  /** 按组切好的条目（'' = 未分组，永远排最后），由 `useEntryGroups` 算。 */
  groups: { name: string; entries: Entry[] }[]
  activeId: string
  /** 有没保存的改动。 */
  dirty: boolean
  multiMode: boolean
  selected: Set<string>
  /** 当前页是不是全勾上了（空列表算没勾，见 `ui/entrySelect.allPicked`）。 */
  allPicked: boolean
  /** 哪个组收起来了。 */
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
  (e: 'toggle-collapse', name: string): void
  (e: 'rename-group', name: string): void
  (e: 'remove-group', name: string): void
  (e: 'open', entry: Entry, event: MouseEvent): void
  (e: 'context', entry: Entry, event: MouseEvent): void
  (e: 'drag-start', entry: Entry, event: PointerEvent): void
  /** 点在空白处：视图借此收起右键菜单。 */
  (e: 'click-blank'): void
}>()

function isCollapsed(name: string): boolean {
  return props.collapsed[name] === true
}
</script>

<template>
  <aside class="entry-list" @click="emit('click-blank')">
    <div class="list-head">
      <span>条目 {{ entries.length }}</span>
      <span class="fill" />
      <el-button size="small" type="primary" plain @click="emit('add-group')">分组</el-button>
      <el-button size="small" :type="multiMode ? 'danger' : 'default'" plain
        @click="emit('toggle-multi')">
        {{ multiMode ? '退出多选' : '多选' }}
      </el-button>
      <el-tag v-if="dirty" size="small" type="warning" effect="plain">未保存</el-tag>
    </div>

    <!-- 多选条：全选 / 已选数 / 删除 -->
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
      <!-- 手动分组：组标题可折叠；条目拖到组上就归进去 -->
      <template v-for="bucket in groups" :key="bucket.name || '__none'">
        <!-- 组标题：像文件树的目录行 —— 平铺、无圆角、左侧竖条标记。
             拖着条目压到这里就归进这个组（落点由 startDrag 的指针逻辑判定，
             这里只负责高亮，不要再加 HTML5 的 @drop，那套在 WebView2 里不触发）。 -->
        <div
          v-if="bucket.name || bucket.entries.length > 0"
          class="group-head"
          :class="{ none: !bucket.name, 'drop-target': dragOverGroup === bucket.name }"
          :data-group="bucket.name"
        >
          <span class="caret" :class="{ open: !isCollapsed(bucket.name) }"
            @click.stop="emit('toggle-collapse', bucket.name)" />
          <span class="group-name">{{ bucket.name || '未分组' }}</span>
          <span class="count">{{ bucket.entries.length }}</span>
          <span class="fill" />
          <template v-if="bucket.name">
            <button class="ghost" title="重命名组" @click.stop="emit('rename-group', bucket.name)">
              重命名
            </button>
            <button class="ghost danger" title="删除组（条目回到未分组）"
              @click.stop="emit('remove-group', bucket.name)">
              删除
            </button>
          </template>
        </div>
        <template v-if="!bucket.name || !isCollapsed(bucket.name)">
          <div
            v-for="entry in bucket.entries"
            :key="entry.id"
            class="entry"
            :class="{ grouped: !!bucket.name,
              active: entry.id === activeId,
              selected: selected.has(entry.id),
              dragging: dragId === entry.id,
              'drop-before': dragOverId === entry.id && dragAfter === false,
              'drop-after': dragOverId === entry.id && dragAfter === true
            }"
            :data-id="entry.id"
            draggable="false"
            @pointerdown="emit('drag-start', entry, $event)"
            @click="emit('open', entry, $event)"
            @contextmenu.prevent="emit('context', entry, $event)"
          >
            <el-checkbox
              v-if="multiMode"
              :model-value="selected.has(entry.id)"
              size="small"
              class="pick"
              @click.stop
              @change="emit('toggle-pick', entry, Boolean($event))"
            />
            <span class="title">{{ entry.标题 || '（无标题）' }}</span>
            <span class="time hint">{{ entry.更新时间 }}</span>
          </div>
        </template>
      </template>
      <el-empty
        v-if="entries.length === 0"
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

.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 4px;
}

.fill {
  flex: 1;
}

/* 条目行：和数据模板的左栏同一套「平铺 + 左侧竖条」选中态 ——
   以前是圆角描边的卡片，和分组标题的树形风格不搭，看着像两个控件。 */
.entry {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 1px;
  width: 100%;
  padding: 6px 10px 6px 12px;
  border: none;
  border-left: 2px solid transparent;
  border-radius: 0;
  cursor: default;
  transition: background-color 0.1s linear;
}

.entry.grouped {
  padding-left: 26px;
}

.entry:hover {
  background: color-mix(in srgb, var(--accent) 5%, transparent);
}

.entry.active {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  border-left-color: var(--accent);
}

.entry.selected {
  background: color-mix(in srgb, var(--danger, #d93b30) 10%, transparent);
}

.entry .title {
  font-size: 12px;
  max-width: 100%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.entry .time {
  font-size: 10px;
}

/* 多选操作条 */
.multi-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 8px;
  background: color-mix(in srgb, var(--danger, #d93b30) 8%, transparent);
  border-bottom: 1px solid var(--border);
}

/* 多选时条目行前面的勾选框 */
.entry .pick {
  flex: none;
  margin-right: 2px;
}

.entry.selected {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}

/* 拖动中的行 / 落点指示线 */
.entry.dragging {
  opacity: 0.45;
}

.entry.drop-before {
  box-shadow: inset 0 2px 0 0 var(--accent);
}

.entry.drop-after {
  box-shadow: inset 0 -2px 0 0 var(--accent);
}

/* 分组标题：参考文件树（VS Code 资源管理器 / Windows 资源管理器）—— 平铺、无圆角、
   左侧一条主色竖条标记组，hover 整行变色，操作用小号纯文字按钮、平时隐藏。
   组内条目缩进 10px，层级一眼能看出来。 */
.group-head {
  display: flex;
  align-items: center;
  gap: 6px;
  margin: 0;
  padding: 5px 8px 5px 6px;
  border: none;
  border-radius: 0;
  border-top: 1px solid var(--border);
  border-left: 2px solid transparent;
  background: transparent;
  cursor: default;
  user-select: none;
  font-size: 12px;
  color: var(--muted);
  transition: background-color 0.1s linear, border-color 0.1s linear;
}

.group-head:hover {
  background: color-mix(in srgb, var(--accent) 6%, transparent);
  border-left-color: var(--accent);
}

/* 未分组：更淡，一条虚线分隔，视觉上退到后面 */
.group-head.none {
  border-top: 1px dashed var(--border);
  color: var(--hint-text);
}

.group-head.none .group-name {
  color: var(--hint-text);
  font-weight: 500;
}

/* 拖着条目压在这个组标题上：整条高亮，表示「松手就归进来」 */
.group-head.drop-target {
  background: var(--accent-soft);
  box-shadow: inset 0 0 0 1px var(--accent);
}

/* 折叠箭头：CSS 三角，展开时转 90° */
.group-head .caret {
  width: 12px;
  height: 12px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  color: var(--muted);
  transition: transform 0.12s linear;
}

.group-head .caret::before {
  content: '';
  width: 0;
  height: 0;
  border-left: 4px solid currentColor;
  border-top: 3.5px solid transparent;
  border-bottom: 3.5px solid transparent;
}

.group-head .caret.open {
  transform: rotate(90deg);
}

.group-head .group-name {
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
  letter-spacing: 0.02em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 条目数：灰括号样式（跟文件树的「(12)」一样） */
.group-head .count {
  font-size: 11px;
  color: var(--hint-text);
  font-variant-numeric: tabular-nums;
}

.group-head .count::before {
  content: '(';
}

.group-head .count::after {
  content: ')';
}

/* 组操作：小号纯文字，平时隐藏 */
.group-head .ghost {
  flex: none;
  border: none;
  background: transparent;
  padding: 0 4px;
  font-size: 11px;
  color: var(--muted);
  cursor: pointer;
  opacity: 0;
  transition: opacity 0.1s linear, color 0.1s linear;
}

.group-head:hover .ghost {
  opacity: 1;
}

.group-head .ghost:hover {
  color: var(--accent);
}

.group-head .ghost.danger:hover {
  color: var(--danger, #d93b30);
}

/* 组内条目缩进，体现层级 */
.entry.grouped {
  padding-left: 20px;
}
</style>
