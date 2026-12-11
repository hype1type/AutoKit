<script setup lang="ts">
/**
 * 导线表里的一行（11 个格子）。
 *
 * 单独拆出来的唯一理由：**并接点那几根要和普通行长得一样**，但排在表的另一段。
 * 同一套格子写两遍，改一处漏一处，表里就会有两种宽度、两种占位符。
 *
 * 行内改的是父给的那份 `wire`（保存单位是整张表），这里不持副本。
 */
import type { WireGroupRow, WireRow } from '../../api/harness'
import {
  LENGTH_SOURCES,
  WIRE_COLORS,
  endpointLabel,
  endpointOf,
  lengthText,
  parseLengthMm,
  splitEndpoint,
  type EndpointGroup,
  type EndpointOption
} from '../../ui/harnessWire'
import { mm2Text, parseMm2 } from '../../ui/electricForm'
import { groupTitle } from '../../ui/harnessGroup'

const props = defineProps<{
  wire: WireRow
  /** 在父表里的下标（删除按它删）。 */
  index: number
  groups: EndpointGroup[]
  options: EndpointOption[]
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
      <el-select
        :model-value="valueOf('from')"
        size="small"
        filterable
        :placeholder="labelOf(valueOf('from')) || '选起点'"
        @update:model-value="(value: string | number | boolean | object | undefined) => setSide('from', String(value ?? ''))"
      >
        <el-option-group v-for="group in groups" :key="group.connector" :label="group.label">
          <el-option
            v-for="option in group.options"
            :key="option.value"
            :label="option.label"
            :value="option.value"
          />
        </el-option-group>
      </el-select>
    </td>
    <td class="c-end" :title="labelOf(valueOf('to'))">
      <el-select
        :model-value="valueOf('to')"
        size="small"
        filterable
        :placeholder="labelOf(valueOf('to')) || '选终点'"
        @update:model-value="(value: string | number | boolean | object | undefined) => setSide('to', String(value ?? ''))"
      >
        <el-option-group v-for="group in groups" :key="group.connector" :label="group.label">
          <el-option
            v-for="option in group.options"
            :key="option.value"
            :label="option.label"
            :value="option.value"
          />
        </el-option-group>
      </el-select>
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
        <el-select
          v-model="wire.color"
          size="small"
          filterable
          allow-create
          clearable
          default-first-option
          placeholder="黑"
          @update:model-value="emit('dirty')"
        >
          <el-option v-for="color in WIRE_COLORS" :key="color" :label="color" :value="color" />
        </el-select>
      </span>
    </td>
    <td class="c-c2">
      <span class="sw-cell">
        <span v-if="wire.color2" class="sw" :style="{ background: swatch(wire.color2) }" />
        <el-select
          v-model="wire.color2"
          size="small"
          filterable
          allow-create
          clearable
          default-first-option
          placeholder="单色"
          @update:model-value="emit('dirty')"
        >
          <el-option v-for="color in WIRE_COLORS" :key="color" :label="color" :value="color" />
        </el-select>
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
      <el-select
        :model-value="wire.lengthSrc"
        size="small"
        clearable
        placeholder="必填"
        @update:model-value="(value: string | number | boolean | object | undefined) => {
          wire.lengthSrc = String(value ?? '')
          emit('dirty')
        }"
      >
        <el-option v-for="source in LENGTH_SOURCES" :key="source" :label="source" :value="source" />
      </el-select>
    </td>
    <td class="c-group" :title="groupName(wire.group)">
      <el-select
        :model-value="wire.group"
        size="small"
        clearable
        placeholder="未分组"
        @update:model-value="(value: string | number | boolean | object | undefined) => onGroup(String(value ?? ''))"
      >
        <el-option v-for="item in wireGroups" :key="item.id" :label="groupTitle(item)" :value="item.id">
          <span>{{ groupTitle(item) }}</span>
          <span class="opt-note">{{ item.name || item.members.length + ' 根' }}</span>
        </el-option>
      </el-select>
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
  height: 28px;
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
