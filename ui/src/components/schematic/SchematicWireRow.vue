<script setup lang="ts">
/** 一行导线：本端孔卡 → 导线（含线号/色标/条色）→ 对端孔卡或并接点方向。 */
import { computed } from 'vue'

import {
  SCHEMATIC_GEOM,
  colorText,
  sizeText,
  textWidth,
  truncate,
  wireColor,
  wireLabel,
  type LayoutWireRow,
  type SchematicPalette
} from '../../ui/schematic'

const props = defineProps<{
  row: LayoutWireRow
  p: SchematicPalette
  width: number
  selected: boolean
  outlineIds: string[]
}>()

const emit = defineEmits<{
  select: [wireId: string]
  drill: [connectorId: string]
}>()

const G = SCHEMATIC_GEOM
const startX = G.leftX + G.leftW

const endX = computed(() => (props.row.row.farNode ? G.busX : G.rightX))
const midX = computed(() => (startX + endX.value) / 2)
const label = computed(() => {
  const w = props.row.row.wire
  const base = wireLabel(w)
  return w.group ? `${base} [${w.group}]` : base
})
const labelWidth = computed(() => textWidth(label.value, 11.5) + 16)
const arrowPoints = computed(() => {
  const y = props.row.y
  if (props.row.row.outward) {
    const tip = endX.value - 6
    return `${tip},${y} ${tip - 9},${y - 4.5} ${tip - 9},${y + 4.5}`
  }
  const tip = startX + 6
  return `${tip},${y} ${tip + 9},${y - 4.5} ${tip + 9},${y + 4.5}`
})
const farClickable = computed(() => {
  const id = props.row.row.farConnector
  return id !== '' && props.outlineIds.includes(id)
})
const farTitle = computed(() => {
  const line = props.row.row
  if (line.far.no) return `${line.farCode}.${line.far.no}`
  return line.farCode || '未知对端'
})
const farSub = computed(() => {
  const line = props.row.row
  if (line.farNode) return ''
  const parts = [line.far.signal, line.far.desc].filter((part) => part.trim() !== '')
  if (parts.length > 0) return truncate(parts.join(' · '), 190, 10.5)
  if (line.farCode.startsWith('搭铁')) return '外部搭铁端点'
  if (line.farConnector === '') return '外部 / 跨线束端点'
  return '点击下钻到对端接插件'
})
const nearSub = computed(() => {
  const pin = props.row.row.near
  if (pin.desc) return pin.desc
  if (pin.wireReq !== null && pin.wireReq !== undefined) return `要求 ${sizeText(pin.wireReq)} mm²`
  return '—'
})
const hitTitle = computed(() => {
  const line = props.row.row
  const w = line.wire
  const far = line.farNode ? `并接点 ${line.farNode.label}` : line.far.no ? `${line.farCode}.${line.far.no}` : line.farCode
  return `${wireLabel(w)} ${colorText(w.color, w.color2)}${w.group ? ` · 线组 ${w.group}` : ''}\n${line.near.signal || line.near.no} → ${far || '未知对端'}`
})
const tint = computed(() => {
  if (props.selected) return props.p.accentSoft
  if (props.row.severity === 'error') return props.p.errorSoft
  if (props.row.severity === 'warn') return props.p.warnSoft
  return 'none'
})
const stroke = computed(() => {
  if (props.selected) return props.p.accent
  if (props.row.severity === 'error') return props.p.error
  if (props.row.severity === 'warn') return props.p.warn
  return props.p.border
})
</script>

