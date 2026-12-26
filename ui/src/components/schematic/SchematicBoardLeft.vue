<script setup lang="ts">
/**
 * 原理图工作台左栏：
 * - A3 图纸（含四区模块预设）：图纸信息 + 元件目录（按类型分组）；
 * - 泳道（含网络优先）：网络检索 + 网络列表（点击高亮整条网络）。
 */
import { computed, ref } from 'vue'

import type { BoardModel, BoardView } from '../../ui/schematicBoard'
import type { BoardSelection } from '../../ui/schematicBoardPick'
import { selectedNodeKey } from '../../ui/schematicBoardPick'

const props = defineProps<{
  model: BoardModel
  view: BoardView
  selection: BoardSelection
  focusNet: string
}>()

const emit = defineEmits<{
  (e: 'pick-node', key: string): void
  (e: 'pick-wire', id: string): void
  (e: 'focus-net', id: string): void
}>()

const query = ref('')

const kindGroups = [
  { kind: 'fuse' as const, label: '电源 · 保护', icon: 'F' },
  { kind: 'connector' as const, label: '接插件', icon: 'C' },
  { kind: 'splice' as const, label: '并接点', icon: 'J' },
  { kind: 'ground' as const, label: '接地点', icon: 'G' }
]

const filteredNodes = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return props.model.nodes
  return props.model.nodes.filter((node) => {
    const pinText = node.rows.map((row) => `${row.pin} ${row.signal} ${row.desc}`).join(' ')
    return `${node.code} ${node.name} ${node.sub} ${node.detail} ${pinText}`.toLowerCase().includes(q)
  })
})
const groups = computed(() =>
  kindGroups
    .map((group) => ({ ...group, nodes: filteredNodes.value.filter((node) => node.kind === group.kind) }))
    .filter((group) => group.nodes.length > 0)
)

const filteredNets = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return props.model.nets
  return props.model.nets.filter((net) =>
    `${net.label} ${net.signals.join(' ')} ${net.wires.join(' ')}`.toLowerCase().includes(q)
  )
})

const counts = computed(() => {
  const by = (kind: string) => props.model.nodes.filter((node) => node.kind === kind).length
  return {
    fuse: by('fuse'),
    connector: by('connector'),
    splice: by('splice'),
    ground: by('ground'),
    wire: props.model.wires.length
  }
})

const currentNet = computed(() => props.model.nets.find((net) => net.id === props.focusNet) ?? null)
</script>

