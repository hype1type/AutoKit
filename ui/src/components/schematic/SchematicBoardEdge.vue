<script setup lang="ts">
/** 原理图上的一条边：真实导线（可点选，显示线号）或供电 / 搭铁归属线（虚线）。 */
import { computed } from 'vue'

import type { RenderedBoardEdge } from '../../ui/schematicBoardLayout'
import type { SchematicPalette } from '../../ui/schematicStyle'
import { wireHalo } from '../../ui/schematicStyle'
import { annotationWidth } from '../../ui/wireAnnotation'

const props = defineProps<{
  edge: RenderedBoardEdge
  color: string
  labelVisible: boolean
  selected: boolean
  focused: boolean
  dimmed: boolean
  issue: boolean
  palette: SchematicPalette
}>()

const emit = defineEmits<{
  (e: 'pick', id: string): void
}>()

const kindColor = computed(() => {
  if (props.edge.kind === 'supply') return props.palette.warn
  if (props.edge.kind === 'ground') return props.palette.ok
  return props.color || props.palette.wireFallback
})
const dash = computed(() => {
  if (props.edge.kind === 'supply') return '6 4'
  if (props.edge.kind === 'ground') return '2 4'
  return undefined
})
const active = computed(() => props.selected || props.focused)
const opacity = computed(() => (props.dimmed ? 0.14 : 1))
const labelWidth = computed(() => Math.max(30, annotationWidth(props.edge.label, 10) + 12))
const labelBox = computed(() => ({
  x: props.edge.labelPoint.x - labelWidth.value / 2,
  y: props.edge.labelPoint.y - 9,
  w: labelWidth.value,
  h: 18
}))
const bridgeRadius = 5
function bridgePath(x: number, y: number, axis: 'h' | 'v'): string {
  return axis === 'h'
    ? `M ${x - bridgeRadius} ${y} A ${bridgeRadius} ${bridgeRadius} 0 0 1 ${x + bridgeRadius} ${y}`
    : `M ${x} ${y + bridgeRadius} A ${bridgeRadius} ${bridgeRadius} 0 0 1 ${x} ${y - bridgeRadius}`
}
const showLabel = computed(() => props.edge.kind === 'wire' && (props.labelVisible || active.value))
const interactive = computed(() => props.edge.kind === 'wire')
</script>

<template>
  <g class="board-edge" :class="{ dimmed, interactive }" :data-edge="edge.key">
    <template v-if="interactive">
      <path
        :d="edge.d"
        fill="none"
        stroke="transparent"
        stroke-width="12"
        stroke-linecap="round"
        stroke-linejoin="round"
        class="edge-hit"
        @click.stop="emit('pick', edge.wireId)"
      />
      <path
        :d="edge.d"
        fill="none"
        :stroke="wireHalo(issue ? palette.error : kindColor, palette)"
        :stroke-width="active ? 5.4 : 4"
        stroke-linecap="round"
        stroke-linejoin="round"
        :opacity="opacity * 0.82"
        pointer-events="none"
      />
    </template>
    <path
      :d="edge.d"
      fill="none"
      :stroke="issue ? palette.error : kindColor"
      :stroke-width="selected ? 2.7 : active ? 2.2 : edge.kind === 'wire' ? 1.6 : 1.2"
      :stroke-dasharray="dash"
      stroke-linecap="round"
      stroke-linejoin="round"
      :opacity="opacity"
      :pointer-events="interactive ? 'stroke' : 'none'"
      class="edge-line"
    />
    <!-- 2.5 / LG-02：与不相连导线交叉处画半圆跨线桥，先铺纸底把直线断开再画弧 -->
    <g v-if="edge.bridges && edge.bridges.length > 0" :opacity="opacity" pointer-events="none">
      <template v-for="(b, i) in edge.bridges" :key="i">
        <circle :cx="b.x" :cy="b.y" :r="bridgeRadius + 0.4" :fill="palette.paper" />
        <path
          :d="bridgePath(b.x, b.y, b.axis)"
          fill="none"
          :stroke="issue ? palette.error : kindColor"
          stroke-width="1.6"
          stroke-linecap="round"
        />
      </template>
    </g>
    <g v-if="showLabel" :opacity="opacity" pointer-events="none">
      <rect
        :x="labelBox.x"
        :y="labelBox.y"
        :width="labelBox.w"
        :height="labelBox.h"
        rx="4"
        :fill="selected ? palette.accentSoft : palette.panel"
        :stroke="issue ? palette.error : selected ? palette.accent : palette.border"
        stroke-width="0.9"
      />
      <text
        :x="edge.labelPoint.x"
        :y="edge.labelPoint.y + 3.5"
        text-anchor="middle"
        :fill="issue ? palette.error : palette.text"
        font-size="10"
        class="mono"
      >{{ edge.label }}</text>
    </g>
    <circle
      v-if="issue"
      :cx="edge.labelPoint.x"
      :cy="edge.labelPoint.y - (showLabel ? 14 : 0)"
      r="5"
      :fill="palette.error"
      pointer-events="none"
    />
    <text
      v-if="issue"
      :x="edge.labelPoint.x"
      :y="edge.labelPoint.y - (showLabel ? 14 : 0) + 3"
      text-anchor="middle"
      fill="#fff"
      font-size="8.5"
      font-weight="700"
      pointer-events="none"
    >!</text>
  </g>
</template>

<style scoped>
.mono {
  font-family: var(--font-mono);
}
text {
  user-select: none;
}
.interactive .edge-hit {
  cursor: pointer;
}
.edge-line {
  transition: opacity 0.12s ease, stroke-width 0.12s ease;
}
.interactive:hover .edge-line {
  stroke-width: 2.4;
}
</style>