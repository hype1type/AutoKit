<script setup lang="ts">
/**
 * 侧栏的一个分组：标题行（折叠 / 右键）+ 组里的工具项 + 拖动落点线。
 *
 * 只画 + emit，不持状态：组的顺序、折叠状态、哪个页归哪个组都在
 * `ui/sidebarLayout.ts` 与 `Sidebar.vue` 手里。拖动的指针判定在
 * `composables/useSidebarDrag.ts`，这里只把 `pointerdown` 转出去。
 */
import { computed } from 'vue'
import { ArrowDown } from '@element-plus/icons-vue'

import type { ToolDef } from '../../views/registry'
import type { SidebarGroupNode } from '../../ui/sidebarLayout'
import { iconOf } from '../../ui/toolIcons'
import { isAndroidClient } from '../../ui/platform'

/** 安卓触屏没有「移开鼠标」：el-tooltip / title 悬浮提示点一下就常驻，直接关掉。 */
const touch = isAndroidClient()

const props = defineProps<{
  group: SidebarGroupNode
  /** 内置工具（「汽车标准件」有 4 个，「数据工具」1 个，自定义组 0 个）。 */
  tools: ToolDef[]
  /** 数据页，已按 `group.pages` 的顺序排好。 */
  pages: ToolDef[]
  mini: boolean
  activeTool: string
  /** 正在拖的项（空串 = 没在拖）。 */
  dragId: string
  /** 落点是否在本组。 */
  dropHere: boolean
  /** 落点在本组的哪一项前面（`null` = 末尾）。 */
  dropBefore: string | null
  /** 本组不收数据页（拖动时画成禁止）。 */
  dropBlocked: boolean
  /** 现在没有项目：标了 `needsProject` 的工具项要标出来（点进去是引导页）。 */
  locked: boolean
}>()

const emit = defineEmits<{
  toggle: []
  open: [tool: ToolDef]
  context: [tool: ToolDef, event: MouseEvent]
  groupContext: [event: MouseEvent]
  dragStart: [tool: ToolDef, event: PointerEvent]
}>()

/** 组里显示的全部工具：内置在前、数据页在后。 */
const all = computed(() => [...props.tools, ...props.pages])

/** 折叠了就没内容（mini 模式强制展开 —— 都折起来等于没法导航）。 */
const open = computed(() => props.mini || !props.group.collapsed)

function startDrag(tool: ToolDef, event: PointerEvent) {
  emit('dragStart', tool, event)
}
</script>

<template>
  <div class="sb-group" :data-group="group.id" :class="{ blocked: dropBlocked }">
    <div
      class="sb-group-head"
      :title="mini && !touch ? group.title : undefined"
      @click="emit('toggle')"
      @contextmenu.prevent.stop="emit('groupContext', $event)"
    >
      <el-icon class="caret" :class="{ folded: group.collapsed && !mini }">
        <ArrowDown />
      </el-icon>
      <span v-if="!mini" class="group-title">{{ group.title }}</span>
      <span v-else class="group-dash" />
      <span v-if="!mini && all.length" class="group-count">{{ all.length }}</span>
    </div>

    <template v-if="open">
      <template v-for="tool in all" :key="tool.id">
        <div v-if="dropHere && dropBefore === tool.id" class="drop-line" />
        <el-tooltip :content="tool.title" placement="right" :disabled="!mini || touch" :show-after="300">
          <div
            class="item sb-item ui-nav-item"
            :data-tool="tool.id"
            :class="{
              active: activeTool === tool.id,
              dragging: dragId === tool.id,
              locked: locked && tool.needsProject
            }"
            @click.stop="emit('open', tool)"
            @contextmenu.prevent.stop="emit('context', tool, $event)"
            @pointerdown="startDrag(tool, $event)"
          >
            <el-icon class="icon"><component :is="iconOf(tool)" /></el-icon>
            <span v-if="!mini" class="label">{{ tool.title }}</span>
            <!-- 「需项目」不清成禁用：点进去是引导页，比点了没反应好 -->
            <span v-if="!mini && locked && tool.needsProject" class="need-proj">需项目</span>
          </div>
        </el-tooltip>
      </template>
      <div v-if="dropHere && dropBefore === null" class="drop-line" />
      <div v-if="!mini && !all.length" class="group-empty">空组：把工具页拖进来</div>
    </template>
  </div>
