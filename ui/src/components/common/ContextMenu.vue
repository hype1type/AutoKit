<script setup lang="ts">
/**
 * 全软件共用的右键菜单（方案 A · 轻量标准）。
 *
 * 只负责「菜单长什么样 + 怎么摆 + 怎么用键盘走」；点下去做什么全部 emit `pick(kind)`。
 * 条目模型、贴边算法在 `ui/contextMenu.ts`，各业务菜单只需把自己的动作翻译成一串
 * `ContextMenuRow`，不要再各写一套 `.ctx` 定位与样式。
 *
 * 交互约定：↑↓ 移动、→ 进子菜单、← 返回、Enter 执行、Esc 先收子菜单再关菜单；
 * 子菜单 hover 延迟展开，点击父项也能展开；子菜单可继续嵌套（多级菜单）。
 * 点击外面 / 窗口 resize 关闭。
 */
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'

import {
  estimateMenuHeight,
  fitMenuForSubmenus,
  isContextMenuAction,
  placeMenu,
  placeTouchMenu,
  submenuDepth,
  type ContextMenuAction,
  type ContextMenuHeader,
  type ContextMenuRow
} from '../../ui/contextMenu'
import { isAndroidClient } from '../../ui/platform'
import ContextMenuPanel from './ContextMenuPanel.vue'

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

const panel = ref<InstanceType<typeof ContextMenuPanel> | null>(null)
/** 当前高亮项的完整路径（根层是 `[index]`，子菜单是 `[父index, 子index]`…）。 */
const activePath = ref<number[]>([0])
/** 已经展开的父项路径；`[i]` = 根项 i 的子菜单开着，`[i, j]` = 更深一层也开着。 */
const openPath = ref<number[]>([])
/** 渲染后量到的真实高度：估高只用于首帧，贴底时不能让估高把菜单顶偏。 */
const measuredHeight = ref<number | null>(null)

/** 触摸端（Android 平板长按）：菜单要让开触点，不能压在手指底下。 */
const touchMode = isAndroidClient()

/** 每列子菜单的宽度 + 与父项之间的 5px 缝隙附近留 1px 余量。 */
const SUBMENU_GAP = 6

const cascadeWidth = computed(
  () => submenuDepth(props.items) * (props.subWidth + SUBMENU_GAP)
)

