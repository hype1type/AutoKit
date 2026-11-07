<script setup lang="ts">
/**
 * 数据模板页的左栏：模板清单（分组 / 多选 / 拖拽归类）。
 *
 * 和数据页的 `EntryList.vue` 同一套交互与 DOM 约定 —— 拖动判定在
 * `useEntryDrag` 里，靠 `.entry[data-id]` 与 `.group-head[data-group]` 找落点，
 * 这两个 class 与 `data-*` 属性不能改名。
 *
 * 这里**只画**：建组、勾选、归组、删除全部 emit 回 `TemplateView` —— 那边才持有
 * 草稿、知道哪个模板被工具页锁着。
 */
import type { TemplateMeta } from '../../api/pages'

const props = defineProps<{
  /** 全部模板（未分组时按名字排）。 */
  metas: TemplateMeta[]
  /** 按组切好：'' = 未分组，永远最后。 */
  groups: { name: string; items: TemplateMeta[] }[]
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
  (e: 'toggle-multi'): void
  (e: 'toggle-all', on: boolean): void
  (e: 'delete-selected'): void
  (e: 'toggle-pick', name: string, on: boolean): void
  (e: 'toggle-collapse', name: string): void
  (e: 'rename-group', name: string): void
  (e: 'remove-group', name: string): void
  (e: 'drag-start', name: string, event: PointerEvent): void
}>()

/** 组是不是收起来的（未分组也可以收）。 */
function isCollapsed(name: string): boolean {
  return props.collapsed[name] === true
}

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

    <!-- 多选条：全选 / 已选数 / 批量删除 -->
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
      <template v-for="bucket in groups" :key="bucket.name || '__none'">
        <!-- 组标题：文件树风格（平铺、无圆角、左侧主色竖条） -->
        <div
          v-if="bucket.name || bucket.items.length > 0"
          class="group-head"
          :class="{ none: !bucket.name, 'drop-target': dragOverGroup === bucket.name }"
          :data-group="bucket.name"
        >
          <span
            class="caret"
            :class="{ open: !isCollapsed(bucket.name) }"
            @click.stop="emit('toggle-collapse', bucket.name)"
          />
          <span class="group-name">{{ bucket.name || '未分组' }}</span>
          <span class="count">{{ bucket.items.length }}</span>
          <span class="fill" />
          <template v-if="bucket.name">
            <button class="ghost" title="重命名组" @click.stop="emit('rename-group', bucket.name)">
              重命名
            </button>
            <button
              class="ghost danger"
              title="删除组（模板回到未分组）"
              @click.stop="emit('remove-group', bucket.name)"
            >
              删除
            </button>
          </template>
        </div>

        <template v-if="!bucket.name || !isCollapsed(bucket.name)">
          <div
            v-for="meta in bucket.items"
            :key="meta.name"
            class="entry"
            :class="{
              active: meta.name === activeName,
              grouped: Boolean(bucket.name),
              selected: selected.has(meta.name),
              dragging: dragId === meta.name,
              'drop-before': dragOverId === meta.name && dragAfter === false,
              'drop-after': dragOverId === meta.name && dragAfter === true
            }"
            :data-id="meta.name"
            :title="meta.error ? `读不出来：${meta.error}` : meta.note || meta.name"
            @pointerdown="emit('drag-start', meta.name, $event)"
            @click="emit('open', meta.name)"
          >
            <el-checkbox
              v-if="multiMode"
              :model-value="selected.has(meta.name)"
              size="small"
              class="pick"
              @click.stop
              @change="emit('toggle-pick', meta.name, Boolean($event))"
            />
            <span class="row">
              <span class="name" :class="{ broken: Boolean(meta.error) }">{{ meta.title }}</span>
              <span class="meta hint">{{ metaLine(meta) }}</span>
            </span>
          </div>
        </template>
      </template>

      <el-empty
        v-if="metas.length === 0"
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

/* ---- 组标题（与数据页侧栏一致的文件树风格） ---- */
.group-head {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 8px 5px 6px;
  border-top: 1px solid var(--border);
  border-left: 2px solid transparent;
  cursor: default;
  user-select: none;
  transition: background-color 0.1s linear, border-color 0.1s linear;
}

.group-head:hover {
  background: color-mix(in srgb, var(--accent) 6%, transparent);
  border-left-color: var(--accent);
}

/* 拖动压在组标题上：整行主色底，明确「松手就归这个组」 */
.group-head.drop-target {
  background: color-mix(in srgb, var(--accent) 16%, transparent);
  border-left-color: var(--accent);
}

.group-head.none {
  border-top: 1px dashed var(--border);
}

.group-head.none .group-name {
  color: var(--hint-text);
  font-weight: 500;
}

.caret {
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

.caret::before {
  content: '';
  width: 0;
  height: 0;
  border-left: 4px solid currentColor;
  border-top: 3.5px solid transparent;
  border-bottom: 3.5px solid transparent;
}

.caret.open {
  transform: rotate(90deg);
}

.group-name {
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
  letter-spacing: 0.02em;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.count {
  font-size: 11px;
  color: var(--hint-text);
  font-variant-numeric: tabular-nums;
}

.count::before {
  content: '(';
}

.count::after {
  content: ')';
}

.ghost {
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

.ghost:hover {
  color: var(--accent);
}

.ghost.danger:hover {
  color: var(--danger, #d93b30);
}

/* ---- 模板行 ---- */
.entry {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px 6px 12px;
  cursor: pointer;
  border-left: 2px solid transparent;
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

.entry.dragging {
  opacity: 0.45;
}

.entry.drop-before {
  box-shadow: inset 0 2px 0 0 var(--accent);
}

.entry.drop-after {
  box-shadow: inset 0 -2px 0 0 var(--accent);
}

.entry .pick {
  flex: none;
}

.row {
  display: flex;
  flex-direction: column;
  gap: 1px;
  min-width: 0;
}

.name {
  font-size: 12px;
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
