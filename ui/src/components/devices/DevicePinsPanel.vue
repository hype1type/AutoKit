<script setup lang="ts">
/**
 * 方案 A+「引脚与连接」：关联接插件 + 符号映射图 + 当前端口条 + 绑定明细表。
 *
 * 图与表共用 `buildPinRows()` 的结果；选中哪个端口，两侧同步高亮，未绑定走虚线警告。
 * 绑定 / 解绑仍在线束孔位表里做（唯一权威来源），这里只读 + 给跳转入口。
 */
import { computed, ref, watch } from 'vue'

import type {
  DeviceBindingRow,
  DeviceConnRow,
  DeviceFunctional,
  MateRow
} from '../../api/harness'
import { resolveDeviceSymbol } from '../../ui/deviceSymbols'
import {
  bindingLabel,
  bindingTarget,
  buildPinRows,
  filterPinRows,
  gaugeText,
  pinCounts,
  wireColorText,
  type DevicePinRow,
  type PinFilter
} from '../../ui/devicePins'
import { wireColorHex } from '../../ui/domainColors'
import type { SymbolDef } from '../../ui/symbolLibrary'
import SymbolGlyph from '../symbols/SymbolGlyph.vue'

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

const rows = computed(() => buildPinRows(props.functional, props.device.bindings))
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

// ── 符号映射图几何（viewBox 640 宽，行高固定，不随内容跳动）──
const MAP_W = 640
const ROW_TOP = 92
const ROW_H = 44
const LEFT_X = 10
const LEFT_W = 236
const RIGHT_X = 372
const RIGHT_W = 258
const mapHeight = computed(() => ROW_TOP + Math.max(1, rows.value.length) * ROW_H + 12)
const mapSubtitle = computed(() => {
  const tag = props.device.tag || props.device.name
  const ports = `${rows.value.length} 个端口`
  return `${tag} · ${ports}`
})

function rowTop(index: number): number {
  return ROW_TOP + index * ROW_H
}
</script>

