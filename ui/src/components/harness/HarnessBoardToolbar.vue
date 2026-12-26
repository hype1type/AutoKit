<script setup lang="ts">
/**
 * 线束图工作台的顶部工具栏（从 HarnessBoardWorkbench 拆出）。
 *
 * - 桌面端：照旧一排放全部按钮（保留原有文案与按钮顺序，快捷键 / 旧操作习惯不变）；
 * - 平板端（Android）：只留常用按钮单行横滑，其余收进「更多」底部面板，按钮加大点按热区。
 */
import { computed, ref } from 'vue'

import { isAndroidClient } from '../../ui/platform'
import type { ToolbarAction } from '../../ui/toolbarActions'
import MoreSheet from '../common/MoreSheet.vue'

type WireMode = 'faint' | 'hide' | 'solo'
type Kind = 'all' | 'branch' | 'feature'

const props = withDefaults(
  defineProps<{
    title: string
    summaryText: string
    selectedWireId: string
    displayLocked: boolean
    editStructure: boolean
    readonly: boolean
    dirty: boolean
    saving: boolean
    kind: Kind
    branchId: string
    branchOptions: { id: string; label: string }[]
    featureValue: string
    featureOptions: string[]
    zoom: number
    exporting: boolean
    standalone: boolean
    allowMultiWindow: boolean
    full: boolean
  }>(),
  { title: '' }
)

const emit = defineEmits<{
  (e: 'toggle-display-lock'): void
  (e: 'cancel-wire-trace'): void
  (e: 'toggle-edit-structure'): void
  (e: 'save-tree'): void
  (e: 'kind-change', value: Kind): void
  (e: 'pick-branch', id: string): void
  (e: 'feature-change', value: string): void
  (e: 'only-path-change'): void
  (e: 'zoom-out'): void
  (e: 'zoom-in'): void
  (e: 'fit'): void
  (e: 'open-meta'): void
  (e: 'export-svg'): void
  (e: 'export-png'): void
  (e: 'open-window'): void
  (e: 'toggle-full'): void
}>()

const wireMode = defineModel<WireMode>('wireMode', { required: true })
const showPinLabels = defineModel<boolean>('showPinLabels', { required: true })
const linkStyle = defineModel<'elbow' | 'diagonal'>('linkStyle', { required: true })
const onlyPath = defineModel<boolean>('onlyPath', { required: true })
const marqueeMode = defineModel<boolean>('marqueeMode', { required: true })
const showRulers = defineModel<boolean>('showRulers', { required: true })
const showGrid = defineModel<boolean>('showGrid', { required: true })
const showMinimap = defineModel<boolean>('showMinimap', { required: true })

function onKindSelect(event: Event): void {
  emit('kind-change', (event.target as HTMLSelectElement).value as Kind)
}
function onBranchPick(event: Event): void {
  emit('pick-branch', (event.target as HTMLSelectElement).value)
}
function onFeaturePick(event: Event): void {
  emit('feature-change', (event.target as HTMLSelectElement).value)
}
function onOnlyPathChange(event: Event): void {
  onlyPath.value = (event.target as HTMLInputElement).checked
  emit('only-path-change')
}

const android = isAndroidClient()
const moreOpen = ref(false)
const moreActions = computed<ToolbarAction[]>(() => {
  const list: ToolbarAction[] = []
  if (props.selectedWireId) {
    list.push(
      {
        key: 'display-lock',
        label: props.displayLocked ? '解除显示锁定' : '锁定显示',
        title: '锁定当前单线显示：移动 / 选中节点时不改变隐藏 / 淡显状态',
        active: props.displayLocked,
        run: () => emit('toggle-display-lock')
      },
      {
        key: 'cancel-trace',
        label: '取消单线追踪',
        run: () => emit('cancel-wire-trace')
      }
    )
  }
  list.push(
    {
      key: 'link-style',
      label: linkStyle.value === 'diagonal' ? '当前：斜线走线' : '当前：折线走线',
      title: '点击切换斜线 / 折线走线',
      run: () => {
        linkStyle.value = linkStyle.value === 'elbow' ? 'diagonal' : 'elbow'
      }
    },
    { key: 'marquee', label: '框选', active: marqueeMode.value, run: () => (marqueeMode.value = !marqueeMode.value) },
    { key: 'rulers', label: '标尺', active: showRulers.value, run: () => (showRulers.value = !showRulers.value) },
    { key: 'grid', label: '网格', active: showGrid.value, run: () => (showGrid.value = !showGrid.value) },
    { key: 'minimap', label: '小地图', active: showMinimap.value, run: () => (showMinimap.value = !showMinimap.value) },
    { key: 'meta', label: '图纸属性', run: () => emit('open-meta') },
    { key: 'export-svg', label: '导出 SVG', disabled: props.exporting, run: () => emit('export-svg') },
    { key: 'export-png', label: '导出 PNG', disabled: props.exporting, run: () => emit('export-png') }
  )
  if (!props.standalone && props.allowMultiWindow !== false) {
    list.push({ key: 'window', label: '独立窗口', run: () => emit('open-window') })
  }
  return list
})
</script>

