<script setup lang="ts">
/**
 * 导线表里的一行（11 个格子）。
 *
 * 单独拆出来的唯一理由：**并接点那几根要和普通行长得一样**，但排在表的另一段。
 * 同一套格子写两遍，改一处漏一处，表里就会有两种宽度、两种占位符。
 *
 * 行内改的是父给的那份 `wire`（保存单位是整张表），这里不持副本。
 */
import { computed } from 'vue'
import type { WireGroupRow, WireRow } from '../../api/harness'
import {
  LENGTH_SOURCES,
  WIRE_COLORS,
  endpointFromPath,
  endpointLabel,
  endpointOf,
  endpointPath,
  lengthText,
  parseLengthMm,
  splitEndpoint,
  wireColorLabel,
  type EndpointNode,
  type EndpointOption,
  type WireIssueField,
  type WireRowIssue
} from '../../ui/harnessWire'
import { groupTitle } from '../../ui/harnessGroup'
import { wireColorHex } from '../../ui/domainColors'
import {
  applyWireLength,
  canApplyWireLength,
  isWireLengthStale,
  type WireLengthEstimate
} from '../../ui/harnessWireLength'
import Mm2Input from '../common/Mm2Input.vue'
import DraftInput from '../common/DraftInput.vue'

const props = defineProps<{
  wire: WireRow
  /** 在父表里的下标（删除按它删）。 */
  index: number
  /** 端点值 → 可读文字（失效端点也要说清）。 */
  options: EndpointOption[]
  /**
   * 端点选择的二级菜单（接插件 → 孔），**由父表算一次、整表共用**。
   *
   * 以前每行自己 `v-for` 一遍 `<el-option>`：195 行 × 2 个下拉 × 216 个选项，一进这一页
   * 就现挂 8 万个节点，卡好几秒 —— 那是那几秒的全部来头。后来换虚拟列表解决了卡，
   * 但两百多条仍然平铺在一个下拉里，找一个孔要滚很久。现在是两级：先点接插件，
   * 再点它的孔，第二列永远只有几个。
   */
  treeOptions: EndpointNode[]
  wireGroups: WireGroupRow[]
  /** 端点有一头落在并接点上：线号前有 ◇，格子里悬停能看说明。 */
  join?: boolean
  /** 这一根线的问题清单（父表按行传下来）：错在哪一格就标哪一格。 */
  issues?: WireRowIssue[]
  /** 按走向树算出的路径 / 建议长度；父表整表算一次后按行传下来。 */
  estimate?: WireLengthEstimate
}>()

const emit = defineEmits<{
  (e: 'dirty'): void
  (e: 'remove', index: number): void
  (e: 'checkpoint'): void
}>()

/**
 * 选端点：一个端点只有一个落点 —— 选了并接点就把接插件 / 孔清掉，反之亦然。
 * 两个都留着，后端会判成「同时指了两处」（那是数据坏了，不是「两个都连」）。
 */
function setSide(side: 'from' | 'to', value: string): void {
  const parts = splitEndpoint(String(value ?? ''))
  if (side === 'from') {
    props.wire.fromConnector = parts.connector
    props.wire.fromPin = parts.pin
    props.wire.fromNode = parts.node
  } else {
    props.wire.toConnector = parts.connector
    props.wire.toPin = parts.pin
    props.wire.toNode = parts.node
  }
  emit('dirty')
}

function valueOf(side: 'from' | 'to'): string {
  return endpointOf(props.wire, side)
}

/** 二级菜单的展开位置：`['c-0001','3']`；没选（或值坏了）给空数组。 */
function pathOf(side: 'from' | 'to'): string[] {
  return endpointPath(valueOf(side))
}

/**
 * 二级菜单选完：把两级路径拼回端点值，再走同一套「选了一边就清另一边」。
 *
 * 清空（clearable）时 Element Plus 给 `null` 或 `[]` —— 两种都要落成空串，
 * 不能落成 `'undefined|undefined'` 那种既不是空、也不是孔的值。
 */