<template>
  <aside class="board-left">
    <div class="search-box">
      <input
        v-model="query"
        type="search"
        :placeholder="view === 'lanes' ? '搜网络 / 信号 / 线号…' : '搜元件 / 接插件 / 端子代号…'"
        aria-label="搜索原理图"
      />
    </div>

    <!-- 泳道 / 网络优先：网络列表 -->
    <template v-if="view === 'lanes'">
      <div class="section-title">
        <span>电气网络</span>
        <span class="badge">{{ filteredNets.length }} / {{ model.wires.length }} 线</span>
      </div>
      <div v-if="currentNet" class="net-current">
        <div class="net-current-head">
          <strong>{{ currentNet.label }}</strong>
          <button type="button" class="link-btn" @click="emit('focus-net', '')">取消高亮</button>
        </div>
        <p>{{ currentNet.wires.length }} 根导线 · {{ currentNet.nodes.length }} 个节点</p>
        <div class="chip-row">
          <button
            v-for="id in currentNet.wires"
            :key="id"
            type="button"
            class="wire-chip"
            :class="{ active: selection?.kind === 'wire' && selection.id === id }"
            @click="emit('pick-wire', id)"
          >{{ model.wires.find((w) => w.id === id)?.no || id }}</button>
        </div>
      </div>
      <ul class="net-list">
        <li
          v-for="net in filteredNets"
          :key="net.id"
          :class="{ active: focusNet === net.id }"
          @click="emit('focus-net', net.id)"
        >
          <span class="net-dot" />
          <div class="net-main">
            <strong>{{ net.label }}</strong>
            <small>{{ net.signals.slice(0, 3).join(' · ') || '未填端子代号' }}</small>
          </div>
          <span class="net-count">{{ net.wires.length }} 线</span>
        </li>
      </ul>
      <p v-if="filteredNets.length === 0" class="empty-hint">没有匹配的网络</p>
    </template>

    <!-- A3 图纸（含四区模块预设）：图纸信息 + 元件目录 -->
    <template v-else>
      <section class="sheet-card">
        <div class="sheet-card-title">{{ view === 'blocks' ? 'A3 图纸 · 四区模块' : 'A3 图纸' }}</div>
        <strong>{{ model.harnessCode }} {{ model.harnessName }}</strong>
        <dl class="sheet-meta">
          <dt>版式</dt><dd>{{ view === 'blocks' ? '四区模块预设 · 自动布局' : '标准横向 · 电气原理图' }}</dd>
          <dt>导线</dt><dd>{{ counts.wire }} 根</dd>
          <dt>元件</dt><dd>{{ model.nodes.length }} 个</dd>
        </dl>
        <div class="stat-row">
          <span>保险丝 {{ counts.fuse }}</span>
          <span>接插件 {{ counts.connector }}</span>
          <span>并接点 {{ counts.splice }}</span>
          <span>接地点 {{ counts.ground }}</span>
        </div>
      </section>

      <div class="section-title">
        <span>元件目录</span>
        <span class="badge">{{ filteredNodes.length }}</span>
      </div>
      <div class="catalog">
        <section v-for="group in groups" :key="group.kind" class="catalog-group">
          <h4>{{ group.label }} <span>{{ group.nodes.length }}</span></h4>
          <button
            v-for="node in group.nodes"
            :key="node.key"
            type="button"
            class="catalog-item"
            :class="{ active: selectedNodeKey(selection) === node.key }"
            @click="emit('pick-node', node.key)"
          >
            <span class="kind-dot" :class="node.kind">{{ group.icon }}</span>
            <span class="item-main">
              <strong>{{ node.code }}</strong>
              <small>{{ node.sub || node.name || node.detail || '—' }}</small>
            </span>
            <span v-if="node.kind === 'connector'" class="item-extra">{{ node.rows.filter((r) => r.pin).length }} 孔</span>
          </button>
        </section>
        <p v-if="groups.length === 0" class="empty-hint">没有匹配的元件</p>
      </div>
    </template>
  </aside>
</template>

