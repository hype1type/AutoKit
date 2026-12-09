<script setup lang="ts">
/**
 * 导线表：一条线束一张（分片存在后端，界面只管这一屏）。
 *
 * **就地改父给的那份 `rows`**（与 `PinTable` / `EntryTable` 同一个理由）：
 * 保存单位是整张表，子组件再持一份副本，保存时必然漏。
 *
 * 三条录入约束在这里就挡住，不留给事后校核：
 * 1. **端点只能从「已用」孔里选** —— 不给自由文本（自由文本就是「写错孔号」）。
 * 2. 线号可以空着，**保存时后端按最大值分配**（人不用记到第几号了）。
 * 3. **填了长度就必须写来源**：实测 / 计算 / 估算。三者可信度差一个量级。
 *
 * 撤销是「改一格」为一步：输入框获得焦点时记一步（`checkpoint`），
 * 不是每按一个键记一步。
 */
import { computed } from 'vue'

import type {
  SpliceRow,
  WireGroupRow,
  WireHistoryRow,
  WireRow,
  WireStatsRow
} from '../../api/harness'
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
  rows: WireRow[]
  /** 本束的并接点：导线端点可以从里面选。 */
  splices: SpliceRow[]
  groups: EndpointGroup[]
  /** 本束的线组（导线只能从里面选，不给手填 —— 手填必错）。 */
  wireGroups: WireGroupRow[]
  options: EndpointOption[]
  history: WireHistoryRow[]
  issues: string[]
  stats: WireStatsRow
  busy?: boolean
  canUndo: boolean
  canRedo: boolean
}>()

const emit = defineEmits<{
  (e: 'dirty'): void
  (e: 'checkpoint'): void
  (e: 'add'): void
  (e: 'remove', index: number): void
  (e: 'add-splice'): void
  (e: 'remove-splice', index: number): void
  (e: 'save'): void
  (e: 'undo'): void
  (e: 'redo'): void
  (e: 'restore', stamp: string): void
  (e: 'groups'): void
}>()

/** 有的接插件一个「已用」孔都没有 —— 那是导线还填不下去，不是表格的错。 */
const hasEndpoint = computed(() => props.options.length > 0)
const badCount = computed(() => props.issues.length)

/**
 * 选端点：一个端点只有一个落点 —— 选了并接点就把接插件 / 孔清掉，反之亦然。
 * 两个都留着，后端会判成「同时指了两处」（那是数据坏了，不是「两个都连」）。
 */
function onFrom(wire: WireRow, value: string): void {
  const parts = splitEndpoint(String(value ?? ''))
  wire.fromConnector = parts.connector
  wire.fromPin = parts.pin
  wire.fromNode = parts.node
  emit('dirty')
}

function onTo(wire: WireRow, value: string): void {
  const parts = splitEndpoint(String(value ?? ''))
  wire.toConnector = parts.connector
  wire.toPin = parts.pin
  wire.toNode = parts.node
  emit('dirty')
}

/** 并接点改名：图上标的就是这串字，改了图就变。 */
function onSpliceName(row: SpliceRow, text: string): void {
  row.name = String(text ?? '')
  emit('dirty')
}

function onWireSize(wire: WireRow, text: string): void {
  wire.wire = parseMm2(String(text ?? ''))
  emit('dirty')
}

function onLength(wire: WireRow, text: string): void {
  wire.lengthMm = parseLengthMm(String(text ?? ''))
  emit('dirty')
}

/** 长度的来源跟着长度走：长度清空了，来源也一并清掉（留着就是假数据）。 */
function onSource(wire: WireRow, value: string): void {
  wire.lengthSrc = String(value ?? '')
  emit('dirty')
}

/** 线组：存的是组 id（组号可改，id 不改）；清空 = 未分组。 */
function onGroup(wire: WireRow, value: string): void {
  wire.group = String(value ?? '')
  emit('dirty')
}


function endpointValue(wire: WireRow, side: 'from' | 'to'): string {
  return endpointOf(wire, side)
}

function labelOf(value: string): string {
  return endpointLabel(value, props.options)
}

function stampText(item: WireHistoryRow): string {
  return `${item.at || item.stamp} · ${item.rows} 根`
}
</script>

