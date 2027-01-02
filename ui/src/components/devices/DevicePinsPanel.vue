<script setup lang="ts">
/**
 * 方案 A+「引脚与连接」：关联接插件 + 符号映射图 + 当前端口条 + 绑定明细表。
 *
 * 图与表共用 `buildPinRows()` 的结果；端口连接 = 物理孔位绑定（唯一权威来源）或逻辑连接
 * （显式逻辑导线 / 上游端口 / 功能绑定搭铁点）；选中端口两侧同步高亮，未连接走虚线。
 */
import { computed, ref, watch } from 'vue'

import type {
  DeviceBindingRow,
  DeviceConnRow,
  DeviceFunctional,
  MateRow
} from '../../api/harness'
import { resolveDeviceSymbol } from '../../ui/deviceSymbols'
import { FUNCTIONAL_KINDS } from '../../ui/deviceFunctional'
import {
  bindingLabel,
  bindingTarget,
  buildPinRows,
  filterPinRows,
  connectionSummary,
  gaugeText,
  linkLabel,
  linkSourceLabel,
  pinCounts,
  wireColorText,
  type DevicePinRow,
  type PinFilter
} from '../../ui/devicePins'
import { wireColorHex } from '../../ui/domainColors'
import type { SymbolDef } from '../../ui/symbolLibrary'
import SymbolGlyph from '../symbols/SymbolGlyph.vue'
import CalcPinBadge from '../power/CalcPinBadge.vue'
const props = defineProps<{
  device: DeviceConnRow
  functional?: DeviceFunctional
  connectors: MateRow[]
  symbols: SymbolDef[]
  symbolId?: string
}>()

const emit = defineEmits<{
  (e: 'open-connector', connector: MateRow): void
  (e: 'go-functional'): void
}>()

const selected = ref('')
const filter = ref<PinFilter>('all')

const rows = computed(() =>
  buildPinRows(props.functional, props.device.bindings, props.device.links)
)
const counts = computed(() => pinCounts(rows.value))
const visibleRows = computed(() => filterPinRows(rows.value, filter.value))
const selectedRow = computed<DevicePinRow | null>(
  () => rows.value.find((row) => row.port.id === selected.value) ?? rows.value[0] ?? null
)
const resolution = computed(() =>
  resolveDeviceSymbol(props.symbolId, props.device, props.symbols)
)
const targetConnector = computed(() => bindingTarget(props.connectors, selectedRow.value))
const targetHint = computed(() => {
  if (!selectedRow.value) return ''
  if (selectedRow.value.bound) {
    return targetConnector.value ? '进入线束孔位表修改或解除绑定' : '对应接插件已不在关联列表里'
  }
  if (props.connectors.length === 0) return '先在线束接插件属性里把「器件」设为当前器件'
  if (props.connectors.length > 1) return '先点上方关联接插件进入孔位表，再给孔绑定端口'
  return '进入线束孔位表给孔绑定此端口'
})

watch(
  () => props.device.id,
  () => {
    selected.value = rows.value[0]?.port.id ?? ''
    filter.value = 'all'
  },
  { immediate: true }
)
watch(
  () => rows.value.map((row) => row.port.id).join('|'),
  () => {
    if (!rows.value.some((row) => row.port.id === selected.value)) {
      selected.value = rows.value[0]?.port.id ?? ''
    }
  }
)

function selectPort(id: string): void {
  selected.value = id
  if (filter.value === 'unbound') {
    const row = rows.value.find((item) => item.port.id === id)
    if (row?.bound) filter.value = 'all'
  }
}

function setFilter(next: PinFilter): void {
  if (filter.value === next) return
  filter.value = next
  if (next === 'unbound') {
    const current = selectedRow.value
    if (!current || current.bound) {
      const first = rows.value.find((row) => !row.bound)
      if (first) selected.value = first.port.id
    }
  }
}

function wireSummary(binding: DeviceBindingRow | null): string {
  if (!binding) return ''
  const color = wireColorText(binding.wireColor, binding.wireColor2)
  const gauge = gaugeText(binding.wireGauge)
  return [color, gauge ? `${gauge} mm²` : ''].filter(Boolean).join(' · ')
}

function dotStyle(binding: DeviceBindingRow | null): Record<string, string> {
  if (!binding) return {}
  const main = wireColorHex(binding.wireColor)
  const second = binding.wireColor2 ? wireColorHex(binding.wireColor2) : ''
  if (!main) return {}
  return { background: second ? `linear-gradient(90deg, ${main} 50%, ${second} 50%)` : main }
}

