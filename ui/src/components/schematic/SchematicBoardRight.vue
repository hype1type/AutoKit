<script setup lang="ts">
/**
 * 原理图工作台右栏：当前选中对象的检查器 + 网络链路 + 校核问题。
 * 两种视图共用这一栏，只是默认提示与网络区显示不同。
 */
import { computed, ref } from 'vue'

import { useFloatingInspector } from '../../composables/useFloatingInspector'
import type { BoardModel, BoardNode, BoardView } from '../../ui/schematicBoard'
import { sizeLabel } from '../../ui/schematicBoard'
import { fuseKey, groundKey } from '../../ui/schematicBoardKeys'
import type { BoardSelection } from '../../ui/schematicBoardPick'
import { colorText } from '../../ui/schematicStyle'
import HigIcon from '../common/HigIcon.vue'
import DrawerPinButton from '../common/DrawerPinButton.vue'

const props = defineProps<{
  model: BoardModel
  view: BoardView
  netMode?: boolean
  selection: BoardSelection
  focusNet: string
  /** 安卓平板：检查器不再自由浮动，改为受父组件控制的右侧抽屉。 */
  android?: boolean
  open?: boolean
  /** 安卓抽屉：置顶后点画布不再自动收起。 */
  pinned?: boolean
}>()

interface BoardNavigate {
  tab: 'wires' | 'pins' | 'connectors' | 'logical'
  connectorId: string
  wireId: string
}

const emit = defineEmits<{
  (e: 'pick', selection: BoardSelection): void
  (e: 'pick-net', id: string): void
  (e: 'navigate', target: BoardNavigate): void
  (e: 'close'): void
  (e: 'toggle-pin'): void
}>()

const floatingHostRef = ref<HTMLElement | null>(null)
const floatingPanelRef = ref<HTMLElement | null>(null)
const {
  hidden: inspectorHidden,
  dragging: inspectorDragging,
  resizing: inspectorResizing,
  panelStyle: inspectorPanelStyle,
  startDrag: startInspectorDrag,
  startResize: startInspectorResize,
  hide: hideInspector,
  show: showInspector
} = useFloatingInspector({ hostRef: floatingHostRef, panelRef: floatingPanelRef }, { minWidth: 260, maxWidth: 720 })

const nodeMap = computed(() => new Map(props.model.nodes.map((node) => [node.key, node])))
const wireMap = computed(() => new Map(props.model.wires.map((wire) => [wire.id, wire])))

const selectedWire = computed(() => {
  const sel = props.selection
  if (sel?.kind === 'wire') return wireMap.value.get(sel.id) ?? null
  if (sel?.kind === 'issue') {
    const issue = props.model.issues.find((item) => item.id === sel.id)
    if (issue?.targetKind === 'wire') return wireMap.value.get(issue.target) ?? null
  }
  return null
})
const selectedLogical = computed(() => {
  const sel = props.selection
  if (sel?.kind !== 'logical') return null
  return props.model.links.find((link) => link.kind === 'logical' && link.id === sel.id) ?? null
})
const selectedNode = computed<BoardNode | null>(() => {
  const sel = props.selection
  if (sel === null) return null
  if (sel.kind === 'node') return nodeMap.value.get(sel.key) ?? null
  if (sel.kind === 'pin') return nodeMap.value.get(sel.key) ?? null
  return null
})
const spliceWires = computed(() => {
  const node = selectedNode.value
  if (!node || node.kind !== 'splice') return []
  return props.model.wires.filter((wire) => wire.from.nodeKey === node.key || wire.to.nodeKey === node.key)
})
const selectedPin = computed(() => {
  const sel = props.selection
  if (sel?.kind !== 'pin') return null
  const node = nodeMap.value.get(sel.key)
  const row = node?.rows.find((item) => item.pin === sel.pin)
  return node && row ? { node, row } : null
})
const selectedIssue = computed(() => {
  const sel = props.selection
  if (sel?.kind !== 'issue') return null
  return props.model.issues.find((item) => item.id === sel.id) ?? null
})
const focusNet = computed(() => props.model.nets.find((net) => net.id === props.focusNet) ?? null)

function endLabel(nodeKey: string, pin: string | undefined): string {
  const node = nodeMap.value.get(nodeKey)
  const code = node ? node.code : nodeKey
  if (!pin) return code
  const signal = props.model.pinIndex[`${nodeKey}#${pin}`]?.signal
  return `${code}.${pin}${signal ? ` · ${signal}` : ''}`
}