<template>
  <div class="wire-table">
    <header class="wire-head">
      <span class="stat">共 {{ stats.total }} 根</span>
      <span v-if="stats.dangling" class="warn">{{ stats.dangling }} 根端点失效</span>
      <span v-if="stats.duplicateNo" class="warn">{{ stats.duplicateNo }} 根线号重复</span>
      <span v-if="stats.noLengthSrc" class="warn">
        {{ stats.noLengthSrc }} 根有长度没来源
      </span>
      <span v-if="stats.noLength" class="muted">{{ stats.noLength }} 根缺长度</span>
      <span class="fill" />
      <el-button size="small" :disabled="!canUndo" @click="emit('undo')">撤销</el-button>
      <el-button size="small" :disabled="!canRedo" @click="emit('redo')">重做</el-button>
      <el-dropdown
        trigger="click"
        :disabled="!history.length"
        @command="(stamp: string | number | object) => emit('restore', String(stamp))"
      >
        <el-button size="small" :disabled="!history.length">
          历史{{ history.length ? `（${history.length}）` : '' }}
        </el-button>
        <template #dropdown>
          <el-dropdown-menu>
            <el-dropdown-item v-for="item in history" :key="item.stamp" :command="item.stamp">
              {{ stampText(item) }}
            </el-dropdown-item>
          </el-dropdown-menu>
        </template>
      </el-dropdown>
      <el-button size="small" @click="emit('groups')">
        线组{{ wireGroups.length ? `（${wireGroups.length}）` : '' }}
      </el-button>
      <el-popover trigger="click" :width="280" placement="bottom-end">
        <template #reference>
          <el-button size="small">
            并接点{{ splices.length ? `（${splices.length}）` : '' }}
          </el-button>
        </template>
        <div class="splice-box">
          <p class="splice-tip">
            几根线在这里是通的（图上画成一枚圆点）。端点选「并接点」就接到这儿。
          </p>
          <div
            v-for="(row, index) in splices"
            :key="row.id || `new-splice-${index}`"
            class="splice-row"
          >
            <el-input
              :model-value="row.name"
              size="small"
              placeholder="466"
              @focus="emit('checkpoint')"
              @update:model-value="(value: string) => onSpliceName(row, value)"
            />
            <span class="close" title="删掉这个并接点" @click="emit('remove-splice', index)">✕</span>
          </div>
          <p v-if="!splices.length" class="splice-empty">还没有并接点</p>
          <el-button size="small" link type="primary" @click="emit('add-splice')">
            加一个
          </el-button>
          <p class="splice-tip">改完点「保存导线」—— 并接点和导线一起存。</p>
        </div>
      </el-popover>
      <el-button size="small" @click="emit('add')">加一行</el-button>
      <el-button size="small" type="primary" :loading="busy" @click="emit('save')">保存导线</el-button>
    </header>

    <p v-if="badCount" class="issue">
      {{ issues[0] }}<span v-if="badCount > 1">（还有 {{ badCount - 1 }} 条）</span>
    </p>
    <p v-else-if="!hasEndpoint" class="issue muted">
      还没有「已用」孔：先到「接插件 / 孔位」把孔位标成「已用」并填上信号名，导线才有地方落。
    </p>

    <div class="wire-scroll">
      <table class="grid">
        <thead>
          <tr>
            <th class="c-no">线号</th>
            <th class="c-end">起点</th>
            <th class="c-end">终点</th>
            <th class="c-num">线径 mm²</th>
            <th class="c-color">颜色</th>
            <th class="c-color">条色</th>
            <th class="c-num">长度 mm</th>
            <th class="c-src">长度来源</th>
            <th class="c-group">线组</th>
            <th class="c-remark">备注</th>
            <th class="c-del" />
          </tr>
        </thead>
        <tbody>
          <tr v-for="(wire, index) in rows" :key="wire.id || `new-${index}`">
            <td>
              <el-input
                v-model="wire.no"
                size="small"
                placeholder="自动编号"
                @update:model-value="emit('dirty')"
              />
            </td>
            <td>
              <el-select
                :model-value="endpointValue(wire, 'from')"
                size="small"
                filterable
                :placeholder="labelOf(endpointValue(wire, 'from')) || '选起点'"
                @update:model-value="(value: string | number | boolean | object | undefined) => onFrom(wire, String(value ?? ''))"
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
            <td>
              <el-select
                :model-value="endpointValue(wire, 'to')"
                size="small"
                filterable
                :placeholder="labelOf(endpointValue(wire, 'to')) || '选终点'"
                @update:model-value="(value: string | number | boolean | object | undefined) => onTo(wire, String(value ?? ''))"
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
            <td>
              <el-input
                :model-value="mm2Text(wire.wire)"
                size="small"
                placeholder="1.5"
                @update:model-value="(value: string | number | boolean | undefined) => onWireSize(wire, String(value ?? ''))"
              />
            </td>
            <td>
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
            </td>
            <td>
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
            </td>
            <td>
              <el-input
                :model-value="lengthText(wire.lengthMm)"
                size="small"
                placeholder="1200"
                @update:model-value="(value: string | number | boolean | undefined) => onLength(wire, String(value ?? ''))"
              />
            </td>
            <td>
              <el-select
                :model-value="wire.lengthSrc"
                size="small"
                clearable
                placeholder="必填"
                @update:model-value="(value: string | number | boolean | object | undefined) => onSource(wire, String(value ?? ''))"
              >
                <el-option
                  v-for="source in LENGTH_SOURCES"
                  :key="source"
                  :label="source"
                  :value="source"
                />
              </el-select>
            </td>
            <td>
              <el-select
                :model-value="wire.group"
                size="small"
                clearable
                placeholder="未分组"
                @update:model-value="(value: string | number | boolean | object | undefined) => onGroup(wire, String(value ?? ''))"
              >
                <el-option
                  v-for="item in wireGroups"
                  :key="item.id"
                  :label="groupTitle(item)"
                  :value="item.id"
                >
                  <span>{{ groupTitle(item) }}</span>
                  <span class="opt-note">{{ item.name || item.members.length + ' 根' }}</span>
                </el-option>
              </el-select>
            </td>
            <td>
              <el-input
                v-model="wire.remark"
                size="small"
                placeholder="备注"
                @update:model-value="emit('dirty')"
              />
            </td>
            <td class="c-del">
              <span class="close" @click="emit('remove', index)">✕</span>
            </td>
          </tr>
          <tr v-if="!rows.length">
            <td colspan="11" class="empty">
              还没有导线。点右上「加一行」，端点从已用的孔里选；线号留空，保存时自动编号。
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<style scoped>
.wire-table {
  display: flex;
  flex-direction: column;
  min-height: 0;
  flex: 1;
  gap: 4px;
}

