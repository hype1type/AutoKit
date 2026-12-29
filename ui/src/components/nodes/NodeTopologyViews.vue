<script setup lang="ts">
import { computed } from 'vue'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../../api/harness'
import type { TopologyRow } from '../../ui/nodeModule'
import {
  buildTopologyGraph,
  buildTopologyPaths,
  formatTopologyLength,
  groupTopologyNodes,
  pathTotalText,
  topologyKindClass,
  type TopologyViewMode
} from '../../ui/nodeTopologyViews'
import NodeTopologyGraph from './NodeTopologyGraph.vue'

const props = defineProps<{
  view: Exclude<TopologyViewMode, 'list' | 'route'>
  rows: TopologyRow[]
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  connectors: ConnectorRow[]
  selectedId: string
}>()

const emit = defineEmits<{ (event: 'select', id: string): void }>()

const graph = computed(() => buildTopologyGraph(props.nodes, props.segments, props.connectors))
const paths = computed(() => buildTopologyPaths(graph.value))
const groups = computed(() => groupTopologyNodes(graph.value))
const tableRows = computed(() =>
  props.rows.map((row) => ({
    ...row,
    kindClass: topologyKindClass(row.kind),
    lengthMm: graph.value.byId.get(row.id)?.lengthMm ?? null
  }))
)
</script>

<template>
  <div class="ntv-root">
    <template v-if="view === 'tree' || view === 'ortho'">
      <NodeTopologyGraph
        v-if="graph.nodes.length"
        :mode="view"
        :nodes="nodes"
        :segments="segments"
        :connectors="connectors"
        :selected-id="selectedId"
        @select="emit('select', $event)"
      />
      <div v-else class="ntv-empty">还没有可绘制的走向节点。</div>
    </template>

    <div v-else-if="view === 'table'" class="ntv-scroll">
      <table class="ntv-table">
        <thead>
          <tr>
            <th>类型</th>
            <th>名称</th>
            <th>上级节点</th>
            <th class="num">下级数</th>
            <th class="num">所在段长度</th>
            <th class="num">深度</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="row in tableRows"
            :key="row.id"
            :class="{ selected: selectedId === row.id }"
            tabindex="0"
            @click="emit('select', row.id)"
            @keydown.enter="emit('select', row.id)"
            @keydown.space.prevent="emit('select', row.id)"
          >
            <td>
              <span class="ntv-kind-tag" :class="row.kindClass">{{ row.kind }}</span>
            </td>
            <td class="ntv-strong">
              <span class="ntv-indent">{{ '· '.repeat(Math.min(Math.max(0, row.depth - 1), 4)) }}</span>
              {{ row.name }}
            </td>
            <td class="ntv-muted">{{ row.parentName || '（起点）' }}</td>
            <td class="num">{{ row.childCount }}</td>
            <td class="num">{{ formatTopologyLength(row.lengthMm) }}</td>
            <td class="num ntv-muted">{{ row.depth }}</td>
          </tr>
        </tbody>
      </table>
    </div>

    <div v-else-if="view === 'paths'" class="ntv-scroll">
      <div v-if="!paths.length" class="ntv-empty">还没有可展示的路径链。</div>
      <div v-else class="ntv-paths">
        <div
          v-for="(path, index) in paths"
          :key="path.id"
          class="ntv-path-card"
          :class="{ active: path.nodes.some((node) => node.id === selectedId) }"
        >
          <div class="ntv-path-head">
            <span class="ntv-path-no">路径 {{ String(index + 1).padStart(2, '0') }}</span>
            <span>{{ path.edges.length }} 段</span>
            <span>途经 {{ path.nodes.filter((node) => node.isTopology).length }} 个拓扑节点</span>
            <span class="ntv-path-total" :title="path.missingLength ? '路径中有未填长度的分支段' : undefined">
              累计 {{ pathTotalText(path) }}
            </span>
          </div>
          <div class="ntv-path-chain">
            <template v-for="(node, step) in path.nodes" :key="`${path.id}-${node.id}`">
              <span v-if="step > 0" class="ntv-seg">{{ formatTopologyLength(node.lengthMm) }}</span>
              <button
                v-if="node.isTopology"
                type="button"
                class="ntv-chip topology"
                :class="{ selected: selectedId === node.id }"
                @click="emit('select', node.id)"
              >
                <span class="ntv-mini-kind">{{ node.kind }}</span>
                <span>{{ node.label }}</span>
              </button>
              <span v-else class="ntv-chip connector">
                <span class="ntv-mini-kind">接插件</span>
                <span>{{ node.label }}</span>
              </span>
            </template>
          </div>
        </div>
      </div>
    </div>

    <div v-else-if="view === 'cards'" class="ntv-scroll">
      <div class="ntv-cards">
        <section v-for="group in groups" :key="group.kind" class="ntv-card-group">
          <div class="ntv-group-head">
            <h3>{{ group.kind }}</h3>
            <span class="ntv-count">{{ group.nodes.length }} 个</span>
          </div>
          <div class="ntv-card-grid">
            <button
              v-for="node in group.nodes"
              :key="node.id"
              type="button"
              class="ntv-node-card"
              :class="{ selected: selectedId === node.id }"
              @click="emit('select', node.id)"
            >
              <div class="ntv-node-card-top">
                <span class="ntv-kind-tag" :class="topologyKindClass(node.kind)">{{ node.kind }}</span>
                <span class="ntv-node-card-title">{{ node.label }}</span>
              </div>
              <div class="ntv-node-card-meta">
                <span>上级</span><b>{{ node.parentLabel || '（起点）' }}</b>
                <span>下级</span><b>{{ node.childCount }} 个</b>
                <span>所在段</span><b>{{ formatTopologyLength(node.lengthMm) }}</b>
              </div>
            </button>
          </div>
          <div v-if="!group.nodes.length" class="ntv-group-empty">这一组还没有节点。</div>
        </section>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ntv-root { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; overflow: hidden; }
