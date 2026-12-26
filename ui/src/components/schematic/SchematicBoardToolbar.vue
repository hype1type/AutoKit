<script setup lang="ts">
import { computed, ref } from 'vue'

import type { BoardModel, BoardView, SheetLayoutPreset } from '../../ui/schematicBoard'
import { boardViewTitle } from '../../ui/schematicBoardCopy'
import { isAndroidClient } from '../../ui/platform'
import type { ToolbarAction } from '../../ui/toolbarActions'
import MoreSheet from '../common/MoreSheet.vue'
import SchematicBoardPages from './SchematicBoardPages.vue'

type LanesMode = 'lanes' | 'nets'

const props = defineProps<{
  model: BoardModel
  view: BoardView
  /** A3 视图内部布局预设；泳道视图为 null（不显示切换）。 */
  sheetLayout: SheetLayoutPreset | null
  lanesMode: LanesMode
  activePage: string
  nodeLabel: (key: string, pin: string) => string
  isNetTable: boolean
  dirty: boolean
  saving: boolean
  zoom: number
  marqueeMode: boolean
  showGrid: boolean
  showRulers: boolean
  showMinimap: boolean
  selectedCount: number
  lockedCount: number
  hasAutoBackup: boolean
  /** 画板是否处于全屏（平板端用）。 */
  fullscreen?: boolean
  /** 左侧元件 / 网络列表是否展开；不传按展开处理（兼容旧调用与单测）。 */
  leftOpen?: boolean
}>()

const emit = defineEmits<{
  (e: 'toggle-left'): void
  (e: 'update:lanesMode', value: LanesMode): void
  (e: 'update:sheetLayout', value: SheetLayoutPreset): void
  (e: 'pick-page', key: string): void
  (e: 'open-meta'): void
  (e: 'select-all'): void
  (e: 'select-kind', kind: string): void
  (e: 'toggle-lock'): void
  (e: 'unlock-all'): void
  (e: 'focus-search'): void
  (e: 'open-templates'): void
  (e: 'toggle-marquee'): void
  (e: 'toggle-grid'): void
  (e: 'toggle-rulers'): void
  (e: 'toggle-minimap'): void
  (e: 'restore-auto'): void
  (e: 'restore-saved'): void
  (e: 'reset'): void
  (e: 'save'): void
  (e: 'zoom-out'): void
  (e: 'zoom-in'): void
  (e: 'fit'): void
  (e: 'export-svg'): void
  (e: 'export-png'): void
  (e: 'export-pages', kind: 'svg' | 'png'): void
  (e: 'toggle-full'): void
}>()

const viewTitle = computed(() => boardViewTitle(props.view, props.lanesMode))
const leftVisible = computed(() => props.leftOpen !== false)
/** 平板端（Android）：工具栏收成单行常用按钮 + 「更多」底部面板，按钮加大。 */
const android = isAndroidClient()
const moreOpen = ref(false)

