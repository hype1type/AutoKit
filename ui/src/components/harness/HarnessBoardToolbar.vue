<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/**
 * 线束图工作台的顶部工具栏（从 HarnessBoardWorkbench 拆出）。
 *
 * - 桌面端：照旧一排放全部按钮（保留原有文案与按钮顺序，快捷键 / 旧操作习惯不变）；
 * - 平板端（Android）：只留常用按钮单行横滑，其余收进「更多」底部面板，按钮加大点按热区。
 */
import { computed, ref, type Ref } from 'vue'

import { isAndroidClient } from '../../ui/platform'
import type { HarnessViewMode } from '../../ui/harnessBoard/harnessViewMode'
import HigIcon from '../common/HigIcon.vue'

type WireMode = 'faint' | 'hide' | 'solo'
type Kind = 'all' | 'branch' | 'feature'

const props = withDefaults(
  defineProps<{
    title: string
    summaryText: string
    selectedWireId: string
    displayLocked: boolean
    editStructure: boolean
    connectMode: boolean
    readonly: boolean
    dirty: boolean
    saving: boolean
    kind: Kind
    branchId: string
    branchOptions: { id: string; label: string }[]
    featureValue: string
    featureOptions: string[]
    /** 稳定的缩放引用盒：工具栏自己订阅 ref，画板主模板不跟着缩放重渲染。 */
    zoomBox: { zoom: Readonly<Ref<number>> }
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
  (e: 'toggle-connect'): void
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
const viewMode = defineModel<HarnessViewMode>('viewMode', { required: true })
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
type PickerKey = 'kind' | 'branch' | 'feature'
const picker = ref<'' | PickerKey>('')
const zoom = computed(() => props.zoomBox.zoom.value)
const kindLabel = computed(() => (props.kind === 'branch' ? '分支' : props.kind === 'feature' ? '功能' : '总图'))
const branchLabel = computed(() => props.branchOptions.find((item) => item.id === props.branchId)?.label ?? '选一段分支')
const featureLabel = computed(() => props.featureValue || '功能 / 信号')
function togglePicker(key: PickerKey): void {
  moreOpen.value = false
  picker.value = picker.value === key ? '' : key
}
function toggleMore(): void {
  picker.value = ''
  moreOpen.value = !moreOpen.value
}
function pickKind(value: string): void {
  picker.value = ''
  emit('kind-change', value as Kind)
}
function pickBranch(id: string): void {
  picker.value = ''
  emit('pick-branch', id)
}
function pickFeature(value: string): void {
  picker.value = ''
  emit('feature-change', value)
}
interface MoreItem {
  key: string
  label: string
  icon: string
  active?: boolean
  disabled?: boolean
  hint?: string
  run: () => void
}
interface MoreGroup {
  title: string
  items: MoreItem[]
}
const moreGroups = computed<MoreGroup[]>(() => {
  const groups: MoreGroup[] = []
  if (props.selectedWireId) {
    groups.push({
      title: '单线显示',
      items: [
        {
          key: 'wire-mode-faint',
          label: '单线：极浅淡显',
          icon: 'eye',
          active: wireMode.value === 'faint',
          run: () => {
            wireMode.value = 'faint'
          }
        },
        {
          key: 'wire-mode-hide',
          label: '单线：隐藏其余',
          icon: 'eye',
          active: wireMode.value === 'hide',
          run: () => {
            wireMode.value = 'hide'
          }
        },
        {
          key: 'wire-mode-solo',
          label: '单线：只留端点',
          icon: 'eye',
          active: wireMode.value === 'solo',
          run: () => {
            wireMode.value = 'solo'
          }
        },
        {
          key: 'display-lock',
          label: props.displayLocked ? '解除显示锁定' : '锁定显示',
          icon: 'lock',
          active: props.displayLocked,
          run: () => emit('toggle-display-lock')
        },
        { key: 'cancel-trace', label: '取消单线追踪', icon: 'close', run: () => emit('cancel-wire-trace') }
      ]
    })
  }
  const displayItems: MoreItem[] = [
    {
      key: 'view-mode',
      label: viewMode.value === 'bundle' ? '切换到原理图视图' : '切换到束线图视图',
      icon: 'refresh',
      active: viewMode.value === 'bundle',
      run: () => {
        viewMode.value = viewMode.value === 'bundle' ? 'schematic' : 'bundle'
      }
    },
    {
      key: 'link-style',
      label: linkStyle.value === 'diagonal' ? '切换：折线走线' : '切换：斜线走线',
      icon: 'refresh',
      run: () => {
        linkStyle.value = linkStyle.value === 'elbow' ? 'diagonal' : 'elbow'
      }
    },
    { key: 'marquee', label: '框选', icon: 'select', active: marqueeMode.value, run: () => (marqueeMode.value = !marqueeMode.value) },
    { key: 'rulers', label: '标尺', icon: 'ruler', active: showRulers.value, run: () => (showRulers.value = !showRulers.value) },
    { key: 'grid', label: '网格', icon: 'grid', active: showGrid.value, run: () => (showGrid.value = !showGrid.value) },
    { key: 'minimap', label: '小地图', icon: 'map', active: showMinimap.value, run: () => (showMinimap.value = !showMinimap.value) }
  ]
  if (viewMode.value === 'schematic') {
    displayItems.splice(1, 0, {
      key: 'pin-labels',
      label: showPinLabels.value ? '隐藏孔位标注' : '显示孔位标注',
      icon: 'eye',
      active: showPinLabels.value,
      run: () => (showPinLabels.value = !showPinLabels.value)
    })
  }
  groups.push({ title: '显示与编辑', items: displayItems })
  // 全屏时顶部工具胶囊会隐藏，编辑 / 保存入口必须也能在「更多」里找到
  if (!props.readonly) {
    groups.push({
      title: '结构编辑',
      items: [
        {
          key: 'edit-structure',
          label: props.editStructure ? '退出结构编辑' : '结构编辑',
          icon: 'edit',
          active: props.editStructure,
          run: () => emit('toggle-edit-structure')
        },
        {
          key: 'connect-mode',
          label: props.connectMode ? '退出连线模式' : '连线模式',
          icon: 'network',
          active: props.connectMode,
          run: () => emit('toggle-connect')
        },
        {
          key: 'save-tree',
          label: props.saving ? '保存中…' : '保存结构',
          icon: 'download',
          disabled: props.saving || !props.dirty,
          run: () => emit('save-tree')
        }
      ]
    })
  }
  const extra: MoreItem[] = [{ key: 'meta', label: '图纸属性', icon: 'info', run: () => emit('open-meta') }]
  if (!props.standalone && props.allowMultiWindow !== false) {
    extra.push({ key: 'window', label: '独立窗口', icon: 'expand', run: () => emit('open-window') })
  }
  groups.push({ title: '图纸', items: extra })
  groups.push({
    title: '导出',
    items: [
      { key: 'export-svg', label: '导出 SVG', icon: 'download', disabled: props.exporting, run: () => emit('export-svg') },
      { key: 'export-png', label: '导出 PNG', icon: 'image', disabled: props.exporting, run: () => emit('export-png') }
    ]
  })
  return groups
})
function runMore(item: MoreItem): void {
  if (item.disabled) return
  moreOpen.value = false
  item.run()
}
</script>

<template>
  <template v-if="android">
    <!-- 平板端（Apple HIG）：顶栏下 contextbar —— 左标题胶囊、中工具胶囊；底部缩放 Dock -->
    <div class="board-toolbar hb-main-toolbar is-touch">
      <div class="hb-float-top glass">
        <strong class="ctx-title">{{ props.title || '线束图' }}</strong>
      </div>
      <div class="hb-float-center glass">
        <div class="hb-seg" role="group" aria-label="线束图模式">
          <button
            type="button"
            class="hb-seg-btn"
            :class="{ on: viewMode === 'bundle' }"
            title="切换视图：原理图式线束图（全孔位表 + 端子线）/ 束线图（接插件简图 + 束线）"
            @click="viewMode = viewMode === 'schematic' ? 'bundle' : 'schematic'"
          >{{ viewMode === 'bundle' ? '束线图' : '原理图' }}</button>
          <button
            v-if="viewMode === 'schematic'"
            type="button"
            class="hb-seg-btn"
            :class="{ on: showPinLabels }"
            title="孔位标注：显示 / 隐藏孔号、线号、端子代号与线色文字"
            @click="showPinLabels = !showPinLabels"
          >孔位标注</button>
          <button
            type="button"
            class="hb-seg-btn"
            :class="{ on: editStructure }"
            :disabled="readonly"
            title="结构编辑：加节点、拖节点改上级、改段长、段中插分支点"
            @click="emit('toggle-edit-structure')"
          >{{ editStructure ? '退出编辑' : '结构编辑' }}</button>
          <button
            type="button"
            class="hb-seg-btn"
            :class="{ on: connectMode }"
            :disabled="readonly"
            title="连线模式：点选要移动的节点，再点它的新上级节点（独立开关）"
            @click="emit('toggle-connect')"
          >{{ connectMode ? '退出连线' : '连线模式' }}</button>
          <button
            type="button"
            class="hb-select-btn"
            :class="{ on: picker === 'kind' }"
            title="画图范围"
            aria-haspopup="menu"
            :aria-expanded="picker === 'kind'"
            @click="togglePicker('kind')"
          >{{ kindLabel }} <HigIcon name="chev" :size="15" /></button>
        </div>
        <button
          v-if="dirty"
          type="button"
          class="hb-save-btn"
          :disabled="readonly || saving"
          @click="emit('save-tree')"
        >{{ saving ? '保存中…' : '保存结构' }}</button>
        <button
          v-if="kind === 'branch'"
          type="button"
          class="hb-select-btn"
          :class="{ on: picker === 'branch' }"
          title="选一段分支"
          aria-haspopup="menu"
          :aria-expanded="picker === 'branch'"
          @click="togglePicker('branch')"
        >{{ branchLabel }} <HigIcon name="chev" :size="15" /></button>
        <template v-if="kind === 'feature'">
          <button
            type="button"
            class="hb-select-btn"
            :class="{ on: picker === 'feature' }"
            title="选一个功能 / 信号"
            aria-haspopup="menu"
            :aria-expanded="picker === 'feature'"
            @click="togglePicker('feature')"
          >{{ featureLabel }} <HigIcon name="chev" :size="15" /></button>
          <label v-if="featureValue !== ''" class="hb-check" title="只留这条回路走到的接插件和束段">
            <input :checked="onlyPath" type="checkbox" @change="onOnlyPathChange" />
            只看此回路
          </label>
        </template>
      </div>
      <div class="hb-float-dock glass" role="toolbar" aria-label="线束图视图">
        <button type="button" class="ibtn" title="缩小" aria-label="缩小" @click="emit('zoom-out')">
          <HigIcon name="minus" :size="19" />
        </button>
        <span class="zoom-text mono">{{ Math.round(zoom * 100) }}%</span>
        <button type="button" class="ibtn" title="放大" aria-label="放大" @click="emit('zoom-in')">
          <HigIcon name="plus" :size="19" />
        </button>
        <span class="dock-sep" />
        <button type="button" class="tbtn" title="适应窗口" @click="emit('fit')">适应</button>
        <button
          type="button"
          class="tbtn"
          :class="{ active: moreOpen }"
          title="更多线束图操作"
          aria-haspopup="menu"
          :aria-expanded="moreOpen"
          @click="toggleMore"
        >更多</button>
        <span class="dock-sep" />
        <button
          type="button"
          class="tbtn pri"
          title="全屏画板"
          @click="emit('toggle-full')"
        ><HigIcon :name="full ? 'collapse' : 'expand'" :size="18" />{{ full ? '退出全屏' : '全屏' }}</button>
      </div>
      <template v-if="picker">
        <div class="hb-pick-mask" @click="picker = ''"></div>
        <div class="hb-pick-pop glass" role="menu" :aria-label="picker === 'kind' ? '画图范围' : picker === 'branch' ? '选择分支' : '选择功能 / 信号'">
          <div class="menu-title">{{ picker === 'kind' ? '画图范围' : picker === 'branch' ? '选择分支' : '选择功能 / 信号' }}</div>
          <template v-if="picker === 'kind'">
            <button type="button" class="menu-item" :class="{ active: kind === 'all' }" role="menuitemradio" :aria-checked="kind === 'all'" @click="pickKind('all')">
              <span>总图</span><HigIcon v-if="kind === 'all'" name="check" :size="18" class="mcheck" />
            </button>
            <button type="button" class="menu-item" :class="{ active: kind === 'branch' }" role="menuitemradio" :aria-checked="kind === 'branch'" @click="pickKind('branch')">
              <span>分支</span><HigIcon v-if="kind === 'branch'" name="check" :size="18" class="mcheck" />
            </button>
            <button type="button" class="menu-item" :class="{ active: kind === 'feature' }" role="menuitemradio" :aria-checked="kind === 'feature'" @click="pickKind('feature')">
              <span>功能</span><HigIcon v-if="kind === 'feature'" name="check" :size="18" class="mcheck" />
            </button>
          </template>
          <template v-else-if="picker === 'branch'">
            <button
              v-for="item in branchOptions"
              :key="item.id"
              type="button"
              class="menu-item"
              :class="{ active: item.id === branchId }"
              role="menuitemradio"
              :aria-checked="item.id === branchId"
              @click="pickBranch(item.id)"
            >
              <span>{{ item.label }}</span>
              <HigIcon v-if="item.id === branchId" name="check" :size="18" class="mcheck" />
            </button>
          </template>
          <template v-else>
            <button
              v-for="item in featureOptions"
              :key="item"
              type="button"
              class="menu-item"
              :class="{ active: item === featureValue }"
              role="menuitemradio"
              :aria-checked="item === featureValue"
              @click="pickFeature(item)"
            >
              <span>{{ item }}</span>
              <HigIcon v-if="item === featureValue" name="check" :size="18" class="mcheck" />
            </button>
          </template>
        </div>
      </template>
      <template v-if="moreOpen">
        <div class="board-more-mask" @click="moreOpen = false"></div>
        <div class="board-more glass" role="menu" aria-label="更多线束图操作">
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

  <div v-else class="board-toolbar hb-main-toolbar">
    <div class="view-title">
      <strong>{{ props.title || '线束图' }}</strong>
      <span>{{ summaryText }}</span>
    </div>

    <AppSelect
      v-if="selectedWireId"
      class="tb-select"
      v-model="wireMode"
      :disabled="displayLocked"
      :title="displayLocked ? '已锁定显示：解锁后可切换单线显示方式' : '单线追踪时其它元素的显示方式'"
    >
      <option value="faint">单线：极浅淡显</option>
      <option value="hide">单线：隐藏其余</option>
      <option value="solo">单线：只留端点</option>
    </AppSelect>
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

    <span class="tb-view-seg" role="group" aria-label="线束图视图">
      <button
        type="button"
        class="tb-btn"
        :class="{ active: viewMode === 'schematic' }"
        title="原理图视图：接插件全孔位表 + 端子线 + 单线追踪"
        @click="viewMode = 'schematic'"
      >
        原理图
      </button>
      <button
        type="button"
        class="tb-btn"
        :class="{ active: viewMode === 'bundle' }"
        title="束线图视图：接插件简图 + 束线主干 / 分支（不画端子线）"
        @click="viewMode = 'bundle'"
      >
        束线图
      </button>
    </span>
    <button
      v-if="viewMode === 'schematic'"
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
      type="button"
      class="tb-btn"
      :class="{ active: connectMode }"
      :disabled="readonly"
      title="连线模式：点选要移动的节点，再点它的新上级节点（独立开关）"
      @click="emit('toggle-connect')"
    >
      {{ connectMode ? '退出连线' : '连线模式' }}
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
    <AppSelect class="tb-select" :value="kind" title="画图范围" @change="onKindSelect">
      <option value="all">总图</option>
      <option value="branch">分支</option>
      <option value="feature">功能</option>
    </AppSelect>
    <AppSelect
      v-if="kind === 'branch'"
      class="tb-select"
      :value="branchId"
      title="选一段分支"
      @change="onBranchPick"
    >
      <option value="" disabled>选一段分支</option>
      <option v-for="item in branchOptions" :key="item.id" :value="item.id">{{ item.label }}</option>
    </AppSelect>
    <template v-if="kind === 'feature'">
      <AppSelect
        class="tb-select"
        :value="featureValue"
        title="选一个功能 / 信号"
        @change="onFeaturePick"
      >
        <option value="" disabled>选一个功能 / 信号</option>
        <option v-for="item in featureOptions" :key="item" :value="item">{{ item }}</option>
      </AppSelect>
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
.tb-view-seg {
  display: inline-flex;
  gap: 2px;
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
  min-height: 0;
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

/* 平板端（方案 B）：工具栏脱离文档流，上下两组悬浮胶囊 */
html.is-android .board-toolbar.hb-main-toolbar.is-touch {
  position: absolute;
  inset: 0;
  z-index: 26;
  display: block;
  padding: 0;
  border: 0;
  background: transparent;
  overflow: visible;
  pointer-events: none;
}
html.is-android .board-toolbar.is-touch .hb-float-top,
html.is-android .board-toolbar.is-touch .hb-float-dock {
  position: absolute;
  display: flex;
  align-items: center;
  flex-wrap: nowrap;
  gap: 5px;
  max-width: calc(100% - 136px);
  padding: 4px 6px;
  border: 1px solid var(--color-border, var(--border));
  border-radius: var(--radius-panel);
  background: var(--color-popover, var(--panel, #fff));
  box-shadow: var(--shadow-md);
  overflow-x: auto;
  overflow-y: hidden;
  -webkit-overflow-scrolling: touch;
  scrollbar-width: none;
  pointer-events: auto;
}
html.is-android .board-toolbar.is-touch .hb-float-top::-webkit-scrollbar,
html.is-android .board-toolbar.is-touch .hb-float-dock::-webkit-scrollbar {
  display: none;
}
html.is-android .board-toolbar.is-touch .hb-float-top {
  top: 12px;
  left: 68px;
}
html.is-android .board-toolbar.is-touch .hb-float-dock {
  bottom: 14px;
  left: 50%;
  transform: translateX(-50%);
}
html.is-android .board-toolbar.is-touch .hb-float-top > *,
html.is-android .board-toolbar.is-touch .hb-float-dock > * {
  flex: 0 0 auto;
}
html.is-android .board-toolbar.is-touch .view-title {
  margin-right: 2px;
}
html.is-android .board-toolbar.is-touch .view-title strong {
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary, var(--muted));
  white-space: nowrap;
}
html.is-android .board-toolbar.is-touch .view-title span {
  display: none;
}
html.is-android .board-toolbar.is-touch .tb-btn {
  height: 32px;
  padding: 0 10px;
  border: 1px solid var(--color-border, var(--border));
  border-radius: var(--radius-control);
  background: var(--color-surface, var(--panel, #fff));
  box-shadow: none;
  color: var(--color-text, var(--text));
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-medium);
}
html.is-android .board-toolbar.is-touch .tb-btn:active:not(:disabled) {
  transform: translateY(1px);
}
html.is-android .board-toolbar.is-touch .hb-float-dock .tb-btn {
  border-color: transparent;
  background: transparent;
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
  height: 32px;
  max-width: 120px;
  padding-right: 24px !important;
  border: 1px solid var(--color-border, var(--border));
  border-radius: var(--radius-control);
  background-color: var(--color-surface, var(--panel, #fff));
  box-shadow: none;
  color: var(--color-text, var(--text));
  font-size: var(--font-size-md);
}
html.is-android .board-toolbar.is-touch .zoom-text {
  min-width: 40px;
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
  font-size: var(--font-size-sm);
  white-space: nowrap;
}
</style>