<style scoped>
.board-left {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  border-right: 1px solid var(--border);
  background: var(--panel, var(--bg));
  overflow: hidden;
}
.search-box {
  padding: 10px 10px 8px;
  border-bottom: 1px solid var(--border);
  flex: 0 0 auto;
}
.search-box input {
  width: 100%;
  box-sizing: border-box;
  height: 30px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--color-surface-subtle, var(--bg));
  color: var(--text);
  font-size: var(--font-size-sm);
  outline: none;
}
.search-box input:focus {
  border-color: var(--accent);
}
.section-title {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 12px 6px;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-bold);
  color: var(--muted);
  letter-spacing: 0.04em;
  flex: 0 0 auto;
}
.badge {
  padding: 0 6px;
  border-radius: var(--radius-control);
  background: var(--color-chip-bg, var(--color-surface-muted));
  color: var(--muted);
  font-size: var(--font-size-2xs);
  line-height: 17px;
  font-family: var(--font-mono);
}
.sheet-card {
  margin: 10px 10px 0;
  padding: 10px 11px;
  border: 1px solid var(--border);
  border-radius: var(--radius-panel);
  background: var(--color-surface-subtle, var(--bg));
  flex: 0 0 auto;
}
.sheet-card-title {
  font-size: var(--font-size-2xs);
  color: var(--muted);
  margin-bottom: 4px;
  letter-spacing: 0.06em;
}
.sheet-card strong {
  display: block;
  font-size: var(--font-size-md);
  line-height: 1.35;
}
.sheet-meta {
  display: grid;
  grid-template-columns: 42px 1fr;
  gap: 3px 6px;
  margin: 8px 0 0;
  font-size: var(--font-size-xs);
}
.sheet-meta dt {
  color: var(--muted);
}
.sheet-meta dd {
  margin: 0;
}
.stat-row {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 8px;
  margin-top: 8px;
  padding-top: 7px;
  border-top: 1px dashed var(--border);
  font-size: var(--font-size-xs);
  color: var(--muted);
}
.catalog {
  flex: 1 1 auto;
  overflow: auto;
  padding: 0 8px 12px;
}
.catalog-group h4 {
  display: flex;
  justify-content: space-between;
  margin: 8px 4px 4px;
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  color: var(--muted);
}
.catalog-group h4 span {
  font-family: var(--font-mono);
  font-weight: var(--font-weight-normal);
}
.catalog-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 6px 7px;
  margin-bottom: 3px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  background: transparent;
  color: var(--text);
  text-align: left;
  cursor: pointer;
  font: inherit;
}
.catalog-item:hover {
  background: var(--color-row-hover, rgba(127, 155, 224, 0.08));
}
.catalog-item.active {
  background: var(--color-accent-soft, rgba(74, 105, 189, 0.12));
  border-color: var(--color-accent-border, var(--accent));
}
.kind-dot {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 20px;
  height: 20px;
  border-radius: var(--radius-control);
  font-size: var(--font-size-2xs);
  font-weight: var(--font-weight-bold);
  font-family: var(--font-mono);
  background: var(--color-chip-bg, var(--color-surface-muted));
  color: var(--muted);
  flex: 0 0 auto;
}
.kind-dot.fuse {
  color: var(--color-warning, #b26a00);
  background: var(--color-warning-soft, rgba(178, 106, 0, 0.15));
}
.kind-dot.connector {
  color: var(--accent, #4a69bd);
  background: var(--color-accent-soft, rgba(74, 105, 189, 0.14));
}
.kind-dot.splice {
  color: var(--color-spec-attention, #6a4bb0);
  background: color-mix(in srgb, var(--color-spec-attention, #6a4bb0) 16%, transparent);
}
.kind-dot.ground {
  color: var(--color-success, #1f7a3d);
  background: var(--color-success-soft, rgba(31, 122, 61, 0.14));
}
.item-main {
  min-width: 0;
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.item-main strong {
  font-size: var(--font-size-sm);
  font-family: var(--font-mono);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.item-main small {
  font-size: var(--font-size-2xs);
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.item-extra {
  font-size: var(--font-size-2xs);
  color: var(--muted);
  flex: 0 0 auto;
}
.net-list {
  list-style: none;
  margin: 0;
  padding: 0 8px 12px;
  flex: 1 1 auto;
  overflow: auto;
}
.net-list li {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 8px;
  margin-bottom: 4px;
  border: 1px solid transparent;
  border-radius: var(--radius-control);
  cursor: pointer;
}
.net-list li:hover {
  background: var(--color-row-hover, rgba(127, 155, 224, 0.08));
}
.net-list li.active {
  background: var(--color-accent-soft, rgba(74, 105, 189, 0.12));
  border-color: var(--color-accent-border, var(--accent));
}
.net-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--accent, #4a69bd);
  flex: 0 0 auto;
}
.net-main {
  flex: 1 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 1px;
}
.net-main strong {
  font-size: var(--font-size-sm);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.net-main small {
  font-size: var(--font-size-2xs);
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.net-count {
  font-size: var(--font-size-2xs);
  color: var(--muted);
  font-family: var(--font-mono);
  flex: 0 0 auto;
}
.net-current {
  margin: 0 10px 8px;
  padding: 9px 10px;
  border: 1px solid var(--color-accent-border, var(--accent));
  border-radius: var(--radius-control);
  background: var(--accent-soft, rgba(74, 105, 189, 0.1));
  flex: 0 0 auto;
}
.net-current-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}
.net-current-head strong {
  font-size: var(--font-size-sm);
}
.net-current p {
  margin: 3px 0 6px;
  font-size: var(--font-size-xs);
  color: var(--muted);
}
.link-btn {
  border: 0;
  padding: 0;
  background: transparent;
  color: var(--accent);
  font-size: var(--font-size-xs);
  cursor: pointer;
}
.chip-row {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  max-height: 96px;
  overflow: auto;
}
.wire-chip {
  padding: 2px 6px;
  border: 1px solid var(--border);
  border-radius: var(--radius-control);
  background: var(--panel);
  color: var(--text);
  font-size: 9.5px;
  font-family: var(--font-mono);
  cursor: pointer;
}
.wire-chip.active,
.wire-chip:hover {
  border-color: var(--accent);
  color: var(--accent);
}
.empty-hint {
  margin: 4px 12px;
  font-size: var(--font-size-xs);
  color: var(--muted);
}
</style>