.ntv-scroll { flex: 1; min-width: 0; min-height: 0; overflow: auto; -webkit-overflow-scrolling: touch; touch-action: pan-x pan-y; }
.ntv-empty { padding: var(--space-6); color: var(--color-text-muted); font-size: var(--font-size-sm); text-align: center; }

/* 表格 */
.ntv-table { width: 100%; min-width: 640px; border-collapse: collapse; font-size: var(--font-size-sm); }
.ntv-table th { position: sticky; top: 0; z-index: 1; padding: var(--space-3) var(--space-4); border-bottom: 1px solid var(--color-border-subtle); background: var(--color-surface-subtle); color: var(--color-text-muted); font-size: var(--font-size-xs); font-weight: var(--font-weight-medium); text-align: left; white-space: nowrap; }
.ntv-table td { padding: var(--space-3) var(--space-4); border-bottom: 1px solid var(--color-border-lighter); vertical-align: middle; }
.ntv-table tbody tr { cursor: pointer; outline: none; }
.ntv-table tbody tr:hover { background: var(--color-surface-hover); }
.ntv-table tbody tr:focus-visible { background: var(--color-accent-soft-subtle); }
.ntv-table tbody tr.selected { background: var(--color-accent-soft-subtle); }
.ntv-table tbody tr.selected td:first-child { box-shadow: inset 3px 0 0 var(--color-accent); }
.ntv-table .num { text-align: right; font-variant-numeric: tabular-nums; white-space: nowrap; }
.ntv-strong { color: var(--color-text); font-weight: var(--font-weight-medium); }
.ntv-muted { color: var(--color-text-muted); }
.ntv-indent { color: var(--color-text-faint); }

/* 类型标记 */
.ntv-kind-tag { display: inline-flex; align-items: center; min-height: 20px; padding: 0 var(--space-2); border-radius: var(--radius-pill); font-size: var(--font-size-2xs); font-weight: var(--font-weight-medium); white-space: nowrap; }
.ntv-kind-tag.branch { background: var(--color-warning-soft); color: var(--color-warning); }
.ntv-kind-tag.grommet { background: var(--color-success-soft); color: var(--color-success); }
.ntv-kind-tag.fixed { background: var(--color-surface-muted); color: var(--color-text-secondary); }
.ntv-kind-tag.connector { border: 1px dashed var(--color-border); background: var(--color-surface-muted); color: var(--color-text-muted); }