</template>

<style scoped>
/* 方案 B：分组不再套灰底块，组头轻量成一行小标题，让选中项的整行填充自己说话 */
.sb-group {
  padding: 0;
  background: transparent;
}

.sb-group + .sb-group {
  margin-top: 12px;
}

.sb-group-head {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 25px;
  padding: 0 10px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  letter-spacing: 0.25px;
  color: var(--color-sidebar-muted);
  cursor: pointer;
  user-select: none;
  transition: color 0.09s ease;
}

.sb-group-head:hover {
  color: var(--color-sidebar-fg);
}

.mini .sb-group + .sb-group {
  margin-top: 8px;
}

.mini .sb-group-head {
  justify-content: center;
  height: 20px;
  padding: 0;
}

/* 图标档只有一条横线当分隔：箭头留着会和横线叠在 56 宽里像乱码 */
.mini .caret {
  display: none;
}

/* 描边箭头在 10–12px 下不糊成一团（原来实心三角缩到 10px 只剩一个点） */
.caret {
  font-size: var(--font-size-xs);
  flex: none;
  opacity: 0.72;
  transition: transform var(--transition-fast);
}

.caret.folded {
  transform: rotate(-90deg);
}

.group-title {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.group-count {
  margin-left: auto;
  font-size: var(--font-size-xs);
  color: var(--color-sidebar-count);
  font-variant-numeric: tabular-nums;
}

.group-dash {
  width: 16px;
  height: 1px;
  background: var(--color-sidebar-sep);
  display: block;
}

.group-empty {
  padding: 6px 10px;
  font-size: var(--font-size-xs);
  color: var(--color-sidebar-muted);
  opacity: 0.7;
}

.item.dragging {
  opacity: 0.45;
}

/* 没有项目时的电气页：整项压暗，右边挂一个「需项目」（不是禁用 —— 点进去是引导页） */
.item.locked {
  color: var(--color-sidebar-muted);
}

.item.locked .icon {
  opacity: 0.55;
}

.need-proj {
  margin-left: auto;
  padding: 0 4px;
  border-radius: var(--radius-micro);
  background: var(--color-sidebar-group-hover);
  color: var(--color-sidebar-muted);
  font-size: 9.5px;
  line-height: 15px;
  white-space: nowrap;
}

.mini .item {
  justify-content: center;
  padding: 0;
  gap: 0;
}

.icon {
  width: 16px;
  flex: none;
  font-size: 16px;
  display: flex;
  justify-content: center;
  color: var(--color-sidebar-icon);
  transition: color var(--transition-fast);
}

.item:hover .icon {
  color: var(--color-sidebar-fg);
}

.item.active .icon {
  color: var(--color-sidebar-mark);
}

.label {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

/* 拖动时的插入线：落在这一项前面就画在它上面 */
.drop-line {
  height: 2px;
  margin: 1px 6px;
  border-radius: var(--radius-micro);
  background: var(--color-sidebar-mark);
}

/* 「汽车标准件」不收数据页：整组压暗一点，配合侧栏的禁止光标 */
.sb-group.blocked .sb-group-head {
  opacity: 0.5;
}

/* ── Android 平板：抽屉里紧凑列表（一屏放完 13 项），窄轨里纯图标 + 细分隔线 ──
   图标组件沿用 Windows 同一套（iconOf）；这里只统一尺寸、圆角和暖色选中态。 */
html.is-android .sb-group + .sb-group {
  margin-top: 6px;
}

html.is-android .sb-group-head {
  height: 25px;
  padding: 0 7px;
  gap: 6px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-sm);
  font-weight: 650;
  letter-spacing: 0.35px;
  color: var(--and-muted);
  transition: background 0.15s ease, color 0.15s ease;
}

html.is-android .sb-group-head:hover {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

html.is-android .caret {
  font-size: 12px;
  opacity: 0.7;
}

html.is-android .group-count {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 18px;
  min-width: 22px;
  padding: 0 6px;
  border-radius: var(--radius-pill);
  background: var(--and-surface-2);
  color: var(--and-muted);
  font-size: var(--font-size-2xs);
  font-weight: 650;
  letter-spacing: 0;
}

html.is-android .group-dash {
  width: 20px;
  height: 1px;
  background: var(--and-line-strong);
}

html.is-android .group-empty {
  padding: 6px 8px;
  font-size: var(--font-size-sm);
  color: var(--and-muted);
}

/* 抽屉条目：36px 高，左侧 27px 暖色图标块，选中项带 3px 暖色竖条 */
html.is-android .sidebar.drawer .item {
  position: relative;
  height: 36px;
  min-height: 36px;
  margin-top: 1px;
  padding: 0 8px 0 6px;
  gap: 9px;
  border-radius: var(--radius-panel);
  color: var(--and-ink);
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-medium);
  letter-spacing: 0.1px;
}

html.is-android .sidebar.drawer .item:hover {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

html.is-android .sidebar.drawer .item .icon {
  width: 27px;
  height: 27px;
  border-radius: var(--radius-control);
  background: var(--and-icon-bg);
  color: var(--and-icon-ink);
  font-size: 16px;
}

html.is-android .sidebar.drawer .item:hover .icon {
  color: var(--and-ink);
}

html.is-android .sidebar.drawer .item.active {
  background: var(--and-accent-soft);
  color: var(--and-accent-ink);
  font-weight: var(--font-weight-semibold);
}

html.is-android .sidebar.drawer .item.active::before {
  content: "";
  position: absolute;
  left: 0;
  top: 9px;
  bottom: 9px;
  width: 3px;
  border-radius: var(--radius-pill);
  background: var(--and-accent);
}

html.is-android .sidebar.drawer .item.active .icon {
  background: var(--and-accent-soft-strong);
  color: var(--and-accent);
}

html.is-android .sidebar.drawer .item.locked {
  color: var(--and-muted);
}

html.is-android .sidebar.drawer .item.locked .icon {
  opacity: 0.6;
}

html.is-android .sidebar.drawer .need-proj {
  border-radius: var(--radius-pill);
  background: var(--and-surface-2);
  color: var(--and-muted);
}

/* 窄轨：一枚图标占 34px 高，组间用细线分隔，13 项全部落在屏内 */
html.is-android .mini .sb-group + .sb-group {
  margin-top: 3px;
}

html.is-android .mini .sb-group-head {
  height: 7px;
  margin: 3px 0;
  padding: 0;
  justify-content: center;
}

html.is-android .mini .sb-group-head:hover {
  background: transparent;
}

html.is-android .mini .item {
  position: relative;
  justify-content: center;
  width: 100%;
  height: 34px;
  min-height: 34px;
  margin-top: 1px;
  padding: 0;
  gap: 0;
  border-radius: var(--radius-control);
  color: var(--and-icon-ink);
  font-size: 13px;
}

html.is-android .mini .item:hover {
  background: var(--and-surface-2);
  color: var(--and-ink);
}

html.is-android .mini .item .icon {
  width: 18px;
  height: 18px;
  font-size: 18px;
  background: transparent;
  color: var(--and-icon-ink);
}

html.is-android .mini .item:hover .icon {
  color: var(--and-ink);
}

html.is-android .mini .item.active {
  background: var(--and-accent-soft);
  color: var(--and-accent);
}

html.is-android .mini .item.active::before {
  content: "";
  position: absolute;
  left: -2px;
  top: 9px;
  bottom: 9px;
  width: 3px;
  border-radius: var(--radius-pill);
  background: var(--and-accent);
}

html.is-android .mini .item.active .icon {
  background: transparent;
  color: var(--and-accent);
}
</style>
