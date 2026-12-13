<script setup lang="ts">
/**
 * 走向的属性面板：选中节点 → 改类型 / 接插件 / 名称 / 上级；选中分支段 → 改长度。
 *
 * 只有「一个东西的属性」，没有「整张图的属性」：走向的可调参数全在节点和边上，
 * 图本身没有样式可调（`docs/harness-model.md` §8 第 6 条）。
 *
 * 长度和来源的关系和导线表一致：**填了长度就必须选来源**（实测 / 计算 / 估算），
 * 不填来源的数是猜的，图纸上不能出现猜的数。
 */
import { computed } from 'vue'
import { Delete, Plus } from '@element-plus/icons-vue'

import type { ConnectorRow, TreeNodeRow, TreeSegmentRow } from '../../api/harness'
import { LENGTH_SOURCES } from '../../ui/harnessWire'
import {
  TREE_KINDS,
  attachIssue,
  branchLabels,
  childrenOf,
  displayName,
  parentOf,
  segmentNumbers
} from '../../ui/harnessTree'

const props = defineProps<{
  nodes: TreeNodeRow[]
  segments: TreeSegmentRow[]
  connectors: ConnectorRow[]
  /** 选中的节点 / 分支段 id。 */
  selectedId: string
  /** 选中的是边还是点（同一个 id 不会重，但类型不一样）。 */
  selectedKind: 'node' | 'edge' | ''
}>()

const emit = defineEmits<{
  patchNode: [patch: Partial<Pick<TreeNodeRow, 'kind' | 'connector' | 'name' | 'coord'>>]
  patchSegment: [payload: { lengthMm: number | null; lengthSrc: string }]
  moveTo: [parentId: string]
  unparent: []
  remove: []
  /** 删掉一条分支段 = 把它的终点断成起点（节点本身还在）。 */
  removeEdge: [to: string]
  addChild: [kind: string]
}>()

const node = computed(() =>
  props.selectedKind === 'node' ? props.nodes.find((item) => item.id === props.selectedId) : undefined
)
const edge = computed(() =>
  props.selectedKind === 'edge'
    ? props.segments.find((item) => item.id === props.selectedId)
    : undefined
)

/** 当前节点的上级（没选上级 = 根）。 */
const parent = computed(() =>
  node.value ? parentOf(props.segments, node.value.id) ?? '' : ''
)

const kids = computed(() => (node.value ? childrenOf(props.segments, node.value.id) : []))

/** 能当上级的节点：挂过去不会成环的那些（和拖拽同一套判断）。 */
const parentOptions = computed(() => {
  const current = node.value
  if (!current) return []
  return props.nodes
    .filter((item) => item.id && item.id !== current.id)
    .filter((item) => attachIssue(props.nodes, props.segments, current.id, item.id) === null)
    .map((item) => ({
      value: item.id,
      label: nameOf(item.id)
    }))
})

/** 名字、段号都是派生的，与画板同一份（`branchLabels` / `segmentNumbers`）。 */
const labels = computed(() => branchLabels(props.nodes, props.segments))
const numbers = computed(() => segmentNumbers(props.nodes, props.segments))

function nameOf(id: string): string {
  const found = props.nodes.find((item) => item.id === id)
  if (!found) return id
  return displayName(found, props.connectors, labels.value)
}

/**
 * 这台接插件现在挂在哪个节点上（没挂 = null）。
 *
 * 下拉里必须把它置灰：一台接插件在走向里只有一个位置，两个节点选同一台，画板会照画
 * 两台同名的 CN2，导线却只能算到其中一台 —— 断面从那里开始错，图上还看不出来。
 * 只拦 UI 是不够的（后端也要拦），但先把最容易犯的那一下挡住。
 */
function holderOf(connectorId: string): TreeNodeRow | null {
  if (connectorId === '') return null
  return (
    props.nodes.find(
      (item) => item.id && item.kind === '接插件' && item.connector === connectorId
    ) ?? null
  )
}

/** 下拉文案：已挂在别处的，直接在标签上写清楚挂在谁那儿，别只置灰让人猜原因。 */
function connectorLabel(item: ConnectorRow): string {
  const base = item.code ? `${item.code} · ${item.model}` : item.model
  const holder = holderOf(item.id)
  if (holder === null || holder.id === node.value?.id) return base
  return `${base}（已挂在「${holder.name || holder.connector || holder.id}」）`
}

/** 长度按毫米填、按毫米存（内部全公制），界面上给个「≈ 米」的换算。 */
function lengthMm(): number | null {
  return edge.value?.lengthMm ?? null
}

function onLength(value: number | null): void {
  emit('patchSegment', {
    lengthMm: value === null || Number.isNaN(value) ? null : Math.round(value),
    lengthSrc: edge.value?.lengthSrc ?? ''
  })
}

function onSource(value: string): void {
  emit('patchSegment', { lengthMm: lengthMm(), lengthSrc: value })
}

function metersText(): string {
  const mm = lengthMm()
  if (mm === null) return '还没量'
  return `≈ ${(mm / 1000).toFixed(2)} m`
}
</script>

