<script setup lang="ts">
/** 备用 / 空置 / 悬空孔行：同样落在接线表里，虚线表示未接线，点击选中看详情。 */
import {
  SCHEMATIC_GEOM,
  truncate,
  type LayoutExtraRow,
  type SchematicPalette
} from '../../ui/schematic'
import { projectionToneStyle } from '../../ui/schematicStyle'
import type { ProjectedPinMark } from '../../ui/schematicProjection'

const props = defineProps<{
  extras: LayoutExtraRow[]
  p: SchematicPalette
  width: number
  selectedPin: string
  marks?: Record<string, ProjectedPinMark>
}>()

const emit = defineEmits<{
  select: [pin: string]
}>()

const G = SCHEMATIC_GEOM
const markX = G.leftX + 150
const markW = 98
const startX = G.leftX + G.leftW + 6
const endX = G.busX + 6
const META: Record<string, { label: string; tip: string }> = {
  spare: { label: '备用孔', tip: '备用 · 不接线' },
  empty: { label: '空置孔', tip: '空置 · 装盲堵' },
  dangling: { label: '悬空孔', tip: '已用但未接线' }
}
const tipWidth: Record<string, number> = { spare: 108, empty: 108, dangling: 118 }

function isSelected(row: LayoutExtraRow): boolean {
  return props.selectedPin !== '' && props.selectedPin === row.pin.no
}

function subOf(row: LayoutExtraRow): string {
  // 有逻辑关联小标时把描述列收窄到小标左侧，避免文字伸到小标下面。
  const maxWidth = markOf(row) ? 98 : 186
  if (row.kind === 'dangling') return truncate(row.pin.signal || row.pin.desc || '已用但未接线', maxWidth, 9.5)
  return truncate(row.pin.signal || row.pin.desc || '—', maxWidth, 9.5)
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

function markOf(row: LayoutExtraRow): ProjectedPinMark | null {
  return props.marks?.[row.pin.no] ?? null
}

function markLabel(row: LayoutExtraRow): string {
  return truncate(markOf(row)?.marker ?? '', markW - 12, 8.5)
}

function markStyle(row: LayoutExtraRow): { fill: string; stroke: string; text: string } {
  return projectionToneStyle(markOf(row)?.tone ?? 'port', props.p)
}

function rowTitle(row: LayoutExtraRow): string {
  const mark = markOf(row)
  const base = `${META[row.kind].label} ${row.pin.no} ${subOf(row)}`
  return mark ? `${base}\n逻辑关联：${mark.markerDetail}` : base
}
</script>

<template>
  <g
    v-for="row in extras"
    :key="row.key"
    class="extra-row"
    :class="[row.kind, { selected: isSelected(row) }]"
  >
    <title>{{ rowTitle(row) }}</title>
    <rect class="row-hover" x="28" :y="row.y - 20" width="944" height="40" rx="5" />
    <rect
      v-if="tintOf(row) !== 'none'"
      x="28"
      :y="row.y - 20"
      width="944"
      height="40"
      rx="5"
      :fill="tintOf(row)"
      :stroke="isSelected(row) ? p.accentBorder : 'none'"
      stroke-width="1"
    />
    <line x1="34" :y1="row.y + 21" x2="966" :y2="row.y + 21" :stroke="p.border" stroke-width="0.7" opacity="0.65" />

    <!-- 本端孔位 -->
    <rect
      :x="G.leftX + 8"
      :y="row.y - 11"
      width="24"
      height="22"
      rx="4"
      :fill="row.kind === 'dangling' ? p.errorSoft : p.paper"
      :stroke="strokeOf(row)"
      stroke-width="0.9"
      stroke-dasharray="4 3"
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
      {{ truncate(row.pin.no, 18, 10.5) }}
    </text>
    <text
      :x="G.leftX + 44"
      :y="row.y - 2.5"
      :fill="row.kind === 'dangling' ? p.error : p.muted"
      font-size="11"
      font-weight="600"
      :font-family="p.font"
    >
      {{ META[row.kind].label }}
    </text>
    <text :x="G.leftX + 44" :y="row.y + 11" :fill="p.muted" font-size="9.5" :font-family="p.font">
      {{ subOf(row) }}
    </text>

    <!-- 逻辑关联小标 -->
    <g v-if="markOf(row)" class="pin-logical-mark" pointer-events="none">
      <title>{{ markOf(row)!.markerDetail }}</title>
      <rect
        :x="markX"
        :y="row.y - 13"
        :width="markW"
        height="16"
        rx="4"
        :fill="markStyle(row).fill"
        :stroke="markStyle(row).stroke"
        stroke-width="0.8"
      />
      <text
        :x="markX + markW / 2"
        :y="row.y - 1.2"
        text-anchor="middle"
        :fill="markStyle(row).text"
        font-size="8.5"
        font-weight="600"
        :font-family="p.mono"
      >
        {{ markLabel(row) }}
      </text>
    </g>

    <!-- 虚线占位 -->
    <line
      :class="row.kind === 'spare' ? 'spare-line' : 'extra-line'"
      :x1="startX"
      :y1="row.y"
      :x2="endX"
      :y2="row.y"
      :stroke="row.kind === 'dangling' ? p.error : p.faint"
      stroke-width="1.5"
      :stroke-dasharray="row.kind === 'empty' ? '2 5' : '6 5'"
    />
    <rect
      :x="G.wireLabelX - tipWidth[row.kind] / 2"
      :y="row.y - 8"
      :width="tipWidth[row.kind]"
      height="16"
      rx="3"
      :fill="p.paper"
      pointer-events="none"
    />
    <text
      :x="G.wireLabelX"
      :y="row.y + 3"
      text-anchor="middle"
      :fill="row.kind === 'dangling' ? p.error : p.muted"
      font-size="9.5"
      font-weight="600"
      :font-family="p.font"
      pointer-events="none"
    >
      {{ META[row.kind].tip }}
    </text>

    <!-- 本端孔位整块可点 -->
    <rect
      class="hit extra-hit"
      data-interactive="1"
      :x="G.leftX"
      :y="row.y - 20"
      :width="G.leftW"
      height="40"
      rx="5"
      fill="transparent"
      style="cursor: pointer"
      @click.stop="emit('select', row.pin.no)"
    />
    <!-- 占位线也可点 -->
    <rect
      class="hit extra-wire-hit"
      data-interactive="1"
      :x="startX"
      :y="row.y - 12"
      :width="endX - startX"
      height="24"
      fill="transparent"
      style="cursor: pointer"
      @click.stop="emit('select', row.pin.no)"
    />
  </g>
</template>

<style scoped>
.row-hover {
  fill: transparent;
  pointer-events: none;
}
.extra-row:hover .row-hover {
  fill: var(--color-row-hover, #eef2f8);
}
.extra-row.selected:hover .row-hover {
  fill: transparent;
}
</style>