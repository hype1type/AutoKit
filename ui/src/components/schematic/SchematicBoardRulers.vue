<template>
  <g v-if="width > 0 && height > 0" class="board-rulers" pointer-events="none">
    <rect x="0" y="0" :width="width" height="18" :fill="palette.panelAlt" opacity="0.94" />
    <rect x="0" y="0" width="22" :height="height" :fill="palette.panelAlt" opacity="0.94" />
    <rect x="0" y="0" width="22" height="18" :fill="palette.panel" />
    <line x1="0" :y1="18" :x2="width" :y2="18" :stroke="palette.borderStrong" stroke-width="0.8" />
    <line :x1="22" y1="0" :x2="22" :y2="height" :stroke="palette.borderStrong" stroke-width="0.8" />

    <g v-for="tick in xTicks" :key="'rx-' + tick.value">
      <line :x1="tick.pos" y1="11" :x2="tick.pos" y2="18" :stroke="palette.borderStrong" stroke-width="0.8" />
      <text :x="tick.pos + 3" y="8.5" :fill="palette.muted" font-size="8.5" font-family="Consolas, monospace">
        {{ tick.value }}
      </text>
    </g>
    <g v-for="tick in yTicks" :key="'ry-' + tick.value">
      <line x1="15" :y1="tick.pos" :x2="22" :y2="tick.pos" :stroke="palette.borderStrong" stroke-width="0.8" />
      <text x="2" :y="tick.pos + 9" :fill="palette.muted" font-size="8.5" font-family="Consolas, monospace">
        {{ tick.value }}
      </text>
    </g>
    <rect x="0" y="0" width="22" height="18" :fill="palette.panel" />
    <line x1="0" y1="18" :x2="22" y2="18" :stroke="palette.borderStrong" stroke-width="0.8" />
    <line x1="22" y1="0" x2="22" y2="18" :stroke="palette.borderStrong" stroke-width="0.8" />
  </g>
</template>

<script setup lang="ts">
import { computed, type Ref } from 'vue'

import type { SchematicPalette } from '../../ui/schematicStyle'
import { rulerStep, rulerTicks } from '../../ui/boardArrange'

const props = defineProps<{
  width: number
  height: number
  pan?: { x: number; y: number }
  zoom?: number
  /** 稳定引用盒：父舞台 / 工作台不再直接读取缩放值，标尺组件自己订阅更新。 */
  viewportBox?: {
    pan: Readonly<Ref<{ x: number; y: number }>>
    zoom: Readonly<Ref<number>>
  }
  palette: SchematicPalette
}>()

const viewPan = computed(() => props.viewportBox?.pan.value ?? props.pan ?? { x: 0, y: 0 })
const viewZoom = computed(() => props.viewportBox?.zoom.value ?? props.zoom ?? 1)
const step = computed(() => rulerStep(viewZoom.value))
const xTicks = computed(() => rulerTicks(viewPan.value.x, props.width, viewZoom.value, step.value))
const yTicks = computed(() => rulerTicks(viewPan.value.y, props.height, viewZoom.value, step.value))
</script>