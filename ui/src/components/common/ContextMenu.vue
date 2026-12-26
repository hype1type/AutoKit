<script setup lang="ts">
/**
 * 全软件共用的右键菜单（方案 A · 轻量标准）。
 *
 * 只负责「菜单长什么样 + 怎么摆 + 怎么用键盘走」；点下去做什么全部 emit `pick(kind)`。
 * 条目模型、贴边算法在 `ui/contextMenu.ts`，各业务菜单只需把自己的动作翻译成一串
 * `ContextMenuRow`，不要再各写一套 `.ctx` 定位与样式。
 *
 * 交互约定：↑↓ 移动、→ 进子菜单、← 返回、Enter 执行、Esc 先收子菜单再关菜单；
 * 子菜单 hover 延迟展开，点击父项也能展开；点击外面 / 窗口 resize 关闭。
 */
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { ArrowRight, Check } from '@element-plus/icons-vue'

import {
  estimateMenuHeight,
  isContextMenuAction,
  placeMenu,
  placeTouchMenu,
  type ContextMenuAction,
  type ContextMenuHeader,
  type ContextMenuRow
} from '../../ui/contextMenu'
import { isAndroidClient } from '../../ui/platform'

const props = withDefaults(
  defineProps<{
    open?: boolean
    x: number
    y: number
    items: ContextMenuRow[]
    header?: ContextMenuHeader | null
    width?: number
    subWidth?: number
    hoverDelay?: number
  }>(),
  {
    open: true,
    header: null,
    width: 224,
    subWidth: 196,
    hoverDelay: 150
  }
)

const emit = defineEmits<{
  (e: 'pick', kind: string): void
  (e: 'close'): void
}>()

const root = ref<HTMLElement | null>(null)
const active = ref(0)
const openSub = ref<number | null>(null)
const subActive = ref(0)
/** 渲染后量到的真实高度：估高只用于首帧，贴底时不能让估高把菜单顶偏。 */
const measuredHeight = ref<number | null>(null)

/** 触摸端（Android 平板长按）：菜单要让开触点，不能压在手指底下。 */
const touchMode = isAndroidClient()

const pos = computed(() => {
  const pointer = { x: props.x, y: props.y }
  const size = {
    width: props.width,
    height: measuredHeight.value ?? estimateMenuHeight(props.items, Boolean(props.header))
  }
  const viewport = { width: window.innerWidth, height: window.innerHeight }
  return touchMode ? placeTouchMenu(pointer, size, viewport) : placeMenu(pointer, size, viewport)
})

/**
 * 刚弹出的一小段时间里忽略遮罩上的关闭：长按抬手 / 原生长按右键可能正好落在刚铺开的遮罩上，
 * 那一下不是「点外面关菜单」，而是弹出手势自己的尾巴。
 */
const JUST_OPENED_MS = 350
let openedAt = 0
function dismissFromMask(): void {
  // 只有触摸长按弹出菜单才有「抬手尾巴落在遮罩上」的问题；桌面鼠标点击立刻生效。
  if (touchMode && Date.now() - openedAt < JUST_OPENED_MS) return
  emit('close')
}

async function measure(): Promise<void> {
  await nextTick()
  if (props.open && root.value) measuredHeight.value = root.value.getBoundingClientRect().height
}

watch(
  [() => props.items, () => props.header],
  () => {
    if (!props.open) return
    void measure()
  }
)

const flipSub = computed(
  () => pos.value.x + props.width + props.subWidth + 8 > window.innerWidth
)

function rowsNeedIcon(rows: ContextMenuRow[]): boolean {
  return rows.some((row) => isContextMenuAction(row) && Boolean(row.icon || row.checked))
}

const topNeedsIcon = computed(() => rowsNeedIcon(props.items))

function actionable(rows: ContextMenuRow[]): number[] {
  return rows
    .map((row, index) => (isContextMenuAction(row) && !row.disabled ? index : -1))
    .filter((index) => index >= 0)
}

function childrenOf(index: number): ContextMenuRow[] {
  const row = props.items[index]
  return row && isContextMenuAction(row) && row.children ? row.children : []
}

function currentRow(): ContextMenuAction | null {
  const row = props.items[active.value]
  return row && isContextMenuAction(row) ? row : null
}

function openChildren(index: number): void {
  const rows = childrenOf(index)
  if (rows.length === 0) return
  openSub.value = index
  subActive.value = actionable(rows)[0] ?? rows.findIndex((row) => isContextMenuAction(row))
  if (subActive.value < 0) subActive.value = 0
}

function move(step: number): void {
  if (openSub.value !== null) {
    const rows = childrenOf(openSub.value)
    const indexes = actionable(rows)
    if (indexes.length === 0) return
    const at = indexes.indexOf(subActive.value)
    subActive.value = indexes[(at + step + indexes.length) % indexes.length]
    return
  }
  const indexes = actionable(props.items)
  if (indexes.length === 0) return
  const at = indexes.indexOf(active.value)
  active.value = indexes[(at + step + indexes.length) % indexes.length]
}

function run(row: ContextMenuAction): void {
  if (row.disabled) return
  emit('pick', row.kind)
  emit('close')
}

function onItemClick(index: number): void {
  const row = props.items[index]
  if (!row || !isContextMenuAction(row) || row.disabled) return
  if (row.children && row.children.length > 0) openChildren(index)
  else run(row)
}

