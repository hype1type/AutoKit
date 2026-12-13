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
  endpointLabel,
  endpointOf,
  lengthText,
  parseLengthMm,
  splitEndpoint,
  type EndpointOption
} from '../../ui/harnessWire'
import { mm2Text, parseMm2 } from '../../ui/electricForm'
import { groupTitle } from '../../ui/harnessGroup'

const props = defineProps<{
  wire: WireRow
  /** 在父表里的下标（删除按它删）。 */
  index: number
  /** 端点值 → 可读文字（失效端点也要说清）。 */
  options: EndpointOption[]
  /**
   * 端点下拉的选项，**由父表算一次、整表共用**。
   *
   * 以前每行自己 `v-for` 一遍 `<el-option>`：195 行 × 2 个下拉 × 216 个选项（31 台接插件
   * 的已用孔 + 99 个并接点），一进这一页就现挂 8 万个节点，界面卡好几秒 —— 这是那几秒的全部来头。
   * 交给 `el-select-v2`（虚拟列表，只画看得见的十几行）之后，节点数跟行数无关。
   */
  selectOptions: { label: string; options: { value: string; label: string }[] }[]
  wireGroups: WireGroupRow[]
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

function labelOf(value: string): string {
  return endpointLabel(value, props.options)
}

/** 线组：存的是组 id（组号可改，id 不改）；清空 = 未分组。 */
function onGroup(value: string): void {
  props.wire.group = String(value ?? '')
  emit('dirty')
}

/** 线组的全名，给单元格 `title` 用：列宽有限，悬停要能看到完整组名。 */
function groupName(id: string): string {
  const item = props.wireGroups.find((row) => row.id === id)
  return item ? groupTitle(item) : ''
}

/** 颜色 → 色点。只认国标 11 色，其余给中性灰（不假装认得出）。 */
const COLOR_HEX: Record<string, string> = {
  黑: '#2b2f34',
  白: '#ffffff',
  红: '#d93b30',
  黄: '#e0b422',
  绿: '#3f8f5a',
  蓝: '#3f6fb5',
  棕: '#8a5a3b',
  灰: '#9aa3b2',
  橙: '#e08a2e',
  紫: '#7a5ca8',
  粉: '#d98aa8'
}

function swatch(name: string): string {
  return COLOR_HEX[name] ?? 'var(--sep-text)'
}

/** 颜色 / 长度来源的选项：模块级常量，195 行共用一份（每行现造一份就是白扔节点）。 */
const COLOR_OPTIONS = WIRE_COLORS.map((color) => ({ value: color, label: color }))
const SOURCE_OPTIONS = LENGTH_SOURCES.map((source) => ({ value: source, label: source }))

/** 线组下拉的选项。选项里不再写第二个小字（虚拟下拉只有一条 label），全名仍挂在单元格 `title` 上。 */
const groupOptions = computed(() => props.wireGroups.map((item) => ({ value: item.id, label: groupTitle(item) })))
</script>

<template>
  <tr class="wire-row">
    <td class="c-no">
      <el-input
        v-model="wire.no"
        size="small"
        placeholder="自动编号"
        @focus="emit('checkpoint')"
        @update:model-value="emit('dirty')"
      />
    </td>
    <td class="c-end" :title="labelOf(valueOf('from'))">
      <el-select-v2
        :model-value="valueOf('from')"
        :options="selectOptions"
        size="small"
        filterable
        clearable
        :placeholder="labelOf(valueOf('from')) || '选起点'"
        @update:model-value="(value: unknown) => setSide('from', String(value ?? ''))"
      />
    </td>
    <td class="c-end" :title="labelOf(valueOf('to'))">
      <el-select-v2
        :model-value="valueOf('to')"
        :options="selectOptions"
        size="small"
        filterable
        clearable
        :placeholder="labelOf(valueOf('to')) || '选终点'"
        @update:model-value="(value: unknown) => setSide('to', String(value ?? ''))"
      />
    </td>
    <td class="c-num2 num">
      <el-input
        :model-value="mm2Text(wire.wire)"
        size="small"
        placeholder="1.5"
        @focus="emit('checkpoint')"
        @update:model-value="(value: string | number | boolean | undefined) => {
          wire.wire = parseMm2(String(value ?? ''))
          emit('dirty')
        }"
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
    <td class="c-num2 num">
      <el-input
        :model-value="lengthText(wire.lengthMm)"
        size="small"
        placeholder="1200"
        @focus="emit('checkpoint')"
        @update:model-value="(value: string | number | boolean | undefined) => {
          wire.lengthMm = parseLengthMm(String(value ?? ''))
          emit('dirty')
        }"
      />
    </td>
    <td class="c-src">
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
  width: 66px;
  font-family: var(--font-mono);
  font-weight: 600;
}

.c-end {
  width: 112px;
}

.c-num2 {
  width: 62px;
}

.c-color {
  width: 92px;
}

.c-c2 {
  width: 62px;
}

.c-src {
  width: 68px;
}

.c-group {
  width: 118px;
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
  font-size: 11px;
  color: var(--hint-text);
}

.close {
  color: var(--hint-text);
  font-size: 11px;
  cursor: pointer;
}

.close:hover {
  color: var(--danger);
}
</style>
