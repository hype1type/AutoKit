<script setup lang="ts">
/** C 方案端子正视图：按真实孔号排布，点击孔位直接联动导线/孔位检查器。 */
import { computed } from 'vue'

import type { SchematicDoc } from '../../api/schematic'
import {
  colorText,
  wireColor,
  wireLabel,
  type SchematicPalette,
  type SchematicSelection
} from '../../ui/schematic'
import {
  SHEET,
  countTerminalPins,
  terminalPins,
  type TerminalMetrics,
  type TerminalPinCell,
  type TerminalPinCounts
} from '../../ui/schematicSheet'
import { projectionToneStyle } from '../../ui/schematicStyle'
import type { ProjectedPinMark } from '../../ui/schematicProjection'

const props = defineProps<{
  doc: SchematicDoc
  p: SchematicPalette
  metrics: TerminalMetrics
  selectedWireId: string
  selectedPin: string
  marks?: Record<string, ProjectedPinMark>
}>()

const emit = defineEmits<{
  select: [sel: SchematicSelection]
}>()

const KIND_LABEL: Record<string, string> = {
  wired: '已接线',
  spare: '备用孔',
  empty: '空置孔',
  dangling: '悬空孔'
}

const pins = computed<TerminalPinCell[]>(() => terminalPins(props.doc))
const counts = computed<TerminalPinCounts>(() => countTerminalPins(pins.value))
const innerX = computed(() => props.metrics.shellX + 12)
const innerY = computed(() => props.metrics.shellY + 9)
const midY = computed(() => props.metrics.panelY + props.metrics.panelH / 2)

const tiles = computed(() =>
  pins.value.map((pin, index) => {
    const col = index % props.metrics.cols
    const row = Math.floor(index / props.metrics.cols)
    return {
      pin,
      index,
      x: innerX.value + col * (props.metrics.cell + props.metrics.gap),
      y: innerY.value + row * (props.metrics.cell + props.metrics.gap)
    }
  })
)

const stats = computed(() => [
  { label: '有线', value: counts.value.wired, color: props.p.accent },
  { label: '备用', value: counts.value.spare, color: props.p.warn },
  { label: '空置', value: counts.value.empty, color: props.p.muted },
  { label: '悬空', value: counts.value.dangling, color: counts.value.dangling > 0 ? props.p.error : props.p.muted }
])

function isSelected(pin: TerminalPinCell): boolean {
  if (pin.kind === 'wired' && pin.line !== null) return props.selectedWireId === pin.line.wire.id
  return props.selectedPin === pin.no
}

function dotColor(pin: TerminalPinCell): string {
  if (pin.kind === 'wired' && pin.line !== null) return wireColor(pin.line.wire.color, props.p.dark)
  if (pin.kind === 'dangling') return props.p.error
  if (pin.kind === 'spare') return props.p.warn
  return props.p.border
}

function tileFill(pin: TerminalPinCell, selected: boolean): string {
  if (selected) return props.p.accentSoft
  if (pin.kind === 'dangling') return props.p.errorSoft
  if (pin.kind === 'spare') return props.p.warnSoft
  if (pin.kind === 'wired') return props.p.panel
  return props.p.paper
}

function tileStroke(pin: TerminalPinCell, selected: boolean): string {
  if (selected) return props.p.accent
  if (pin.kind === 'wired' && pin.line !== null) return wireColor(pin.line.wire.color, props.p.dark)
  if (pin.kind === 'dangling') return props.p.error
  if (pin.kind === 'spare') return props.p.warn
  return props.p.border
}

function markOf(pin: TerminalPinCell): ProjectedPinMark | null {
  return props.marks?.[pin.no] ?? null
}

function markColor(pin: TerminalPinCell): string {
  const mark = markOf(pin)
  return mark ? projectionToneStyle(mark.tone, props.p).stroke : props.p.border
}

function pinTip(pin: TerminalPinCell): string {
  const mark = markOf(pin)
  const logic = mark ? `\n逻辑关联：${mark.markerDetail}` : ''
  if (pin.kind === 'wired' && pin.line !== null) {
    const w = pin.line.wire
    return `${pin.no} 号孔 · ${KIND_LABEL.wired} · ${wireLabel(w)} ${colorText(w.color, w.color2)}${logic}`
  }
  const tail = pin.pin === null ? '' : ' · 点击查看详情'
  return `${pin.no} 号孔 · ${KIND_LABEL[pin.kind]}${tail}${logic}`
}

function pinClickable(pin: TerminalPinCell): boolean {
  return (pin.kind === 'wired' && pin.line !== null) || pin.pin !== null
}

function pickPin(pin: TerminalPinCell): void {
  if (!pinClickable(pin)) return
  if (pin.kind === 'wired' && pin.line !== null) {
    emit('select', { kind: 'wire', id: pin.line.wire.id })
    return
  }
  emit('select', { kind: 'pin', pin: pin.no })
}
</script>

