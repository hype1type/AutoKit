<script setup lang="ts">
/**
 * 条目行的右键菜单。
 *
 * 结构：分区（打开 / 操作 / 危险）+ 子菜单（复制 / 归入分组）+ 快捷键提示。
 * 为什么不是一条流水账：组一多、动作一多，平铺菜单会变成一屏，找一项要逐行扫；
 * 子菜单把「N 个组」收进一个入口，顶层永远只有 6–7 项。
 *
 * 交互：↑↓ 移动、→ 进子菜单、← 返回、Enter 执行、Esc 关闭；子菜单也可以点开，
 * hover 只做 150ms 延迟展开（扫过就弹很难用）。
 *
 * 只认「右键的是哪一条 + 摆在哪儿 + 有哪些组」，点下去要干什么全部 emit 回
 * `PageView`（查看 / 编辑 / 复制 / 导出 / 删除都要动草稿和落盘，这里拿不到）。
 *
 * teleport 到 body：清单是 `overflow: auto` 的，菜单留在里面会被裁掉。
 * 坐标由视图用 `ui/contextMenu.placeMenu` 算好（要贴边翻面），这里不重复算。
 */
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import {
  ArrowRight,
  Check,
  Clock,
  CopyDocument,
  Delete,
  Download,
  EditPen,
  FolderOpened,
  Plus,
  View
} from '@element-plus/icons-vue'
import type { Component } from 'vue'

import type { Entry } from '../../api/pages'
import type { GroupTreeNode } from '../../ui/groupTree'

interface MenuItem {
  kind: string
  label: string
  icon?: Component
  hint?: string
  danger?: boolean
  disabled?: boolean
  /** 子菜单项；分隔线也允许出现在子菜单里。 */
  children?: MenuRow[]
}

type MenuRow = MenuItem | { separator: true }

const props = defineProps<{
  /** 菜单开着的位置；`null` 表示没开。 */
  menu: { entry: Entry; x: number; y: number } | null
  /** 分组树（未分组那项不要，组菜单里单独处理）。 */
  groups: GroupTreeNode<Entry>[]
  /** 右键这条现在在哪个组（id，空串 = 未分组）。 */
  currentGroup: string
  /** 多选时的条数；0/1 表示单条。 */
  selectedCount: number
}>()

const emit = defineEmits<{
  (e: 'act', kind: string): void
  (e: 'close'): void
}>()

const root = ref<HTMLElement | null>(null)
const active = ref(0)
const openSub = ref<number | null>(null)
const subActive = ref(0)

/** 组树拍平成子菜单项，缩进按深度。空组也列 —— 归组本来就可以先归再填。 */
const groupItems = computed(() => {
  const out: MenuItem[] = []
  const walk = (nodes: GroupTreeNode<Entry>[], depth: number) => {
    for (const node of nodes) {
      if (node.id === '') continue
      out.push({
        kind: `group:${node.id}`,
        label: node.name,
        disabled: node.id === props.currentGroup
      })
      walk(node.children, depth + 1)
    }
  }
  walk(props.groups, 0)
  return out
})

const items = computed<MenuRow[]>(() => {
  const multi = props.selectedCount > 1
  const rows: MenuRow[] = [
    { kind: 'view', label: '查看', icon: View, hint: 'Enter' },
    { kind: 'edit', label: '编辑', icon: EditPen, hint: 'F2' },
    { separator: true },
    {
      kind: 'copy',
      label: '复制',
      icon: CopyDocument,
      children: [
        { kind: 'copy-title', label: '复制标题' },
        { kind: 'copy-json', label: '复制为 JSON' },
        { kind: 'duplicate', label: '创建副本' }
      ]
    },
    {
      kind: 'group',
      label: '归入分组',
      icon: FolderOpened,
      children: [
        ...groupItems.value,
        ...(props.currentGroup ? [{ kind: 'group:', label: '移出分组' }] : []),
        ...(groupItems.value.length > 0 ? [{ separator: true as const }] : []),
        { kind: 'new-group', label: '新建组…', icon: Plus }
      ]
    },
    { kind: 'export', label: '导出这一条…', icon: Download },
    { kind: 'history', label: '历史记录…', icon: Clock },
    { separator: true },
    {
      kind: 'delete',
      label: multi ? `删除所选的 ${props.selectedCount} 条` : '删除…',
      icon: Delete,
      danger: true
    }
  ]
  return rows
})

/** 子菜单里的行（保持分隔线，键盘跳过）。 */
function childrenOf(index: number): MenuRow[] {
  const row = items.value[index]
  return row && !('separator' in row) && row.children ? row.children : []
}

function actionable(rows: MenuRow[]): number[] {
  return rows.map((row, index) => ('separator' in row ? -1 : index)).filter((index) => index >= 0)
}

function currentRow(): MenuItem | null {
  const row = items.value[active.value]
  return row && !('separator' in row) ? row : null
}

function move(step: number) {
  if (openSub.value !== null) {
    const rows = childrenOf(openSub.value)
    const indexes = actionable(rows)
    if (indexes.length === 0) return
    const at = indexes.indexOf(subActive.value)
    const next = indexes[(at + step + indexes.length) % indexes.length]
    subActive.value = next
    return
  }
  const indexes = actionable(items.value)
  if (indexes.length === 0) return
  const at = indexes.indexOf(active.value)
  active.value = indexes[(at + step + indexes.length) % indexes.length]
}

function openChildren(index: number) {
  const rows = childrenOf(index)
  if (rows.length === 0) return
  openSub.value = index
  subActive.value = actionable(rows)[0] ?? 0
}