function setSidePath(side: 'from' | 'to', value: unknown): void {
  const path = Array.isArray(value) ? value.map((item) => String(item ?? '')) : []
  setSide(side, endpointFromPath(path))
}

function labelOf(value: string): string {
  return endpointLabel(value, props.options)
}

/** 线组：存的是组 id（组号可改，id 不改）；清空 = 未分组。 */
function onGroup(value: string): void {
  props.wire.group = String(value ?? '')
  emit('dirty')
}

/** 长度：照旧落在整数毫米上；打了一半的非法字先别把原值清掉（草稿由输入框留）。 */
function onLength(value: string): void {
  const raw = String(value ?? '').trim()
  if (!raw) {
    props.wire.lengthMm = null
  } else {
    const mm = parseLengthMm(raw)
    if (mm !== null) props.wire.lengthMm = mm
  }
  emit('dirty')
}

/** 线组的全名，给单元格 `title` 用：列宽有限，悬停要能看到完整组名。 */
function groupName(id: string): string {
  const item = props.wireGroups.find((row) => row.id === id)
  return item ? groupTitle(item) : ''
}

/** 颜色 → 色点；统一走设置里的导线颜色，自定义颜色认不出给中性灰。 */
function swatch(name: string): string {
  return wireColorHex(name) || 'var(--sep-text)'
}

/** 颜色 / 长度来源的选项：模块级常量，195 行共用一份（每行现造一份就是白扔节点）。 */
const COLOR_OPTIONS = WIRE_COLORS.map((color) => ({ value: color, label: wireColorLabel(color) }))
const SOURCE_OPTIONS = LENGTH_SOURCES.map((source) => ({ value: source, label: source }))

/** 线组下拉的选项。选项里不再写第二个小字（虚拟下拉只有一条 label），全名仍挂在单元格 `title` 上。 */
const groupOptions = computed(() => props.wireGroups.map((item) => ({ value: item.id, label: groupTitle(item) })))

const rowIssues = computed<WireRowIssue[]>(() => props.issues ?? [])
const badCount = computed(() => rowIssues.value.filter((item) => item.level === 'bad').length)
const hasBad = computed(() => badCount.value > 0)

function issuesOf(field: WireIssueField): WireRowIssue[] {
  return rowIssues.value.filter((item) => item.field === field || (item.field === 'both' && (field === 'from' || field === 'to')))
}

function cellClass(field: WireIssueField): Record<string, boolean> {
  const list = issuesOf(field)
  return {
    'cell-bad': list.some((item) => item.level === 'bad'),
    'cell-warn': list.length > 0 && list.every((item) => item.level === 'warn')
  }
}

function cellTitle(field: WireIssueField, base = ''): string | undefined {
  const texts = issuesOf(field).map((item) => item.text)
  if (base) texts.push(base)
  return texts.length > 0 ? texts.join('；') : undefined
}

/** 线号格：◇ 说明 + 线号重复问题一起放悬停里。 */
const noTitle = computed(() => {
  const texts: string[] = []
  if (props.join) texts.push('线号前的 ◇ 表示这根线有一端接在并接点上（另一端是接插件孔位），不是孔位端点')
  texts.push(...issuesOf('no').map((item) => item.text))
  return texts.length > 0 ? texts.join('；') : undefined
})

const flagTitle = computed(() => rowIssues.value.map((item) => item.text).join('；'))
const flagCount = computed(() => rowIssues.value.length)

