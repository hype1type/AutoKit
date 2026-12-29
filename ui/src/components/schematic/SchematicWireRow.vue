<script setup lang="ts">
/** 图纸表格的一行导线：孔位/信号 → 带两行标注的线号 → 对端孔或并接点（并接点由外层浮层绘制）。 */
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
import { projectionToneStyle } from '../../ui/schematicStyle'
import type { ProjectedPinMark } from '../../ui/schematicProjection'

const props = defineProps<{
  row: LayoutWireRow
  p: SchematicPalette
  width: number
  selected: boolean
  outlineIds: string[]
  pinMark?: ProjectedPinMark | null
}>()

const emit = defineEmits<{
  select: [wireId: string]
  drill: [connectorId: string]
}>()

const G = SCHEMATIC_GEOM
const startX = G.leftX + G.leftW + 6
const markX = G.leftX + 150
const markW = 98
const endXForRow = computed(() => (props.row.row.farNode ? G.busX - 6 : G.busX + 6))

const rawLabel = computed(() => {
  const w = props.row.row.wire
  const base = wireLabel(w)
  return w.group ? `${base} [${w.group}]` : base
})
const label = computed(() => truncate(rawLabel.value, 270, 10.5))
const labelWidth = computed(() => Math.min(304, Math.max(80, textWidth(label.value, 10.5) + 26)))
const chipX = computed(() => (startX + endXForRow.value) / 2 - labelWidth.value / 2)
const subLabel = computed(() => {
  const w = props.row.row.wire
  return truncate(`${sizeText(w.size)} mm² · ${colorText(w.color, w.color2)}`, 260, 8.5)
})
const arrowPoints = computed(() => {
  const y = props.row.y
  if (props.row.row.outward) {
    const tip = startX - 2
    return `${tip},${y} ${tip + 8},${y - 4} ${tip + 8},${y + 4}`
  }
  const tip = endXForRow.value + 4
  return `${tip},${y} ${tip - 8},${y - 4} ${tip - 8},${y + 4}`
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
  if (parts.length > 0) {
    return truncate(`${parts.join(' · ')}${farClickable.value ? ' · 点击下钻' : ''}`, 236, 9.5)
  }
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
  const far = line.farNode
    ? `并接点 ${line.farNode.label}`
    : line.far.no
      ? `${line.farCode}.${line.far.no}`
      : line.farCode
  const mark = props.pinMark ? `\n逻辑关联：${props.pinMark.markerDetail}` : ''
  return `${wireLabel(w)} ${colorText(w.color, w.color2)}${w.group ? ` · 线组 ${w.group}` : ''}\n${line.near.signal || line.near.no} → ${far || '未知对端'}${mark}`
})
const tint = computed(() => {
  if (props.selected) return props.p.accentSoft
  if (props.row.severity === 'error') return props.p.errorSoft
  if (props.row.severity === 'warn') return props.p.warnSoft
  return 'none'
})
const badgeColor = computed(() => (props.row.severity === 'error' ? props.p.error : props.p.warn))
const markLabel = computed(() => truncate(props.pinMark?.marker ?? '', markW - 12, 8.5))
const markStyle = computed(() =>
  projectionToneStyle(props.pinMark?.tone ?? 'port', props.p)
)
const signalMaxWidth = computed(() => (props.pinMark ? 98 : 170))
const subMaxWidth = computed(() => (props.pinMark ? 98 : 190))
</script>

