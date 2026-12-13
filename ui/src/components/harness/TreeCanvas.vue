<script setup lang="ts">
/**
 * 走向画布。
 *
 * 三条在这份组件里必须成立：
 * 1. **只画不存**：坐标是算出来的（`layoutTree`），不写回数据 —— 改图 = 改数据，
 *    不存在「导出的图」这一层（`docs/harness-model.md` §8 第 6 条）。
 * 2. **永远等于表格里的数据**：节点 / 分支段直接来自草稿，画布不持有副本，
 *    所以「图上少一个节点」只可能是数据少一个节点。
 * 3. 数据画不出来时**不假装能画**：有问题的边不画曲线，问题列在顶上（不许折叠）。
 *
 * 编辑期的拖拽不是「把盒子挪到那儿」：**拖到一个节点上 = 挂到它下面**。
 * 位置永远是算出来的，所以拖错了一下也不会有「图歪了」这种状态要收拾。
 */
import { computed, ref } from 'vue'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../../api/harness'
import {
  NODE_H,
  NODE_W,
  branchLabels,
  clipText,
  layoutTree,
  nodeLines,
  segmentLabel,
  segmentNumbers,
  type PlacedEdge,
  type PlacedNode,
  type Point
} from '../../ui/harnessTree'

const props = defineProps<{
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  /** 后端算的问题 + 本地看出来的问题：非空时顶上红框列出。 */
  problems: string[]
  /** 接插件：节点上要显示编号与型号。 */
  connectors: ConnectorRow[]
  /** 正在铺初版（按钮转圈）。 */
  busy?: boolean
  /** 可编辑：能拖、能点选。只读时这些手势全部关掉。 */
  editable?: boolean
  /** 当前选中的节点 / 分支段 id。 */
  selectedId?: string
}>()

const emit = defineEmits<{
  seed: []
  /** 点选：节点 / 分支段 / 空白处（null）。 */
  pick: [payload: { kind: 'node' | 'edge'; id: string } | null]
  /** 把 `id` 挂到 `parentId` 下面（拖拽落点）。 */
  move: [payload: { id: string; parentId: string }]
}>()

/** 有走向时不许重铺：初版是猜的，改过的那棵不能被它盖掉。 */
const canSeed = computed(() => props.nodes.length === 0 && props.busy !== true)

const layout = computed(() => layoutTree(props.nodes, props.segments))
const byId = computed(() => new Map(props.nodes.map((node) => [node.id, node])))
const points = computed(() => new Map(layout.value.nodes.map((node) => [node.id, node])))

/**
 * 名字与段号都是**派生**的：无名的分支点图上写「分支点 G」，段写 `L3`。
 * 画板（`boardModel`）用的是同一个 `branchLabels`，所以两处永远是同一套名字。
 */
const labels = computed(() => branchLabels(props.nodes, props.segments))
const numbers = computed(() => segmentNumbers(props.nodes, props.segments))

/**
 * 视口至少这么大，内容不够时居中。
 *
 * `preserveAspectRatio` 默认按「视口 / 内容」里更小的那个比例缩放：
 * 一条只有 1 个节点的线束，内容框是 132×40，塞进 900×740 的画布会被放大
 * 5 倍多 —— 一个接线点占满半屏，看着像画错了。给视口垫到最小尺寸，
 * 缩放就恒定为 1 附近，节点保持设计尺寸。
 */
const MIN_VIEW_W = 900
const MIN_VIEW_H = 560
const viewBox = computed(() => {
  const w = Math.max(layout.value.width + 32, MIN_VIEW_W)
  const h = Math.max(layout.value.height + 32, MIN_VIEW_H)
  return `${(layout.value.width - w) / 2} ${(layout.value.height - h) / 2} ${w} ${h}`
})

function kindOf(id: string): string {
  switch (byId.value.get(id)?.kind) {
    case '接插件':
      return 'connector'
    case '过孔':
      return 'grommet'
    case '固定点':
      return 'fixed'
    default:
      return 'junction'
  }
}

function titleOf(id: string): string {
  const node = byId.value.get(id)
  if (!node) return id
  return clipText(nodeLines(node, props.connectors, labels.value).title, 16)
}

function subOf(id: string): string {
  const node = byId.value.get(id)
  if (!node) return ''
  return clipText(nodeLines(node, props.connectors, labels.value).sub, 18)
}

/**
 * 边上那句话：`L3 · 1.40 m · 实测`。
 *
 * 段号在前 —— 裁线表按段号排，图上看长度只是核对。段号是**派生**的（`segmentNumbers`），
 * 不写进数据：改结构时它会跟着重新排，存死一个号的话人一挪节点就要手工重排。
 */
function edgeText(edge: PlacedEdge): string {
  const no = numbers.value.get(edge.id) ?? ''
  const label = segmentLabel(edge)
  return no === '' ? label : `${no} · ${label}`
}