<template>
  <template v-if="android">
    <!-- 平板端：常用按钮一行横滑，其余进「更多」底部面板 -->
    <div class="board-toolbar hb-main-toolbar is-touch">
      <div class="view-title">
        <strong>{{ props.title || '线束图' }}</strong>
      </div>
      <button
        type="button"
        class="tb-btn"
        :class="{ active: showPinLabels }"
        title="孔位标注：显示 / 隐藏孔号、线号、端子代号与线色文字"
        @click="showPinLabels = !showPinLabels"
      >孔位标注</button>
      <button
        type="button"
        class="tb-btn"
        :class="{ active: editStructure }"
        :disabled="readonly"
        title="结构编辑：加节点、拖节点改上级、改段长、段中插分支点"
        @click="emit('toggle-edit-structure')"
      >{{ editStructure ? '退出编辑' : '结构编辑' }}</button>
      <button
        v-if="dirty"
        type="button"
        class="tb-btn primary"
        :disabled="readonly || saving"
        @click="emit('save-tree')"
      >{{ saving ? '保存中…' : '保存结构' }}</button>
      <select class="tb-select" :value="kind" title="画图范围" @change="onKindSelect">
        <option value="all">总图</option>
        <option value="branch">分支</option>
        <option value="feature">功能</option>
      </select>
      <select
        v-if="kind === 'branch'"
        class="tb-select"
        :value="branchId"
        title="选一段分支"
        @change="onBranchPick"
      >
        <option value="" disabled>选一段分支</option>
        <option v-for="item in branchOptions" :key="item.id" :value="item.id">{{ item.label }}</option>
      </select>
      <template v-if="kind === 'feature'">
        <select
          class="tb-select"
          :value="featureValue"
          title="选一个功能 / 信号"
          @change="onFeaturePick"
        >
          <option value="" disabled>选一个功能 / 信号</option>
          <option v-for="item in featureOptions" :key="item" :value="item">{{ item }}</option>
        </select>
        <label v-if="featureValue !== ''" class="hb-check" title="只留这条回路走到的接插件和束段">
          <input :checked="onlyPath" type="checkbox" @change="onOnlyPathChange" />
          只看此回路
        </label>
      </template>
      <button type="button" class="tb-btn" title="缩小" @click="emit('zoom-out')">−</button>
      <span class="zoom-text">{{ Math.round(zoom * 100) }}%</span>
      <button type="button" class="tb-btn" title="放大" @click="emit('zoom-in')">＋</button>
      <button type="button" class="tb-btn" title="适应窗口" @click="emit('fit')">适应</button>
      <button type="button" class="tb-btn" title="更多线束图操作" @click="moreOpen = true">更多</button>
      <button
        type="button"
        class="tb-btn"
        :class="{ primary: !full }"
        title="全屏画板"
        @click="emit('toggle-full')"
      >{{ full ? '退出全屏' : '全屏' }}</button>
    </div>
    <MoreSheet :open="moreOpen" title="线束图操作" :actions="moreActions" @close="moreOpen = false" />
  </template>

  <div v-else class="board-toolbar hb-main-toolbar">
    <div class="view-title">
      <strong>{{ props.title || '线束图' }}</strong>
      <span>{{ summaryText }}</span>
    </div>

    <select
      v-if="selectedWireId"
      class="tb-select"
      v-model="wireMode"
      :disabled="displayLocked"
      :title="displayLocked ? '已锁定显示：解锁后可切换单线显示方式' : '单线追踪时其它元素的显示方式'"
    >
      <option value="faint">单线：极浅淡显</option>
      <option value="hide">单线：隐藏其余</option>
      <option value="solo">单线：只留端点</option>
    </select>
    <button
      v-if="selectedWireId"
      type="button"
      class="tb-btn"
      :class="{ active: displayLocked }"
      :title="displayLocked ? '已锁定显示：移动 / 选中节点不会改变当前单线追踪与隐藏状态；Esc 解锁' : '锁定当前单线显示：移动接插件、分支点等节点时不改变隐藏 / 淡显状态'"
      @click="emit('toggle-display-lock')"
    >
      {{ displayLocked ? '已锁定显示' : '锁定显示' }}
    </button>
    <button
      v-if="selectedWireId"
      type="button"
      class="tb-btn active"
      title="取消单线追踪（Esc / 空白点击 / 再点同一根线）"
      @click="emit('cancel-wire-trace')"
    >
      取消追踪
    </button>

    <button
      type="button"
      class="tb-btn"
      :class="{ active: showPinLabels }"
      title="孔位标注：显示 / 隐藏孔号、线号、端子代号与线色文字；关闭后仍保留孔位和线色"
      @click="showPinLabels = !showPinLabels"
    >
      孔位标注
    </button>
    <button
      type="button"
      class="tb-btn"
      :title="linkStyle === 'diagonal' ? '当前：斜线走线（分支点直接斜插吊件）；点击改为折线' : '当前：折线走线（先横向再垂直）；点击改为斜线'"
      @click="linkStyle = linkStyle === 'elbow' ? 'diagonal' : 'elbow'"
    >
      {{ linkStyle === 'diagonal' ? '斜线走线' : '折线走线' }}
    </button>

    <button
      type="button"
      class="tb-btn"
      :class="{ active: editStructure }"
      :disabled="readonly"
      title="结构编辑：加节点、拖节点改上级、改段长、段中插分支点，全部在端子接线视图完成"
      @click="emit('toggle-edit-structure')"
    >
      {{ editStructure ? '退出编辑' : '结构编辑' }}
    </button>
    <button
      v-if="dirty"
      type="button"
      class="tb-btn primary"
      :disabled="readonly || saving"
      @click="emit('save-tree')"
    >
      {{ saving ? '保存中…' : '保存结构' }}
    </button>

    <span class="tb-sep" />
    <select class="tb-select" :value="kind" title="画图范围" @change="onKindSelect">
      <option value="all">总图</option>
      <option value="branch">分支</option>
      <option value="feature">功能</option>
    </select>
    <select
      v-if="kind === 'branch'"
      class="tb-select"
      :value="branchId"
      title="选一段分支"
      @change="onBranchPick"
    >
      <option value="" disabled>选一段分支</option>
      <option v-for="item in branchOptions" :key="item.id" :value="item.id">{{ item.label }}</option>
    </select>
    <template v-if="kind === 'feature'">
      <select
        class="tb-select"
        :value="featureValue"
        title="选一个功能 / 信号"
        @change="onFeaturePick"
      >
        <option value="" disabled>选一个功能 / 信号</option>
        <option v-for="item in featureOptions" :key="item" :value="item">{{ item }}</option>
      </select>
      <label v-if="featureValue !== ''" class="hb-check" title="只留这条回路走到的接插件和束段，其余整块隐藏">
        <input :checked="onlyPath" type="checkbox" @change="onOnlyPathChange" />
        只看此回路
      </label>
    </template>

    <span class="tb-sep" />
    <button
      type="button"
      class="tb-btn"
      title="框选模式：开着时拖空白就能框选；关闭时按住 Shift 拖空白也能框选"
      :class="{ active: marqueeMode }"
      @click="marqueeMode = !marqueeMode"
    >
      框选
    </button>
    <button type="button" class="tb-btn" title="显示 / 隐藏标尺" :class="{ active: showRulers }" @click="showRulers = !showRulers">标尺</button>
    <button type="button" class="tb-btn" title="显示 / 隐藏网格（拖动松手时按 5px 网格吸附，按住 Alt 绕过）" :class="{ active: showGrid }" @click="showGrid = !showGrid">网格</button>
    <button type="button" class="tb-btn" title="显示 / 隐藏小地图" :class="{ active: showMinimap }" @click="showMinimap = !showMinimap">小地图</button>
    <span class="tb-sep" />
    <button type="button" class="tb-btn" title="缩小" @click="emit('zoom-out')">−</button>
    <span class="zoom-text">{{ Math.round(zoom * 100) }}%</span>
    <button type="button" class="tb-btn" title="放大" @click="emit('zoom-in')">＋</button>
    <button type="button" class="tb-btn" title="适应窗口（0）" @click="emit('fit')">适应</button>
    <span class="tb-sep" />
    <button type="button" class="tb-btn" @click="emit('open-meta')">图纸属性</button>
    <button type="button" class="tb-btn" :disabled="exporting" @click="emit('export-svg')">导出 SVG</button>
    <button type="button" class="tb-btn" :disabled="exporting" @click="emit('export-png')">导出 PNG</button>
    <button v-if="!standalone && allowMultiWindow !== false" type="button" class="tb-btn" @click="emit('open-window')">独立窗口</button>
    <button type="button" class="tb-btn" @click="emit('toggle-full')">{{ full ? '退出全屏' : '全屏' }}</button>
  </div>