/** 走向建议：已经与当前「计算」长度一致、已过期、可覆盖、被锁定，分别给出不同提示。 */
const est = computed(() => props.estimate ?? null)
const estStale = computed(() => (est.value ? isWireLengthStale(props.wire, est.value) : false))
const estApplicable = computed(() => (est.value ? canApplyWireLength(props.wire, est.value) : false))
const estMatches = computed(() => {
  const item = est.value
  if (!item || item.status !== 'ok' || item.suggestedMm === null) return false
  const src = (props.wire.lengthSrc ?? '').trim()
  return src === '计算' && props.wire.lengthMm === item.suggestedMm
})
const estLockLabel = computed(() => {
  const src = (props.wire.lengthSrc ?? '').trim()
  if (src === '实测' || src === '估算') return src
  if (src === '' && props.wire.lengthMm !== null && props.wire.lengthMm !== undefined) return '手填'
  return src || '未标来源'
})
const estShort = computed(() => {
  const item = est.value
  if (!item) return ''
  if (item.status === 'incomplete') return `缺 ${item.missingSegIds.length} 段`
  if (item.status === 'unmapped') return '端点未挂树'
  if (item.status === 'same-node') return '同节点'
  if (item.status === 'no-route') return '无路径'
  if (item.status === 'missing-tree') return '无走向树'
  return ''
})
const estTitle = computed(() => {
  const item = est.value
  if (!item) return ''
  if (item.status === 'ok' && item.suggestedMm !== null) {
    const base = `走向路径 ${item.pathMm} mm` +
      (item.allowanceMm > 0 ? ` + 余量 ${item.allowanceMm} mm` : '') +
      ` = 建议 ${item.suggestedMm} mm`
    if (estStale.value) return `${base}；当前「计算」长度 ${props.wire.lengthMm} mm 已过期，可点更新`
    if (estMatches.value) return `${base}；当前「计算」长度已一致`
    if (estApplicable.value) return `${base}；点「采用」写入长度并记为「计算」`
    return `${base}；当前来源「${estLockLabel.value}」不自动覆盖`
  }
  if (item.status === 'incomplete') {
    return `走向路径不完整：缺长度的段 ${item.missingSegIds.join('、')}；不拿 0 代替，先到节点页补段长`
  }
  if (item.status === 'unmapped') return '端点没有挂到走向树（搭铁点、器件端口、保险丝端子或尚未定位的并接点）'
  if (item.status === 'same-node') return '起点和终点落在走向树的同一个节点（同一接插件内跳线或并接点就在该节点），走向路径长度为 0，无法按路径建议'
  if (item.status === 'no-route') return '两个端点在走向树上找不到连通路径'
  return '当前线束还没有走向树，先到节点页建立走向'
})

/** 采用建议长度：先记撤销点，再改本行的长度与来源。 */
function adoptEstimate(): void {
  const item = est.value
  if (!item || !canApplyWireLength(props.wire, item)) return
  emit('checkpoint')
  if (!applyWireLength(props.wire, item)) return
  emit('dirty')
}
</script>