function openRow(row: DevicePinRow): void {
  const target = bindingTarget(props.connectors, row)
  if (target) emit('open-connector', target)
}

function short(text: string, max: number): string {
  const value = (text ?? '').trim()
  return value.length > max ? `${value.slice(0, max - 1)}…` : value
}

// ── 符号映射图几何（对齐方案 A+ demo：viewBox 960 宽 / 30 行距 / 50 头高）──
const MAP_W = 960
const MAP_TOP = 10
const MAP_ROW_GAP = 30
const MAP_HEADER_H = 50
const DEV_X = 24
const DEV_W = 280
const CONN_X = 614
const CONN_W = 322
const mapBoxHeight = computed(
  () => MAP_HEADER_H + Math.max(1, rows.value.length) * MAP_ROW_GAP + 4
)
const mapHeight = computed(() => MAP_TOP + mapBoxHeight.value + 10)
const functionalText = computed(
  () =>
    FUNCTIONAL_KINDS.find((item) => item.value === (props.functional?.kind ?? ''))?.label ??
    '未定义'
)
const mapSubtitle = computed(
  () => `${functionalText.value} · ${rows.value.length} 端口 · ${counts.value.bound} 已连接`
)
const mapConnTitle = computed(() => {
  const list = props.connectors
  if (!list.length) return '未关联接插件（可选）'
  if (list.length === 1) {
    const c = list[0]
    return c.name?.trim() ? `${c.code || c.id} · ${c.name.trim()}` : c.code || c.id
  }
  return `${list.map((c) => c.code || c.id).join(' / ')} · ${list.length} 个接插件`
})
const mapConnSub = computed(() => {
  const list = props.connectors
  if (!list.length) return '可用显式逻辑导线 / 上游端口建立连接'
  if (list.length > 1) return `${list[0].harnessCode} · 每个端口按绑定点对应接插件`
  const c = list[0]
  return [c.harnessCode, `${c.cavities} 孔`, c.role || '无线', c.model].filter(Boolean).join(' · ')
})

function rowY(index: number): number {
  return MAP_TOP + MAP_HEADER_H + 17 + index * MAP_ROW_GAP
}

function wirePath(y: number, spread: number): string {
  return `M${DEV_X + DEV_W + 4} ${y} C ${DEV_X + DEV_W + spread} ${y}, ${CONN_X - spread} ${y}, ${CONN_X - 4} ${y}`
}

function wireStroke(row: DevicePinRow): string | undefined {
  const color = row.primary?.wireColor ? wireColorHex(row.primary.wireColor) : ''
  return color || undefined
}

function rowRoleText(row: DevicePinRow): string {
  const role = (row.roleText ?? '').trim()
  const name = (row.port.name ?? '').trim()
  return role && role !== name ? role : ''
}

function targetText(row: DevicePinRow): string {
  if (!row.primary) {
    if (!row.links.length) return '待连接'
    const first = linkLabel(row.links[0])
    const more = row.links.length > 1 ? ` +${row.links.length - 1}` : ''
    return short(`${first}${more}`, 42)
  }
  const base = `${row.primary.connectorCode} · 孔 ${row.primary.pin}`
  const peer = row.primary.peer ? ` → ${row.primary.peer}` : ''
  const more = row.extraCount > 0 ? ` +${row.extraCount}` : ''
  return short(`${base}${peer}${more}`, 42)
}
</script>

