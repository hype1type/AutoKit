<script setup lang="ts">
/**
 * 接插件代号大选择器（方案 C）：固定 720×468 的选择弹窗。
 *
 * 线束清单的接插件属性弹窗里，「编号」不再用会跳动/悬停展开多列的级联：
 * 点「选择」打开这个固定尺寸的模态选择器，左边按线束分类，右边搜索
 * （默认跨全库搜 代号 / 名称 / 车型配置）与三列表格，底部预览已选并确认。
 *
 * 弹窗高度与编号字段高度都与选择器无关 —— 打开、搜索、换分类、选号都不会
 * 让底下的接插件属性弹窗动一下。
 *
 * 数据整理（线束分组、前缀排序、筛选）全部来自 `ui/connectorCode.ts` 的纯函数，
 * 这里只持界面状态（当前分类 / 搜索词 / 已选代号）。每次打开都从 `currentCode`
 * 重新初始化，取消不落任何改动。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type { ConnectorCodeEntry } from '../../api/connectorCode'
import {
  codeGroups,
  entryGroup,
  filterEntries,
  findCodeEntry,
  type HarnessLabelSource
} from '../../ui/connectorCode'
import ConnectorCodeGroupList from './ConnectorCodeGroupList.vue'

const props = defineProps<{
  modelValue: boolean
  entries: ConnectorCodeEntry[]
  /** 线束代号册条目：用来把分类前缀显示成 `CA 发动机舱线束`。 */
  harnessEntries?: HarnessLabelSource[]
  /** 标题右侧的册名（如 吉利）。 */
  bookName?: string
  /** 打开时已选的编号：命中册内条目就预先高亮并滚到它。 */
  currentCode?: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /** 点了「确定选择」：回传册内规范代号。 */
  confirm: [code: string]
}>()

const searchInput = ref<HTMLInputElement | null>(null)
const listEl = ref<HTMLElement | null>(null)

const query = ref('')
const selectedCode = ref('')
const groupPrefix = ref('')

const groups = computed(() => codeGroups(props.entries, props.harnessEntries ?? []))
const orderedEntries = computed(() => groups.value.flatMap((group) => group.entries))

const activeGroup = computed(
  () => groups.value.find((group) => group.prefix === groupPrefix.value) ?? groups.value[0]
)

const searching = computed(() => Boolean(query.value.trim()))

const visibleEntries = computed(() => {
  if (searching.value) return filterEntries(orderedEntries.value, '', query.value)
  return activeGroup.value?.entries ?? []
})

const selectedEntry = computed(() => findCodeEntry(props.entries, selectedCode.value))

const infoText = computed(() => {
  if (searching.value) {
    return `全库搜索「${query.value.trim()}」 · ${visibleEntries.value.length} 条`
  }
  const group = activeGroup.value
  if (!group) return '暂无接插件代号'
  return `${group.label} · ${visibleEntries.value.length} 条`
})

const previewText = computed(() => {
  const entry = selectedEntry.value
  if (!entry) return '尚未选择接插件代号'
  const name = entry.name || '（未填名称）'
  return `已选：${entry.code} · ${name}${entry.note ? `（${entry.note}）` : ''}`
})

/** 把已选行滚进视野；center=false 时只保证「能看见」（切分类后不把列表跳来跳去）。 */
function scrollToSelected(center = true): void {
  const list = listEl.value
  if (!list) return
  const row = list.querySelector<HTMLElement>('.picker-row.selected')
  if (!row) {
    list.scrollTop = 0
    return
  }
  if (center) {
    list.scrollTop = Math.max(0, row.offsetTop - (list.clientHeight - row.offsetHeight) / 2)
  } else {
    row.scrollIntoView({ block: 'nearest' })
  }
}

function focusSearch(): void {
  searchInput.value?.focus()
}

function close(): void {
  emit('update:modelValue', false)
}

function openSession(): void {
  const hit = findCodeEntry(props.entries, props.currentCode ?? '')
  selectedCode.value = hit?.code ?? ''
  const prefix = hit ? entryGroup(hit) || '其他' : ''
  groupPrefix.value = groups.value.some((group) => group.prefix === prefix)
    ? prefix
    : (groups.value[0]?.prefix ?? '')
  query.value = ''
  void nextTick(() => {
    focusSearch()
    scrollToSelected(true)
  })
}

watch(
  () => props.modelValue,
  (open) => {
    if (!open) return
    openSession()
  },
  { immediate: true }
)

watch(query, () => {
  void nextTick(() => {
    if (listEl.value) listEl.value.scrollTop = 0
  })
})

function pickGroup(prefix: string): void {
  groupPrefix.value = prefix
  query.value = ''
  void nextTick(() => {
    focusSearch()
    scrollToSelected(false)
  })
}