<template>
  <tr class="wire-row" :class="{ 'row-bad': hasBad }">
    <td
      class="c-no"
      :class="cellClass('no')"
      :title="noTitle"
    >
      <el-input
        v-model="wire.no"
        size="small"
        placeholder="自动编号"
        @focus="emit('checkpoint')"
        @update:model-value="emit('dirty')"
      />
    </td>
    <td class="c-end" :class="cellClass('from')" :title="cellTitle('from', labelOf(valueOf('from')))">
      <el-cascader
        :model-value="pathOf('from')"
        :options="treeOptions"
        :props="{ expandTrigger: 'click' }"
        size="small"
        filterable
        clearable
        :show-all-levels="false"
        separator=" · "
        :placeholder="labelOf(valueOf('from')) || '选起点'"
        @update:model-value="(value: unknown) => setSidePath('from', value)"
      />
    </td>
    <td class="c-end" :class="cellClass('to')" :title="cellTitle('to', labelOf(valueOf('to')))">
      <el-cascader
        :model-value="pathOf('to')"
        :options="treeOptions"
        :props="{ expandTrigger: 'click' }"
        size="small"
        filterable
        clearable
        :show-all-levels="false"
        separator=" · "
        :placeholder="labelOf(valueOf('to')) || '选终点'"
        @update:model-value="(value: unknown) => setSidePath('to', value)"
      />
    </td>
    <td class="c-num2 num" :class="cellClass('wire')" :title="cellTitle('wire', '线径（截面积，mm²）')">
      <Mm2Input
        :model-value="wire.wire"
        @update:model-value="(value: number | null) => {
          wire.wire = value
        }"
        @dirty="emit('dirty')"
        @checkpoint="emit('checkpoint')"
      />
    </td>
    <td class="c-color">
      <span class="sw-cell">
        <span class="sw" :style="{ background: swatch(wire.color) }" />
        <el-select-v2
          v-model="wire.color"
          :options="COLOR_OPTIONS"
          size="small"
          filterable
          allow-create
          clearable
          default-first-option
          placeholder="黑"
          @update:model-value="emit('dirty')"
        />
      </span>
    </td>
    <td class="c-c2">
      <span class="sw-cell">
        <span v-if="wire.color2" class="sw" :style="{ background: swatch(wire.color2) }" />
        <el-select-v2
          v-model="wire.color2"
          :options="COLOR_OPTIONS"
          size="small"
          filterable
          allow-create
          clearable
          default-first-option
          placeholder="单色"
          @update:model-value="emit('dirty')"
        />
      </span>
    </td>
    <td class="c-num2 num" :class="cellClass('length')" :title="cellTitle('length', '长度（mm）')">
      <DraftInput
        :model-value="lengthText(wire.lengthMm)"
        size="small"
        placeholder="1200"
        @focus="emit('checkpoint')"
        @update:model-value="onLength"
      />
    </td>
    <td class="c-src" :class="cellClass('lengthSrc')" :title="cellTitle('lengthSrc', '长度来源：实测 / 计算 / 估算')">
      <el-select-v2
        :model-value="wire.lengthSrc"
        :options="SOURCE_OPTIONS"
        size="small"
        clearable
        placeholder="必填"
        @update:model-value="(value: unknown) => {
          wire.lengthSrc = String(value ?? '')
          emit('dirty')
        }"
      />
    </td>
    <td class="c-length-est" :title="estTitle">
      <div v-if="est" class="len-est">
        <template v-if="est.status === 'ok' && est.suggestedMm !== null">
          <span class="est-num">{{ est.suggestedMm }}</span>
          <span v-if="estStale" class="est-badge stale">已过期</span>
          <span v-else-if="estMatches" class="est-badge ok">已一致</span>
          <span v-else-if="!estApplicable" class="est-badge lock">{{ estLockLabel }}</span>
          <button
            v-if="estApplicable"
            type="button"
            class="est-btn"
            :title="estStale ? '用当前走向建议值更新这根线的「计算」长度' : '采用走向建议值并记为「计算」长度'"
            @click.stop="adoptEstimate"
          >
            {{ estStale ? '更新' : '采用' }}
          </button>
        </template>
        <span v-else class="est-note">{{ estShort }}</span>
      </div>
    </td>
    <td class="c-group" :title="groupName(wire.group)">
      <el-select-v2
        :model-value="wire.group"
        :options="groupOptions"
        size="small"
        clearable
        placeholder="未分组"
        @update:model-value="(value: unknown) => onGroup(String(value ?? ''))"
      />
    </td>
    <td class="c-remark">
      <el-input
        v-model="wire.remark"
        size="small"
        placeholder="备注"
        @focus="emit('checkpoint')"
        @update:model-value="emit('dirty')"
      />
    </td>
    <td
      class="c-flag"
      :title="flagTitle || undefined"
      :aria-label="flagTitle || undefined"
    >
      <span v-if="flagCount > 0" class="flag" :class="hasBad ? 'bad' : 'warn'">
        !{{ flagCount > 1 ? flagCount : '' }}
      </span>
    </td>
    <td class="c-del">
      <span class="close" title="删掉这根" @click="emit('remove', index)">✕</span>
    </td>
  </tr>
