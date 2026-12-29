<script setup lang="ts">
/** 原理图上的一条边：真实导线 / 显式逻辑导线（均可点选追踪）或供电 / 搭铁归属线（仅展示）。 */
import { computed } from 'vue'

import type { RenderedBoardEdge } from '../../ui/schematicBoardLayout'
import type { SchematicPalette } from '../../ui/schematicStyle'
import { wireHalo } from '../../ui/schematicStyle'
import { wireLabelSize } from '../../ui/wireAnnotation'

const props = withDefaults(defineProps<{
  edge: RenderedBoardEdge
  color: string
  labelVisible: boolean
  selected: boolean
  focused: boolean
  dimmed: boolean
  issue: boolean
  palette: SchematicPalette
  /** halo 整层垫底；line 只画导线；label 最后盖在所有线上面；main 兼容单组件全画。 */
  phase?: 'halo' | 'line' | 'label' | 'main'
}>(), { phase: 'main' })

const emit = defineEmits<{
  (e: 'pick', id: string): void
}>()

const kindColor = computed(() => {
  if (props.edge.kind === 'supply') return props.palette.warn
  if (props.edge.kind === 'ground') return props.palette.ok
  if (props.edge.kind === 'logical') return props.palette.dark ? '#c4b5fd' : '#7c3aed'
  return props.color || props.palette.wireFallback
})
const dash = computed(() => {
  if (props.edge.kind === 'supply') return '6 4'
  if (props.edge.kind === 'ground') return '2 4'
  if (props.edge.kind === 'logical') return '10 4 2 4'
  return undefined
})
const active = computed(() => props.selected || props.focused)
const opacity = computed(() => (props.dimmed ? 0.14 : 1))
const labelSize = computed(() => wireLabelSize(props.edge.label, 10))
const labelLines = computed(() => labelSize.value.lines)
const labelHeight = computed(() => labelSize.value.height)
const labelBox = computed(() => ({
  x: props.edge.labelPoint.x - labelSize.value.width / 2,
  y: props.edge.labelPoint.y - labelHeight.value / 2,
  w: labelSize.value.width,
  h: labelHeight.value
}))
/** 两行标签：第一行线号、第二行规格/信号；单行时保持原来的居中基线。 */
const labelBaselines = computed(() =>
  labelLines.value.length > 1
    ? labelLines.value.map((_, index) => (index === 0 ? -2.5 : 9.5))
    : [3.5]
)
const issueY = computed(
  () => props.edge.labelPoint.y - (showLabel.value ? labelHeight.value / 2 + 5 : 0)
)
const showLabel = computed(() => props.edge.kind === 'logical' || (props.edge.kind === 'wire' && (props.labelVisible || active.value)))
const interactive = computed(() => props.edge.kind === 'wire' || props.edge.kind === 'logical')
/** 逻辑导线标签浮在连线上方，点线或点线号都能选中追踪。 */
const labelClickable = computed(() => props.edge.kind === 'logical')
const showHalo = computed(() => props.edge.kind === 'wire' || (props.edge.kind === 'logical' && active.value))
</script>

<template>
  <g
    v-if="phase === 'halo'"
    class="board-edge-halo"
    :data-edge="edge.key"
    :opacity="opacity * 0.82"
    pointer-events="none"
  >
    <path
      v-if="showHalo"
      :d="edge.d"
      fill="none"
      :stroke="wireHalo(issue ? palette.error : kindColor, palette)"
      :stroke-width="active ? 5.4 : 4"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
  </g>
  <g v-if="phase !== 'halo' && phase !== 'label'" class="board-edge" :class="{ dimmed, interactive }" :data-edge="edge.key">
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
    </template>
    <path
      :d="edge.d"
      fill="none"
      :stroke="issue ? palette.error : kindColor"
      :stroke-width="selected ? 2.7 : active ? 2.2 : edge.kind === 'wire' ? 1.6 : edge.kind === 'logical' ? 1.8 : 1.2"
      :stroke-dasharray="dash"
      stroke-linecap="round"
      stroke-linejoin="round"
      :opacity="opacity"
      :pointer-events="interactive ? 'stroke' : 'none'"
      class="edge-line"
    />
  </g>
  <g
    v-if="phase === 'label' || phase === 'main'"
    class="board-edge-label"
    :class="{ interactive: labelClickable }"
    :data-edge="edge.key"
    :opacity="opacity"
    :pointer-events="labelClickable ? 'auto' : 'none'"
    @click.stop="labelClickable && emit('pick', edge.wireId)"
  >
    <g v-if="showLabel">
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
        v-for="(line, index) in labelLines"
        :key="index"
        :x="edge.labelPoint.x"
        :y="edge.labelPoint.y + (labelBaselines[index] ?? 3.5)"
        text-anchor="middle"
        :fill="issue ? palette.error : palette.text"
        font-size="10"
        class="mono"
      >{{ line }}</text>
    </g>
    <circle
      v-if="issue"
      :cx="edge.labelPoint.x"
      :cy="issueY"
      r="5"
      :fill="palette.error"
      pointer-events="none"
    />
    <text
      v-if="issue"
      :x="edge.labelPoint.x"
      :y="issueY + 3"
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
.interactive .edge-hit,
.board-edge-label.interactive {
  cursor: pointer;
}
.edge-line {
  transition: opacity var(--transition-fast), stroke-width var(--transition-fast);
}
.interactive:hover .edge-line {
  stroke-width: 2.4;
}
</style>