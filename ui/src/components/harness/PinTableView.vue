<script setup lang="ts">
import AppSelect from '../common/AppSelect.vue'
/**
 * 接插件孔位表的**只读样式视图**（和编辑用的 12 列孔位表分开）。
 *
 * 给图纸文档、打印和「只想知道这个孔接哪」的时候用：一行一个孔，列是
 * 孔号 / 状态 / 端子代号 / 功能描述 / 线色 / 线径 / 端子系列 / 线号 / 去向。
 * 数据全从孔位表 + 导线表现算（`ui/harnessBoard/pinTable.ts`），这里只画。
 */
import { computed, nextTick, ref, watch } from 'vue'

import type { ConnectorRow, PinRow, PinSetRow, SpliceRow, WireRow } from '../../api/harness'
import type { PartRow } from '../../api/connectorLibrary'
import { paletteFor } from '../../ui/harnessBoard/boardPalette'
import CalcPinBadge from '../power/CalcPinBadge.vue'
import { pinViewRows, type PinViewRow } from '../../ui/harnessBoard/pinTable'
import { WIRE_COLOR_CODES, wireColorLabel } from '../../ui/harnessWire'

const props = defineProps<{
  connector: ConnectorRow
  pins: PinRow[]
  wires: WireRow[]
  connectors: ConnectorRow[]
  splices: SpliceRow[]
  pinSets: PinSetRow[]
  /** 护套在接插件库里的那一条：性别 / 孔数从这里来。 */
  housing?: PartRow | null
  /** 从规则中心 / 电源核算跳过来时要高亮的孔号。 */
  highlightPin?: string
}>()