<template>
  <div class="inspector">
    <div v-if="node" class="body">
      <div class="title">节点</div>
      <label class="row">
        <span>名称</span>
        <el-input
          size="small"
          :model-value="node.name"
          placeholder="备注（留空就显示接插件编号）"
          @update:model-value="(value: string) => emit('patchNode', { name: value })"
        />
      </label>
      <label class="row">
        <span>类型</span>
        <el-select
          size="small"
          :model-value="node.kind"
          @update:model-value="(value: string) => emit('patchNode', { kind: value })"
        >
          <el-option v-for="kind in TREE_KINDS" :key="kind" :label="kind" :value="kind" />
        </el-select>
      </label>
      <label v-if="node.kind === '接插件'" class="row">
        <span>接插件</span>
        <el-select
          size="small"
          filterable
          :model-value="node.connector"
          placeholder="选这条线束里的接插件"
          @update:model-value="(value: string) => emit('patchNode', { connector: value })"
        >
          <el-option
            v-for="item in connectors"
            :key="item.id"
            :label="connectorLabel(item)"
            :value="item.id"
            :disabled="holderOf(item.id) !== null && holderOf(item.id)?.id !== node.id"
          />
        </el-select>
      </label>
      <label class="row">
        <span>上级</span>
        <el-select
          size="small"
          :model-value="parent"
          placeholder="（无：它是起点）"
          @update:model-value="(value: string) => (value ? emit('moveTo', value) : emit('unparent'))"
        >
          <el-option label="（无：它是起点）" value="" />
          <el-option
            v-for="option in parentOptions"
            :key="option.value"
            :label="option.label"
            :value="option.value"
          />
        </el-select>
      </label>
      <div class="hint">
        {{ kids.length ? `下面挂着 ${kids.length} 个节点` : '没有下级' }}；挪节点也可以直接拖。
      </div>
      <div class="actions">
        <el-button size="small" :icon="Plus" @click="emit('addChild', '分支点')">
          加下级
        </el-button>
        <el-button size="small" :icon="Delete" type="danger" plain @click="emit('remove')">
          删除
        </el-button>
      </div>
    </div>

    <div v-else-if="edge" class="body">
      <div class="title">分支段 <span class="seg-no">{{ numbers.get(edge.id) ?? '' }}</span></div>
      <div class="pair">
        <span>{{ nameOf(edge.from) }}</span>
        <span class="arrow">→</span>
        <span>{{ nameOf(edge.to) }}</span>
      </div>
      <label class="row">
        <span>长度</span>
        <el-input-number
          size="small"
          :model-value="edge.lengthMm"
          :min="0"
          :step="10"
          :controls="false"
          placeholder="mm"
          @update:model-value="onLength"
        />
      </label>
      <label class="row">
        <span>来源</span>
        <el-select
          size="small"
          :model-value="edge.lengthSrc"
          :disabled="edge.lengthMm === null"
          placeholder="实测 / 计算 / 估算"
          @update:model-value="onSource"
        >
          <el-option v-for="item in LENGTH_SOURCES" :key="item" :label="item" :value="item" />
        </el-select>
      </label>
      <div class="hint">
        {{ metersText() }}。填了长度就必须选来源：不写来源的数是猜的，图纸上不能出现猜的数。
      </div>
      <div class="actions">
        <el-button
          size="small"
          :icon="Delete"
          type="danger"
          plain
          @click="emit('removeEdge', edge.to)"
        >
          删掉这条分支段
        </el-button>
      </div>
    </div>

    <div v-else class="body empty">
      <div class="title">没选中</div>
      <p>点一个盒子改它的属性；点一条连线改长度。</p>
      <p class="hint">拖动盒子 = 把它挂到另一个盒子下面（拖错就按撤销）。</p>
    </div>
  </div>
</template>

<style scoped>
.inspector {
  width: 268px;
  flex: none;
  height: 100%;
  min-height: 0;
  overflow: auto;
  /* 右侧属性面板：一条左竖线，不套卡片 —— 画布和它本来就是同一块工作区 */
  border-left: 1px solid var(--border);
  background: var(--panel);
  padding: 10px 12px 14px;
}

.title {
  font-size: 12px;
  font-weight: 600;
  color: var(--text);
  margin-bottom: 8px;
}

/* 段号是派生的（不落数据），用等宽字摆明它是「编号」不是名字的一部分 */
.seg-no {
  margin-left: 4px;
  font-family: var(--mono);
  font-weight: 500;
  color: var(--muted);
}

.row {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 8px;
  font-size: 12px;
}

.row > span {
  width: 48px;
  flex: none;
  color: var(--muted);
}

.row :deep(.el-select),
.row :deep(.el-input),
.row :deep(.el-input-number) {
  flex: 1;
  min-width: 0;
}

.pair {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  margin-bottom: 10px;
  color: var(--text);
  word-break: break-all;
}

.arrow {
  color: var(--muted);
}

.hint {
  font-size: 11px;
  line-height: 1.7;
  color: var(--hint-text);
  margin-bottom: 8px;
}

.actions {
  display: flex;
  gap: 6px;
  margin-top: 4px;
}

.empty p {
  margin: 0 0 6px;
  font-size: 12px;
  color: var(--muted);
}
</style>