</template>

<style scoped>
td {
  /* 行高等高：父表按 30px 一行算滚动位置（行窗口化），这里少一像素就会越滚越偏 */
  box-sizing: border-box;
  height: 30px;
  padding: 1px 4px;
  border-bottom: 1px solid var(--row-hover);
  vertical-align: middle;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.c-no {
  width: 80px;
  font-family: var(--font-mono);
  font-weight: var(--font-weight-semibold);
}

/* 有问题的格子：底色轻轻标出来，悬停 title 给具体原因 */
td.cell-bad {
  background: color-mix(in srgb, var(--danger) 9%, transparent);
}

td.cell-warn {
  background: color-mix(in srgb, var(--card-warn) 10%, transparent);
}

.c-flag {
  width: 40px;
  text-align: center;
}

.flag {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 15px;
  height: 15px;
  padding: 0 3px;
  border-radius: var(--radius-control);
  font-size: 9.5px;
  font-weight: var(--font-weight-bold);
  font-style: normal;
  line-height: 1;
}

.flag.bad {
  background: var(--card-bg-error);
  color: var(--danger);
}

.flag.warn {
  background: var(--card-bg-warn);
  color: var(--card-title-warn);
}

.c-end {
  /* 二级菜单选完显示「C01 · 3 KL30」：比原来的「C01 3 KL30」长一点，宽度跟着放宽一滴 */
  width: 124px;
}

.c-end :deep(.el-cascader) {
  width: 100%;
  line-height: normal;
}

.c-end :deep(.el-input__inner) {
  text-overflow: ellipsis;
}

.c-num2 {
  width: 62px;
}

.c-color {
  width: 150px;
}

.c-c2 {
  width: 130px;
}

.c-src {
  width: 68px;
}

.c-group {
  width: 118px;
}

.c-length-est {
  width: 150px;
}

.len-est {
  display: flex;
  align-items: center;
  gap: 4px;
  min-width: 0;
}

.est-num {
  font-family: var(--font-mono);
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--text);
  white-space: nowrap;
}

.est-badge {
  flex: none;
  padding: 1px 4px;
  border-radius: var(--radius-control);
  font-size: 10px;
  line-height: 1.35;
  white-space: nowrap;
}

.est-badge.stale {
  color: var(--card-title-warn);
  background: var(--card-bg-warn);
}

.est-badge.ok {
  color: var(--color-success);
  background: var(--color-success-soft);
}

.est-badge.lock {
  color: var(--muted);
  background: var(--row-hover);
}

.est-btn {
  flex: none;
  padding: 2px 6px;
  border: 1px solid var(--color-accent-border);
  border-radius: var(--radius-control);
  background: var(--color-accent-soft);
  color: var(--color-accent-soft-fg);
  font-size: 10px;
  line-height: 1.4;
  cursor: pointer;
}

.est-btn:hover {
  background: var(--color-accent);
  border-color: var(--color-accent);
  color: var(--color-text-on-accent);
}

.est-note {
  font-size: 11px;
  color: var(--hint-text);
  white-space: nowrap;
}

.c-remark {
  width: auto;
  min-width: 120px;
}

.c-del {
  width: 26px;
  text-align: center;
}

.num {
  text-align: right;
}

/* 色点：条色只占一个点（文字在悬停里），省下的宽度给备注 */
.sw-cell {
  display: flex;
  align-items: center;
  gap: 3px;
  min-width: 0;
}

.sw {
  flex: none;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  border: 1px solid var(--sep-text);
}

.sw-cell :deep(.el-select) {
  width: 100%;
  min-width: 0;
}

.opt-note {
  float: right;
  margin-left: 10px;
  font-size: var(--font-size-xs);
  color: var(--hint-text);
}

.close {
  color: var(--hint-text);
  font-size: var(--font-size-xs);
  cursor: pointer;
}

.close:hover {
  color: var(--danger);
}
</style>