function fuseCode(id: string): string {
  const node = nodeMap.value.get(fuseKey(id))
  return node?.code || (id ? '已删保险丝' : '')
}
function groundCode(id: string): string {
  const node = nodeMap.value.get(groundKey(id))
  return node?.code || (id ? '已删接地点' : '')
}

function wireLabel(id: string): string {
  return wireMap.value.get(id)?.no || id
}

function logicalEnd(tag: string, device: string, port: string): string {
  const name = tag || device || '未接器件'
  return port ? `${name}.${port}` : name
}

const logicalCount = computed(() => props.model.links.filter((link) => link.kind === 'logical').length)
const issueCount = computed(() => props.model.issues.length)
const errorCount = computed(() => props.model.issues.filter((item) => item.severity === 'error').length)
const pinCount = computed(() => props.model.nodes.filter((n) => n.kind === 'connector').reduce((sum, n) => sum + n.rows.filter((r) => r.pin).length, 0))
const isSheetView = computed(() => props.view === 'sheet' || props.view === 'blocks')
const kindCounts = computed(() => {
  const by = (kind: BoardNode['kind']) => props.model.nodes.filter((node) => node.kind === kind).length
  return {
    fuse: by('fuse'),
    connector: by('connector'),
    device: by('device'),
    splice: by('splice'),
    ground: by('ground')
  }
})
const overviewTitle = computed(() => {
  if (props.view === 'sheet') return '图纸工作台'
  if (props.view === 'blocks') return 'A3 图纸 · 四区模块'
  return props.netMode ? '网络优先' : '网络泳道'
})
const overviewTip = computed(() => {
  if (props.view === 'sheet') {
    return '传统电气原理图：左侧电源与保护、主接插件，中间并接分配与独立器件，右侧负载。没有接插件的器件也会以器件卡片上板，显式逻辑导线可直接看到。拖动元件调整版面，保存后单独存图纸坐标。'
  }
  if (props.view === 'blocks') {
    return 'A3 图纸的四区模块布局预设：按电源保护 / 主接插件 / 并接分配 / 负载分区。卡片直接显示孔位对应线号，拖动只改四区模块版面坐标。'
  }
  if (props.netMode) {
    return '网络优先 · 轨道图：主干在左、分支在右；导线是轨道、线号在轨道上、端点卡片是站点。点网络高亮，点导线或端点看详情。'
  }
  return '点左侧网络高亮整条链路，再点导线查看起点、终点与参数；版面按泳道视图单独保存。'
})
</script>

