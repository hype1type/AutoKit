<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/** 回路图工具栏：行内搜索 / 类型 / 仅看问题、缩放、导出。 */
import { computed, ref, type Ref } from 'vue'

import type { SchematicFilters } from '../../ui/schematic'
import { isAndroidClient } from '../../ui/platform'
import HigIcon from '../common/HigIcon.vue'

const props = defineProps<{
  /** 稳定的缩放引用盒：工具栏自己读取 ref，画布主模板不跟着缩放重渲染。 */
  zoomBox: { zoom: Readonly<Ref<number>> }
  exporting: boolean
  issueTotal: number
  filtersActive: boolean
  /** 画板全屏（平板端）。 */
  fullscreen?: boolean
}>()

const emit = defineEmits<{
  'zoom-in': []
  'zoom-out': []
  fit: []
  actual: []
  'export-svg': []
  'export-png': []
  clear: []
  'toggle-full': []
}>()

const filters = defineModel<SchematicFilters>('filters', { required: true })
const zoom = computed(() => props.zoomBox.zoom.value)

const query = computed({
  get: () => filters.value.query,
  set: (value: string) => {
    filters.value = { ...filters.value, query: value }
  }
})

const kindOptions = [
  { value: '', label: '全部类型' },
  { value: '信号', label: '信号' },
  { value: '电源', label: '电源' },
  { value: '接地', label: '接地' },
  { value: 'splice', label: '并接点' }
]

function setKind(event: Event): void {
  const value = (event.target as HTMLSelectElement).value
  filters.value = { ...filters.value, kind: value }
}

function toggleIssues(): void {
  filters.value = { ...filters.value, issueOnly: !filters.value.issueOnly }
}

/** 平板端（HIG）：搜索占一行；类型 / 缩放 / 更多 / 全屏收进底部 Dock；更多为两列分组玻璃浮层。 */
const android = isAndroidClient()
const moreOpen = ref(false)
const kindMenuOpen = ref(false)
const kindLabel = computed(() => kindOptions.find((opt) => opt.value === filters.value.kind)?.label ?? '全部类型')
interface MoreItem {
  key: string
  label: string
  icon: string
  active?: boolean
  disabled?: boolean
  run: () => void
}
interface MoreGroup {
  title: string
  items: MoreItem[]
}
const moreGroups = computed<MoreGroup[]>(() => [
  {
    title: '视图',
    items: [{ key: 'actual', label: '原始大小 100%', icon: 'fit', run: () => emit('actual') }]
  },
  {
    title: '导出',
    items: [
      { key: 'export-svg', label: '导出 SVG', icon: 'download', disabled: props.exporting, run: () => emit('export-svg') },
      { key: 'export-png', label: '导出 PNG', icon: 'image', disabled: props.exporting, run: () => emit('export-png') }
    ]
  }
])
function pickKind(value: string): void {
  filters.value = { ...filters.value, kind: value }
  kindMenuOpen.value = false
}
function runMore(item: MoreItem): void {
  if (item.disabled) return
  moreOpen.value = false
  item.run()
}
function toggleKindMenu(): void {
  moreOpen.value = false
  kindMenuOpen.value = !kindMenuOpen.value
}
function toggleMore(): void {
  kindMenuOpen.value = false
  moreOpen.value = !moreOpen.value
}
</script>

