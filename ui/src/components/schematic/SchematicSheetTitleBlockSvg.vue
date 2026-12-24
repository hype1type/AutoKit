<script setup lang="ts">
/** 图纸标题栏：图名、接插件、图号、版本、页码、比例与单位页脚。 */
import { computed } from 'vue'

import type { SchematicDoc } from '../../api/schematic'
import { truncate, type SchematicPalette, type SchematicSummary } from '../../ui/schematic'

const props = defineProps<{
  doc: SchematicDoc
  p: SchematicPalette
  summary: SchematicSummary
  width: number
  titleTop: number
}>()

const cols = [
  { x: 34, label: '图名 / TITLE', key: 'title' },
  { x: 228, label: '接插件 / CONNECTOR', key: 'conn' },
  { x: 448, label: '图号 / DRAWING NO.', key: 'no' },
  { x: 636, label: '版本 / REV.', key: 'rev' },
  { x: 764, label: '页码 / SHEET', key: 'sheet' },
  { x: 862, label: '比例 / SCALE', key: 'scale' }
]
const leftPad = 8
const values = computed<Record<string, string>>(() => ({
  title: '线束接线图',
  conn: truncate(`${props.doc.code || '—'} · ${props.doc.name || '未填名称'}`, 190, 10.5),
  no: props.doc.code || '—',
  rev: 'Rev.A',
  sheet: '1 / 1',
  scale: '1:1'
}))
const monoKeys = new Set(['conn', 'no', 'sheet', 'scale'])
const footerY = computed(() => props.titleTop + 55)
</script>

<template>
  <g class="sheet-titleblock">
    <rect
      x="34"
      :y="titleTop"
      width="932"
      height="44"
      :fill="p.panelAlt"
      :stroke="p.borderStrong"
      stroke-width="1.1"
    />
    <line
      v-for="x in [228, 448, 636, 764, 862]"
      :key="x"
      :x1="x"
      :y1="titleTop"
      :x2="x"
      :y2="titleTop + 44"
      :stroke="p.border"
      stroke-width="0.8"
    />
    <g v-for="col in cols" :key="col.key">
      <text
        :x="col.x + leftPad"
        :y="titleTop + 13"
        :fill="p.faint"
        font-size="7"
        letter-spacing="0.3"
        :font-family="p.mono"
      >
        {{ col.label }}
      </text>
      <text
        :x="col.x + leftPad"
        :y="titleTop + 32"
        :fill="p.text"
        font-size="10.5"
        :font-weight="col.key === 'title' || col.key === 'no' ? 700 : 600"
        :font-family="monoKeys.has(col.key) ? p.mono : p.font"
      >
        {{ values[col.key] }}
      </text>
    </g>
    <text x="34" :y="footerY" :fill="p.faint" font-size="7.5" :font-family="p.mono">
      单位 mm · 第 1 页 / 共 1 页 · {{ summary.lines }} 根线
    </text>
    <text :x="width - 34" :y="footerY" text-anchor="end" :fill="p.faint" font-size="7.5" :font-family="p.mono">
      AutoKit · {{ doc.code || '—' }}
    </text>
  </g>
</template>