function pickEntry(code: string): void {
  selectedCode.value = code
}

function moveSelection(delta: 1 | -1): void {
  const list = visibleEntries.value
  if (!list.length) return
  let index = list.findIndex((entry) => entry.code === selectedCode.value)
  if (index < 0) index = delta > 0 ? 0 : list.length - 1
  else index = (index + delta + list.length) % list.length
  selectedCode.value = list[index].code
  void nextTick(() => scrollToSelected(false))
}

function confirm(code = selectedCode.value): void {
  const entry = findCodeEntry(props.entries, code)
  if (!entry) return
  emit('confirm', entry.code)
  close()
}

function confirmByKeyboard(): void {
  const list = visibleEntries.value
  if (!list.length) return
  const chosen = list.some((entry) => entry.code === selectedCode.value)
    ? selectedCode.value
    : list[0].code
  selectedCode.value = chosen
  confirm(chosen)
}

/** 选择器打开期间接管键盘：Esc 只关选择器（不连带关底下的接插件属性弹窗）。 */
function onWindowKeydown(event: KeyboardEvent): void {
  if (!props.modelValue) return
  if (event.key === 'Escape') {
    event.preventDefault()
    event.stopPropagation()
    close()
    return
  }
  if (event.isComposing) return
  const target = event.target
  const onButton = target instanceof HTMLButtonElement
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    event.stopPropagation()
    moveSelection(event.key === 'ArrowDown' ? 1 : -1)
    return
  }
  if (event.key === 'Enter' && !onButton) {
    event.preventDefault()
    event.stopPropagation()
    confirmByKeyboard()
  }
}

onMounted(() => {
  window.addEventListener('keydown', onWindowKeydown, true)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onWindowKeydown, true)
})
</script>

<template>
  <Teleport to="body">
    <div v-if="modelValue" class="picker-mask" @mousedown.self="close">
      <div class="picker-modal" role="dialog" aria-modal="true" aria-label="选择接插件代号">
        <header class="picker-head">
          <span class="picker-title">选择接插件代号</span>
          <span class="picker-sub">{{ bookName || '当前册' }} · {{ entries.length }} 条</span>
          <button type="button" class="icon-btn" aria-label="关闭" @click="close">×</button>
        </header>

        <div class="picker-body">
          <ConnectorCodeGroupList
            :groups="groups"
            :active-prefix="activeGroup?.prefix ?? ''"
            @pick="pickGroup"
          />

          <section class="picker-main">
            <div class="search-box">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
                <circle cx="7" cy="7" r="4.5" />
                <path d="M10.5 10.5 14 14" />
              </svg>
              <input
                ref="searchInput"
                v-model="query"
                placeholder="搜索全部线束：代号 / 名称 / 车型配置"
                autocomplete="off"
                spellcheck="false"
              />
            </div>
            <div class="picker-info">{{ infoText }}</div>
            <div class="picker-table-head">
              <span>代号</span>
              <span>名称</span>
              <span>车型 / 配置</span>
            </div>
            <div ref="listEl" class="picker-list">
              <div v-if="!visibleEntries.length" class="empty">没有匹配的接插件代号</div>
              <div
                v-for="entry in visibleEntries"
                :key="entry.code"
                class="picker-row"
                :class="{ selected: entry.code === selectedCode }"
                :title="`${entry.code} · ${entry.name || '（未填名称）'}`"
                @click="pickEntry(entry.code)"
                @dblclick="confirm(entry.code)"
              >
                <span class="c-code">
                  <i v-if="searching" class="mini-tag">{{ entryGroup(entry) || '—' }}</i>
                  {{ entry.code }}
                </span>
                <span class="c-name">{{ entry.name || '（未填名称）' }}</span>
                <span class="c-note-cell" :title="entry.note || ''">{{ entry.note || '—' }}</span>
              </div>
            </div>
          </section>
        </div>

        <footer class="picker-foot">
          <div class="sel-preview" :title="previewText">{{ previewText }}</div>
          <div class="picker-actions">
            <button type="button" class="btn" @click="close">取消</button>
            <button type="button" class="btn primary" :disabled="!selectedEntry" @click="confirm()">
              确定选择
            </button>
          </div>
        </footer>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.picker-mask {
  position: fixed;
  inset: 0;
  /* Element Plus zIndex 从 3000 起递增，选择器必须压在接插件属性弹窗之上 */
  z-index: 4000;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 16px;
  background: rgba(12, 15, 20, 0.46);
  backdrop-filter: blur(1.5px);
}