const moreActions = computed<ToolbarAction[]>(() => {
  const list: ToolbarAction[] = []
  if (!props.isNetTable) {
    list.push(
      { key: 'select-all', label: '全选', title: '全选当前页元件', run: () => emit('select-all') },
      {
        key: 'lock',
        label: `锁定/解锁${props.selectedCount ? ` (${props.selectedCount})` : ''}`,
        title: '锁定 / 解锁选中元件',
        disabled: props.selectedCount === 0,
        run: () => emit('toggle-lock')
      }
    )
    if (props.lockedCount > 0) {
      list.push({
        key: 'unlock-all',
        label: `解锁全部 (${props.lockedCount})`,
        run: () => emit('unlock-all')
      })
    }
    list.push(
      { key: 'search', label: '搜索', title: '搜索线号 / 接插件 / 孔位 / 网络', run: () => emit('focus-search') },
      { key: 'marquee', label: '框选', active: props.marqueeMode, run: () => emit('toggle-marquee') },
      { key: 'grid', label: '网格', active: props.showGrid, run: () => emit('toggle-grid') },
      { key: 'rulers', label: '标尺', active: props.showRulers, run: () => emit('toggle-rulers') },
      { key: 'minimap', label: '小地图', active: props.showMinimap, run: () => emit('toggle-minimap') }
    )
  }
  list.push({ key: 'meta', label: '图纸属性', run: () => emit('open-meta') })
  if (!props.isNetTable) {
    list.push({ key: 'templates', label: '版面模板', run: () => emit('open-templates') })
    if (props.hasAutoBackup) {
      list.push({ key: 'restore-auto', label: '撤销排布', run: () => emit('restore-auto') })
    }
    list.push(
      { key: 'restore-saved', label: '恢复版面', disabled: !props.dirty, run: () => emit('restore-saved') },
      { key: 'auto-layout', label: '自动排布', run: () => emit('reset') },
      {
        key: 'save',
        label: props.dirty ? '保存版面' : '版面已保存',
        disabled: !props.dirty || props.saving,
        run: () => emit('save')
      }
    )
  }
  list.push(
    { key: 'export-svg', label: '导出 SVG', run: () => emit('export-svg') },
    { key: 'export-png', label: '导出 PNG', run: () => emit('export-png') }
  )
  if (props.model.pageIndex.pages.length > 1) {
    list.push(
      { key: 'export-pages-svg', label: '分页 SVG', title: '按图页逐张导出 SVG', run: () => emit('export-pages', 'svg') },
      { key: 'export-pages-png', label: '分页 PNG', title: '按图页逐张导出 PNG', run: () => emit('export-pages', 'png') }
    )
  }
  return list
})

function onKindPick(event: Event): void {
  const el = event.target as HTMLSelectElement
  if (el.value) emit('select-kind', el.value)
  el.value = ''
}
</script>