function onSubClick(parentIndex: number, childIndex: number): void {
  const row = childrenOf(parentIndex)[childIndex]
  if (row && isContextMenuAction(row)) run(row)
}

let hoverTimer: ReturnType<typeof setTimeout> | undefined
function clearHoverTimer(): void {
  if (hoverTimer !== undefined) {
    clearTimeout(hoverTimer)
    hoverTimer = undefined
  }
}

function hover(index: number): void {
  active.value = index
  clearHoverTimer()
  const row = props.items[index]
  if (row && isContextMenuAction(row) && !row.disabled && row.children?.length) {
    hoverTimer = setTimeout(() => openChildren(index), props.hoverDelay)
  } else {
    openSub.value = null
  }
}

function onKey(event: KeyboardEvent): void {
  if (!props.open) return
  const key = event.key
  if (key === 'Escape') {
    event.preventDefault()
    if (openSub.value !== null) openSub.value = null
    else emit('close')
    return
  }
  if (key === 'ArrowDown' || key === 'ArrowUp') {
    event.preventDefault()
    move(key === 'ArrowDown' ? 1 : -1)
    return
  }
  if (key === 'ArrowRight') {
    event.preventDefault()
    if (openSub.value === null) openChildren(active.value)
    return
  }
  if (key === 'ArrowLeft') {
    event.preventDefault()
    if (openSub.value !== null) openSub.value = null
    return
  }
  if (key === 'Enter') {
    event.preventDefault()
    if (openSub.value !== null) {
      const row = childrenOf(openSub.value)[subActive.value]
      if (row && isContextMenuAction(row)) run(row)
      return
    }
    const row = currentRow()
    if (!row) return
    if (row.children?.length) openChildren(active.value)
    else run(row)
  }
}

function closeOnResize(): void {
  emit('close')
}

let attached = false
function attach(): void {
  if (attached) return
  attached = true
  window.addEventListener('keydown', onKey, true)
  window.addEventListener('resize', closeOnResize)
}

function detach(): void {
  if (!attached) return
  attached = false
  window.removeEventListener('keydown', onKey, true)
  window.removeEventListener('resize', closeOnResize)
  clearHoverTimer()
}

watch(
  () => props.open,
  async (open) => {
    active.value = 0
    openSub.value = null
    subActive.value = 0
    measuredHeight.value = null
    clearHoverTimer()
    if (!open) {
      detach()
      return
    }
    openedAt = Date.now()
    attach()
    await nextTick()
    root.value?.focus()
    await measure()
  },
  { immediate: true }
)

onBeforeUnmount(detach)
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="ctx-mask"
      @click="dismissFromMask"
      @contextmenu.prevent="dismissFromMask"
    />
    <ul
      v-if="open"
      ref="root"
      class="ctx"
      role="menu"
      tabindex="-1"
      :style="{ left: `${pos.x}px`, top: `${pos.y}px`, width: `${width}px` }"
      @contextmenu.prevent
    >
      <li v-if="header" class="ctx-head">
        <span class="ctx-title">{{ header.title }}</span>
        <span v-if="header.badge" class="ctx-badge">{{ header.badge }}</span>
      </li>

      <template v-for="(row, index) in items" :key="index">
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
            active: index === active,
            danger: row.danger,
            disabled: row.disabled,
            'has-sub': row.children && row.children.length > 0,
            checked: row.checked
          }"
          :aria-disabled="row.disabled ? 'true' : undefined"
          @mouseenter="hover(index)"
          @click="onItemClick(index)"
        >
          <el-icon v-if="topNeedsIcon" class="ic">
            <Check v-if="row.checked" />
            <component :is="row.icon" v-else-if="row.icon" />
          </el-icon>
          <span class="label">{{ row.label }}</span>
          <span v-if="row.hint" class="hint">{{ row.hint }}</span>
          <el-icon v-if="row.children && row.children.length > 0" class="arrow">
            <ArrowRight />
          </el-icon>

          <ul
            v-if="openSub === index && row.children && row.children.length > 0"
            class="ctx sub"
            :class="{ flip: flipSub }"
            role="menu"
            :style="{ width: `${subWidth}px` }"
            @click.stop
          >
            <template v-for="(child, childIndex) in row.children" :key="childIndex">
              <li v-if="'separator' in child" class="sep" role="separator" />
              <li v-else-if="'section' in child" class="section" role="presentation">
                {{ child.section }}
              </li>
              <li v-else-if="'hintText' in child" class="hint-item" role="presentation">
                {{ child.hintText }}
              </li>
              <li
                v-else
                class="item"
                role="menuitem"
                :class="{
                  active: childIndex === subActive,
                  danger: child.danger,
                  disabled: child.disabled,
                  checked: child.checked
                }"
                :aria-disabled="child.disabled ? 'true' : undefined"
                @mouseenter="subActive = childIndex"
                @click.stop="onSubClick(index, childIndex)"
              >
                <el-icon v-if="rowsNeedIcon(row.children)" class="ic">
                  <Check v-if="child.checked" />
                  <component :is="child.icon" v-else-if="child.icon" />
                </el-icon>
                <span class="label">{{ child.label }}</span>
                <span v-if="child.hint" class="hint">{{ child.hint }}</span>
              </li>
            </template>
          </ul>
        </li>
      </template>
    </ul>
  </Teleport>
</template>

<style scoped>
.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}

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

.ctx.sub.flip {
  left: auto;
  right: 100%;
  margin-left: 0;
  margin-right: 5px;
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