.wire-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 2px;
  font-size: 12px;
  color: var(--muted);
  flex-wrap: wrap;
}

.stat {
  font-size: 12px;
}

.warn {
  color: var(--card-warn);
  font-size: 12px;
}

.muted {
  color: var(--muted);
}

.fill {
  flex: 1;
}

.issue {
  margin: 0;
  padding: 4px 6px;
  font-size: 12px;
  color: var(--card-warn);
  background: var(--sheet-bg);
  border-radius: var(--radius-sm);
}

/* 与孔位表同一套：不套外框（详情卡已经是框），表头压到 11px，控件默认无框 */
.wire-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.grid {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
}

.grid th {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--panel);
  border-bottom: 1px solid var(--border);
  font-size: 11px;
  font-weight: 500;
  color: var(--hint-text);
  text-align: left;
  padding: 5px 6px;
  white-space: nowrap;
}

.grid td {
  border-bottom: 1px solid var(--border);
  padding: 1px 3px;
  vertical-align: middle;
}

.grid tbody tr:hover td {
  background: var(--row-hover);
}

.grid :deep(.el-input__wrapper),
.grid :deep(.el-select__wrapper) {
  min-height: 24px;
  padding: 0 6px;
  background: transparent;
  box-shadow: none;
}

.grid :deep(.el-input__wrapper:hover),
.grid :deep(.el-select__wrapper:hover) {
  background: var(--row-hover);
}

.grid :deep(.el-input__wrapper.is-focus),
.grid :deep(.el-select__wrapper.is-focused) {
  background: var(--panel);
  box-shadow: 0 0 0 1px var(--accent) inset;
}

.empty {
  padding: 18px;
  text-align: center;
  color: var(--muted);
  font-size: 12px;
}

.c-no {
  width: 96px;
}

.c-end {
  width: 210px;
}

.c-num {
  width: 88px;
}

.c-color {
  width: 84px;
}

.c-src {
  width: 92px;
}

.c-group {
  width: 112px;
}

.splice-box {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.splice-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.splice-tip {
  margin: 0;
  font-size: 11px;
  color: var(--hint-text);
  line-height: 1.5;
}

.splice-empty {
  margin: 0;
  font-size: 12px;
  color: var(--muted);
}

.opt-note {
  float: right;
  margin-left: 10px;
  font-size: 11px;
  color: var(--hint-text);
}

.c-remark {
  width: 130px;
}

.c-del {
  width: 30px;
  text-align: center;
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
