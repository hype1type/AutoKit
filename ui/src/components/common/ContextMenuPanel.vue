<script setup lang="ts">
/**
 * 右键菜单的一层面板（`ContextMenu` 的递归子组件）。
 *
 * 根层与子菜单共用同一份模板与样式，子菜单还可以继续挂子菜单（例如「改上级 → 接插件 → 节点」）。
 * 这里只负责画和把 hover / click 的路径抛回去；键盘与展开状态由 `ContextMenu` 统一管。
 */
import { computed } from 'vue'
import { ArrowRight, Check } from '@element-plus/icons-vue'

import {
  isContextMenuAction,
  submenuOpensUp,
  type ContextMenuHeader,
  type ContextMenuRow
} from '../../ui/contextMenu'

const props = withDefaults(
  defineProps<{
    rows: ContextMenuRow[]
    path: number[]
    activePath: number[]
    openPath: number[]
    subWidth: number
    depth?: number
    flip?: boolean
    header?: ContextMenuHeader | null
  }>(),
  { depth: 0, flip: false, header: null }
)

const emit = defineEmits<{
  (e: 'hover', path: number[]): void
  (e: 'click', path: number[]): void
}>()

const localNeedsIcon = computed(() =>
  props.rows.some((row) => isContextMenuAction(row) && Boolean(row.icon || row.checked))
)

/**
 * 这一层面板里还挂着下一级子菜单吗？
 * 挂着的层不能设 `overflow: auto`，否则绝对定位的下一级会被裁在滚动容器里（还会冒出横竖滚动条）；
 * 只有真正的最末级列表才允许滚动。
 */
const hasNested = computed(() =>
  props.rows.some((row) => isContextMenuAction(row) && Boolean(row.children && row.children.length > 0))
)

function pathAt(index: number): number[] {
  return [...props.path, index]
}

function samePath(a: number[], b: number[]): boolean {
  return a.length === b.length && a.every((value, index) => value === b[index])
}

function isActive(path: number[]): boolean {
  return samePath(path, props.activePath)
}

function isOpen(path: number[]): boolean {
  return (
    props.openPath.length >= path.length &&
    path.every((value, index) => props.openPath[index] === value)
  )
}
</script>

<template>
  <ul
    class="ctx"
    :class="{ sub: depth > 0, flip: depth > 0 && flip, nested: hasNested }"
    :style="depth > 0 ? { width: `${subWidth}px` } : undefined"
    role="menu"
  >
    <template v-if="depth === 0 && header">
      <li class="ctx-head">
        <span class="ctx-title">{{ header.title }}</span>
        <span v-if="header.badge" class="ctx-badge">{{ header.badge }}</span>
      </li>
    </template>

    <template v-for="(row, index) in rows" :key="index">
      <li v-if="'separator' in row" class="sep" role="separator" />
      <li v-else-if="'section' in row" class="section" role="presentation">{{ row.section }}</li>
      <li v-else-if="'hintText' in row" class="hint-item" role="presentation">
        {{ row.hintText }}
      </li>
      <li
        v-else
        class="item"
        role="menuitem"
        :class="{
          active: isActive(pathAt(index)),
          danger: row.danger,
          disabled: row.disabled,
          'has-sub': row.children && row.children.length > 0,
          checked: row.checked
        }"
        :aria-disabled="row.disabled ? 'true' : undefined"
        @mouseenter="emit('hover', pathAt(index))"
        @click.stop="emit('click', pathAt(index))"
      >
        <el-icon v-if="localNeedsIcon" class="ic">
          <Check v-if="row.checked" />
          <component :is="row.icon" v-else-if="row.icon" />
        </el-icon>
        <span class="label">{{ row.label }}</span>
        <span v-if="row.hint" class="hint">{{ row.hint }}</span>
        <el-icon v-if="row.children && row.children.length > 0" class="arrow">
          <ArrowRight />
        </el-icon>

        <ContextMenuPanel
          v-if="isOpen(pathAt(index)) && row.children && row.children.length > 0"
          :rows="row.children"
          :path="pathAt(index)"
          :active-path="activePath"
          :open-path="openPath"
          :sub-width="subWidth"
          :depth="depth + 1"
          :flip="flip"
          :class="{ up: submenuOpensUp(index, rows.length) }"
          @hover="emit('hover', $event)"
          @click="emit('click', $event)"
        />
      </li>
    </template>
  </ul>
</template>