function run(row: MenuItem) {
  if (row.disabled) return
  emit('act', row.kind)
  emit('close')
}

function onKey(event: KeyboardEvent) {
  if (!props.menu) return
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
      if (row && !('separator' in row)) run(row)
      return
    }
    const row = currentRow()
    if (!row) return
    if (row.children) openChildren(active.value)
    else run(row)
  }
}

let hoverTimer: ReturnType<typeof setTimeout> | undefined
function hover(index: number) {
  active.value = index
  if (hoverTimer !== undefined) clearTimeout(hoverTimer)
  const row = items.value[index]
  if (row && !('separator' in row) && row.children) {
    hoverTimer = setTimeout(() => openChildren(index), 150)
  } else {
    openSub.value = null
  }
}

function flipSub(): boolean {
  if (!props.menu) return false
  return props.menu.x + 236 + 210 > window.innerWidth
}

watch(
  () => props.menu,
  async (menu) => {
    active.value = 0
    openSub.value = null
    subActive.value = 0
    if (!menu) return
    await nextTick()
    root.value?.focus()
  },
  { immediate: true }
)

window.addEventListener('keydown', onKey)
onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  if (hoverTimer !== undefined) clearTimeout(hoverTimer)
})
</script>

<template>
  <teleport to="body">
    <div v-if="menu" class="ctx-mask" @click="emit('close')" @contextmenu.prevent="emit('close')" />
    <div
      v-if="menu"
      ref="root"
      class="ctx"
      tabindex="-1"
      :style="{ left: `${menu.x}px`, top: `${menu.y}px` }"
      @contextmenu.prevent
    >
      <div class="ctx-head">
        <span class="ctx-title">{{ menu.entry.标题 || '（无标题）' }}</span>
        <span v-if="selectedCount > 1" class="ctx-count">已选 {{ selectedCount }} 条</span>
      </div>

      <template v-for="(row, index) in items" :key="index">
        <div v-if="'separator' in row" class="sep" />
        <div
          v-else
          class="item"
          :class="{
            active: index === active,
            danger: row.danger,
            disabled: row.disabled
          }"
          @mouseenter="hover(index)"
          @click="row.children ? openChildren(index) : run(row)"
        >
          <el-icon v-if="row.icon" class="ic"><component :is="row.icon" /></el-icon>
          <span class="label">{{ row.label }}</span>
          <el-icon v-if="row.children" class="arrow"><ArrowRight /></el-icon>
          <span v-else-if="row.hint" class="hint">{{ row.hint }}</span>

          <div
            v-if="openSub === index && childrenOf(index).length > 0"
            class="ctx sub"
            :class="{ flip: flipSub() }"
            @mouseleave="openSub = null"
          >
            <template v-for="(child, childIndex) in childrenOf(index)" :key="childIndex">
              <div v-if="'separator' in child" class="sep" />
              <div
                v-else
                class="item"
                :class="{
                  active: childIndex === subActive,
                  danger: child.danger,
                  disabled: child.disabled
                }"
                @mouseenter="subActive = childIndex"
                @click.stop="run(child)"
              >
                <el-icon class="ic">
                  <Check v-if="child.kind === `group:${currentGroup}`" />
                </el-icon>
                <span class="label">{{ child.label }}</span>
              </div>
            </template>
          </div>
        </div>
      </template>
    </div>
  </teleport>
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
  margin: 0;
  padding: 4px;
  width: 236px;
  outline: none;
  background: var(--el-bg-color-overlay);
  border: 1px solid var(--border);
  border-radius: 8px;
  box-shadow: var(--el-box-shadow);
  font-size: 12.5px;
  user-select: none;
}

.ctx-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 8px 6px;
  margin-bottom: 2px;
  border-bottom: 1px solid var(--border);
}

.ctx-title {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11.5px;
  color: var(--muted);
}

.ctx-count {
  flex: none;
  font-size: 11px;
  color: var(--accent-deep);
}

.item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 8px;
  height: 30px;
  padding: 0 8px;
  border-radius: 5px;
  cursor: default;
  color: var(--text);
}

.item.active {
  background: var(--accent-soft);
  color: var(--accent-deep);
}

.item .ic {
  flex: none;
  width: 14px;
  font-size: 14px;
  color: var(--muted);
}

.item.active .ic {
  color: var(--accent-deep);
}

.item .label {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.item .hint {
  flex: none;
  font-size: 11px;
  font-family: var(--font-mono, monospace);
  color: var(--hint-text);
}

.item .arrow {
  flex: none;
  font-size: 11px;
  color: var(--muted);
}

.item.danger {
  color: var(--danger);
}

.item.danger .ic,
.item.danger .hint {
  color: var(--danger);
}

.item.danger.active {
  background: var(--card-bg-duplicate);
  color: var(--danger);
}

.item.disabled {
  opacity: 0.45;
}

.sep {
  height: 1px;
  margin: 4px 6px;
  background: var(--border);
}

/* 子菜单：贴在当前项右边；右边放不下就翻到左边（`flipSub`） */
.ctx.sub {
  position: absolute;
  left: 100%;
  top: -4px;
  width: 200px;
  max-height: min(70vh, 520px);
  overflow: auto;
}

.ctx.sub.flip {
  left: auto;
  right: 100%;
}

/* 勾选位：每行都留一个 14px 图标位（空着也占宽），组名才能对齐 */
.ctx.sub .ic {
  width: 14px;
}
</style>