const pos = computed(() => {
  const pointer = { x: props.x, y: props.y }
  const size = {
    width: props.width,
    height: measuredHeight.value ?? estimateMenuHeight(props.items, Boolean(props.header))
  }
  const viewport = { width: window.innerWidth, height: window.innerHeight }
  const placed = touchMode ? placeTouchMenu(pointer, size, viewport) : placeMenu(pointer, size, viewport)
  return {
    x: fitMenuForSubmenus(placed.x, props.width, cascadeWidth.value, viewport.width),
    y: placed.y
  }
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
  const el = panel.value?.$el as HTMLElement | undefined
  if (props.open && el) measuredHeight.value = el.getBoundingClientRect().height
}

watch(
  [() => props.items, () => props.header],
  () => {
    if (!props.open) return
    void measure()
  }
)

const flipSub = computed(() => {
  const need = Math.max(cascadeWidth.value, props.subWidth + SUBMENU_GAP)
  const rightRoom = window.innerWidth - 8 - (pos.value.x + props.width)
  if (rightRoom >= need) return false
  const leftRoom = pos.value.x - 8
  return leftRoom >= need || leftRoom > rightRoom
})

function actionable(rows: ContextMenuRow[]): number[] {
  return rows
    .map((row, index) => (isContextMenuAction(row) && !row.disabled ? index : -1))
    .filter((index) => index >= 0)
}

function rowAt(rowPath: number[]): ContextMenuAction | null {
  if (rowPath.length === 0) return null
  let rows = props.items
  for (let i = 0; i < rowPath.length - 1; i++) {
    const parent = rows[rowPath[i]]
    if (!parent || !isContextMenuAction(parent) || !parent.children) return null
    rows = parent.children
  }
  const row = rows[rowPath[rowPath.length - 1]]
  return row && isContextMenuAction(row) ? row : null
}

function childrenOfPath(rowPath: number[]): ContextMenuRow[] {
  const row = rowAt(rowPath)
  return row?.children ?? []
}

function currentRows(): ContextMenuRow[] {
  return openPath.value.length === 0 ? props.items : childrenOfPath(openPath.value)
}

function currentRow(): ContextMenuAction | null {
  return rowAt(activePath.value)
}

function resetActive(): void {
  const first = actionable(props.items)[0] ?? props.items.findIndex((row) => isContextMenuAction(row))
  activePath.value = [Math.max(first, 0)]
  openPath.value = []
}

function openChildren(rowPath: number[]): void {
  const rows = childrenOfPath(rowPath)
  if (rows.length === 0) return
  openPath.value = [...rowPath]
  const first = actionable(rows)[0] ?? rows.findIndex((row) => isContextMenuAction(row))
  activePath.value = [...rowPath, Math.max(first, 0)]
}

function closeSub(): void {
  if (openPath.value.length === 0) return
  const previous = [...openPath.value]
  openPath.value = previous.slice(0, -1)
  activePath.value = previous
}

function move(step: number): void {
  const rows = currentRows()
  const indexes = actionable(rows)
  if (indexes.length === 0) return
  const currentIndex = activePath.value[activePath.value.length - 1] ?? 0
  const at = indexes.indexOf(currentIndex)
  const next = indexes[(at + step + indexes.length) % indexes.length]
  activePath.value = [...openPath.value, next]
}

function run(row: ContextMenuAction): void {
  if (row.disabled) return
  emit('pick', row.kind)
  emit('close')
}

function onItemClick(rowPath: number[]): void {
  const row = rowAt(rowPath)
  if (!row || row.disabled) return
  if (row.children && row.children.length > 0) {
    clearHoverTimer()
    openChildren(rowPath)
  } else {
    run(row)
  }
}

let hoverTimer: ReturnType<typeof setTimeout> | undefined
function clearHoverTimer(): void {
  if (hoverTimer !== undefined) {
    clearTimeout(hoverTimer)
    hoverTimer = undefined
  }
}

function onItemHover(rowPath: number[]): void {
  activePath.value = rowPath
  clearHoverTimer()
  const row = rowAt(rowPath)
  if (!row || row.disabled) return
  if (row.children && row.children.length > 0) {
    hoverTimer = setTimeout(() => openChildren(rowPath), props.hoverDelay)
  } else {
    // 移到叶子项：只收起这一级和更深的子菜单，祖先的子菜单保持展开
    openPath.value = rowPath.slice(0, -1)
  }
}

function onKey(event: KeyboardEvent): void {
  if (!props.open) return
  const key = event.key
  if (key === 'Escape') {
    event.preventDefault()
    if (openPath.value.length > 0) closeSub()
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
    const row = currentRow()
    if (row?.children?.length) openChildren(activePath.value)
    return
  }
  if (key === 'ArrowLeft') {
    event.preventDefault()
    closeSub()
    return
  }
  if (key === 'Enter') {
    event.preventDefault()
    const row = currentRow()
    if (!row) return
    if (row.children && row.children.length > 0) openChildren(activePath.value)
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
    measuredHeight.value = null
    clearHoverTimer()
    if (!open) {
      detach()
      return
    }
    resetActive()
    openedAt = Date.now()
    attach()
    await nextTick()
    const el = panel.value?.$el as HTMLElement | undefined
    el?.focus()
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
    <ContextMenuPanel
      v-if="open"
      ref="panel"
      class="ctx"
      role="menu"
      tabindex="-1"
      :style="{ left: `${pos.x}px`, top: `${pos.y}px`, width: `${width}px` }"
      :rows="items"
      :path="[]"
      :active-path="activePath"
      :open-path="openPath"
      :sub-width="subWidth"
      :depth="0"
      :flip="flipSub"
      :header="header"
      @hover="onItemHover"
      @click="onItemClick"
      @contextmenu.prevent
    />
  </Teleport>
</template>

<style scoped>
.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 4000;
}
</style>