<template>
  <template v-if="android">
    <!-- 平板端：一行常用按钮（放不下可横滑），长尾动作进「更多」底部面板，避免折成三四行吃掉画布 -->
    <div class="board-toolbar is-touch">
      <div class="view-title">
        <strong>{{ viewTitle.strong }}</strong>
      </div>
      <button
        type="button"
        class="tb-btn"
        :class="{ active: !leftVisible }"
        :aria-pressed="!leftVisible"
        :title="leftVisible ? '折叠左侧元件 / 网络列表，把宽度让给图纸' : '展开左侧元件 / 网络列表'"
        @click="emit('toggle-left')"
      >{{ leftVisible ? '收起列表' : '展开列表' }}</button>
      <div v-if="view === 'lanes'" class="sub-switch" role="group" aria-label="泳道视图模式">
        <button
          type="button"
          :class="{ active: lanesMode === 'lanes' }"
          :aria-pressed="lanesMode === 'lanes'"
          @click="emit('update:lanesMode', 'lanes')"
        >泳道</button>
        <button
          type="button"
          :class="{ active: lanesMode === 'nets' }"
          :aria-pressed="lanesMode === 'nets'"
          @click="emit('update:lanesMode', 'nets')"
        >网络优先</button>
      </div>
      <div v-if="sheetLayout" class="sub-switch" role="group" aria-label="A3 布局预设">
        <button
          type="button"
          :class="{ active: sheetLayout === 'standard' }"
          :aria-pressed="sheetLayout === 'standard'"
          @click="emit('update:sheetLayout', 'standard')"
        >标准横向</button>
        <button
          type="button"
          :class="{ active: sheetLayout === 'blocks' }"
          :aria-pressed="sheetLayout === 'blocks'"
          @click="emit('update:sheetLayout', 'blocks')"
        >四区模块</button>
      </div>
      <SchematicBoardPages
        :index="model.pageIndex"
        :active="activePage"
        :node-label="nodeLabel"
        @pick="emit('pick-page', $event)"
      />
      <button
        v-if="!isNetTable && dirty"
        type="button"
        class="tb-btn primary"
        :disabled="saving"
        @click="emit('save')"
      >{{ saving ? '保存中…' : '保存版面' }}</button>
      <span class="fill" />
      <button type="button" class="tb-btn" title="缩小" @click="emit('zoom-out')">−</button>
      <span class="zoom-text mono">{{ Math.round(zoom * 100) }}%</span>
      <button type="button" class="tb-btn" title="放大" @click="emit('zoom-in')">+</button>
      <button type="button" class="tb-btn" title="适应窗口" @click="emit('fit')">适应</button>
      <button
        type="button"
        class="tb-btn"
        :class="{ active: moreOpen }"
        title="更多图纸操作"
        @click="moreOpen = true"
      >更多</button>
      <button
        type="button"
        class="tb-btn"
        :class="{ primary: !fullscreen }"
        title="全屏画板：隐藏外壳与左侧列表，只看图纸"
        @click="emit('toggle-full')"
      >{{ fullscreen ? '退出全屏' : '全屏' }}</button>
    </div>
    <MoreSheet :open="moreOpen" title="图纸操作" :actions="moreActions" @close="moreOpen = false" />
  </template>
  <div v-else class="board-toolbar">
    <div class="view-title">
      <strong>{{ viewTitle.strong }}</strong>
      <span>{{ viewTitle.text }}</span>
    </div>
    <button
      type="button"
      class="tb-btn"
      :class="{ active: !leftVisible }"
      :aria-pressed="!leftVisible"
      :title="leftVisible ? '折叠左侧元件 / 网络列表，把宽度让给图纸' : '展开左侧元件 / 网络列表'"
      @click="emit('toggle-left')"
    >{{ leftVisible ? '收起列表' : '展开列表' }}</button>
    <div v-if="view === 'lanes'" class="sub-switch" role="group" aria-label="泳道视图模式">
      <button
        type="button"
        title="按系统分层的整束泳道视图"
        :class="{ active: lanesMode === 'lanes' }"
        :aria-pressed="lanesMode === 'lanes'"
        @click="emit('update:lanesMode', 'lanes')"
      >泳道</button>
      <button
        type="button"
        title="按网络画轨道图，主干在左、分支在右"
        :class="{ active: lanesMode === 'nets' }"
        :aria-pressed="lanesMode === 'nets'"
        @click="emit('update:lanesMode', 'nets')"
      >网络优先</button>
    </div>
    <div v-if="sheetLayout" class="sub-switch" role="group" aria-label="A3 布局预设">
      <button
        type="button"
        title="标准 A3 横向排版（传统电气原理图）"
        :class="{ active: sheetLayout === 'standard' }"
        :aria-pressed="sheetLayout === 'standard'"
        @click="emit('update:sheetLayout', 'standard')"
      >标准横向</button>
      <button
        type="button"
        title="四区模块布局预设：电源保护 / 主接插件 / 并接分配 / 负载"
        :class="{ active: sheetLayout === 'blocks' }"
        :aria-pressed="sheetLayout === 'blocks'"
        @click="emit('update:sheetLayout', 'blocks')"
      >四区模块</button>
    </div>
    <SchematicBoardPages
      :index="model.pageIndex"
      :active="activePage"
      :node-label="nodeLabel"
      @pick="emit('pick-page', $event)"
    />
    <template v-if="!isNetTable">
      <span class="tb-sep" />
      <button type="button" class="tb-btn" title="全选当前页元件（Ctrl+A）" @click="emit('select-all')">全选</button>
      <select class="tb-select" title="按类型选择当前页元件" aria-label="按类型选择" @change="onKindPick">
        <option value="">按类型选…</option>
        <option value="connector">接插件</option>
        <option value="splice">并接点</option>
        <option value="fuse">保险丝</option>
        <option value="ground">搭铁点</option>
      </select>
      <button
        type="button"
        class="tb-btn"
        :disabled="selectedCount === 0"
        title="锁定 / 解锁选中元件（Ctrl+L）；锁定后不能拖动、对齐或方向键微调"
        @click="emit('toggle-lock')"
      >锁定/解锁{{ selectedCount ? ` (${selectedCount})` : '' }}</button>
      <button
        v-if="lockedCount > 0"
        type="button"
        class="tb-btn"
        title="解锁当前视图的全部元件"
        @click="emit('unlock-all')"
      >解锁全部 ({{ lockedCount }})</button>
      <button type="button" class="tb-btn" title="搜索线号 / 接插件 / 孔位 / 网络（Ctrl+F）" @click="emit('focus-search')">
        搜索
      </button>
    </template>
    <span class="fill" />
    <button type="button" class="tb-btn" title="图号、图幅、版本、签署与修订记录" @click="emit('open-meta')">图纸属性</button>
    <template v-if="!isNetTable">
      <button
        type="button"
        class="tb-btn"
        :class="{ active: marqueeMode }"
        title="框选模式：在空白处拖出选框（按住 Shift 可临时框选）"
        :aria-pressed="marqueeMode"
        @click="emit('toggle-marquee')"
      >框选</button>
      <button
        type="button"
        class="tb-btn"
        :class="{ active: showGrid }"
        title="显示 / 隐藏网格"
        :aria-pressed="showGrid"
        @click="emit('toggle-grid')"
      >网格</button>
      <button
        type="button"
        class="tb-btn"
        :class="{ active: showRulers }"
        title="显示 / 隐藏标尺"
        :aria-pressed="showRulers"
        @click="emit('toggle-rulers')"
      >标尺</button>
      <button
        type="button"
        class="tb-btn"
        :class="{ active: showMinimap }"
        title="显示 / 隐藏右下角小地图"
        :aria-pressed="showMinimap"
        @click="emit('toggle-minimap')"
      >小地图</button>
      <button type="button" class="tb-btn" title="保存 / 套用 / 导入导出当前视图的版面模板" @click="emit('open-templates')">
        版面模板
      </button>
      <button v-if="hasAutoBackup" type="button" class="tb-btn" title="回到自动排布前的版面" @click="emit('restore-auto')">
        撤销排布
      </button>
      <button
        type="button"
        class="tb-btn"
        :disabled="!dirty"
        title="放弃未保存改动，回到上次保存的版面"
        @click="emit('restore-saved')"
      >恢复版面</button>
      <button type="button" class="tb-btn" title="按当前视图重新自动排布" @click="emit('reset')">自动排布</button>
      <button type="button" class="tb-btn primary" :disabled="!dirty || saving" @click="emit('save')">
        {{ saving ? '保存中…' : dirty ? '保存版面' : '版面已保存' }}
      </button>
      <span class="tb-sep" />
    </template>
    <button type="button" class="tb-btn" title="缩小" @click="emit('zoom-out')">−</button>
    <span class="zoom-text mono">{{ Math.round(zoom * 100) }}%</span>
    <button type="button" class="tb-btn" title="放大" @click="emit('zoom-in')">+</button>
    <button type="button" class="tb-btn" title="适应窗口" @click="emit('fit')">适应</button>
    <button type="button" class="tb-btn" @click="emit('export-svg')">导出 SVG</button>
    <button type="button" class="tb-btn" @click="emit('export-png')">导出 PNG</button>
    <template v-if="model.pageIndex.pages.length > 1">
      <button type="button" class="tb-btn" title="按图页逐张导出 SVG 到一个文件夹" @click="emit('export-pages', 'svg')">
        分页 SVG
      </button>
      <button type="button" class="tb-btn" title="按图页逐张导出 PNG 到一个文件夹" @click="emit('export-pages', 'png')">
        分页 PNG
      </button>
    </template>
  </div>