<template>
  <template v-if="android">
    <div class="canvas-toolbar is-touch">
      <div class="ct-row ct-float-top">
        <div class="search-box">
          <span class="search-ico" aria-hidden="true"><HigIcon name="search" :size="17" /></span>
          <input
            v-model="query"
            class="search-input"
            type="search"
            placeholder="筛选线号 / 孔号 / 端子代号…"
            aria-label="搜索当前回路图"
          />
        </div>
        <button
          class="tool-btn toggle"
          :class="{ active: filters.issueOnly }"
          type="button"
          :disabled="issueTotal === 0"
          @click="toggleIssues"
        >
          仅看问题 <span v-if="issueTotal > 0" class="badge">{{ issueTotal }}</span>
        </button>
        <button v-if="filtersActive" class="tool-btn ghost" type="button" @click="emit('clear')">清除</button>
      </div>
      <div class="ct-row ct-float-dock">
        <button
          type="button"
          class="tool-btn kind-btn"
          :class="{ active: kindMenuOpen }"
          aria-haspopup="menu"
          :aria-expanded="kindMenuOpen"
          aria-label="按信号类型筛选"
          @click="toggleKindMenu"
        >{{ kindLabel }} <HigIcon name="chev" :size="15" /></button>
        <span class="spacer" />
        <div class="zoom-group">
          <button class="tool-btn icon" type="button" title="缩小" aria-label="缩小" @click="emit('zoom-out')">−</button>
          <span class="zoom-label">{{ Math.round(zoom * 100) }}%</span>
          <button class="tool-btn icon" type="button" title="放大" aria-label="放大" @click="emit('zoom-in')">+</button>
          <button class="tool-btn" type="button" title="适应窗口" @click="emit('fit')">适应</button>
        </div>
        <button
          type="button"
          class="tool-btn"
          :class="{ active: moreOpen }"
          title="更多接线图操作"
          aria-haspopup="menu"
          :aria-expanded="moreOpen"
          @click="toggleMore"
        >更多</button>
        <button
          type="button"
          class="tool-btn"
          :class="{ primary: !fullscreen }"
          title="全屏画板：隐藏外壳与左右面板，只看接线图"
          @click="emit('toggle-full')"
        >{{ fullscreen ? '退出全屏' : '全屏' }}</button>
      </div>
      <template v-if="kindMenuOpen">
        <div class="wire-kind-mask" @click="kindMenuOpen = false"></div>
        <div class="wire-kind-pop glass" role="menu" aria-label="导线类型筛选">
          <div class="menu-title">导线类型</div>
          <button
            v-for="opt in kindOptions"
            :key="opt.value"
            type="button"
            class="menu-item"
            :class="{ active: opt.value === filters.kind }"
            role="menuitemradio"
            :aria-checked="opt.value === filters.kind"
            @click="pickKind(opt.value)"
          >
            <span>{{ opt.label }}</span>
            <HigIcon v-if="opt.value === filters.kind" name="check" :size="18" class="mcheck" />
          </button>
        </div>
      </template>
      <template v-if="moreOpen">
        <div class="board-more-mask" @click="moreOpen = false"></div>
        <div class="board-more glass" role="menu" aria-label="更多接线图操作">
          <div v-for="group in moreGroups" :key="group.title" class="mgroup">
            <div class="mgroup-title">{{ group.title }}</div>
            <button
              v-for="item in group.items"
              :key="item.key"
              type="button"
              class="menu-item"
              :class="{ active: item.active, disabled: item.disabled }"
              :disabled="item.disabled"
              role="menuitem"
              @click="runMore(item)"
            >
              <HigIcon :name="item.icon" :size="18" />
              <span>{{ item.label }}</span>
              <HigIcon v-if="item.active" name="check" :size="18" class="mcheck" />
            </button>
          </div>
        </div>
      </template>
    </div>
  </template>
  <div v-else class="canvas-toolbar">
    <span class="spacer" />
    <div class="zoom-group">
      <button class="tool-btn icon" type="button" title="缩小（-）" aria-label="缩小" @click="emit('zoom-out')">−</button>
      <span class="zoom-label">{{ Math.round(zoom * 100) }}%</span>
      <button class="tool-btn icon" type="button" title="放大（+）" aria-label="放大" @click="emit('zoom-in')">+</button>
      <button class="tool-btn" type="button" title="适应窗口（0）" @click="emit('fit')">适应</button>
      <button class="tool-btn" type="button" title="原始大小 100%（1）" @click="emit('actual')">100%</button>
    </div>
    <button class="tool-btn" type="button" :disabled="exporting" @click="emit('export-svg')">导出 SVG</button>
    <button class="tool-btn primary" type="button" :disabled="exporting" @click="emit('export-png')">导出 PNG</button>
    <div class="filter-group" role="search" aria-label="接线图筛选">
      <AppSelect class="kind-select" :value="filters.kind" aria-label="按信号类型筛选" @change="setKind">
        <option v-for="opt in kindOptions" :key="opt.value" :value="opt.value">{{ opt.label }}</option>
      </AppSelect>
      <div class="search-box">
        <span class="search-ico" aria-hidden="true">⌕</span>
        <input
          v-model="query"
          class="search-input"
          type="search"
          placeholder="当前图内筛选线号 / 孔号 / 端子代号…"
          aria-label="搜索当前回路图"
        />
      </div>
      <button
        class="tool-btn toggle"
        :class="{ active: filters.issueOnly }"
        type="button"
        :disabled="issueTotal === 0"
        @click="toggleIssues"
      >
        仅看问题 <span v-if="issueTotal > 0" class="badge">{{ issueTotal }}</span>
      </button>
      <button v-if="filtersActive" class="tool-btn ghost" type="button" @click="emit('clear')">清除筛选</button>
    </div>
  </div>
</template>

