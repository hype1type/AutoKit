<script setup lang="ts">
/** 并接点汇流：同组导线在右列汇到一条竖线与一个圆点，再挂一张可点击的分支卡。 */
import type { LayoutSpliceGroup, SchematicPalette } from '../../ui/schematic'

defineProps<{
  groups: LayoutSpliceGroup[]
  p: SchematicPalette
  selectedId: string
}>()

const emit = defineEmits<{
  select: [id: string]
}>()
</script>

<template>
  <g
    v-for="g in groups"
    :key="g.id"
    class="splice-group"
    :class="{ selected: selectedId === g.id }"
    data-interactive="1"
    style="cursor: pointer"
    @click.stop="emit('select', g.id)"
  >
    <title>并接点 {{ g.label }} · {{ g.wires }} 路（点击查看全部分支）</title>
    <line
      v-if="g.yBottom > g.yTop"
      :x1="g.x"
      :y1="g.yTop"
      :x2="g.x"
      :y2="g.yBottom"
      :stroke="p.junction"
      stroke-width="1.8"
      stroke-linecap="round"
    />
    <circle
      v-if="selectedId === g.id"
      :cx="g.x"
      :cy="g.y"
      r="10"
      fill="none"
      :stroke="p.accent"
      stroke-width="1.8"
    />
    <circle class="junction" :cx="g.x" :cy="g.y" r="5" :fill="p.junction" :stroke="p.paper" stroke-width="1.8" />

    <rect
      :x="g.x + 14"
      :y="g.y - 18"
      width="236"
      height="36"
      rx="5"
      :fill="p.panel"
      :stroke="selectedId === g.id ? p.accent : p.border"
      :stroke-width="selectedId === g.id ? 1.4 : 0.9"
    />
    <text
      :x="g.x + 24"
      :y="g.y - 3"
      :fill="p.text"
      font-size="11"
      font-weight="700"
      :font-family="p.font"
    >
      {{ g.label }} · {{ g.wires }} 路
    </text>
    <text
      :x="g.x + 24"
      :y="g.y + 11"
      :fill="p.muted"
      font-size="9"
      :font-family="p.font"
    >
      点击查看 {{ g.branches.length }} 路分支
    </text>
    <rect
      class="splice-hit"
      :x="g.x - 8"
      :y="g.y - 18"
      width="260"
      height="36"
      fill="transparent"
    />
  </g>
</template>