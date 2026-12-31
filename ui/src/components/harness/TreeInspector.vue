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
  SEG_DIRS,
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
  /** 只开放这些节点类型；不传 = `TREE_KINDS` 全部（走向页）。节点模块排除接插件。 */
  allowedKinds?: string[]
  /** 节点属性区的说明文案；不传沿用走向页的拖拽提示。 */
  hint?: string
}>()

const emit = defineEmits<{
  patchNode: [patch: Partial<Pick<TreeNodeRow, 'kind' | 'connector' | 'name' | 'remark' | 'coord'>>]
  patchSegment: [payload: { lengthMm: number | null; lengthSrc: string; dir?: string }]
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

/** 下级写成一行：图上认名字，别在这里又抛一串 id。 */
const kidsText = computed(() =>
  kids.value.length ? kids.value.map((id) => nameOf(id)).join('，') : '没有下级'
)

const isConnectorNode = computed(() => node.value?.kind === '接插件')

const kindOptions = computed(() => {
  if (isConnectorNode.value) return ['接插件']
  const base =
    props.allowedKinds && props.allowedKinds.length
      ? TREE_KINDS.filter((kind) => props.allowedKinds!.includes(kind))
      : TREE_KINDS
  // 接插件节点由线束清单统一生成，不在走向里新建/改成接插件节点。
  return base.filter((kind) => kind !== '接插件')
})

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

/** 方向：空 = 自动（上下交替），上 / 下 / 右 由人指定。 */
function onDir(value: string): void {
  emit('patchSegment', {
    lengthMm: lengthMm(),
    lengthSrc: edge.value?.lengthSrc ?? '',
    dir: value
  })
}

const DIR_LABEL: Record<string, string> = {
  '': '自动（上下交替）',
  上: '上：吊在父节点上方',
  下: '下：吊在父节点下方',
  右: '右：从父节点往前接'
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
      <div class="ihead">
        <b>{{ nameOf(node.id) }}</b>
        <span class="kind">{{ node.kind }}</span>
        <span class="sp" />
        <span class="iid">{{ node.id }}</span>
      </div>

      <div class="grid">
        <label class="field">
          <span>{{ node.kind === '分支点' ? '名称（图上字母）' : '名称' }}</span>
          <div class="ctl">
            <el-input
              size="small"
              :model-value="node.name"
              :placeholder="node.kind === '分支点' ? '如 分支点 A（留空自动发字母）' : '备注（留空就显示接插件编号）'"
              @update:model-value="(value: string) => emit('patchNode', { name: value })"
            />
          </div>
        </label>
        <label v-if="node.kind === '分支点'" class="field wide">
          <span>备注</span>
          <div class="ctl">
            <el-input
              size="small"
              :model-value="node.remark ?? ''"
              placeholder="图上显示的备注，可留空"
              @update:model-value="(value: string) => emit('patchNode', { remark: value })"
            />
          </div>
        </label>
        <label class="field">
          <span>类型</span>
          <div class="ctl">
            <el-select
              size="small"
              :model-value="node.kind"
              :disabled="isConnectorNode"
              @update:model-value="(value: string) => emit('patchNode', { kind: value })"
            >
              <el-option v-for="kind in kindOptions" :key="kind" :label="kind" :value="kind" />
            </el-select>
          </div>
        </label>

        <label v-if="node.kind === '接插件'" class="field wide">
          <span>接插件</span>
          <div class="ctl">
            <el-select
              size="small"
              filterable
              :disabled="isConnectorNode"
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
          </div>
        </label>

        <label class="field">
          <span>上级</span>
          <div class="ctl">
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
          </div>
        </label>
        <label class="field">
          <span>下级</span>
          <div class="ctl">
            <el-input size="small" :model-value="kidsText" readonly />
          </div>
        </label>
      </div>

      <div class="ihint">
        <template v-if="isConnectorNode">
          接插件节点由线束清单统一维护：接插件的增删、型号与孔位在线束清单里操作；这里只调整它在走向中的位置与上下级。
        </template>
        <template v-else>
          {{ hint ?? '把它的标记拖到另一个节点上＝改挂接，也可以直接改上级；拖错了按 Ctrl+Z。' }}
        </template>
      </div>
      <div class="iactions">
        <el-button size="small" :icon="Plus" @click="emit('addChild', '分支点')">
          加下级
        </el-button>
        <el-button
          v-if="!isConnectorNode"
          size="small"
          :icon="Delete"
          type="danger"
          plain
          @click="emit('remove')"
        >
          删除
        </el-button>
      </div>
    </div>

    <div v-else-if="edge" class="body">
      <div class="ihead">
        <b>分支段</b>
        <span v-if="numbers.get(edge.id)" class="kind">{{ numbers.get(edge.id) }}</span>
        <span class="sp" />
        <span class="iid">{{ edge.id }}</span>
      </div>

      <div class="pair">
        <span>{{ nameOf(edge.from) }}</span>
        <span class="arrow">→</span>
        <span>{{ nameOf(edge.to) }}</span>
        <span class="len">{{ metersText() }}</span>
      </div>

      <div class="grid">
        <label class="field">
          <span>长度</span>
          <div class="ctl">
            <el-input-number
              size="small"
              :model-value="edge.lengthMm"
              :min="0"
              :step="10"
              :controls="false"
              placeholder="mm"
              @update:model-value="onLength"
            />
          </div>
        </label>
        <label class="field">
          <span>来源</span>
          <div class="ctl">
            <el-select
              size="small"
              :model-value="edge.lengthSrc"
              :disabled="edge.lengthMm === null"
              placeholder="实测 / 计算 / 估算"
              @update:model-value="onSource"
            >
              <el-option v-for="item in LENGTH_SOURCES" :key="item" :label="item" :value="item" />
            </el-select>
          </div>
        </label>
        <label class="field wide">
          <span>方向</span>
          <div class="ctl">
            <el-select size="small" :model-value="edge.dir ?? ''" @update:model-value="onDir">
              <el-option
                v-for="item in SEG_DIRS"
                :key="item"
                :label="DIR_LABEL[item]"
                :value="item"
              />
            </el-select>
          </div>
        </label>
      </div>

      <div class="ihint">
        填了长度就必须选来源：不写来源的数是猜的，图纸上不能出现猜的数。
        主干的横轴按段长等比 —— 把 1400 改成 2200，图上这一段会立刻变长。<br />
        方向决定这一支往哪边走：<b>上 / 下</b> 就是图纸上吊在主干哪一侧，<b>右</b> 是继续往前接；
        留空仍按「上、下交替」。图纸只认这三个方向，向左会压回已画区域，所以不提供。
      </div>
      <div class="iactions">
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
      <div class="iempty">
        点一个标记改属性，点一条线改长度。<em>拖标记 = 挂到别的节点下面。</em><br />
        空白处点一下取消选中；滚轮缩放，拖空白平移。
      </div>
    </div>
  </div>
</template>

<style scoped>
/* 检查器横跨抽屉**全宽**：以前是 268px 的一条窄栏，右边一片空，两个字段挤一行又放不下 */
.inspector {
  width: 100%;
  height: 100%;
  min-height: 0;
  overflow: auto;
  background: var(--panel);
  padding: 10px 12px 12px;
}

.ihead {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
}

.ihead b {
  font-size: var(--font-size-sm);
}

.kind {
  font-size: var(--font-size-2xs);
  color: var(--accent-deep);
  background: var(--accent-soft);
  border-radius: var(--radius-micro);
  padding: 1px 5px;
}

.sp {
  flex: 1;
}

.iid {
  font: 10.5px/1 var(--mono);
  color: var(--hint-text);
}

.grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px 14px;
}

.field {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  font-size: var(--font-size-sm);
}

.field > span {
  flex: 0 0 52px;
  color: var(--muted);
  font-size: var(--font-size-sm);
}

.field .ctl {
  flex: 1;
  min-width: 0;
  display: flex;
}

.field .ctl :deep(.el-select),
.field .ctl :deep(.el-input),
.field .ctl :deep(.el-input-number) {
  width: 100%;
  min-width: 0;
}

.field.wide {
  grid-column: 1 / -1;
}

.ihint {
  margin-top: 9px;
  font-size: var(--font-size-xs);
  line-height: 1.8;
  color: var(--hint-text);
}

.iactions {
  display: flex;
  gap: 6px;
  margin-top: 9px;
}

.iempty {
  padding: 10px 2px;
  font-size: var(--font-size-sm);
  line-height: 1.95;
  color: var(--muted);
}

.iempty em {
  font-style: normal;
  color: var(--hint-text);
}

.pair {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 0 0 10px;
  padding: 6px 10px;
  font-size: var(--font-size-md);
  background: var(--accent-soft);
  border-radius: var(--radius-control);
  overflow: hidden;
}

.pair .arrow {
  flex: none;
  color: var(--accent-deep);
}

.pair .len {
  margin-left: auto;
  flex: none;
  font: 11px/1 var(--mono);
  color: var(--accent-deep);
}
</style>