/** 父的右边缘 → 子的左边缘，一条水平的三次贝塞尔（走向图的读法是从左往右）。 */
function edgePath(edge: PlacedEdge): string {
  const from = points.value.get(edge.from)
  const to = points.value.get(edge.to)
  if (!from || !to) return ''
  const x1 = from.x + NODE_W / 2
  const x2 = to.x - NODE_W / 2
  const mid = (x1 + x2) / 2
  return `M ${x1} ${from.y} C ${mid} ${from.y}, ${mid} ${to.y}, ${x2} ${to.y}`
}

/** 长度标签摆在曲线的中点（半个弯的地方），不压线。 */
function labelAt(edge: PlacedEdge): { x: number; y: number } {
  const from = points.value.get(edge.from) as PlacedNode
  const to = points.value.get(edge.to) as PlacedNode
  return { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 - 5 }
}

// ───────────────────────────── 拖拽 ─────────────────────────────

const svgRef = ref<SVGSVGElement | null>(null)

/** 拖拽中：起点、当前指针（SVG 坐标）、是否真的动了、落点是哪个节点。 */
const drag = ref<{
  id: string
  x: number
  y: number
  moved: boolean
  over: string | null
} | null>(null)

/** 屏幕 → SVG 用户坐标。`viewBox` 会缩放，不能拿 clientX 当坐标用。 */
function toSvg(event: PointerEvent): Point | null {
  const svg = svgRef.value
  const matrix = svg?.getScreenCTM()
  if (!svg || !matrix) return null
  const point = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse())
  return { x: point.x, y: point.y }
}

/** 指针落在哪个节点上（框内即算，不必精确到像素）。 */
function hitTest(point: Point, ignore: string): string | null {
  for (const node of layout.value.nodes) {
    if (node.id === ignore) continue
    if (
      Math.abs(point.x - node.x) <= NODE_W / 2 &&
      Math.abs(point.y - node.y) <= NODE_H / 2
    ) {
      return node.id
    }
  }
  return null
}

function onNodeDown(event: PointerEvent, id: string): void {
  if (!props.editable) return
  const point = toSvg(event)
  if (!point) return
  drag.value = { id, x: point.x, y: point.y, moved: false, over: null }
  svgRef.value?.setPointerCapture(event.pointerId)
}

function onMove(event: PointerEvent): void {
  const current = drag.value
  if (!current) return
  const point = toSvg(event)
  if (!point) return
  // 抖一下不算拖（手点的时候指针一定会移动一两个像素）
  if (!current.moved && Math.hypot(point.x - current.x, point.y - current.y) < 4) return
  current.moved = true
  current.x = point.x
  current.y = point.y
  current.over = hitTest(point, current.id)
}

function onUp(event: PointerEvent): void {
  const current = drag.value
  if (!current) return
  drag.value = null
  svgRef.value?.releasePointerCapture(event.pointerId)

  if (!current.moved) {
    // 没拖动 = 点选。点已选中的再点一下不取消：取消要按空白处（不然改完一格
    // 顺手点一下盒子，面板就没了）
    emit('pick', { kind: 'node', id: current.id })
    return
  }
  if (current.over) emit('move', { id: current.id, parentId: current.over })
}

/** 拖到没有节点的地方 = 什么也不做（松开在原地，数据一点没变）。 */
const dragFrom = computed(() =>
  drag.value ? points.value.get(drag.value.id) ?? null : null
)
</script>

