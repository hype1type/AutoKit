<script setup lang="ts">
/** 现代线束图单行图例（左下角）：与页眉 / 图框同一套视觉，打印与屏幕共用。 */
import type { BoardPalette } from '../../ui/harnessBoard/boardPalette'

defineProps<{
  palette: BoardPalette
  x: number
  y: number
}>()
</script>

<template>
  <g class="hd-legend" :transform="`translate(${x} ${y})`" pointer-events="none">
    <line x1="0" y1="-3" x2="22" y2="-3" :stroke="palette.ink" stroke-width="2.6" />
    <text x="27" y="0" :fill="palette.muted" font-size="8.5">主干束（粗细=断面）</text>
    <path d="M 119 -7 H 133 A 4 4 0 0 1 133 1 H 119 A 4 4 0 0 1 119 -7 Z" fill="none" :stroke="palette.ink" stroke-width="1.4" />
    <text x="138" y="0" :fill="palette.muted" font-size="8.5">接插件护套</text>
    <circle cx="204" cy="-3" r="4" fill="none" :stroke="palette.ink" stroke-width="1.5" />
    <text x="213" y="0" :fill="palette.muted" font-size="8.5">分支点</text>
    <circle cx="252" cy="-3" r="4" fill="none" :stroke="palette.splice" stroke-width="1.5" />
    <circle cx="252" cy="-3" r="1.8" :fill="palette.splice" />
    <text x="261" y="0" :fill="palette.muted" font-size="8.5">并接点</text>
    <circle cx="300" cy="-3" r="2.6" :fill="palette.ink" />
    <text x="308" y="0" :fill="palette.muted" font-size="8.5">端子 / 孔位</text>
    <line x1="372" y1="-3" x2="388" y2="-3" :stroke="palette.info" stroke-width="1.2" stroke-dasharray="4 3" />
    <circle cx="390" cy="-3" r="2.8" fill="none" :stroke="palette.info" stroke-width="1.2" />
    <text x="398" y="0" :fill="palette.muted" font-size="8.5">未展开分支</text>
    <text x="458" y="0" :fill="palette.dimText" font-size="8.5">颜色=线色 · ×空置 · ○预留</text>
  </g>
</template>