</template>

<style scoped>
.board-toolbar {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px;
  flex: 0 0 auto;
  padding: 6px 10px;
  border-bottom: 1px solid var(--border);
  background: var(--panel, var(--bg));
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
  overflow: hidden;
  color: var(--muted);
  font-size: var(--font-size-xs);
  white-space: nowrap;
  text-overflow: ellipsis;
}
.tb-btn {
  height: 26px;
  padding: 0 9px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, var(--bg));
  color: var(--text);
  font: inherit;
  font-size: var(--font-size-xs);
  white-space: nowrap;
  cursor: pointer;
  transition:
    border-color var(--transition-fast, var(--transition-fast)),
    background var(--transition-fast, var(--transition-fast)),
    color var(--transition-fast, var(--transition-fast));
}
.tb-btn:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--accent);
}
.tb-btn.active {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent, #4a69bd) 16%, transparent);
  color: var(--accent);
  font-weight: var(--font-weight-semibold);
}
.tb-btn.primary {
  border-color: var(--accent);
  background: var(--accent);
  color: #fff;
}
.tb-btn.primary:disabled {
  border-color: var(--border);
  background: var(--color-surface-subtle, var(--bg));
  color: var(--muted);
  opacity: 0.55;
}
.tb-btn:disabled {
  opacity: 0.45;
  cursor: default;
}
.tb-select {
  height: 26px;
  max-width: 110px;
  padding: 0 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, var(--bg));
  color: var(--text);
  font: inherit;
  font-size: var(--font-size-xs);
  outline: none;
}
.tb-select:hover,
.tb-select:focus {
  border-color: var(--accent);
}
.tb-sep {
  width: 1px;
  height: 16px;
  margin: 0 2px;
  background: var(--border);
}
.zoom-text {
  min-width: 38px;
  color: var(--muted);
  font-size: var(--font-size-xs);
  font-variant-numeric: tabular-nums;
  text-align: center;
}