const emit = defineEmits<{
  /** 点「编辑孔位」：由父组件切进可编辑的孔位表。 */
  (e: 'edit'): void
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

const scrollHost = ref<HTMLElement | null>(null)
watch(
  [() => props.highlightPin, shownRows],
  async () => {
    const pin = String(props.highlightPin ?? '').trim()
    if (!pin) return
    await nextTick()
    const row = Array.from(scrollHost.value?.querySelectorAll<HTMLElement>('tbody tr[data-pin]') ?? [])
      .find((el) => el.dataset.pin === pin)
    row?.scrollIntoView({ block: 'center', behavior: 'smooth' })
  },
  { immediate: true }
)
</script>

<template>
  <div class="pin-table-view">
    <div class="ptv-head">
      <div class="head-main">
        <div class="title">
          <b>{{ connector.code || '未编号' }}</b>
          <span v-if="connector.name" class="name">{{ connector.name }}</span>
          <span class="model">{{ connector.model || '未绑定型号' }}</span>
          <span class="mode-pill">只读</span>
        </div>
        <div class="tags">
          <span class="tag">{{ genderText }}</span>
          <span class="tag">{{ cavities }} 孔</span>
          <span v-if="connector.role" class="tag">{{ connector.role }}</span>
          <span v-for="sheet in connector.sheets" :key="sheet" class="tag">{{ sheet }}</span>
          <span class="counts">
            已用 {{ stats.used }} · 空置 {{ stats.blank }} · 预留 {{ stats.reserved }} / 共 {{ stats.total }}
          </span>
        </div>
      </div>
      <div class="ptv-ops">
        <label class="op">
          <span>线色</span>
          <AppSelect v-model="colorMode">
            <option value="text">中文</option>
            <option value="code">代号</option>
            <option value="chip">色块</option>
          </AppSelect>
        </label>
        <label class="op check">
          <input v-model="hideEmpty" type="checkbox" />
          隐藏空孔
        </label>
        <el-button type="primary" size="small" @click="emit('edit')">编辑孔位</el-button>
      </div>
    </div>

    <div ref="scrollHost" class="ptv-scroll">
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
          <tr
            v-for="row in shownRows"
            :key="row.no"
            :data-pin="row.no"
            :class="[toneOf(row.state), { hl: highlightPin && String(row.no) === String(highlightPin) }]"
          >
            <td class="c-no mono">{{ row.no }}</td>
            <td class="c-state">
              <span class="st" :class="toneOf(row.state)"><i />{{ row.state || '—' }}</span>
            </td>
            <td class="b">
              {{ row.signal || '—' }}
              <CalcPinBadge :connector-id="connector.id" :pin="String(row.no)" />
            </td>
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
    <div class="ptv-foot">
      <span class="foot-hint">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <rect x="5" y="11" width="14" height="9" rx="2" />
          <path d="M8 11V8a4 4 0 0 1 8 0v3" />
        </svg>
        只读视图 · 点右上角「编辑孔位」修改
      </span>
      <span>孔号由护套孔数生成，不可修改</span>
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

.ptv-table tbody tr.hl {
  outline: 2px solid var(--color-accent, #2563eb);
  outline-offset: -2px;
  background: color-mix(in srgb, var(--color-accent, #2563eb) 12%, var(--panel, #fff));
}

.ptv-head {
  flex: 0 0 auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px 12px;
  padding: 11px 14px 10px;
  border-bottom: 1px solid var(--color-border-lighter, #eef1f5);
}

.head-main {
  flex: 0 1 auto;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.title {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 5px 8px;
  min-width: 0;
}

.title b {
  font-family: Consolas, 'Cascadia Mono', monospace;
  font-size: 15px;
  font-weight: 800;
  letter-spacing: 0.01em;
}

.title .name {
  font-size: var(--font-size-md);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text, #1f2430);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.title .model {
  font-family: Consolas, 'Cascadia Mono', monospace;
  font-size: var(--font-size-xs);
  color: var(--color-text-muted, #6b7280);
}

.mode-pill {
  flex: none;
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 7px;
  border-radius: var(--radius-pill);
  background: var(--color-surface-muted, #f0f2f6);
  color: var(--color-text-muted, #6b7280);
  font-size: 10px;
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0.02em;
  white-space: nowrap;
}

.tags {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 4px 7px;
}

.tag {
  padding: 1px 6px;
  border-radius: var(--radius-micro);
  background: var(--color-surface-muted, #f0f2f6);
  color: var(--color-text-muted, #6b7280);
  font-size: var(--font-size-2xs);
  line-height: 17px;
  white-space: nowrap;
}

.ptv-ops {
  margin-left: auto;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 7px 9px;
}

.op {
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: var(--font-size-sm);
  color: var(--muted, #6b7280);
  white-space: nowrap;
}

.op .app-select {
  height: 24px;
  min-height: 0;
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
  margin-left: 3px;
  font-size: var(--font-size-2xs);
  color: var(--color-text-muted, #6b7280);
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.ptv-foot {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 7px 14px;
  border-top: 1px solid var(--color-border-lighter, #eef1f5);
  background: var(--color-surface-subtle, #fbfcfd);
  color: var(--color-text-muted, #6b7280);
  font-size: var(--font-size-2xs);
}

.foot-hint {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}

.foot-hint svg {
  width: 11px;
  height: 11px;
  flex: none;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}

/* Android 平板：只读页右上「编辑孔位」和筛选控件放大到触控高度。 */
html.is-android .ptv-head {
  padding: 10px 12px;
  gap: 7px 10px;
}

html.is-android .ptv-ops {
  gap: 7px 9px;
}

html.is-android .ptv-ops .op .app-select {
  height: 36px;
  min-height: 36px;
  padding: 0 26px 0 9px;
  font-size: var(--font-size-md);
}

html.is-android .ptv-ops .op.check input {
  width: 17px;
  height: 17px;
}

html.is-android .ptv-ops :deep(.el-button) {
  height: 36px;
  padding: 0 15px;
  font-size: var(--font-size-md);
  border-radius: var(--radius-control);
}

html.is-android .ptv-head .tags {
  gap: 4px 7px;
}

html.is-android .ptv-head .counts {
  font-size: var(--font-size-xs);
  white-space: normal;
}

html.is-android .ptv-foot {
  flex-wrap: wrap;
  gap: 4px 10px;
  padding: 7px 12px;
  font-size: var(--font-size-xs);
  line-height: 1.4;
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