<style scoped>
.ctx {
  position: fixed;
  z-index: 4001;
  box-sizing: border-box;
  margin: 0;
  padding: var(--space-2);
  list-style: none;
  outline: none;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: linear-gradient(
    180deg,
    color-mix(in srgb, var(--color-surface) 96%, var(--color-accent) 4%),
    var(--color-surface)
  );
  box-shadow: var(--shadow-lg);
  color: var(--color-text);
  font-size: var(--font-size-md);
  font-family: var(--font-ui);
  line-height: 1.35;
  user-select: none;
}

.ctx-head {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin: 0 2px 5px;
  padding: 5px 8px 9px;
  border-bottom: 1px solid var(--color-border-subtle);
}

.ctx-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
}

.ctx-badge {
  flex: none;
  padding: 2px 7px;
  border-radius: var(--radius-pill);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: var(--font-size-2xs);
  white-space: nowrap;
}

.item {
  position: relative;
  display: flex;
  align-items: center;
  gap: var(--space-3);
  min-height: 30px;
  padding: 0 9px;
  border-radius: var(--radius-control);
  cursor: default;
  color: var(--color-text);
  transition:
    background var(--transition-fast),
    color var(--transition-fast);
}

.item .ic {
  flex: none;
  width: 14px;
  height: 14px;
  font-size: var(--font-size-lg);
  color: var(--color-text-muted);
  transition: color var(--transition-fast);
}

.item .label {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item .hint {
  flex: none;
  white-space: nowrap;
  font-family: var(--font-mono);
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
  letter-spacing: 0.02em;
}

.item .arrow {
  flex: none;
  width: 11px;
  height: 11px;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.item.active:not(.disabled),
.item:hover:not(.disabled) {
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
}

.item.active:not(.disabled) > .ic,
.item:hover:not(.disabled) > .ic,
.item.active:not(.disabled) > .arrow,
.item:hover:not(.disabled) > .arrow {
  color: var(--color-accent-soft-fg);
}

.item.active:not(.disabled) > .hint,
.item:hover:not(.disabled) > .hint {
  color: color-mix(in srgb, var(--color-accent-soft-fg) 72%, transparent);
}

.item.danger {
  color: var(--color-danger);
}

.item.danger > .ic,
.item.danger > .hint {
  color: var(--color-danger);
}

.item.danger.active:not(.disabled),
.item.danger:hover:not(.disabled) {
  background: var(--color-danger-soft);
  color: var(--color-danger);
}

.item.danger.active:not(.disabled) > .ic,
.item.danger:hover:not(.disabled) > .ic,
.item.danger.active:not(.disabled) > .arrow,
.item.danger:hover:not(.disabled) > .arrow,
.item.danger.active:not(.disabled) > .hint,
.item.danger:hover:not(.disabled) > .hint {
  color: var(--color-danger);
}

.item.disabled {
  opacity: 0.42;
  cursor: default;
}

.item.disabled:hover,
.item.disabled.active {
  background: transparent;
  color: var(--color-text);
}

.item.disabled.danger:hover,
.item.disabled.danger.active {
  color: var(--color-danger);
}

.sep {
  height: 1px;
  margin: 5px 8px;
  padding: 0;
  background: var(--color-border-subtle);
}

.section {
  padding: 7px 9px 3px;
  font-size: var(--font-size-2xs);
  color: var(--color-text-faint);
  letter-spacing: 0.06em;
  cursor: default;
}

.hint-item {
  display: flex;
  align-items: center;
  min-height: 30px;
  padding: 0 9px;
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
  cursor: default;
}

/* 子菜单：贴在父项右侧；右边放不下就翻到左边（`flipSub`） */
.ctx.sub {
  position: absolute;
  left: 100%;
  top: -6px;
  margin-left: 5px;
  z-index: 3;
  max-height: min(70vh, 520px);
  overflow: auto;
}

/* 还有下一级的面板：不裁切、不滚动，否则弹出的第三级菜单会被裁掉 */
.ctx.sub.nested {
  max-height: none;
  overflow: visible;
}

.ctx.sub.flip {
  left: auto;
  right: 100%;
  margin-left: 0;
  margin-right: 5px;
}
/* 靠下的条目：子菜单底边对齐父项底部，避免继续往下排超出窗口 */
.ctx.sub.up {
  top: auto;
  bottom: -6px;
}

/* Android 平板：手指点按热区加高，长按弹出的菜单也更好认 */
html.is-android .ctx {
  font-size: var(--font-size-lg);
}
html.is-android .ctx .item {
  min-height: 40px;
}
html.is-android .ctx .hint-item {
  min-height: 36px;
}
html.is-android .ctx .section {
  padding-top: 9px;
}
</style>