<style scoped>
.canvas-toolbar {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  flex-wrap: wrap;
}
.search-box {
  display: flex;
  align-items: center;
  gap: 4px;
  height: 28px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  min-width: 170px;
  flex: 0 1 250px;
  max-width: 320px;
}
.filter-group {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  flex: 0 1 auto;
  min-width: 0;
}
.search-ico {
  color: var(--muted);
  font-size: var(--font-size-lg);
  line-height: 1;
}
.search-input {
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: var(--font-size-sm);
  width: 100%;
  font-family: inherit;
}
.kind-select {
  height: 28px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  color: var(--text);
  font-size: var(--font-size-sm);
  padding: 0 6px;
  font-family: inherit;
}
.tool-btn {
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  color: var(--text);
  font-size: var(--font-size-sm);
  cursor: pointer;
  white-space: nowrap;
  font-family: inherit;
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.tool-btn:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--accent);
}
.tool-btn:disabled {
  opacity: 0.45;
  cursor: default;
}
.tool-btn.active {
  background: var(--accent-soft);
  border-color: var(--accent);
  color: var(--accent);
  font-weight: var(--font-weight-semibold);
}
.tool-btn.ghost {
  border-style: dashed;
  color: var(--muted);
}
.tool-btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: var(--color-text-on-accent);
}
.tool-btn.primary:hover:not(:disabled) {
  color: var(--color-text-on-accent);
  background: var(--accent-deep);
}
.tool-btn.icon {
  width: 28px;
  padding: 0;
  justify-content: center;
  font-size: 15px;
}
.badge {
  min-width: 16px;
  height: 16px;
  padding: 0 4px;
  border-radius: var(--radius-control);
  background: var(--danger);
  color: var(--color-text-on-accent);
  font-size: var(--font-size-2xs);
  line-height: 16px;
  text-align: center;
}
.spacer {
  flex: 1 1 auto;
}
.zoom-group {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}
.zoom-label {
  min-width: 42px;
  text-align: center;
  font-size: var(--font-size-sm);
  color: var(--muted);
  font-family: var(--font-mono);
}

/* 平板端（方案 B）：工具条离开文档流，顶部搜索胶囊 + 底部缩放操作胶囊浮在画布上 */
html.is-android .canvas-toolbar.is-touch {
  position: absolute;
  inset: 0;
  z-index: 25;
  display: block;
  padding: 0;
  border: 0;
  background: transparent;
  pointer-events: none;
}
html.is-android .canvas-toolbar.is-touch .ct-row {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  pointer-events: auto;
  overflow-x: auto;
  overflow-y: hidden;
  scrollbar-width: none;
  -webkit-overflow-scrolling: touch;
}
html.is-android .canvas-toolbar.is-touch .ct-row::-webkit-scrollbar {
  display: none;
}
html.is-android .canvas-toolbar.is-touch .ct-row > * {
  flex: 0 0 auto;
}
html.is-android .canvas-toolbar.is-touch .ct-float-top {
  position: absolute;
  top: 10px;
  left: 68px;
  right: 68px;
  justify-content: flex-end;
}
html.is-android .canvas-toolbar.is-touch .ct-float-dock {
  position: absolute;
  bottom: 14px;
  left: 50%;
  transform: translateX(-50%);
  max-width: calc(100% - 136px);
  padding: 4px 6px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: var(--color-popover);
  box-shadow: var(--shadow-md);
}
html.is-android .canvas-toolbar.is-touch .search-box {
  flex: 0 1 280px;
  min-width: 160px;
  max-width: 280px;
  height: 38px;
  padding: 0 10px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: var(--color-popover);
  box-shadow: var(--shadow-md);
}
html.is-android .canvas-toolbar.is-touch .search-input {
  font-size: var(--font-size-md);
}
html.is-android .canvas-toolbar.is-touch .ct-float-top .tool-btn {
  height: 38px;
  padding: 0 12px;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-panel);
  background: var(--color-popover);
  box-shadow: var(--shadow-sm);
}
html.is-android .canvas-toolbar.is-touch .ct-float-dock .spacer {
  display: none;
}
html.is-android .canvas-toolbar.is-touch .tool-btn,
html.is-android .canvas-toolbar.is-touch .kind-select {
  height: 34px;
  font-size: var(--font-size-md);
}
html.is-android .canvas-toolbar.is-touch .ct-float-dock .tool-btn,
html.is-android .canvas-toolbar.is-touch .ct-float-dock .kind-select {
  border-color: transparent;
  background: transparent;
  box-shadow: none;
  padding: 0 10px;
}
html.is-android .canvas-toolbar.is-touch .ct-float-dock .tool-btn.active {
  background: var(--color-accent-soft);
  border-color: var(--color-accent-border);
}
html.is-android .canvas-toolbar.is-touch .tool-btn.icon {
  width: 34px;
  padding: 0;
}
html.is-android .canvas-toolbar.is-touch .zoom-group {
  gap: 0;
}
</style>