<template>
  <section class="pins-panel">
    <section class="section-card map-card">
      <div class="section-head">
        <b>符号与引脚映射</b>
        <span class="note">符号映射图 · 点击图中端口或下方表格行，两侧同步高亮</span>
        <span class="sb-diagram-legend">
          <span class="legend-line"><i />已连接</span>
          <span class="legend-line"><i class="dash" />未连接</span>
        </span>
      </div>

      <div class="a-conn-row">
        <span class="lbl">关联接插件</span>
        <template v-if="connectors.length">
          <button
            v-for="item in connectors"
            :key="`${item.harnessId}/${item.id}`"
            type="button"
            class="a-conn-pill conn"
            :title="`打开线束 ${item.harnessCode} · ${item.code} · ${item.model || '未绑定型号'}`"
            @click="emit('open-connector', item)"
          >
            <span class="harness">{{ item.harnessCode }}</span>
            <span class="code">{{ item.code }}</span>
            <span v-if="item.name" class="nm">{{ item.name }}</span>
            <span class="md">{{ item.cavities }} 孔</span>
            <span class="open-btn">打开</span>
          </button>
        </template>
        <span v-else class="no-conn">未关联接插件（可选）：电源直连、内部供电或搭铁点可用逻辑连接</span>
      </div>

      <div v-if="rows.length === 0" class="a-empty-block">
        <div class="empty-title">这台器件还没有功能端口</div>
        <div class="empty-desc">
          先到「功能定义」声明端口（线圈 / 触点 / 档位），再到线束孔位表把孔绑定到端口；
          绑定后映射图和明细表会同步出现。
        </div>
        <button type="button" class="btn sm primary" @click="emit('go-functional')">去功能定义</button>
      </div>

      <template v-else>
        <div class="a-map-wrap">
          <svg
            class="pin-map a-map-svg"
            :viewBox="`0 0 ${MAP_W} ${mapHeight}`"
            preserveAspectRatio="xMidYMid meet"
            role="img"
            aria-label="器件端口与接插件孔位映射图"
          >
            <!-- 左侧器件框 -->
            <rect
              :x="DEV_X"
              :y="MAP_TOP"
              :width="DEV_W"
              :height="mapBoxHeight"
              rx="11"
              class="dev-box"
            />
            <SymbolGlyph
              v-if="resolution.symbol"
              :sym="resolution.symbol"
              :x="DEV_X + 10"
              :y="MAP_TOP + 8"
              :size="32"
              class="map-glyph"
            />
            <text :x="DEV_X + 50" :y="MAP_TOP + 25" font-size="12.5" class="box-title">
              {{ short(`${device.tag || device.name || '未命名器件'} · ${device.name || '未命名器件'}`, 26) }}
            </text>
            <text :x="DEV_X + 50" :y="MAP_TOP + 41" font-size="10" class="box-sub">
              {{ short(mapSubtitle, 34) }}
            </text>
            <line
              :x1="DEV_X"
              :y1="MAP_TOP + MAP_HEADER_H"
              :x2="DEV_X + DEV_W"
              :y2="MAP_TOP + MAP_HEADER_H"
              class="box-divider"
            />

            <!-- 右侧接插件框 -->
            <rect
              :x="CONN_X"
              :y="MAP_TOP"
              :width="CONN_W"
              :height="mapBoxHeight"
              rx="11"
              class="conn-box"
              :class="{ 'no-conn': !connectors.length }"
            />
            <text :x="CONN_X + 14" :y="MAP_TOP + 24" font-size="12" class="box-title">
              {{ short(mapConnTitle, 38) }}
            </text>
            <text :x="CONN_X + 14" :y="MAP_TOP + 40" font-size="9.5" class="box-sub">
              {{ short(mapConnSub, 56) }}
            </text>
            <line
              :x1="CONN_X"
              :y1="MAP_TOP + MAP_HEADER_H"
              :x2="CONN_X + CONN_W"
              :y2="MAP_TOP + MAP_HEADER_H"
              class="box-divider"
            />

            <!-- 每一行端口 ↔ 接插件孔位 -->
            <g
              v-for="(row, index) in rows"
              :key="row.port.id"
              class="map-row"
              @click="selectPort(row.port.id)"
            >
              <title>{{ `${row.port.id} ${row.port.name || row.roleText} · ${connectionSummary(row)}` }}</title>
              <rect
                :x="DEV_X + 6"
                :y="rowY(index) - 14"
                :width="DEV_W - 12"
                height="26"
                rx="6"
                class="row-bg"
                :class="
                  selectedRow?.port.id === row.port.id
                    ? ['sel-row', { miss: !row.bound }]
                    : 'row-hover'
                "
              />
              <text :x="DEV_X + 14" :y="rowY(index) + 3" font-size="11" class="port-id">
                {{ row.port.id }}
              </text>
              <text :x="DEV_X + 46" :y="rowY(index) + 3" font-size="10.5" class="port-text">
                {{ short(row.port.name || row.roleText, 16) }}
              </text>
              <text
                v-if="rowRoleText(row)"
                :x="DEV_X + DEV_W - 12"
                :y="rowY(index) + 3"
                text-anchor="end"
                font-size="8.5"
                class="box-sub"
              >
                {{ short(rowRoleText(row), 8) }}
              </text>
              <circle
                :cx="DEV_X + DEV_W"
                :cy="rowY(index)"
                r="4"
                class="pin-dot"
                :class="row.bound ? 'bound' : 'miss'"
              />

              <path
                v-if="selectedRow?.port.id === row.port.id"
                class="wire-halo"
                :d="wirePath(rowY(index), 84)"
              />
              <path
                class="wire"
                :class="[row.bound ? '' : 'dash', selectedRow?.port.id === row.port.id ? '' : 'dim']"
                :style="wireStroke(row) ? { stroke: wireStroke(row) } : undefined"
                :d="wirePath(rowY(index), 80)"
              />
              <template v-if="row.primary">
                <text
                  :x="(DEV_X + DEV_W + CONN_X) / 2"
                  :y="rowY(index) - 5"
                  text-anchor="middle"
                  class="net-label strong"
                >
                  {{ short(row.primary.signal || '未命名网络', 18) }}
                </text>
                <text
                  :x="(DEV_X + DEV_W + CONN_X) / 2"
                  :y="rowY(index) + 10"
                  text-anchor="middle"
                  class="net-label"
                >
                  {{ short(wireSummary(row.primary) || '未布导线', 24) }}
                </text>
              </template>
              <template v-else-if="row.links.length">
                <text
                  :x="(DEV_X + DEV_W + CONN_X) / 2"
                  :y="rowY(index) - 5"
                  text-anchor="middle"
                  class="net-label strong"
                >
                  {{ linkSourceLabel(row.links[0].source) }}
                </text>
                <text
                  :x="(DEV_X + DEV_W + CONN_X) / 2"
                  :y="rowY(index) + 10"
                  text-anchor="middle"
                  class="net-label"
                >
                  {{ short(linkLabel(row.links[0]), 26) }}
                </text>
              </template>
              <text
                v-else
                :x="(DEV_X + DEV_W + CONN_X) / 2"
                :y="rowY(index) + 3"
                text-anchor="middle"
                font-size="9"
                class="unbound-note"
              >
                未连接
              </text>

              <rect
                :x="CONN_X + 6"
                :y="rowY(index) - 14"
                :width="CONN_W - 12"
                height="26"
                rx="6"
                class="row-bg"
                :class="
                  selectedRow?.port.id === row.port.id
                    ? ['sel-row', { miss: !row.bound }]
                    : 'row-hover'
                "
              />
              <circle
                :cx="CONN_X"
                :cy="rowY(index)"
                r="4"
                class="pin-dot"
                :class="row.bound ? 'bound' : 'miss'"
              />
              <text
                v-if="row.primary || row.links.length"
                :x="CONN_X + 13"
                :y="rowY(index) + 3"
                font-size="10.5"
                class="port-text"
              >
                {{ targetText(row) }}
              </text>
              <text
                v-else
                :x="CONN_X + 13"
                :y="rowY(index) + 3"
                font-size="10"
                class="unbound-note"
              >
                待连接
              </text>
            </g>
          </svg>
        </div>

        <div class="selected-bar" :class="{ miss: selectedRow && !selectedRow.bound }">
          <span class="sb-label">当前端口</span>
          <span class="port-code mono">{{ selectedRow?.port.id }}</span>
          <span class="sb-name">{{ selectedRow?.port.name || selectedRow?.roleText }}</span>
          <span v-if="selectedRow && rowRoleText(selectedRow)" class="sb-role">{{ selectedRow.roleText }}</span>
          <span class="sb-detail">
            <template v-if="selectedRow?.primary">
              <span class="mono strong">{{ bindingLabel(selectedRow) }}</span>
              <template v-if="selectedRow.primary.signal">
                <span class="sep">·</span>
                <span>网络 {{ selectedRow.primary.signal }}</span>
              </template>
              <template v-if="wireSummary(selectedRow.primary)">
                <span class="sep">·</span>
                <span>导线 {{ wireSummary(selectedRow.primary) }}</span>
              </template>
              <template v-if="selectedRow.primary.peer">
                <span class="sep">·</span>
                <span>对端 {{ selectedRow.primary.peer }}</span>
              </template>
            </template>
            <template v-else-if="selectedRow?.links.length">
              <span v-for="(link, index) in selectedRow.links" :key="index" class="mono strong">
                {{ index ? ' · ' : '' }}{{ linkLabel(link) }}
              </span>
            </template>
            <template v-else>
              <span class="warn-text">尚未连接 —— {{ targetHint }}</span>
            </template>
          </span>
          <button
            type="button"
            class="btn sm primary"
            :disabled="!targetConnector"
            :title="targetHint"
            @click="targetConnector && emit('open-connector', targetConnector)"
          >{{ selectedRow?.primary ? '去孔位表改绑' : '去孔位表绑定' }}</button>
        </div>
      </template>
    </section>

    <section v-if="rows.length > 0" class="section-card bind-table">
      <div class="section-head">
        <b>连接明细</b>
        <span class="note">功能端口 ↔ 接插件孔位或逻辑连接（逻辑导线 / 上游 / 搭铁点）↔ 网络 ↔ 对端</span>
        <span class="push table-tools">
          <span class="a-filter">
            <button type="button" class="chip" :class="{ on: filter === 'all' }" @click="setFilter('all')">
              全部 <em>{{ counts.total }}</em>
            </button>
            <button type="button" class="chip" :class="{ on: filter === 'unbound' }" @click="setFilter('unbound')">
              未连接 <em>{{ counts.unbound }}</em>
            </button>
          </span>
          <span class="pin-stat" :class="counts.bound === counts.total ? 'ok' : 'miss'">
            {{ counts.bound }} / {{ counts.total }} 已连接
          </span>
        </span>
      </div>

      <div class="table-wrap">
        <table class="a-table pin-table">
          <colgroup>
            <col style="width: 54px" />
            <col style="width: 162px" />
            <col style="width: 140px" />
            <col style="width: 118px" />
            <col style="width: 132px" />
            <col />
            <col style="width: 68px" />
          </colgroup>
          <thead>
            <tr>
              <th>端口</th>
              <th>功能</th>
              <th>接插件 · 孔位</th>
              <th>网络</th>
              <th>导线 / 线径</th>
              <th>对端</th>
              <th></th>
            </tr>
          </thead>
          <tbody v-if="visibleRows.length > 0">
            <tr
              v-for="row in visibleRows"
              :key="row.port.id"
              :class="{ active: selectedRow?.port.id === row.port.id, selected: selectedRow?.port.id === row.port.id, unbound: !row.bound }"
              @click="selectPort(row.port.id)"
            >
              <td>
                <span class="port-code mono">{{ row.port.id }}</span>
              </td>
              <td>
                <div class="func-cell">
                  <span class="func-name">{{ row.port.name || row.roleText }}</span>
                  <span v-if="rowRoleText(row)" class="a-role">{{ rowRoleText(row) }}</span>
                </div>
              </td>
              <td>
                <template v-if="row.primary">
                  <span class="mono b-conn">{{ bindingLabel(row) }}</span><CalcPinBadge :connector-id="row.primary.connectorId" :pin="row.primary.pin" />
                </template>
                <template v-else-if="row.links.length">
                  <span
                    v-for="(link, li) in row.links"
                    :key="li"
                    class="mono b-conn link-conn"
                  >{{ linkLabel(link) }}</span>
                </template>
                <span v-else class="a-pin-miss">未连接</span>
              </td>
              <td>
                <span v-if="row.primary" class="a-net">{{ row.primary.signal || '—' }}</span>
                <span v-else class="a-muted">—</span>
              </td>
              <td>
                <template v-if="row.primary && wireSummary(row.primary)">
                  <span class="wire-cell">
                    <i class="wire-dot" :style="dotStyle(row.primary)" />
                    <span>{{ wireSummary(row.primary) }}</span>
                  </span>
                </template>
                <span v-else class="a-muted">—</span>
              </td>
              <td>
                <span v-if="row.primary?.peer" class="a-peer mono">{{ row.primary.peer }}</span>
                <span v-else-if="row.links.length" class="a-peer mono">
                  {{ row.links.map((item) => item.target).join('、') }}
                </span>
                <span v-else class="a-muted">—</span>
              </td>
              <td class="col-act">
                <button
                  v-if="row.bound"
                  type="button"
                  class="btn sm ghost"
                  :disabled="!bindingTarget(connectors, row)"
                  @click.stop="openRow(row)"
                >改绑</button>
                <button
                  v-else
                  type="button"
                  class="btn sm soft"
                  :disabled="!bindingTarget(connectors, row)"
                  @click.stop="openRow(row)"
                >去连接</button>
              </td>
            </tr>
          </tbody>
          <tbody v-else>
            <tr>
              <td colspan="7" class="empty-filter">
                {{ filter === 'unbound' ? '这台器件没有未连接的端口' : '还没有端口连接记录' }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </section>
</template>

<style scoped src="./DevicePinsPanel.css"></style>