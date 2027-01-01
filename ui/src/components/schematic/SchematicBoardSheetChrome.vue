<script setup lang="ts">
/**
 * 图纸工作台（传统电气图）的底图：图框、标题栏、图例与页眉（1.1–1.3）。
 *
 * 标题栏数据来自 `DrawingMeta`（与拓扑图共用解析），图例按 0.2 冻结版绘制：
 * 并接点紫色 ◎、空置 ×+■、预留虚线圆圈等。只读，不绑交互。
 */
import { computed } from 'vue'

import type { BoardModel } from '../../ui/schematicBoard'
import { wireColor, type SchematicPalette } from '../../ui/schematicStyle'
import { fitDrawingText, type DrawingMeta, type LegendItem } from '../../ui/drawingSheet'
import { SYMBOL_LEGEND, SYMBOL_SPECS } from '../../ui/schematicSymbols'
import SchematicSymbol from './SchematicSymbol.vue'

const props = defineProps<{
  model: BoardModel
  /**
   * 宽高拆成两个原始数字，而不是传 `bounds` 对象。
   * 拖动元件时几何每帧重算都会生成新的 `bounds` 对象；传对象会让整张底图（图框 / 图例 / 标题栏 /
   * 几十个符号）在每次 pointermove 都重渲染，这是「标准横向」拖动卡、四区模块不卡的原因。
   */
  width: number
  height: number
  palette: SchematicPalette
  meta: DrawingMeta
}>()

const frame = computed(() => ({
  x: 18,
  y: 18,
  w: props.width - 36,
  h: props.height - 36
}))
const panelW = 384
const legend = computed(() => ({
  x: props.width - panelW - 18,
  y: 54,
  w: panelW,
  h: 284
}))
const titleBlock = computed(() => ({
  x: props.width - panelW - 18,
  y: props.height - 34 - 152,
  w: panelW,
  h: 152
}))

const legendItems: { key: LegendItem['key']; label: string; sub?: string }[] = [
  { key: 'joint', label: '连通点' },
  { key: 'cross', label: '跨线不连' },
  { key: 'splice', label: '并接点（总线柱）' },
  { key: 'ground', label: '搭铁点', sub: 'G1 名称' },
  { key: 'branch', label: '拓扑分支点' },
  { key: 'openBranch', label: '未画分支断口' },
  { key: 'male', label: '公头（插头）' },
  { key: 'female', label: '母头（插座）' },
  { key: 'blank', label: '空置孔（盲堵）' },
  { key: 'reserved', label: '预留孔' },
  { key: 'wire', label: '导线按线色 / 线号', sub: 'W0001 0.75 R' }
]

function cut(text: string, maxPx: number, px = 9.3): string {
  return fitDrawingText(text, maxPx, px)
}