/* 平板端：单行横滑 + 大按钮 */
html.is-android .board-toolbar.is-touch {
  display: flex;
  align-items: center;
  flex-wrap: nowrap;
  gap: 7px;
  padding: 7px 10px;
  overflow-x: auto;
  overflow-y: hidden;
  -webkit-overflow-scrolling: touch;
  scrollbar-width: none;
  border-bottom: 1px solid var(--border);
  background: var(--panel, var(--bg));
  flex: 0 0 auto;
}
html.is-android .board-toolbar.is-touch::-webkit-scrollbar {
  display: none;
}
html.is-android .board-toolbar.is-touch > * {
  flex: 0 0 auto;
}
html.is-android .board-toolbar.is-touch .view-title {
  display: flex;
  align-items: baseline;
  min-width: 0;
  margin-right: 2px;
}
html.is-android .board-toolbar.is-touch .view-title strong {
  font-size: var(--font-size-md);
  white-space: nowrap;
}
html.is-android .board-toolbar.is-touch .view-title span {
  display: none;
}
html.is-android .board-toolbar.is-touch .tb-btn {
  height: 36px;
  padding: 0 13px;
  border: 1px solid var(--color-border, var(--border));
  border-radius: var(--radius-control);
  background: var(--color-surface, var(--panel, #fff));
  box-shadow: var(--shadow-sm);
  color: var(--color-text, var(--text));
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-medium);
}
html.is-android .board-toolbar.is-touch .tb-btn:active:not(:disabled) {
  transform: translateY(1px);
}
html.is-android .board-toolbar.is-touch .tb-btn.active {
  border-color: var(--accent);
  background: var(--color-accent-soft, color-mix(in srgb, var(--accent) 14%, transparent));
  box-shadow: none;
  color: var(--accent);
  font-weight: var(--font-weight-semibold);
}
html.is-android .board-toolbar.is-touch .tb-btn.primary {
  border-color: var(--accent);
  background: var(--accent);
  color: #fff;
}
html.is-android .board-toolbar.is-touch .tb-btn.primary:disabled {
  opacity: 0.55;
  background: var(--color-surface-subtle, var(--bg));
  color: var(--muted);
  border-color: var(--border);
}
html.is-android .board-toolbar.is-touch .tb-select {
  height: 36px;
  max-width: 132px;
  padding-right: 26px !important;
  border: 1px solid var(--color-border, var(--border));
  border-radius: var(--radius-control);
  background-color: var(--color-surface, var(--panel, #fff));
  box-shadow: var(--shadow-sm);
  color: var(--color-text, var(--text));
  font-size: var(--font-size-md);
}
html.is-android .board-toolbar.is-touch .zoom-text {
  min-width: 42px;
  text-align: center;
  font-size: var(--font-size-sm);
  color: var(--muted);
}
html.is-android .board-toolbar.is-touch .tb-sep {
  display: none;
}
html.is-android .board-toolbar.is-touch .hb-check {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: var(--font-size-md);
  white-space: nowrap;
}
</style>