/* 路径链 */
.ntv-paths { padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-3); }
.ntv-path-card { padding: var(--space-3) var(--space-4); border: 1px solid var(--color-border-subtle); border-radius: var(--radius-panel); background: var(--color-surface); }
.ntv-path-card.active { border-color: var(--color-accent-border); background: var(--color-accent-soft-subtle); }
.ntv-path-head { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-2); margin-bottom: var(--space-3); color: var(--color-text-muted); font-size: var(--font-size-xs); }
.ntv-path-no { display: inline-flex; align-items: center; height: 20px; padding: 0 var(--space-2); border-radius: var(--radius-pill); background: var(--color-surface-muted); color: var(--color-text-secondary); font-size: var(--font-size-2xs); font-weight: var(--font-weight-semibold); }
.ntv-path-total { margin-left: auto; color: var(--color-text-secondary); font-weight: var(--font-weight-semibold); font-variant-numeric: tabular-nums; }
.ntv-path-chain { display: flex; align-items: center; flex-wrap: wrap; gap: var(--space-1) var(--space-2); }
.ntv-chip { display: inline-flex; align-items: center; gap: var(--space-1); min-height: var(--control-h-xl); padding: 0 var(--space-3); border: 1px solid var(--color-border-subtle); border-radius: var(--radius-control); background: var(--color-surface-subtle); color: var(--color-text); font: inherit; font-size: var(--font-size-xs); white-space: nowrap; }
.ntv-chip.topology { cursor: pointer; }
.ntv-chip.topology:hover { border-color: var(--color-accent-border); background: var(--color-accent-soft-subtle); }
.ntv-chip.connector { border-style: dashed; background: var(--color-surface-muted); color: var(--color-text-muted); }
.ntv-chip.selected { border-color: var(--color-accent); background: var(--color-accent-soft); color: var(--color-accent-soft-fg); font-weight: var(--font-weight-semibold); }
.ntv-mini-kind { color: var(--color-text-faint); font-size: var(--font-size-2xs); }
.ntv-chip.selected .ntv-mini-kind { color: var(--color-accent-soft-fg); }
.ntv-seg { display: inline-flex; align-items: center; gap: var(--space-1); padding: 0 var(--space-1); color: var(--color-text-faint); font-size: var(--font-size-2xs); font-variant-numeric: tabular-nums; }
.ntv-seg::before,
.ntv-seg::after { content: ''; display: inline-block; width: 9px; height: 1px; background: var(--color-border); }

/* 分组卡片 */
.ntv-cards { padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-6); }
.ntv-group-head { display: flex; align-items: center; gap: var(--space-3); margin-bottom: var(--space-3); }
.ntv-group-head h3 { margin: 0; color: var(--color-text); font-size: var(--font-size-md); font-weight: var(--font-weight-semibold); }
.ntv-count { color: var(--color-text-muted); font-size: var(--font-size-xs); }
.ntv-card-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(205px, 1fr)); gap: var(--space-3); }
.ntv-node-card { min-width: 0; padding: var(--space-3) var(--space-4); border: 1px solid var(--color-border-subtle); border-radius: var(--radius-panel); background: var(--color-surface); color: var(--color-text); font: inherit; text-align: left; cursor: pointer; transition: border-color var(--transition-fast), background var(--transition-fast), box-shadow var(--transition-fast); }
.ntv-node-card:hover { border-color: var(--color-border-strong); box-shadow: var(--shadow-sm); }
.ntv-node-card:focus-visible { outline: 2px solid var(--color-accent-border); outline-offset: 1px; }
.ntv-node-card.selected { border-color: var(--color-accent-border); background: var(--color-accent-soft-subtle); box-shadow: 0 0 0 2px var(--color-accent-soft); }
.ntv-node-card-top { display: flex; align-items: center; gap: var(--space-2); margin-bottom: var(--space-2); }
.ntv-node-card-title { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--font-size-md); font-weight: var(--font-weight-semibold); }
.ntv-node-card-meta { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 3px var(--space-3); color: var(--color-text-muted); font-size: var(--font-size-xs); }
.ntv-node-card-meta b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--color-text-secondary); font-weight: var(--font-weight-medium); }
.ntv-group-empty { padding: var(--space-4); border: 1px dashed var(--color-border-subtle); border-radius: var(--radius-control); color: var(--color-text-muted); font-size: var(--font-size-xs); }

@media (max-width: 900px) {
  .ntv-card-grid { grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: var(--space-2); }
  .ntv-node-card { padding: var(--space-3); }
  .ntv-paths { padding: var(--space-2); gap: var(--space-2); }
  .ntv-path-card { padding: var(--space-3); }
  .ntv-cards { padding: var(--space-2); gap: var(--space-5); }
}
</style>