const sheetSub = computed(
  () => `${props.meta.status} · 数据源：导线表 / 孔位表 / 电源定义 · 自动生成`
)
const latestRev = computed(() =>
  props.meta.latestRevision !== '' ? `${props.meta.date} · ${props.meta.latestRevision}` : `日期 ${props.meta.date}`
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

    <!-- 页眉 -->
    <text x="44" y="50" :fill="palette.text" font-size="17" font-weight="700">
      {{ cut(`${meta.code}  ${meta.name} · ${meta.kind}`, width - 360, 17) }}
    </text>
    <text x="44" y="69" :fill="palette.muted" font-size="10">{{ cut(sheetSub, width - 360, 10) }}</text>
    <text :x="width - 44" y="50" text-anchor="end" :fill="palette.text" font-size="10.5" font-weight="600">
      图号 {{ meta.number }} · 版本 {{ meta.version }} · 第 {{ meta.page }} / {{ meta.pages }} 页
    </text>
    <line x1="44" y1="80" :x2="width - 44" y2="80" :stroke="palette.border" stroke-width="0.9" />

    <!-- 图例（0.2 冻结符号） -->
    <g :transform="`translate(${legend.x} ${legend.y})`">
      <rect :width="legend.w" :height="legend.h" rx="8" :fill="palette.panel" :stroke="palette.border" stroke-width="1" />
      <text x="12" y="19" :fill="palette.text" font-size="11" font-weight="700">图例 · 符号与标注（0.2 冻结版）</text>
      <line x1="12" y1="27" :x2="legend.w - 12" y2="27" :stroke="palette.border" stroke-width="0.8" />

      <g v-for="(item, i) in legendItems" :key="item.key" :transform="`translate(${12 + (i % 2) * 186} ${44 + Math.floor(i / 2) * 22})`">
        <!-- 符号在 (14, 0) 附近，标签从 x=34 起 -->
        <template v-if="item.key === 'joint'">
          <path d="M4 0H24M14 -7V7" :stroke="palette.text" stroke-width="1.2" />
          <circle cx="14" cy="0" r="2.6" :fill="palette.text" />
        </template>
        <template v-else-if="item.key === 'cross'">
          <path d="M4 0H11M17 0H24M14 -7V7" fill="none" :stroke="palette.text" stroke-width="1.2" />
          <path d="M11 0A3 3 0 0 1 17 0" fill="none" :stroke="palette.text" stroke-width="1.2" />
        </template>
        <template v-else-if="item.key === 'splice'">
          <rect x="10" y="-8" width="8" height="16" rx="4" fill="none" :stroke="palette.junction" stroke-width="1.4" />
          <circle cx="10" cy="-3.5" r="1.6" :fill="palette.junction" />
          <circle cx="10" cy="3.5" r="1.6" :fill="palette.junction" />
          <circle cx="18" cy="-2.5" r="1.6" :fill="palette.paper" :stroke="palette.junction" stroke-width="1" />
          <circle cx="18" cy="2.5" r="1.6" :fill="palette.paper" :stroke="palette.junction" stroke-width="1" />
        </template>
        <template v-else-if="item.key === 'ground'">
          <path d="M14 -7V0M6 0H22M9 3H19M12 6H16" fill="none" :stroke="palette.warn" stroke-width="1.4" stroke-linecap="round" />
        </template>
        <template v-else-if="item.key === 'branch'">
          <circle cx="14" cy="0" r="4" :fill="palette.paper" :stroke="palette.text" stroke-width="1.3" />
          <text x="14" y="2.5" text-anchor="middle" :fill="palette.text" font-size="7">A</text>
        </template>
        <template v-else-if="item.key === 'openBranch'">
          <path d="M4 5L18 -5" fill="none" :stroke="palette.warn" stroke-width="1.3" stroke-dasharray="3 2.4" />
          <circle cx="20" cy="-6" r="2.8" :fill="palette.paper" :stroke="palette.warn" stroke-width="1.3" />
        </template>
        <template v-else-if="item.key === 'male' || item.key === 'female'">
          <rect x="4" y="-6" width="20" height="12" rx="3.5" fill="none" :stroke="palette.text" :stroke-width="item.key === 'male' ? 1.7 : 1.3" />
          <path v-if="item.key === 'male'" d="M11 6H17V9.4H11Z" :fill="palette.text" />
          <rect v-else x="11" y="3" width="6" height="3.4" rx="1" :fill="palette.paper" :stroke="palette.text" stroke-width="1.2" />
        </template>
        <template v-else-if="item.key === 'blank'">
          <path d="M8 -1H20M14 -5V5" :stroke="palette.muted" stroke-width="1.2" />
          <rect x="20" y="-4" width="5" height="5" rx="1" :fill="palette.muted" />
        </template>
        <template v-else-if="item.key === 'reserved'">
          <circle cx="14" cy="0" r="5.4" fill="none" :stroke="palette.muted" stroke-width="1.2" stroke-dasharray="2.4 2" />
          <text x="14" y="2.4" text-anchor="middle" :fill="palette.muted" font-size="7">1</text>
        </template>
        <template v-else>
          <path d="M4 -3H24" :stroke="wireColor('蓝', palette.dark)" stroke-width="2.2" stroke-linecap="round" />
          <path d="M4 4H24" :stroke="wireColor('红', palette.dark)" stroke-width="2.2" stroke-linecap="round" />
        </template>
        <text x="36" y="3.2" :fill="palette.muted" font-size="9.3">{{ item.label }}</text>
        <text v-if="item.sub" :x="legend.w / 2 - 10" y="3.2" :fill="palette.faint" font-size="8">{{ item.sub }}</text>
      </g>

      <!-- 2.1 标准电气符号（GB/T 4728 / IEC 60617） -->
      <line x1="12" y1="182" :x2="legend.w - 12" y2="182" :stroke="palette.border" stroke-width="0.8" />
      <text x="12" y="198" :fill="palette.text" font-size="10" font-weight="600">器件符号（2.1 · GB/T 4728）</text>
      <g
        v-for="(kind, i) in SYMBOL_LEGEND"
        :key="kind"
        :transform="`translate(${12 + (i % 5) * 73} ${210 + Math.floor(i / 5) * 32})`"
      >
        <SchematicSymbol :kind="kind" :x="0" :y="0" :size="20" :palette="palette" />
        <text x="23" y="14" :fill="palette.muted" font-size="8.3">{{ SYMBOL_SPECS[kind].label }}</text>
      </g>
    </g>

    <!-- 标题栏 -->
    <g :transform="`translate(${titleBlock.x} ${titleBlock.y})`">
      <rect :width="titleBlock.w" :height="titleBlock.h" rx="3" :fill="palette.panelAlt" :stroke="palette.borderStrong" stroke-width="1.1" />
      <line x1="0" y1="30" :x2="titleBlock.w" y2="30" :stroke="palette.border" stroke-width="0.8" />
      <line x1="0" y1="58" :x2="titleBlock.w" y2="58" :stroke="palette.border" stroke-width="0.8" />
      <line x1="0" y1="86" :x2="titleBlock.w" y2="86" :stroke="palette.border" stroke-width="0.8" />
      <line x1="0" y1="114" :x2="titleBlock.w" y2="114" :stroke="palette.border" stroke-width="0.8" />
      <line x1="196" y1="58" x2="196" y2="114" :stroke="palette.border" stroke-width="0.8" />

      <text x="12" y="20" :fill="palette.text" font-size="12" font-weight="700">{{ cut(`图名  ${meta.title}`, 268, 12) }}</text>
      <text :x="titleBlock.w - 12" y="20" text-anchor="end" :fill="palette.accent" font-size="10.5" font-weight="700">版本 {{ meta.version }}</text>

      <text x="12" y="49" :fill="palette.muted" font-size="9.5">图号</text>
      <text x="44" y="49" :fill="palette.text" font-size="9.8">{{ cut(meta.number, 132, 9.8) }}</text>
      <text x="204" y="49" :fill="palette.muted" font-size="9.5">线束号</text>
      <text x="246" y="49" :fill="palette.text" font-size="9.8">{{ cut(meta.code, 128, 9.8) }}</text>

      <text x="12" y="77" :fill="palette.muted" font-size="9.5">图幅 {{ meta.sheetSize }}</text>
      <text x="86" y="77" :fill="palette.text" font-size="9.5">{{ cut(`比例 ${meta.scale}`, 96, 9.5) }}</text>
      <text x="204" y="77" :fill="palette.muted" font-size="9.5">单位 {{ meta.unit }}</text>
      <text x="300" y="77" :fill="palette.text" font-size="9.5">{{ meta.page }} / {{ meta.pages }}</text>

      <text x="12" y="105" :fill="palette.muted" font-size="9">设计 {{ cut(meta.designer || '—', 46, 9) }}</text>
      <text x="108" y="105" :fill="palette.muted" font-size="9">审核 {{ cut(meta.checker || '—', 38, 9) }}</text>
      <text x="210" y="105" :fill="palette.muted" font-size="9">批准 {{ cut(meta.approver || '—', 38, 9) }}</text>
      <text x="304" y="105" :fill="palette.muted" font-size="9">第 {{ meta.page }} 页</text>

      <text x="12" y="133" :fill="palette.text" font-size="9" font-weight="600">{{ cut(`状态 ${meta.status}`, 172, 9) }}</text>
      <text x="204" y="133" :fill="palette.muted" font-size="8.6">{{ cut(`最近修订 ${latestRev}`, 170, 8.6) }}</text>
    </g>
  </g>
</template>