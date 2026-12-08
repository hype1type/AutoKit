<script setup lang="ts">
/**
 * 走向画布（**只读**）。
 *
 * 三条在这份组件里必须成立：
 * 1. **只画不存**：坐标是算出来的（`layoutTree`），不写回数据 —— 改图 = 改数据，
 *    不存在「导出的图」这一层（`docs/harness-model.md` §8 第 6 条）。
 * 2. **永远等于表格里的数据**：节点 / 分支段直接来自后端，画布不持有副本，
 *    所以「图上少一个节点」只可能是数据少一个节点。
 * 3. 数据画不出来时**不假装能画**：有问题的边不画曲线，问题列在顶上（不许折叠）。
 */
import { computed } from 'vue'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../../api/harness'
import {
  NODE_H,
  NODE_W,
  clipText,
  layoutTree,
  nodeLines,
  segmentLabel,
  type PlacedEdge,
  type PlacedNode
} from '../../ui/harnessTree'

const props = defineProps<{
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  /** 后端算的问题清单：非空时画布只画能画的那部分，并在顶上红框列出。 */
  problems: string[]
  /** 接插件：节点上要显示编号与型号。 */
  connectors: ConnectorRow[]
  /** 正在铺初版（按钮转圈）。 */
  busy?: boolean
}>()

const emit = defineEmits<{ seed: [] }>()

/** 有走向时不许重铺：初版是猜的，改过的那棵不能被它盖掉。 */
const canSeed = computed(() => props.nodes.length === 0 && props.busy !== true)

const layout = computed(() => layoutTree(props.nodes, props.segments))
const byId = computed(() => new Map(props.nodes.map((node) => [node.id, node])))
const points = computed(() => new Map(layout.value.nodes.map((node) => [node.id, node])))

const viewBox = computed(
  () => `-16 -16 ${layout.value.width + 32} ${layout.value.height + 32}`
)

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
  return clipText(nodeLines(node, props.connectors).title, 16)
}

function subOf(id: string): string {
  const node = byId.value.get(id)
  if (!node) return ''
  return clipText(nodeLines(node, props.connectors).sub, 18)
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
</script>

<template>
  <div class="panel">
    <div class="head">
      <span class="count">{{ layout.nodes.length }} 节点 / {{ layout.edges.length }} 分支段</span>
      <span class="fill" />
      <span class="note">只读：改走向在下一步做</span>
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
      class="canvas"
      :viewBox="viewBox"
      preserveAspectRatio="xMidYMid meet"
      role="img"
      aria-label="线束走向树"
    >
      <g v-for="edge in layout.edges" :key="edge.id">
        <path class="edge" :d="edgePath(edge)" />
        <text class="edge-label" :x="labelAt(edge).x" :y="labelAt(edge).y" text-anchor="middle">
          {{ segmentLabel(edge) }}
        </text>
      </g>

      <g
        v-for="node in layout.nodes"
        :key="node.id"
        :transform="`translate(${node.x - NODE_W / 2}, ${node.y - NODE_H / 2})`"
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
  gap: 6px;
  padding: 4px 0;
}

.head {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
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

.canvas {
  flex: 1;
  min-height: 0;
  width: 100%;
  background: var(--sheet-bg);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.edge {
  fill: none;
  stroke: var(--line);
  stroke-width: 1.4;
}

.edge-label {
  font-size: 10px;
  fill: var(--muted);
  font-family: var(--font-mono);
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
