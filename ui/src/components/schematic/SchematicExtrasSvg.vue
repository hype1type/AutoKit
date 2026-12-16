<script setup lang="ts">
/** 备用 / 空置 / 悬空孔行：虚线画出来，点击选中看详情。 */
import {
  SCHEMATIC_GEOM,
  truncate,
  type LayoutExtraRow,
  type SchematicPalette
} from '../../ui/schematic'

const props = defineProps<{
  extras: LayoutExtraRow[]
  p: SchematicPalette
  width: number
  selectedPin: string
}>()

const emit = defineEmits<{
  select: [pin: string]
}>()

const G = SCHEMATIC_GEOM
const startX = G.leftX + G.leftW
const META: Record<string, { label: string; tip: string }> = {
  spare: { label: '备用孔', tip: '备用 · 不接线' },
  empty: { label: '空置孔', tip: '空置 · 装盲堵' },
  dangling: { label: '悬空孔', tip: '已用但未接线' }
}

function isSelected(row: LayoutExtraRow): boolean {
  return props.selectedPin !== '' && props.selectedPin === row.pin.no
}

function subOf(row: LayoutExtraRow): string {
  if (row.kind === 'dangling') return truncate(row.pin.signal || row.pin.desc || '已用但未接线', 140, 10.5)
  return truncate(row.pin.signal || row.pin.desc || '—', 140, 10.5)
}

function strokeOf(row: LayoutExtraRow): string {
  if (isSelected(row)) return props.p.accent
  if (row.kind === 'dangling') return props.p.error
  return props.p.border
}

function tintOf(row: LayoutExtraRow): string {
  if (isSelected(row)) return props.p.accentSoft
  if (row.kind === 'dangling') return props.p.errorSoft
  return 'none'
}
</script>

<template>
  <g
    v-for="row in extras"
    :key="row.key"
    class="extra-row"
    :class="[row.kind, { selected: isSelected(row) }]"
  >
    <title>{{ META[row.kind].label }} {{ row.pin.no }} {{ subOf(row) }}</title>
    <rect
      v-if="tintOf(row) !== 'none'"
      x="12"
      :y="row.y - 29"
      :width="width - 24"
      height="58"
      rx="10"
      :fill="tintOf(row)"
    />
    <line
      :class="row.kind === 'spare' ? 'spare-line' : 'extra-line'"
      :x1="startX"
      :y1="row.y"
      :x2="G.busX"
      :y2="row.y"
      :stroke="row.kind === 'dangling' ? p.error : p.faint"
      stroke-width="1.6"
      :stroke-dasharray="row.kind === 'empty' ? '2 5' : '6 5'"
    />
    <text
      :x="(startX + G.busX) / 2"
      :y="row.y - 8"
      text-anchor="middle"
      :fill="row.kind === 'dangling' ? p.error : p.muted"
      font-size="10.5"
      font-weight="600"
      :font-family="p.font"
    >
      {{ META[row.kind].tip }}
    </text>
    <rect
      :x="G.leftX"
      :y="row.y - 23"
      :width="G.leftW"
      height="46"
      rx="8"
      :fill="row.kind === 'dangling' ? p.errorSoft : p.panel"
      :stroke="strokeOf(row)"
      :stroke-width="isSelected(row) ? 1.8 : 1.2"
      stroke-dasharray="5 4"
    />
    <circle
      :cx="G.leftX + 24"
      :cy="row.y"
      r="13"
      :fill="p.panelAlt"
      :stroke="strokeOf(row)"
      stroke-width="1"
      stroke-dasharray="4 3"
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
      {{ truncate(row.pin.no, 18, 12) }}
    </text>
    <text
      :x="G.leftX + 46"
      :y="row.y - 4"
      :fill="row.kind === 'dangling' ? p.error : p.muted"
      font-size="12"
      font-weight="600"
      :font-family="p.font"
    >
      {{ META[row.kind].label }}
    </text>
    <text :x="G.leftX + 46" :y="row.y + 12" :fill="p.muted" font-size="10" :font-family="p.font">
      {{ subOf(row) }}
    </text>
    <rect
      class="hit extra-hit"
      data-interactive="1"
      :x="G.leftX"
      :y="row.y - 23"
      :width="G.leftW"
      height="46"
      rx="8"
      fill="transparent"
      style="cursor: pointer"
      @click.stop="emit('select', row.pin.no)"
    />
  </g>
</template>