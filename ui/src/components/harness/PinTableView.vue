<script setup lang="ts">
/**
 * 接插件孔位表的**只读样式视图**（和编辑用的 12 列孔位表分开）。
 *
 * 给图纸文档、打印和「只想知道这个孔接哪」的时候用：一行一个孔，列是
 * 孔号 / 状态 / 端子代号 / 功能描述 / 线色 / 线径 / 端子系列 / 线号 / 去向。
 * 数据全从孔位表 + 导线表现算（`ui/harnessBoard/pinTable.ts`），这里只画。
 */
import { computed, ref } from 'vue'

import type { ConnectorRow, PinRow, PinSetRow, SpliceRow, WireRow } from '../../api/harness'
import type { PartRow } from '../../api/electric'
import { paletteFor } from '../../ui/harnessBoard/boardPalette'
import { pinViewRows, type PinViewRow } from '../../ui/harnessBoard/pinTable'
import { WIRE_COLOR_CODES, wireColorLabel } from '../../ui/harnessWire'

const props = defineProps<{
  connector: ConnectorRow
  pins: PinRow[]
  wires: WireRow[]
  connectors: ConnectorRow[]
  splices: SpliceRow[]
  pinSets: PinSetRow[]
  /** 护套在电器库里的那一条：性别 / 孔数从这里来。 */
  housing?: PartRow | null
}>()

/** 线色显示：中文色名 / IEC 代号 / 色块。 */
const colorMode = ref<'text' | 'code' | 'chip'>('text')
const hideEmpty = ref(false)

const rows = computed<PinViewRow[]>(() =>
  pinViewRows(props.connector, props.pins, props.wires, props.connectors, props.splices, props.pinSets)
)

const shownRows = computed(() =>
  hideEmpty.value ? rows.value.filter((row) => row.state === '已用') : rows.value
)

const stats = computed(() => {
  const all = rows.value
  return {
    used: all.filter((row) => row.state === '已用').length,
    blank: all.filter((row) => row.state === '空置').length,
    reserved: all.filter((row) => row.state === '预留').length,
    total: all.length
  }
})

const genderText = computed(() => {
  const g = props.housing?.gender ?? ''
  if (g === 'male') return '公头'
  if (g === 'female') return '母头'
  return g || '—'
})

const cavities = computed(() => props.connector.cavities || props.housing?.cavities || props.pins.length)

function gaugeText(wire: number | null): string {
  if (wire === null || wire === undefined) return '—'
  return `${(wire / 100).toFixed(2).replace(/0$/, '')} mm²`
}

function swatch(color: string): string {
  if (!color) return 'transparent'
  const palette = paletteFor(false)
  return palette.wire[color] ?? palette.wireUnknown
}

function colorText(row: PinViewRow): string {
  if (!row.color) return '—'
  if (colorMode.value === 'code') {
    const a = WIRE_COLOR_CODES[row.color] ?? row.color
    const b = row.color2 ? WIRE_COLOR_CODES[row.color2] ?? row.color2 : ''
    return b ? `${a}-${b}` : a
  }
  return row.color2 ? `${row.color}/${row.color2}` : row.color
}

function toneOf(state: string): string {
  return state === '已用' ? 'used' : state === '预留' ? 'res' : 'blank'
}

function colorTitle(row: PinViewRow): string {
  if (!row.color) return ''
  return row.color2 ? `${wireColorLabel(row.color)} / ${wireColorLabel(row.color2)}` : wireColorLabel(row.color)
}
</script>