<template>
  <g class="wire-row" :class="{ selected, ['sev-' + row.severity]: row.severity !== '' }">
    <title>{{ hitTitle }}</title>
    <rect class="row-hover" x="12" :y="row.y - 29" :width="width - 24" height="58" rx="10" />
    <rect
      v-if="tint !== 'none'"
      x="12"
      :y="row.y - 29"
      :width="width - 24"
      height="58"
      rx="10"
      :fill="tint"
      :stroke="selected ? p.accentBorder : 'none'"
      stroke-width="1"
    />

    <!-- 导线：底描边保证白线在浅色纸上也看得见；条色用虚线叠一层 -->
    <line :x1="startX" :y1="row.y" :x2="endX" :y2="row.y" :stroke="p.dark ? p.borderStrong : p.wireEdge" stroke-width="5" stroke-linecap="round" />
    <line
      :x1="startX"
      :y1="row.y"
      :x2="endX"
      :y2="row.y"
      :stroke="wireColor(row.row.wire.color, p.dark)"
      stroke-width="2.6"
      stroke-linecap="round"
    />
    <line
      v-if="row.row.wire.color2"
      :x1="startX"
      :y1="row.y"
      :x2="endX"
      :y2="row.y"
      :stroke="wireColor(row.row.wire.color2, p.dark)"
      stroke-width="2.6"
      stroke-dasharray="9 7"
      stroke-linecap="butt"
    />
    <line
      class="wire-hit"
      data-interactive="1"
      :x1="startX"
      :y1="row.y"
      :x2="endX"
      :y2="row.y"
      stroke="transparent"
      stroke-width="16"
      pointer-events="stroke"
      style="cursor: pointer"
      @click.stop="emit('select', row.row.wire.id)"
    />
    <polygon :points="arrowPoints" :fill="p.borderStrong" />

    <!-- 线上标签 -->
    <circle
      :cx="midX - labelWidth / 2 - 7"
      :cy="row.y - 12.5"
      r="4"
      :fill="wireColor(row.row.wire.color, p.dark)"
      :stroke="p.borderStrong"
      stroke-width="0.8"
    />
    <text
      :x="midX + 4"
      :y="row.y - 8.5"
      text-anchor="middle"
      :fill="p.text"
      font-size="11.5"
      font-weight="600"
      :font-family="p.mono"
    >
      {{ label }}
    </text>
    <text
      v-if="row.row.wire.remark"
      :x="midX"
      :y="row.y + 15"
      text-anchor="middle"
      :fill="p.muted"
      font-size="9.5"
      :font-family="p.font"
    >
      {{ truncate(row.row.wire.remark, 200, 9.5) }}
    </text>

    <!-- 本端孔卡片 -->
    <rect
      :x="G.leftX"
      :y="row.y - 23"
      :width="G.leftW"
      height="46"
      rx="8"
      :fill="p.panel"
      :stroke="stroke"
      :stroke-width="selected ? 1.8 : 1.2"
    />
    <circle
      :cx="G.leftX + 24"
      :cy="row.y"
      r="13"
      :fill="p.panelAlt"
      :stroke="row.row.near.wireReq !== null && row.row.near.wireReq !== undefined ? p.borderStrong : p.border"
      stroke-width="1"
    />
    <text
      :x="G.leftX + 24"
      :y="row.y + 4"
      text-anchor="middle"
      :fill="p.text"
      font-size="12"
      font-weight="700"
      :font-family="p.mono"
    >
      {{ truncate(row.row.near.no, 18, 12) }}
    </text>
    <text :x="G.leftX + 46" :y="row.y - 4" :fill="p.text" font-size="12.5" font-weight="600" :font-family="p.font">
      {{ truncate(row.row.near.signal || '—', 146, 12.5) }}
    </text>
    <text :x="G.leftX + 46" :y="row.y + 12" :fill="p.muted" font-size="10" :font-family="p.font">
      {{ truncate(nearSub, 152, 10) }}
    </text>
    <rect
      class="hit near-hit"
      data-interactive="1"
      :x="G.leftX"
      :y="row.y - 23"
      :width="G.leftW"
      height="46"
      rx="8"
      fill="transparent"
      style="cursor: pointer"
      @click.stop="emit('select', row.row.wire.id)"
    />
    <g v-if="row.issues.length > 0" pointer-events="none">
      <circle
        :cx="G.leftX + G.leftW - 4"
        :cy="row.y - 23"
        r="8"
        :fill="row.severity === 'error' ? p.error : p.warn"
        :stroke="p.paper"
        stroke-width="1.5"
      />
      <text
        :x="G.leftX + G.leftW - 4"
        :y="row.y - 19.5"
        text-anchor="middle"
        fill="var(--color-text-on-accent)"
        font-size="11"
        font-weight="700"
        :font-family="p.font"
      >
        !
      </text>
    </g>

    <!-- 对端孔卡片（并接点行不画框） -->
    <g v-if="!row.row.farNode">
      <rect
        class="far-card"
        :x="G.rightX"
        :y="row.y - 23"
        :width="G.rightW"
        height="46"
        rx="8"
        :fill="p.panel"
        :stroke="farClickable ? p.accentBorder : p.border"
        stroke-width="1.2"
      />
      <text
        :x="G.rightX + 16"
        :y="row.y - 4"
        :fill="p.text"
        font-size="12.5"
        font-weight="700"
        :font-family="p.mono"
      >
        {{ truncate(farTitle, 190, 12.5) }}
      </text>
      <text :x="G.rightX + 16" :y="row.y + 12" :fill="p.muted" font-size="10.5" :font-family="p.font">
        {{ farSub }}
      </text>
      <text
        v-if="farClickable"
        :x="G.rightX + G.rightW - 14"
        :y="row.y + 4.5"
        text-anchor="middle"
        :fill="p.accent"
        font-size="16"
        font-weight="700"
        :font-family="p.font"
      >
        ›
      </text>
      <rect
        v-if="farClickable"
        class="hit far-hit"
        data-interactive="1"
        :x="G.rightX"
        :y="row.y - 23"
        :width="G.rightW"
        height="46"
        rx="8"
        fill="transparent"
        style="cursor: pointer"
        @click.stop="emit('drill', row.row.farConnector)"
      />
    </g>
  </g>
</template>

<style scoped>
.row-hover {
  fill: transparent;
  pointer-events: none;
}
.wire-row:hover .row-hover {
  fill: var(--color-row-hover, #eef2f8);
}
.wire-row.selected:hover .row-hover {
  fill: transparent;
}
</style>