<template>
  <section class="pins-panel">
    <section class="section-card map-card">
      <div class="section-head">
        <b>符号与引脚映射</b>
        <span class="note">符号映射图 · 点击图中端口或下方表格行，两侧同步高亮</span>
        <span class="sb-diagram-legend">
          <span class="legend-line"><i />已绑定</span>
          <span class="legend-line"><i class="dash" />未绑定</span>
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
            :title="`打开线束 ${item.harnessCode} · ${item.code} · ${item.model || '未选型号'}`"
            @click="emit('open-connector', item)"
          >
            <span class="harness">{{ item.harnessCode }}</span>
            <span class="code">{{ item.code }}</span>
            <span v-if="item.name" class="nm">{{ item.name }}</span>
            <span class="md">{{ item.cavities }} 孔</span>
            <span class="open-btn">打开</span>
          </button>
        </template>
        <span v-else class="no-conn">⚠ 未关联接插件：先确认这台器件由哪条线束供电</span>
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
            preserveAspectRatio="xMinYMin meet"
            role="img"
            aria-label="器件端口与接插件孔位映射图"
          >
            <text x="18" y="24" class="map-heading">器件符号 · 端口</text>
            <text :x="RIGHT_X + 4" y="24" class="map-heading">接插件 · 孔位</text>

            <rect
              :x="LEFT_X"
              y="34"
              :width="LEFT_W"
              :height="mapHeight - 48"
              rx="12"
              class="device-box"
            />
            <line :x1="LEFT_X + 14" y1="80" :x2="LEFT_X + LEFT_W - 14" y2="80" class="box-divider" />

            <SymbolGlyph
              v-if="resolution.symbol"
              :sym="resolution.symbol"
              :x="LEFT_X + 12"
              :y="42"
              :size="28"
              class="device-glyph"
            />
            <text :x="LEFT_X + 48" y="54" class="t-strong map-device-name">
              {{ short(device.tag || device.name || '未命名器件', 16) }}
            </text>
            <text :x="LEFT_X + 48" y="69" class="t-muted map-device-sub">
              {{ short(mapSubtitle, 24) }}
            </text>

            <g
              v-for="(row, index) in rows"
              :key="row.port.id"
              class="map-row"
              :class="{ selected: selectedRow?.port.id === row.port.id, dim: selectedRow && selectedRow.port.id !== row.port.id }"
              @click="selectPort(row.port.id)"
            >
              <title>{{ `${row.port.id} ${row.port.name || row.roleText} · ${bindingLabel(row)}` }}</title>
              <rect
                :x="LEFT_X + 8"
                :y="rowTop(index) + 3"
                :width="LEFT_W - 16"
                height="36"
                rx="8"
                :class="selectedRow?.port.id === row.port.id ? 'port-row-active' : 'port-row'"
              />
              <rect
                :x="LEFT_X + 14"
                :y="rowTop(index) + 10"
                width="30"
                height="22"
                rx="5"
                class="port-pill"
              />
              <text
                :x="LEFT_X + 29"
                :y="rowTop(index) + 25"
                text-anchor="middle"
                class="t-strong mono port-id"
              >{{ short(row.port.id, 4) }}</text>
              <text :x="LEFT_X + 52" :y="rowTop(index) + 19" class="t-strong port-name">
                {{ short(row.port.name || row.roleText, 14) }}
              </text>
              <text :x="LEFT_X + 52" :y="rowTop(index) + 33" class="t-faint port-role">
                {{ row.roleText }} · 端口 {{ row.port.id }}
              </text>

              <line
                :x1="LEFT_X + LEFT_W - 8"
                :y1="rowTop(index) + 21"
                :x2="RIGHT_X"
                :y2="rowTop(index) + 21"
                :class="row.bound ? 'wire-line' : 'wire-line unbound'"
              />
              <circle
                :cx="LEFT_X + LEFT_W - 8"
                :cy="rowTop(index) + 21"
                r="3"
                :class="row.bound ? 'node-dot' : 'node-dot unbound'"
              />
              <circle
                :cx="RIGHT_X"
                :cy="rowTop(index) + 21"
                r="3"
                :class="row.bound ? 'node-dot' : 'node-dot unbound'"
              />

              <g class="target-card" :class="{ dim: selectedRow && selectedRow.port.id !== row.port.id }" @click.stop="selectPort(row.port.id)">
                <rect
                  :x="RIGHT_X"
                  :y="rowTop(index) + 3"
                  :width="RIGHT_W"
                  height="36"
                  rx="8"
                  :class="row.bound ? (selectedRow?.port.id === row.port.id ? 'target-rect active' : 'target-rect') : 'target-rect empty'"
                />
                <template v-if="row.primary">
                  <text :x="RIGHT_X + 12" :y="rowTop(index) + 18" class="t-strong target-main mono">
                    {{ short(`${row.primary.connectorCode} · 孔 ${row.primary.pin}`, 18) }}
                  </text>
                  <text :x="RIGHT_X + 12" :y="rowTop(index) + 32" class="t-muted target-sub">
                    {{ short([row.primary.signal || '未命名网络', wireSummary(row.primary) || '未布导线', row.primary.peer ? `→ ${row.primary.peer}` : ''].filter(Boolean).join(' · '), 34) }}
                  </text>
                  <g v-if="row.extraCount > 0">
                    <rect :x="RIGHT_X + RIGHT_W - 42" :y="rowTop(index) + 9" width="32" height="16" rx="8" class="more-pill" />
                    <text :x="RIGHT_X + RIGHT_W - 26" :y="rowTop(index) + 20.5" text-anchor="middle" class="t-muted more-text">
                      +{{ row.extraCount }}
                    </text>
                  </g>
                </template>
                <template v-else>
                  <text :x="RIGHT_X + 12" :y="rowTop(index) + 18" class="t-warn target-main">未绑定孔位</text>
                  <text :x="RIGHT_X + 12" :y="rowTop(index) + 32" class="t-faint target-sub">
                    在线束孔位表把孔绑定到端口 {{ row.port.id }}
                  </text>
                </template>
              </g>
            </g>
          </svg>
        </div>

        <div class="selected-bar" :class="{ miss: selectedRow && !selectedRow.bound }">
          <span class="sb-label">当前端口</span>
          <span class="port-code mono">{{ selectedRow?.port.id }}</span>
          <span class="sb-name">{{ selectedRow?.port.name || selectedRow?.roleText }}</span>
          <span class="sb-role">{{ selectedRow?.roleText }}</span>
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
            <template v-else>
              <span class="warn-text">尚未绑定接插件孔位 —— {{ targetHint }}</span>
            </template>
          </span>
          <button
            type="button"
            class="btn sm primary"
            :disabled="!targetConnector"
            :title="targetHint"
            @click="targetConnector && emit('open-connector', targetConnector)"
          >{{ selectedRow?.bound ? '去孔位表改绑' : '去孔位表绑定' }}</button>
        </div>
      </template>
    </section>

    <section v-if="rows.length > 0" class="section-card bind-table">
      <div class="section-head">
        <b>绑定明细</b>
        <span class="note">功能端口 ↔ 接插件孔位 ↔ 网络 ↔ 对端</span>
        <span class="push table-tools">
          <span class="a-filter">
            <button type="button" class="chip" :class="{ on: filter === 'all' }" @click="setFilter('all')">
              全部 <em>{{ counts.total }}</em>
            </button>
            <button type="button" class="chip" :class="{ on: filter === 'unbound' }" @click="setFilter('unbound')">
              未绑定 <em>{{ counts.unbound }}</em>
            </button>
          </span>
          <span class="pin-stat" :class="counts.bound === counts.total ? 'ok' : 'miss'">
            {{ counts.bound }} / {{ counts.total }} 已绑定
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
                  <span class="a-role">{{ row.roleText }}</span>
                </div>
              </td>
              <td>
                <template v-if="row.bound">
                  <span class="mono b-conn">{{ bindingLabel(row) }}</span>
                </template>
                <span v-else class="a-pin-miss">未绑定</span>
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
                >去绑定</button>
              </td>
            </tr>
          </tbody>
          <tbody v-else>
            <tr>
              <td colspan="7" class="empty-filter">
                {{ filter === 'unbound' ? '这台器件没有未绑定的端口' : '还没有端口绑定记录' }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </section>
</template>

<style scoped src="./DevicePinsPanel.css"></style>