<template>
  <div ref="floatingHostRef" class="board-right-host" :class="{ 'is-android': android, 'is-open': open }">
    <div
      v-if="android && open && !pinned"
      class="board-right-backdrop"
      @click="emit('close')"
    ></div>
    <aside
      v-show="android ? open : !inspectorHidden"
      ref="floatingPanelRef"
      class="board-right"
      :class="{ dragging: inspectorDragging, resizing: inspectorResizing, 'is-android-drawer': android }"
      :style="android ? undefined : inspectorPanelStyle"
    >
      <div
        v-if="!android"
        class="panel-resize panel-resize-left"
        title="左右拖动调整检查器宽度"
        @pointerdown="startInspectorResize($event, 'left')"
      ></div>
      <div class="panel-head" title="按住标题栏拖动检查器" @pointerdown="!android && startInspectorDrag($event)">
        <strong>检查器</strong>
        <div class="panel-head-actions">
          <DrawerPinButton
            v-if="android"
            :pinned="Boolean(pinned)"
            @toggle="emit('toggle-pin')"
          />
          <button
            v-if="selection"
            type="button"
            class="clear-btn"
            @click="emit('pick', null)"
          >取消选中</button>
          <button
            type="button"
            class="panel-hide-btn"
            :title="android ? '关闭检查器' : '隐藏检查器'"
            :aria-label="android ? '关闭检查器' : '隐藏检查器'"
            @click="android ? emit('close') : hideInspector()"
          ><HigIcon v-if="android" name="close" :size="18" /><template v-else>隐藏</template></button>
        </div>
      </div>

      <div class="panel-body">
      <!-- 选中导线 -->
      <section v-if="selectedWire" class="card inspector-card" data-card="wire">
        <div class="card-kicker">导线</div>
        <div class="card-title-row">
          <strong class="mono">{{ selectedWire.no || selectedWire.id }}</strong>
          <span class="pill" :class="{ bad: selectedWire.size === null }">
            {{ selectedWire.size === null ? '缺线径' : `${sizeLabel(selectedWire.size)} mm²` }}
          </span>
        </div>
        <dl class="kv">
          <dt>线色</dt><dd>{{ colorText(selectedWire.color, selectedWire.color2) }}</dd>
          <dt>长度</dt><dd>{{ selectedWire.lengthMm === null ? '未填' : `${selectedWire.lengthMm} mm` }}</dd>
          <dt>起点</dt><dd>{{ endLabel(selectedWire.from.nodeKey, selectedWire.from.pin) }}</dd>
          <dt>终点</dt><dd>{{ endLabel(selectedWire.to.nodeKey, selectedWire.to.pin) }}</dd>
          <template v-if="selectedWire.remark"><dt>备注</dt><dd>{{ selectedWire.remark }}</dd></template>
        </dl>
        <div class="chain">
          <span>{{ endLabel(selectedWire.from.nodeKey, selectedWire.from.pin) }}</span>
          <em>→</em>
          <span>{{ endLabel(selectedWire.to.nodeKey, selectedWire.to.pin) }}</span>
        </div>
        <button
          type="button"
          class="primary-btn"
          @click="emit('navigate', { tab: 'wires', wireId: selectedWire.id, connectorId: selectedWire.from.nodeKey.startsWith('conn:') ? selectedWire.from.nodeKey.slice(5) : selectedWire.to.nodeKey.startsWith('conn:') ? selectedWire.to.nodeKey.slice(5) : '' })"
        >去导线修改</button>
      </section>

      <!-- 选中显式逻辑导线 -->
      <section v-else-if="selectedLogical" class="card inspector-card" data-card="logical">
        <div class="card-kicker">显式逻辑导线</div>
        <div class="card-title-row">
          <strong class="mono">{{ selectedLogical.logical?.code || selectedLogical.label }}</strong>
          <span class="pill">逻辑连接</span>
        </div>
        <dl class="kv">
          <dt>起点</dt>
          <dd>{{ selectedLogical.logical ? logicalEnd(selectedLogical.logical.fromTag, selectedLogical.logical.fromDevice, selectedLogical.logical.fromPort) : endLabel(selectedLogical.from.nodeKey, selectedLogical.from.pin) }}</dd>
          <dt>终点</dt>
          <dd>{{ selectedLogical.logical ? logicalEnd(selectedLogical.logical.toTag, selectedLogical.logical.toDevice, selectedLogical.logical.toPort) : endLabel(selectedLogical.to.nodeKey, selectedLogical.to.pin) }}</dd>
          <template v-if="selectedLogical.logical?.remark"><dt>备注</dt><dd>{{ selectedLogical.logical.remark }}</dd></template>
        </dl>
        <div class="chain">
          <span>{{ selectedLogical.logical ? logicalEnd(selectedLogical.logical.fromTag, selectedLogical.logical.fromDevice, selectedLogical.logical.fromPort) : endLabel(selectedLogical.from.nodeKey, selectedLogical.from.pin) }}</span>
          <em>→</em>
          <span>{{ selectedLogical.logical ? logicalEnd(selectedLogical.logical.toTag, selectedLogical.logical.toDevice, selectedLogical.logical.toPort) : endLabel(selectedLogical.to.nodeKey, selectedLogical.to.pin) }}</span>
        </div>
        <p class="node-detail">逻辑导线只在器件功能端口之间表达连接，不进入物理布线、线径与 BOM。</p>
        <button
          type="button"
          class="primary-btn"
          @click="emit('navigate', { tab: 'logical', connectorId: '', wireId: '' })"
        >去导线修改</button>
      </section>

      <!-- 选中孔 -->
      <section v-else-if="selectedPin" class="card inspector-card" data-card="pin">
        <div class="card-kicker">孔位 · {{ selectedPin.node.code }}</div>
        <div class="card-title-row">
          <strong class="mono">{{ selectedPin.node.code }}.{{ selectedPin.row.pin }}</strong>
          <span class="pill">{{ selectedPin.row.kind || '未分类型' }}</span>
        </div>
        <dl class="kv">
          <dt>端子代号</dt><dd>{{ selectedPin.row.signal || '—' }}</dd>
          <dt>功能</dt><dd>{{ selectedPin.row.desc || '—' }}</dd>
          <template v-if="selectedPin.row.fuse"><dt>保险丝</dt><dd class="mono">{{ fuseCode(selectedPin.row.fuse) }}</dd></template>
          <template v-if="selectedPin.row.ground"><dt>接地点</dt><dd class="mono">{{ groundCode(selectedPin.row.ground) }}</dd></template>
        </dl>
        <div class="btn-row">
          <button type="button" class="ghost-btn" @click="emit('pick', { kind: 'node', key: selectedPin.node.key })">看整只接插件</button>
          <button
            type="button"
            class="primary-btn"
            @click="emit('navigate', { tab: 'pins', connectorId: selectedPin.node.id, wireId: '' })"
          >去孔位表修改</button>
        </div>
      </section>

      <!-- 选中元件 -->
      <section v-else-if="selectedNode" class="card inspector-card" data-card="node">
        <div class="card-kicker">
          {{ selectedNode.kind === 'connector' ? '接插件' : selectedNode.kind === 'device' ? '器件' : selectedNode.kind === 'fuse' ? '保险丝' : selectedNode.kind === 'splice' ? '并接点' : '接地点' }}
        </div>
        <div class="card-title-row">
          <strong class="mono">{{ selectedNode.code }}</strong>
          <span v-if="selectedNode.rating" class="pill">{{ selectedNode.rating }}</span>
        </div>
        <p v-if="selectedNode.name" class="node-name">{{ selectedNode.name }}</p>
        <p v-if="selectedNode.detail" class="node-detail">{{ selectedNode.detail }}</p>

        <template v-if="selectedNode.kind === 'connector'">
          <div class="sub-title">孔位 · {{ selectedNode.rows.filter((r) => r.pin).length }}</div>
          <div class="pin-table">
            <button
              v-for="row in selectedNode.rows.filter((r) => r.pin)"
              :key="row.pin"
              type="button"
              class="pin-row"
              :class="{ active: selection?.kind === 'pin' && selection.key === selectedNode.key && selection.pin === row.pin }"
              @click="emit('pick', { kind: 'pin', key: selectedNode.key, pin: row.pin })"
            >
              <span class="pin-no mono">{{ row.pin }}</span>
              <span class="pin-signal">{{ row.signal || '—' }}</span>
              <span class="pin-desc">{{ row.desc || row.kind }}</span>
            </button>
          </div>
          <button
            type="button"
            class="primary-btn"
            @click="emit('navigate', { tab: 'connectors', connectorId: selectedNode.id, wireId: '' })"
          >去接插件属性修改</button>
        </template>
        <template v-else-if="selectedNode.kind === 'device'">
          <div class="sub-title">功能端口 · {{ selectedNode.rows.filter((r) => r.pin).length }}</div>
          <div class="pin-table">
            <div
              v-for="row in selectedNode.rows.filter((r) => r.pin)"
              :key="row.pin"
              class="pin-row"
            >
              <span class="pin-no mono">{{ row.pin }}</span>
              <span class="pin-signal">{{ row.signal || '—' }}</span>
              <span class="pin-desc">{{ row.bind ? `绑 ${row.bind}` : row.desc || '—' }}</span>
            </div>
          </div>
          <p v-if="selectedNode.rows.every((r) => !r.pin)" class="node-detail">这个器件还没定义功能端口</p>
        </template>
        <template v-else-if="selectedNode.kind === 'splice'">
          <div class="sub-title">经过这个并接点的导线</div>
          <div class="chip-row">
            <button
              v-for="wire in spliceWires"
              :key="wire.id"
              type="button"
              class="wire-chip"
              @click="emit('pick', { kind: 'wire', id: wire.id })"
            >{{ wire.no }}</button>
          </div>
        </template>
      </section>

      <!-- 选中校核问题 -->
      <section v-else-if="selectedIssue" class="card inspector-card" data-card="issue">
        <div class="card-kicker">校核问题</div>
        <div class="card-title-row">
          <strong>{{ selectedIssue.title }}</strong>
          <span class="pill" :class="{ bad: selectedIssue.severity === 'error' }">{{ selectedIssue.severity === 'error' ? '错误' : '提示' }}</span>
        </div>
        <p class="node-detail">{{ selectedIssue.detail }}</p>
        <button
          v-if="selectedIssue.targetKind === 'wire'"
          type="button"
          class="ghost-btn"
          @click="emit('pick', { kind: 'wire', id: selectedIssue.target })"
        >定位到导线</button>
        <button
          v-else-if="selectedIssue.targetKind === 'node' && nodeMap.has(selectedIssue.target)"
          type="button"
          class="ghost-btn"
          @click="emit('pick', { kind: 'node', key: selectedIssue.target })"
        >定位到元件</button>
      </section>

      <!-- 未选中：概览（A3 图纸视图展示图纸信息与数量，泳道视图展示统计） -->
      <section v-else class="card overview-card">
        <template v-if="isSheetView">
          <div class="card-kicker">{{ view === 'blocks' ? 'A3 图纸 · 四区模块' : 'A3 图纸' }}</div>
          <div class="card-title-row">
            <strong>{{ model.harnessCode }} {{ model.harnessName }}</strong>
          </div>
          <dl class="kv">
            <dt>版式</dt><dd>{{ view === 'blocks' ? '四区模块预设 · 自动布局' : '标准横向 · 电气原理图' }}</dd>
            <dt>导线</dt><dd>{{ model.wires.length }} 根</dd>
            <dt>元件</dt><dd>{{ model.nodes.length }} 个</dd>
            <dt>孔位</dt><dd>{{ pinCount }} 个已画</dd>
          </dl>
          <div class="sheet-types">
            <span>保险丝 {{ kindCounts.fuse }}</span>
            <span>接插件 {{ kindCounts.connector }}</span>
            <span>器件 {{ kindCounts.device }}</span>
            <span>并接点 {{ kindCounts.splice }}</span>
            <span>接地点 {{ kindCounts.ground }}</span>
            <span v-if="logicalCount">逻辑导线 {{ logicalCount }}</span>
          </div>
          <p class="overview-tip">{{ overviewTip }}</p>
        </template>
        <template v-else>
          <div class="card-kicker">{{ overviewTitle }}</div>
          <p class="overview-tip">{{ overviewTip }}</p>
          <div class="overview-stats">
            <div><strong>{{ model.wires.length }}</strong><span>导线</span></div>
            <div><strong>{{ model.nodes.length }}</strong><span>元件</span></div>
            <div><strong>{{ pinCount }}</strong><span>已画孔位</span></div>
            <div><strong>{{ issueCount }}</strong><span>校核问题</span></div>
          </div>
        </template>
      </section>

      <!-- 当前高亮网络 -->
      <section v-if="focusNet" class="card net-card" data-card="net">
        <div class="card-kicker">网络链路</div>
        <div class="card-title-row">
          <strong>{{ focusNet.label }}</strong>
          <span class="pill">{{ focusNet.wires.length }} 根线</span>
        </div>
        <p v-if="focusNet.signals.length" class="net-signals">
          信号：{{ focusNet.signals.join(' · ') }}
        </p>
        <div class="chip-row">
          <button
            v-for="id in focusNet.wires"
            :key="id"
            type="button"
            class="wire-chip"
            :class="{ active: selection?.kind === 'wire' && selection.id === id }"
            @click="emit('pick', { kind: 'wire', id })"
          >{{ wireLabel(id) }}</button>
        </div>
        <div class="net-nodes">
          <button
            v-for="key in focusNet.nodes"
            :key="key"
            type="button"
            class="ghost-chip"
            @click="emit('pick', { kind: 'node', key })"
          >{{ nodeMap.get(key)?.code || key }}</button>
        </div>
        <button type="button" class="ghost-btn wide" @click="emit('pick-net', '')">取消网络高亮</button>
      </section>

      <!-- 校核问题列表 -->
      <section class="card issue-card">
        <div class="issue-head">
          <strong>校核问题</strong>
          <span class="issue-summary">{{ errorCount }} 错误 · {{ issueCount - errorCount }} 提示</span>
        </div>
        <p v-if="model.issues.length === 0" class="no-issue">当前数据未发现结构性问题</p>
        <button
          v-for="issue in model.issues"
          :key="issue.id"
          type="button"
          class="issue-item"
          :class="{ active: selection?.kind === 'issue' && selection.id === issue.id, error: issue.severity === 'error' }"
          @click="emit('pick', { kind: 'issue', id: issue.id })"
        >
          <span class="issue-mark">{{ issue.severity === 'error' ? '✕' : '!' }}</span>
          <span class="issue-main">
            <strong>{{ issue.title }}</strong>
            <small>{{ issue.detail }}</small>
          </span>
        </button>
      </section>
      </div>
      <div
        v-if="!android"
        class="panel-resize panel-resize-right"
        title="左右拖动调整检查器宽度"
        @pointerdown="startInspectorResize($event, 'right')"
      ></div>
    </aside>

    <button
      v-if="!android && inspectorHidden"
      type="button"
      class="floating-inspector-restore"
      title="显示检查器"
      @click="showInspector"
    >
      <span class="restore-grip" aria-hidden="true">⋮⋮</span>
      检查器
    </button>
  </div>
</template>

<style scoped src="./SchematicBoardRight.css"></style>