<template>
  <div class="panel">
    <div class="head">
      <span class="count">{{ layout.nodes.length }} 节点 / {{ layout.edges.length }} 分支段</span>
      <span class="fill" />
      <span v-if="editable" class="note">拖动节点＝挂到它下面；点空白处取消选中</span>
      <el-button size="small" :loading="busy" :disabled="!canSeed" @click="emit('seed')">
        按接插件铺一版
      </el-button>
    </div>

    <ul v-if="problems.length" class="problems">
      <li v-for="(text, index) in problems" :key="index">{{ text }}</li>
    </ul>

    <div v-if="!layout.nodes.length" class="empty">
      <p>还没有走向。</p>
      <p class="hint">
        走向是「节点 + 分支段」：接插件是一个节点，拐弯 / 过孔 / 固定点各是一个节点，
        中间用分支段连起来。点「按接插件铺一版」可以先得到一条链，再在上面改。
      </p>
    </div>

    <svg
      v-else
      ref="svgRef"
      class="canvas"
      :class="{ dragging: !!drag }"
      :viewBox="viewBox"
      preserveAspectRatio="xMidYMid meet"
      role="img"
      aria-label="线束走向树"
      @pointermove="onMove"
      @pointerup="onUp"
      @pointercancel="onUp"
    >
      <!-- 空白处：点一下取消选中 -->
      <rect
        class="backdrop"
        x="0"
        y="0"
        :width="layout.width"
        :height="layout.height"
        @click="emit('pick', null)"
      />

      <g v-for="edge in layout.edges" :key="edge.id">
        <path class="edge" :class="{ on: selectedId === edge.id }" :d="edgePath(edge)" />
        <!-- 细线不好点：盖一条透明粗线专门接点击 -->
        <path
          v-if="editable"
          class="edge-hit"
          :d="edgePath(edge)"
          @click.stop="emit('pick', { kind: 'edge', id: edge.id })"
        />
        <text class="edge-label" :x="labelAt(edge).x" :y="labelAt(edge).y" text-anchor="middle">
          {{ edgeText(edge) }}
        </text>
      </g>

      <!-- 拖着的时候：从原位到指针拉一条虚线，说明「要挂到那儿去」 -->
      <line
        v-if="drag && drag.moved && dragFrom"
        class="ghost"
        :x1="dragFrom.x"
        :y1="dragFrom.y"
        :x2="drag.x"
        :y2="drag.y"
      />

      <g
        v-for="node in layout.nodes"
        :key="node.id"
        class="node"
        :class="{
          on: selectedId === node.id,
          dragging: drag?.id === node.id && drag.moved,
          over: drag?.over === node.id
        }"
        :transform="`translate(${node.x - NODE_W / 2}, ${node.y - NODE_H / 2})`"
        @pointerdown="onNodeDown($event, node.id)"
      >
        <rect class="box" :class="kindOf(node.id)" :width="NODE_W" :height="NODE_H" rx="6" />
        <text class="title" x="10" y="17">{{ titleOf(node.id) }}</text>
        <text class="sub" x="10" y="31">{{ subOf(node.id) }}</text>
      </g>
    </svg>
  </div>
</template>

<style scoped>
.panel {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
}

/* 一条细头：几节点几段 + 一句操作提示 + 「铺一版」 */
.head {
  flex: 0 0 30px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 12px;
  border-bottom: 1px solid var(--border);
  background: var(--toolbar-bg);
  font-size: 11.5px;
}

.fill {
  flex: 1;
}

.count {
  color: var(--muted);
}

.note {
  color: var(--hint-text);
  font-size: 11px;
}

.problems {
  margin: 0;
  padding: 6px 10px;
  list-style: none;
  font-size: 12px;
  line-height: 1.7;
  color: var(--card-error);
  background: var(--card-bg-warn);
  border: 1px solid var(--card-error);
  border-radius: var(--radius-sm);
}

.empty {
  padding: 18px 10px;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.8;
}

.empty p {
  margin: 0 0 6px;
}

.hint {
  color: var(--hint-text);
  max-width: 560px;
}

/* 画布：点阵底 + 不套边框。走向图铺满它，窗口窄的时候整棵树按比例缩，不裁剪 */
.canvas {
  flex: 1;
  min-height: 0;
  width: 100%;
  background:
    radial-gradient(circle at 1px 1px, var(--border) 1px, transparent 0) 0 0 / 16px 16px,
    var(--sheet-bg);
  touch-action: none;
}

.canvas.dragging {
  cursor: grabbing;
}

.backdrop {
  fill: transparent;
}

.edge {
  fill: none;
  stroke: var(--sep-text);
  stroke-width: 1.4;
}

.edge.on {
  stroke: var(--accent);
  stroke-width: 2.2;
}

.edge-hit {
  fill: none;
  stroke: transparent;
  stroke-width: 12;
  cursor: pointer;
}

.edge-label {
  font-size: 10px;
  fill: var(--muted);
  font-family: var(--font-mono);
}

.ghost {
  stroke: var(--accent);
  stroke-width: 1.2;
  stroke-dasharray: 4 4;
}

.node {
  cursor: pointer;
}

.canvas.dragging .node {
  cursor: grabbing;
}

.box {
  fill: var(--panel);
  stroke: var(--border);
  stroke-width: 1.2;
}

/* 接插件是图的「实体」，画得最实；其余都是路上的标记，靠线型区分。 */
.box.connector {
  stroke: var(--accent);
  stroke-width: 1.8;
}

.box.grommet {
  stroke-dasharray: 5 4;
}

.box.fixed {
  stroke-dasharray: 2 3;
}

.node.on .box {
  stroke: var(--accent);
  stroke-width: 2.6;
}

/* 拖到哪个节点上：那个节点描一圈虚线，说明松手会挂到这儿 */
.node.over .box {
  stroke: var(--accent);
  stroke-width: 2.6;
  stroke-dasharray: 6 3;
}

.node.dragging {
  opacity: 0.45;
}

.title {
  font-size: 12px;
  fill: var(--text);
}

.sub {
  font-size: 10px;
  fill: var(--muted);
  font-family: var(--font-mono);
}
</style>