<template>
  <g class="terminal-panel">
    <!-- 面板底 -->
    <rect
      :x="SHEET.terminalPanelX"
      :y="metrics.panelY"
      :width="SHEET.terminalPanelW"
      :height="metrics.panelH"
      rx="6"
      :fill="p.panelAlt"
      :stroke="p.border"
      stroke-width="1"
    />
    <line
      x1="172"
      :y1="metrics.panelY + 12"
      x2="172"
      :y2="metrics.panelBottom - 12"
      :stroke="p.border"
      stroke-width="1"
      stroke-dasharray="3 3"
    />

    <!-- 左：图块说明 -->
    <text x="48" :y="midY - 42" :fill="p.faint" font-size="7.5" letter-spacing="0.7" :font-family="p.mono">
      BLOCK NO.
    </text>
    <text x="48" :y="midY - 22" :fill="p.text" font-size="12" font-weight="700" :font-family="p.font">
      端子正视图
    </text>
    <text x="48" :y="midY - 2" :fill="p.muted" font-size="9" :font-family="p.font">
      按真实孔号排布
    </text>
    <text x="48" :y="midY + 12" :fill="p.muted" font-size="9" :font-family="p.font">
      点击孔位查看连接关系
    </text>
    <text x="48" :y="midY + 32" :fill="p.faint" font-size="9" :font-family="p.mono">
      孔数 {{ doc.cavities }}
    </text>

    <!-- 中：端子壳与孔位 -->
    <rect
      :x="metrics.shellX - 3"
      :y="metrics.shellY + metrics.shellH / 2 - 11"
      width="4"
      height="22"
      rx="2"
      :fill="p.border"
    />
    <rect
      :x="metrics.shellX + metrics.shellW - 1"
      :y="metrics.shellY + metrics.shellH / 2 - 11"
      width="4"
      height="22"
      rx="2"
      :fill="p.border"
    />
    <rect
      :x="metrics.shellX"
      :y="metrics.shellY"
      :width="metrics.shellW"
      :height="metrics.shellH"
      rx="8"
      :fill="p.panel"
      :stroke="p.borderStrong"
      stroke-width="1.4"
    />

    <g
      v-for="tile in tiles"
      :key="tile.pin.no"
      class="pin-tile"
      :class="[`pin-${tile.pin.kind}`, { selected: isSelected(tile.pin) }]"
      :data-interactive="pinClickable(tile.pin) ? '1' : undefined"
      :style="{ cursor: pinClickable(tile.pin) ? 'pointer' : 'default' }"
      @click.stop="pickPin(tile.pin)"
    >
      <title>{{ pinTip(tile.pin) }}</title>
      <rect
        v-if="isSelected(tile.pin)"
        :x="tile.x - 2"
        :y="tile.y - 2"
        :width="metrics.cell + 4"
        :height="metrics.cell + 4"
        rx="6"
        fill="none"
        :stroke="p.accent"
        stroke-width="1.8"
      />
      <rect
        :x="tile.x"
        :y="tile.y"
        :width="metrics.cell"
        :height="metrics.cell"
        rx="4"
        :fill="tileFill(tile.pin, isSelected(tile.pin))"
        :stroke="tileStroke(tile.pin, isSelected(tile.pin))"
        :stroke-width="isSelected(tile.pin) ? 1.8 : 1"
      />
      <text
        :x="tile.x + metrics.cell / 2"
        :y="tile.y + 15.5"
        text-anchor="middle"
        :fill="tile.pin.kind === 'empty' ? p.muted : p.text"
        font-size="9.5"
        font-weight="600"
        :font-family="p.mono"
      >
        {{ tile.pin.no }}
      </text>
      <circle
        :cx="tile.x + metrics.cell / 2"
        :cy="tile.y + 22.5"
        r="2"
        :fill="dotColor(tile.pin)"
      />
      <circle
        v-if="markOf(tile.pin)"
        class="pin-logical-dot"
        :cx="tile.x + metrics.cell - 5"
        :cy="tile.y + 5"
        r="2.4"
        :fill="markColor(tile.pin)"
        :stroke="p.paper"
        stroke-width="0.9"
      />
    </g>

    <!-- 右：孔位状态统计 -->
    <line
      x1="790"
      :y1="metrics.panelY + 12"
      x2="790"
      :y2="metrics.panelBottom - 12"
      :stroke="p.border"
      stroke-width="1"
      stroke-dasharray="3 3"
    />
    <g v-for="(stat, i) in stats" :key="stat.label">
      <circle cx="808" :cy="midY - 42 + i * 22 - 3" r="2.5" :fill="stat.color" />
      <text x="818" :y="midY - 42 + i * 22" :fill="p.muted" font-size="9.5" :font-family="p.font">
        {{ stat.label }}
      </text>
      <text
        x="958"
        :y="midY - 42 + i * 22 + 1"
        text-anchor="end"
        :fill="stat.color"
        font-size="13"
        font-weight="700"
        :font-family="p.mono"
      >
        {{ stat.value }}
      </text>
    </g>
  </g>
</template>