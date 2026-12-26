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

/* ── Android 平板：分组头和导航项都按手指尺寸放大 ─────────────────────── */
html.is-android .sb-group-head {
  height: 34px;
  padding: 0 8px;
  font-size: var(--font-size-sm);
}

html.is-android .mini .sb-group-head {
  height: 28px;
}

html.is-android .item {
  height: 44px;
  min-height: 44px;
  margin-top: 2px;
  padding: 0 10px;
}

html.is-android .mini .item {
  padding: 0;
}
</style>