<template>
  <g class="wire-row" :class="{ selected, ['sev-' + row.severity]: row.severity !== '' }">
    <title>{{ hitTitle }}</title>
    <rect class="row-hover" x="28" :y="row.y - 20" width="944" height="40" rx="5" />
    <rect
      v-if="tint !== 'none'"
      x="28"
      :y="row.y - 20"
      width="944"
      height="40"
      rx="5"
      :fill="tint"
      :stroke="selected ? p.accentBorder : 'none'"
      stroke-width="1"
    />
    <line x1="34" :y1="row.y + 21" x2="966" :y2="row.y + 21" :stroke="p.border" stroke-width="0.7" opacity="0.65" />

    <!-- 本端孔位 / 信号 -->
    <rect
      :x="G.leftX + 8"
      :y="row.y - 11"
      width="24"
      height="22"
      rx="4"
      :fill="p.paper"
      :stroke="row.row.near.wireReq !== null && row.row.near.wireReq !== undefined ? p.borderStrong : p.border"
      stroke-width="0.9"
    />
    <text
      :x="G.leftX + 20"
      :y="row.y + 4"
      text-anchor="middle"
      :fill="p.text"
      font-size="10.5"
      font-weight="700"
      :font-family="p.mono"
    >
      {{ truncate(row.row.near.no, 18, 10.5) }}
    </text>
    <text
      :x="G.leftX + 44"
      :y="row.y - 2.5"
      :fill="p.text"
      font-size="11.5"
      font-weight="600"
      :font-family="p.font"
    >
      {{ truncate(row.row.near.signal || '—', signalMaxWidth, 11.5) }}
    </text>
    <text :x="G.leftX + 44" :y="row.y + 11" :fill="p.muted" font-size="9.5" :font-family="p.font">
      {{ truncate(nearSub, subMaxWidth, 9.5) }}
    </text>
    <!-- 逻辑关联小标：孔位绑定的器件端口 / 保险丝 / 搭铁 / 经过的逻辑导线 -->
    <g v-if="pinMark" class="pin-logical-mark" pointer-events="none">
      <title>{{ pinMark.markerDetail }}</title>
      <rect
        :x="markX"
        :y="row.y - 13"
        :width="markW"
        height="16"
        rx="4"
        :fill="markStyle.fill"
        :stroke="markStyle.stroke"
        stroke-width="0.8"
      />
      <text
        :x="markX + markW / 2"
        :y="row.y - 1.2"
        text-anchor="middle"
        :fill="markStyle.text"
        font-size="8.5"
        font-weight="600"
        :font-family="p.mono"
      >
        {{ markLabel }}
      </text>
    </g>
    <g v-if="row.issues.length > 0" pointer-events="none">
      <circle :cx="G.leftX + 258" :cy="row.y - 10" r="4.2" :fill="badgeColor" :stroke="p.paper" stroke-width="1.2" />
      <text
        :x="G.leftX + 258"
        :y="row.y - 7.4"
        text-anchor="middle"
        :fill="p.paper"
        font-size="7"
        font-weight="700"
        :font-family="p.font"
      >
        !
      </text>
    </g>

    <!-- 导线本体 -->
    <line
      :x1="startX"
      :y1="row.y"
      :x2="endXForRow"
      :y2="row.y"
      :stroke="p.dark ? p.borderStrong : p.wireEdge"
      stroke-width="4.4"
      stroke-linecap="round"
    />
    <line
      :x1="startX"
      :y1="row.y"
      :x2="endXForRow"
      :y2="row.y"
      :stroke="wireColor(row.row.wire.color, p.dark)"
      stroke-width="2.4"
      stroke-linecap="round"
    />
    <line
      v-if="row.row.wire.color2"
      :x1="startX"
      :y1="row.y"
      :x2="endXForRow"
      :y2="row.y"
      :stroke="wireColor(row.row.wire.color2, p.dark)"
      stroke-width="2.4"
      stroke-dasharray="8 6"
      stroke-linecap="butt"
    />
    <line
      class="wire-hit"
      data-interactive="1"
      :x1="startX"
      :y1="row.y"
      :x2="endXForRow"
      :y2="row.y"
      stroke="transparent"
      stroke-width="14"
      pointer-events="stroke"
      style="cursor: pointer"
      @click.stop="emit('select', row.row.wire.id)"
    />
    <polygon :points="arrowPoints" :fill="p.borderStrong" />

    <!-- 线号标签：第一行线号+线组，第二行线径+颜色 -->
    <rect
      :x="chipX"
      :y="row.y - 15"
      :width="labelWidth"
      height="30"
      rx="4"
      :fill="p.paper"
      :stroke="selected ? p.accentBorder : p.border"
      stroke-width="0.8"
      pointer-events="none"
    />
    <rect
      :x="chipX + 5"
      :y="row.y - 10"
      width="3"
      height="20"
      rx="1.5"
      :fill="wireColor(row.row.wire.color, p.dark)"
      pointer-events="none"
    />
    <text
      :x="chipX + labelWidth / 2 + 3"
      :y="row.y - 2"
      text-anchor="middle"
      :fill="p.text"
      font-size="10.5"
      font-weight="600"
      :font-family="p.mono"
      pointer-events="none"
    >
      {{ label }}
    </text>
    <text
      :x="chipX + labelWidth / 2 + 3"
      :y="row.y + 10"
      text-anchor="middle"
      :fill="p.muted"
      font-size="8.5"
      :font-family="p.font"
      pointer-events="none"
    >
      {{ subLabel }}
    </text>

    <!-- 对端接插件（并接点行由浮层负责，不画卡片） -->
    <g v-if="!row.row.farNode">
      <text
        :x="G.rightX + 8"
        :y="row.y - 2"
        :fill="p.text"
        font-size="11.5"
        font-weight="700"
        :font-family="p.mono"
      >
        {{ truncate(farTitle, 190, 11.5) }}
      </text>
      <text :x="G.rightX + 8" :y="row.y + 11" :fill="p.muted" font-size="9.5" :font-family="p.font">
        {{ farSub }}
      </text>
      <text
        v-if="farClickable"
        :x="G.rightX + G.rightW - 16"
        :y="row.y + 4"
        text-anchor="middle"
        :fill="p.accent"
        font-size="15"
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
        :y="row.y - 20"
        :width="G.rightW"
        height="40"
        rx="5"
        fill="transparent"
        style="cursor: pointer"
        @click.stop="emit('drill', row.row.farConnector)"
      />
    </g>

    <!-- 本端整块可点 -->
    <rect
      class="hit near-hit"
      data-interactive="1"
      :x="G.leftX"
      :y="row.y - 20"
      :width="G.leftW"
      height="40"
      rx="5"
      fill="transparent"
      style="cursor: pointer"
      @click.stop="emit('select', row.row.wire.id)"
    />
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