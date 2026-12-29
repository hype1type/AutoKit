<script setup lang="ts">
/** 接线图底部的逻辑投影：显式逻辑导线的物理实现路径 + 状态 / 未贯通原因。 */
import type { SchematicProjectionLayout } from '../../ui/schematicSheet'
import {
  projectionToneStyle,
  type SchematicPalette
} from '../../ui/schematicStyle'

const props = defineProps<{
  layout: SchematicProjectionLayout
  p: SchematicPalette
}>()

function chipStyle(kind: string): { fill: string; stroke: string; text: string } {
  return projectionToneStyle(kind, props.p)
}

function statusStyle(status: string): { fill: string; stroke: string; text: string } {
  if (status === 'complete') return { fill: props.p.accentSoft, stroke: props.p.accentBorder, text: props.p.accentDeep }
  if (status === 'partial') return { fill: props.p.warnSoft, stroke: props.p.warn, text: props.p.warn }
  return { fill: props.p.panelAlt, stroke: props.p.borderStrong, text: props.p.muted }
}
</script>

<template>
  <g class="logical-projection">
    <text
      x="34"
      :y="layout.headerY"
      :fill="p.text"
      font-size="10.5"
      font-weight="700"
      :font-family="p.font"
    >
      逻辑投影
    </text>
    <text
      x="92"
      :y="layout.headerY"
      :fill="p.muted"
      font-size="8.5"
      :font-family="p.font"
    >
      显式逻辑导线的物理实现路径 · 仅接线图投影（线束图保持纯物理）
    </text>
    <line
      x1="34"
      :y1="layout.dividerY"
      x2="966"
      :y2="layout.dividerY"
      :stroke="p.border"
      stroke-width="0.8"
    />

    <g
      v-for="card in layout.cards"
      :key="card.key"
      class="projection-card"
      :class="`status-${card.status}`"
    >
      <rect
        x="34"
        :y="card.top"
        width="932"
        :height="card.height"
        rx="6"
        :fill="p.panelAlt"
        :stroke="p.border"
        stroke-width="0.9"
      />

      <!-- 逻辑导线编号 -->
      <rect
        :x="card.badgeX"
        :y="card.badgeY"
        :width="card.badgeW"
        height="18"
        rx="4"
        :fill="p.accentSoft"
        :stroke="p.accentBorder"
        stroke-width="0.8"
      />
      <text
        :x="card.badgeX + card.badgeW / 2"
        :y="card.badgeY + 12.5"
        text-anchor="middle"
        :fill="p.accentDeep"
        font-size="9.5"
        font-weight="700"
        :font-family="p.mono"
      >
        {{ card.badgeText }}
      </text>

      <!-- 两端器件端口 -->
      <text
        :x="card.endpointX"
        :y="card.summaryY"
        :fill="p.text"
        font-size="9.5"
        font-weight="600"
        :font-family="p.font"
      >
        {{ card.endpointText }}
      </text>

      <!-- 路径状态 -->
      <rect
        :x="card.summaryX"
        :y="card.badgeY"
        :width="card.summaryW"
        height="18"
        rx="9"
        :fill="statusStyle(card.status).fill"
        :stroke="statusStyle(card.status).stroke"
        stroke-width="0.8"
      />
      <text
        :x="card.summaryX + card.summaryW / 2"
        :y="card.badgeY + 12.5"
        text-anchor="middle"
        :fill="statusStyle(card.status).text"
        font-size="8.5"
        font-weight="600"
        :font-family="p.font"
      >
        {{ card.summaryText }}
      </text>

      <!-- 物理路径 chips -->
      <g v-for="chip in card.chips" :key="`${chip.x}:${chip.y}:${chip.text}`">
        <title>{{ chip.title }}</title>
        <rect
          :x="chip.x"
          :y="chip.y"
          :width="chip.w"
          height="18"
          rx="4"
          :fill="chipStyle(chip.kind).fill"
          :stroke="chipStyle(chip.kind).stroke"
          stroke-width="0.75"
        />
        <text
          :x="chip.x + chip.w / 2"
          :y="chip.y + 12.5"
          text-anchor="middle"
          :fill="chipStyle(chip.kind).text"
          font-size="9"
          :font-family="p.mono"
        >
          {{ chip.text }}
        </text>
        <text
          v-if="chip.arrow"
          :x="chip.x + chip.w + 5.5"
          :y="chip.y + 12.5"
          text-anchor="middle"
          :fill="p.faint"
          font-size="10"
          :font-family="p.font"
        >
          ›
        </text>
      </g>

      <!-- 未贯通原因 / 提示 -->
      <text
        v-for="(note, i) in card.notes"
        :key="`${card.key}:note:${i}`"
        :x="note.x"
        :y="note.y"
        :fill="card.status === 'partial' ? p.warn : p.muted"
        font-size="8.5"
        :font-family="p.font"
      >
        {{ note.text }}
      </text>
    </g>
  </g>
</template>
