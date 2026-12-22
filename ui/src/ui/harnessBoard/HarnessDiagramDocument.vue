<script setup lang="ts">
/**
 * 线束图独立 SVG 文档（供「出图」单文件 HTML 嵌入）。
 *
 * 与工作台共用同一个 `HarnessDiagramLayer`（新 SVG 画板引擎），不再调用旧 Canvas / boardToSvg。
 * 页眉、图框、标题栏、图例与工作台画面保持同一套现代线束图视觉；白纸浅色，适合打印。
 */
import { computed } from 'vue'

import type { Board } from '../../ui/harnessBoard/boardModel'
import { schematicPalette } from '../../ui/schematicStyle'
import type { DrawingMeta } from '../../ui/drawingSheet'
import HarnessDiagramLayer from '../../components/harness/HarnessDiagramLayer.vue'

const props = defineProps<{
  board: Board
  frame: { x1: number; y1: number; x2: number; y2: number }
  meta: DrawingMeta
  title: string
  subtitle: string
}>()

const pal = schematicPalette(false)
const width = computed(() => Math.max(1, props.frame.x2 - props.frame.x1))
const height = computed(() => Math.max(1, props.frame.y2 - props.frame.y1))
const box = computed(() => ({
  x: Math.max(16, width.value - 250),
  y: Math.max(16, height.value - 54)
}))
</script>

<template>
  <svg
    xmlns="http://www.w3.org/2000/svg"
    class="hd-export-svg"
    :viewBox="`0 0 ${width} ${height}`"
    :width="width"
    :height="height"
    preserveAspectRatio="xMidYMid meet"
  >
    <rect x="0" y="0" :width="width" :height="height" :fill="pal.paper" />
    <rect x="0.5" y="0.5" :width="Math.max(0, width - 1)" :height="Math.max(0, height - 1)" fill="none" :stroke="pal.border" stroke-width="1" />

    <g pointer-events="none">
      <text x="20" y="25" :fill="pal.text" font-size="14" font-weight="700" :font-family="pal.font">{{ title }}</text>
      <text x="20" y="42" :fill="pal.muted" font-size="10" :font-family="pal.font">{{ subtitle }}</text>
    </g>

    <g pointer-events="none">
      <rect :x="box.x" :y="box.y" width="234" height="38" rx="5" :fill="pal.panel" :stroke="pal.border" stroke-width="0.9" />
      <text :x="box.x + 10" :y="box.y + 16" :fill="pal.text" font-size="10.5" font-weight="700" :font-family="pal.font">
        {{ meta.number || meta.code || '—' }}
      </text>
      <text :x="box.x + 10" :y="box.y + 30" :fill="pal.muted" font-size="9" :font-family="pal.font">
        {{ meta.title || meta.name }} · {{ meta.version || '—' }} · {{ meta.date || '' }}
      </text>
    </g>

    <g :transform="`translate(${-frame.x1} ${-frame.y1})`">
      <HarnessDiagramLayer :board="board" :frame="frame" :dark="false" />
    </g>
  </svg>
</template>