<template>
  <div class="pin-table-view">
    <div class="ptv-head">
      <div class="head-main">
        <div class="title">
          <b>{{ connector.code || '未编号' }}</b>
          <span v-if="connector.name" class="name">{{ connector.name }}</span>
          <span class="model">{{ connector.model || '未绑定型号' }}</span>
        </div>
        <div class="tags">
          <span class="tag">{{ genderText }}</span>
          <span class="tag">{{ cavities }} 孔</span>
          <span v-if="connector.role" class="tag">{{ connector.role }}</span>
          <span v-for="sheet in connector.sheets" :key="sheet" class="tag">{{ sheet }}</span>
        </div>
      </div>
      <div class="ptv-ops">
        <label class="op">
          <span>线色</span>
          <select v-model="colorMode">
            <option value="text">中文</option>
            <option value="code">代号</option>
            <option value="chip">色块</option>
          </select>
        </label>
        <label class="op check">
          <input v-model="hideEmpty" type="checkbox" />
          隐藏空孔
        </label>
        <span class="counts">
          已用 {{ stats.used }} · 空置 {{ stats.blank }} · 预留 {{ stats.reserved }} / 共 {{ stats.total }}
        </span>
      </div>
    </div>

    <div class="ptv-scroll">
      <table class="ptv-table">
        <thead>
          <tr>
            <th class="c-no">孔号</th>
            <th class="c-state">状态</th>
            <th>端子代号</th>
            <th>功能描述</th>
            <th class="c-color">线色</th>
            <th class="num">线径</th>
            <th>端子系列</th>
            <th>线号</th>
            <th>去向</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="row in shownRows" :key="row.no" :class="toneOf(row.state)">
            <td class="c-no mono">{{ row.no }}</td>
            <td class="c-state">
              <span class="st" :class="toneOf(row.state)"><i />{{ row.state || '—' }}</span>
            </td>
            <td class="b">{{ row.signal || '—' }}</td>
            <td class="desc" :title="row.desc">{{ row.desc || '—' }}</td>
            <td class="c-color" :title="colorTitle(row)">
              <template v-if="colorMode === 'chip'">
                <span v-if="row.color" class="chips">
                  <i class="chip" :style="{ background: swatch(row.color) }" />
                  <i v-if="row.color2" class="chip" :style="{ background: swatch(row.color2) }" />
                </span>
                <span v-else class="em">—</span>
              </template>
              <template v-else>
                <span :class="{ em: !row.color }">{{ colorText(row) }}</span>
              </template>
            </td>
            <td class="num mono">{{ gaugeText(row.wire) }}</td>
            <td>{{ row.terminal || '—' }}</td>
            <td class="mono">{{ row.wireNo || '—' }}</td>
            <td class="depart" :title="row.depart">{{ row.depart || '—' }}</td>
          </tr>
          <tr v-if="shownRows.length === 0">
            <td colspan="9" class="empty">
              {{ hideEmpty && rows.length > 0 ? '没有已用孔（取消「隐藏空孔」看全部）' : '这张孔位表还没有孔' }}
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<style scoped>
.pin-table-view {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--panel, #fff);
}

.ptv-head {
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 16px;
  padding: 10px 12px;
  border-bottom: 1px solid var(--border, #d9dee5);
}

.head-main {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.title {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}

.title b {
  font-size: 15px;
}

.title .name {
  font-size: var(--font-size-md);
  color: var(--text, #1f2430);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.title .model {
  font-size: var(--font-size-sm);
  color: var(--muted, #6b7280);
}

.tags {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.tag {
  padding: 1px 6px;
  border-radius: var(--radius-micro);
  background: var(--row-hover, #f3f6fb);
  color: var(--muted, #6b7280);
  font-size: var(--font-size-xs);
}

.ptv-ops {
  margin-left: auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px;
}

.op {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: var(--font-size-sm);
  color: var(--muted, #6b7280);
  white-space: nowrap;
}

.op select {
  height: 24px;
  padding: 0 5px;
  border: 1px solid var(--border, #d9dee5);
  border-radius: var(--radius-control);
  background: var(--panel, #fff);
  color: var(--text, #1f2430);
  font: inherit;
  font-size: var(--font-size-sm);
}

.op.check {
  cursor: pointer;
  user-select: none;
}

.op.check input {
  margin: 0;
  cursor: pointer;
}

.counts {
  font-size: var(--font-size-sm);
  color: var(--muted, #6b7280);
  font-variant-numeric: tabular-nums;
}

.ptv-scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
}

.ptv-table {
  width: 100%;
  min-width: 760px;
  border-collapse: collapse;
  font-size: var(--font-size-sm);
}

.ptv-table th {
  position: sticky;
  top: 0;
  z-index: 1;
  padding: 7px 8px;
  border-bottom: 1px solid var(--border, #d9dee5);
  background: var(--panel, #fff);
  color: var(--muted, #6b7280);
  font-weight: var(--font-weight-medium);
  text-align: left;
  white-space: nowrap;
}

.ptv-table td {
  padding: 6px 8px;
  border-bottom: 1px solid var(--border-soft, #eef1f5);
  white-space: nowrap;
}

.ptv-table tr.used {
  background: color-mix(in srgb, var(--accent-soft, #eef2fb) 35%, transparent);
}

.ptv-table tbody tr:hover {
  background: var(--row-hover, #f3f6fb);
}

.c-no {
  width: 46px;
  text-align: center;
}

.c-state {
  width: 74px;
}

.c-color {
  width: 84px;
}

.num {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.mono {
  font-family: Consolas, 'Cascadia Mono', monospace;
  font-size: var(--font-size-sm);
}

.b {
  font-weight: var(--font-weight-semibold);
}

.desc {
  max-width: 240px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.depart {
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.em {
  color: var(--muted, #6b7280);
}

.st {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: var(--font-size-sm);
}

.st i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--muted, #6b7280);
}

.st.used i {
  background: var(--ok, #2e7d32);
}

.st.res i {
  background: var(--accent, #3b58a5);
}

.st.blank i {
  background: var(--border, #c8d0de);
}

.chips {
  display: inline-flex;
  gap: 2px;
  vertical-align: middle;
}

.chip {
  display: inline-block;
  width: 16px;
  height: 12px;
  border-radius: var(--radius-micro);
  border: 1px solid rgba(0, 0, 0, 0.18);
}

.empty {
  padding: 26px 8px;
  text-align: center;
  color: var(--muted, #6b7280);
}
</style>