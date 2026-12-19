<script setup lang="ts">
/** 图纸工作台（传统电气图）的底图：A3 图框、标题栏、图例与页眉，全部只读。 */
import { computed } from 'vue'

import type { BoardModel } from '../../ui/schematicBoard'
import type { SchematicPalette } from '../../ui/schematicStyle'

const props = defineProps<{
  model: BoardModel
  bounds: { width: number; height: number }
  palette: SchematicPalette
}>()

const frame = computed(() => ({
  x: 18,
  y: 18,
  w: props.bounds.width - 36,
  h: props.bounds.height - 36
}))
const legend = computed(() => ({
  x: props.bounds.width - 392,
  y: 54,
  w: 358,
  h: 194
}))
const titleBlock = computed(() => ({
  x: props.bounds.width - 392,
  y: props.bounds.height - 132,
  w: 358,
  h: 98
}))
const sheetSub = computed(
  () =>
    `线束号 ${props.model.harnessCode || '—'} · 数据源：导线表 / 孔位表 / 电源定义 · 自动生成，只读视图`
)
</script>

<template>
  <g data-chrome="sheet" pointer-events="none">
    <rect
      :x="frame.x"
      :y="frame.y"
      :width="frame.w"
      :height="frame.h"
      rx="5"
      :fill="palette.paper"
      :stroke="palette.borderStrong"
      stroke-width="1.5"
    />
    <rect
      :x="frame.x + 7"
      :y="frame.y + 7"
      :width="frame.w - 14"
      :height="frame.h - 14"
      fill="none"
      :stroke="palette.border"
      stroke-width="1"
    />

    <text x="44" y="52" :fill="palette.text" font-size="17" font-weight="700">
      {{ model.harnessCode }} {{ model.harnessName }} · 电气原理图
    </text>
    <text x="44" y="70" :fill="palette.muted" font-size="10.5">{{ sheetSub }}</text>
    <text :x="bounds.width - 44" y="52" text-anchor="end" :fill="palette.muted" font-size="10.5">
      第 1 页 / 共 1 页
    </text>
    <line x1="44" y1="80" :x2="bounds.width - 44" y2="80" :stroke="palette.border" stroke-width="0.9" />

    <!-- 图例 -->
    <g :transform="`translate(${legend.x} ${legend.y})`">
      <rect :width="legend.w" :height="legend.h" rx="8" :fill="palette.panel" :stroke="palette.border" stroke-width="1" />
      <text x="12" y="20" :fill="palette.text" font-size="11" font-weight="700">图例 / 说明</text>
      <line x1="12" y1="28" :x2="legend.w - 12" y2="28" :stroke="palette.border" stroke-width="0.8" />

      <rect x="12" y="40" width="24" height="14" rx="3" fill="none" :stroke="palette.borderStrong" stroke-width="1.2" />
      <text x="46" y="51" :fill="palette.muted" font-size="10">接插件（多孔）</text>

      <rect x="12" y="62" width="24" height="14" rx="3" fill="none" :stroke="palette.borderStrong" stroke-width="1.2" />
      <path d="M18 69H30" :stroke="palette.warn" stroke-width="1.8" />
      <text x="46" y="73" :fill="palette.muted" font-size="10">保险丝 / 保护器件</text>

      <path d="M24 84V91M14 91H34M17 95H31M21 99H27" fill="none" :stroke="palette.ok" stroke-width="1.5" stroke-linecap="round" />
      <text x="46" y="95" :fill="palette.muted" font-size="10">搭铁点</text>

      <circle cx="24" cy="114" r="5.5" fill="none" :stroke="palette.borderStrong" stroke-width="1.3" />
      <circle cx="24" cy="114" r="2.2" :fill="palette.junction" />
      <text x="46" y="117" :fill="palette.muted" font-size="10">并接点</text>

      <path d="M12 136H36" :stroke="palette.wireFallback" stroke-width="2.2" stroke-linecap="round" />
      <text x="46" y="139" :fill="palette.muted" font-size="10">导线（按线色，带线号）</text>

      <path d="M12 157H36" fill="none" :stroke="palette.warn" stroke-width="1.6" stroke-dasharray="5 4" stroke-linecap="round" />
      <text x="46" y="160" :fill="palette.muted" font-size="10">供电归属链接</text>

      <path d="M12 178H36" fill="none" :stroke="palette.ok" stroke-width="1.6" stroke-dasharray="2 4" stroke-linecap="round" />
      <text x="46" y="181" :fill="palette.muted" font-size="10">搭铁归属链接</text>
    </g>

    <!-- 标题栏 -->
    <g :transform="`translate(${titleBlock.x} ${titleBlock.y})`">
      <rect :width="titleBlock.w" :height="titleBlock.h" rx="3" :fill="palette.panelAlt" :stroke="palette.borderStrong" stroke-width="1.1" />
      <line x1="0" y1="28" :x2="titleBlock.w" y2="28" :stroke="palette.border" stroke-width="0.8" />
      <line x1="0" y1="53" :x2="titleBlock.w" y2="53" :stroke="palette.border" stroke-width="0.8" />
      <line x1="0" y1="76" :x2="titleBlock.w" y2="76" :stroke="palette.border" stroke-width="0.8" />
      <text x="12" y="19" :fill="palette.text" font-size="11.5" font-weight="700">CarRe · 线束电气原理图（自动生成）</text>
      <text x="12" y="43" :fill="palette.muted" font-size="10">线束号</text>
      <text x="58" y="43" :fill="palette.text" font-size="10.5" font-weight="600">{{ model.harnessCode || '—' }}</text>
      <text x="146" y="43" :fill="palette.muted" font-size="10">图幅</text>
      <text x="180" y="43" :fill="palette.text" font-size="10.5">A3 横向</text>
      <text x="262" y="43" :fill="palette.muted" font-size="10">页次</text>
      <text x="296" y="43" :fill="palette.text" font-size="10.5">1 / 1</text>
      <text x="12" y="67" :fill="palette.muted" font-size="10">线束名称</text>
      <text x="66" y="67" :fill="palette.text" font-size="10.5">{{ model.harnessName || '—' }}</text>
      <text x="12" y="90" :fill="palette.muted" font-size="10">
        元件 {{ model.nodes.length }} · 导线 {{ model.wires.length }} · 校核问题 {{ model.issues.length }}
      </text>
      <text :x="titleBlock.w - 12" y="90" text-anchor="end" :fill="palette.faint" font-size="9.5">拖动调整版面 · 保存后生效</text>
    </g>
  </g>
</template>