</template>

<style scoped>
.board-toolbar {
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--panel, var(--bg));
  flex: 0 0 auto;
  flex-wrap: wrap;
}
.view-title {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
  margin-right: 4px;
}
.view-title strong {
  font-size: var(--font-size-md);
  white-space: nowrap;
}
.view-title span {
  font-size: var(--font-size-xs);
  color: var(--muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.fill {
  flex: 1 1 auto;
}
.sub-switch {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 2px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, var(--bg));
  flex: 0 0 auto;
}
.sub-switch button {
  height: 21px;
  padding: 0 8px;
  border: 0;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--muted);
  font-size: var(--font-size-xs);
  cursor: pointer;
  font-family: inherit;
  white-space: nowrap;
}
.sub-switch button:hover {
  color: var(--text);
}
.sub-switch button.active {
  background: var(--accent, #4a69bd);
  color: #fff;
  font-weight: var(--font-weight-semibold);
}
.tb-btn {
  height: 25px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, var(--bg));
  color: var(--text);
  font-size: var(--font-size-xs);
  cursor: pointer;
  font-family: inherit;
  white-space: nowrap;
}
.tb-btn:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--accent);
}
.tb-btn.primary {
  border-color: var(--accent, #4a69bd);
  background: var(--accent, #4a69bd);
  color: #fff;
}
.tb-btn.primary:disabled {
  opacity: 0.55;
  cursor: default;
  background: var(--color-surface-subtle, var(--bg));
  color: var(--muted);
  border-color: var(--border);
}
.tb-btn.active {
  border-color: var(--accent, #4a69bd);
  background: color-mix(in srgb, var(--accent, #4a69bd) 16%, transparent);
  color: var(--accent, #4a69bd);
  font-weight: var(--font-weight-semibold);
}
.tb-btn:disabled {
  opacity: 0.45;
  cursor: default;
}
.tb-select {
  height: 25px;
  max-width: 98px;
  padding: 0 5px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, var(--bg));
  color: var(--text);
  font-size: var(--font-size-xs);
  font-family: inherit;
  outline: none;
}
.tb-select:hover,
.tb-select:focus {
  border-color: var(--accent);
}
.tb-sep {
  width: 1px;
  height: 16px;
  background: var(--border);
  margin: 0 2px;
}
.zoom-text {
  min-width: 38px;
  text-align: center;
  font-size: var(--font-size-xs);
  color: var(--muted);
}
.mono {
  font-family: var(--font-mono);
}

/* 平板端：单行横滑 + 大按钮（见 styles/base.css 的触屏工具栏规则） */
html.is-android .board-toolbar.is-touch {
  flex-wrap: nowrap;
  overflow-x: auto;
  overflow-y: hidden;
  -webkit-overflow-scrolling: touch;
  scrollbar-width: none;
  gap: 6px;
  padding: 6px 10px;
}
html.is-android .board-toolbar.is-touch::-webkit-scrollbar {
  display: none;
}
html.is-android .board-toolbar.is-touch > * {
  flex: 0 0 auto;
}
html.is-android .board-toolbar.is-touch .fill {
  display: none;
}
html.is-android .board-toolbar.is-touch .tb-btn,
html.is-android .board-toolbar.is-touch .tb-select,
html.is-android .board-toolbar.is-touch .sub-switch button {
  height: 34px;
  font-size: var(--font-size-md);
}
html.is-android .board-toolbar.is-touch .tb-btn {
  padding: 0 12px;
}
html.is-android .board-toolbar.is-touch .sub-switch button {
  padding: 0 12px;
}
html.is-android .board-toolbar.is-touch .tb-select {
  height: 34px;
  max-width: 120px;
  font-size: var(--font-size-md);
}
html.is-android .board-toolbar.is-touch .zoom-text {
  min-width: 44px;
  font-size: var(--font-size-sm);
}

@media (max-width: 1180px) {
  .view-title span {
    display: none;
  }
}
</style>