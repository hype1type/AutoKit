<script setup lang="ts">
import { computed } from 'vue'

import type { BoardModel, BoardView, SheetLayoutPreset } from '../../ui/schematicBoard'
import { boardViewTitle } from '../../ui/schematicBoardCopy'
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
}>()

const emit = defineEmits<{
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
}>()

const viewTitle = computed(() => boardViewTitle(props.view, props.lanesMode))

function onKindPick(event: Event): void {
  const el = event.target as HTMLSelectElement
  if (el.value) emit('select-kind', el.value)
  el.value = ''
}
</script>

<template>
  <div class="board-toolbar">
    <div class="view-title">
      <strong>{{ viewTitle.strong }}</strong>
      <span>{{ viewTitle.text }}</span>
    </div>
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
  font-size: 12.5px;
  white-space: nowrap;
}
.view-title span {
  font-size: 10.5px;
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
  border-radius: 7px;
  background: var(--color-surface-subtle, var(--bg));
  flex: 0 0 auto;
}
.sub-switch button {
  height: 21px;
  padding: 0 8px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--muted);
  font-size: 10.5px;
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
  font-weight: 600;
}
.tb-btn {
  height: 25px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--color-surface-subtle, var(--bg));
  color: var(--text);
  font-size: 10.5px;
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
  font-weight: 600;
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
  border-radius: 6px;
  background: var(--color-surface-subtle, var(--bg));
  color: var(--text);
  font-size: 10.5px;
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
  font-size: 10.5px;
  color: var(--muted);
}
.mono {
  font-family: var(--font-mono);
}
@media (max-width: 1180px) {
  .view-title span {
    display: none;
  }
}
</style>