.picker-modal {
  width: 720px;
  height: 468px;
  max-width: calc(100vw - 24px);
  max-height: calc(100vh - 24px);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--color-surface);
  color: var(--color-text);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-lg);
  font-family: var(--font-ui);
  font-size: var(--font-size-md);
  line-height: 1.5;
}

.picker-head {
  flex: none;
  height: 46px;
  padding: 0 14px 0 18px;
  display: flex;
  align-items: center;
  gap: 10px;
  border-bottom: 1px solid var(--color-border-subtle);
}

.picker-title {
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
}

.picker-sub {
  margin-right: auto;
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-normal);
  color: var(--color-text-muted);
}

.icon-btn {
  width: 24px;
  height: 24px;
  padding: 0;
  border: none;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--color-text-muted);
  font-size: var(--font-size-xl);
  line-height: 1;
  cursor: pointer;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}

.icon-btn:hover {
  background: var(--color-surface-muted);
  color: var(--color-text);
}

.picker-body {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: 176px minmax(0, 1fr);
}

.picker-main {
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 10px 12px 6px;
}

.search-box {
  position: relative;
  display: flex;
  align-items: center;
  min-width: 0;
}

.search-box svg {
  position: absolute;
  left: 8px;
  width: 13px;
  height: 13px;
  color: var(--color-text-faint);
  pointer-events: none;
}

.search-box input {
  width: 100%;
  height: 30px;
  padding: 0 8px 0 27px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  outline: none;
  background: var(--color-surface);
  color: var(--color-text);
  font: inherit;
  font-size: var(--font-size-sm);
}

.search-box input::placeholder {
  color: var(--color-text-placeholder);
}

.search-box input:focus {
  border-color: var(--color-accent);
  box-shadow: 0 0 0 2px var(--color-accent-soft);
}

.picker-info {
  flex: none;
  height: 18px;
  line-height: 18px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.picker-table-head {
  flex: none;
  display: grid;
  grid-template-columns: 68px minmax(0, 1fr) 82px;
  gap: 8px;
  padding: 0 8px 5px;
  border-bottom: 1px solid var(--color-border-subtle);
  font-size: var(--font-size-xs);
  color: var(--color-text-faint);
}

.picker-list {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding: 2px 0 4px;
}

.picker-row {
  display: grid;
  grid-template-columns: 68px minmax(0, 1fr) 82px;
  gap: 8px;
  align-items: center;
  min-height: 34px;
  padding: 5px 8px;
  border-radius: var(--radius-control);
  cursor: pointer;
  user-select: none;
}

.picker-row:hover {
  background: var(--color-row-hover);
}

.picker-row.selected {
  background: var(--color-accent-soft);
}

.c-code {
  display: flex;
  align-items: center;
  gap: 4px;
  overflow: hidden;
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-bold);
  color: var(--color-accent-soft-fg);
  white-space: nowrap;
}

.mini-tag {
  flex: none;
  padding: 1px 3px;
  border: 1px solid var(--color-accent-border);
  border-radius: var(--radius-micro);
  background: var(--color-surface);
  color: var(--color-accent-soft-fg);
  font-family: var(--font-mono);
  font-size: 9.5px;
  font-style: normal;
  font-weight: var(--font-weight-bold);
  line-height: 12px;
}

.c-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-md);
  color: var(--color-text-secondary);
}

.c-note-cell {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
}

.picker-row.selected .c-note-cell {
  color: var(--color-accent-soft-fg);
}

.empty {
  padding: 28px 12px;
  text-align: center;
  font-size: var(--font-size-sm);
  color: var(--color-text-faint);
}

.picker-foot {
  flex: none;
  height: 48px;
  padding: 0 14px 0 18px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  border-top: 1px solid var(--color-border-subtle);
}

.sel-preview {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-sm);
  color: var(--color-text-muted);
}

.picker-actions {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
}

.btn {
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-control);
  background: var(--color-surface);
  color: var(--color-text-secondary);
  font: inherit;
  font-size: var(--font-size-sm);
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--transition-fast), border-color var(--transition-fast);
}

.btn:hover {
  background: var(--color-surface-hover);
  border-color: var(--color-border-strong);
}

.btn.primary {
  border-color: var(--color-accent);
  background: var(--color-accent);
  color: var(--color-text-on-accent);
  font-weight: var(--font-weight-medium);
}

.btn.primary:hover {
  filter: brightness(1.06);
}

.btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
  filter: none;
}

.picker-list::-webkit-scrollbar {
  width: 8px;
  height: 8px;
}

.picker-list::-webkit-scrollbar-thumb {
  border: 2px solid transparent;
  border-radius: var(--radius-panel);
  background: var(--color-border);
  background-clip: content-box;
}
</style>