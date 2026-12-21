<script setup lang="ts">
/** 接线图页眉：图框抬头、图号/版本与接插件信息带（画在 SVG 里，导出一起带走）。 */
import { computed } from 'vue'

import type { SchematicDoc } from '../../api/schematic'
import {
  roleInfo,
  textWidth,
  truncate,
  type SchematicPalette,
  type SchematicSummary
} from '../../ui/schematic'

const props = defineProps<{
  doc: SchematicDoc
  p: SchematicPalette
  summary: SchematicSummary
  width: number
}>()

const roleX = computed(() => 34 + textWidth(props.doc.code || '未编号', 21) + 12)
const role = computed(() => roleInfo(props.doc.role))
const metaLine = computed(() => {
  const d = props.doc
  return truncate(
    `型号 ${d.model || '—'} · 孔数 ${d.cavities} · 器件 ${d.device || '未挂载'} · 配对件 ${d.mate || '未填'}`,
    640,
    9.5
  )
})
const chips = computed(() => {
  const s = props.summary
  const totalIssues = s.errors + s.warns
  return [
    { label: '线', value: s.lines, bad: false },
    { label: '并接点', value: s.splices, bad: false },
    { label: '问题', value: totalIssues, bad: totalIssues > 0 },
    { label: '悬空', value: s.dangling, bad: s.dangling > 0 }
  ]
})
const chipStartX = computed(() => props.width - 34 - (chips.value.length * 58 + (chips.value.length - 1) * 6))
const pinMeta = computed(() => `备用 ${props.summary.spare} · 空置 ${props.summary.empty} · 悬空 ${props.summary.dangling}`)
</script>

<template>
  <g class="doc-head">
    <!-- 抬头 -->
    <text x="34" y="39" :fill="p.text" font-size="13.5" font-weight="700" :font-family="p.font">
      线束接线图
    </text>
    <text x="34" y="52" :fill="p.faint" font-size="7.5" letter-spacing="0.8" :font-family="p.mono">
      CONNECTOR WIRING DIAGRAM
    </text>
    <text
      :x="width - 34"
      y="36"
      text-anchor="end"
      :fill="p.muted"
      font-size="9.5"
      :font-family="p.mono"
    >
      图号 {{ doc.code || '—' }}
    </text>
    <text :x="width - 34" y="50" text-anchor="end" :fill="p.faint" font-size="8.5" :font-family="p.font">
      版本 Rev.A · 第 1 / 1 页 · 比例 1:1
    </text>
    <line x1="34" y1="58" x2="966" y2="58" :stroke="p.borderStrong" stroke-width="1" />

    <!-- 接插件信息带 -->
    <text x="34" y="90" :fill="p.text" font-size="21" font-weight="700" :font-family="p.mono">
      {{ doc.code || '未编号' }}
    </text>
    <rect
      :x="roleX"
      y="74"
      width="40"
      height="18"
      rx="3"
      :fill="p.accentSoft"
      :stroke="p.accentBorder"
      stroke-width="1"
    />
    <text
      :x="roleX + 20"
      y="86.5"
      text-anchor="middle"
      :fill="p.accentDeep"
      font-size="9.5"
      font-weight="600"
      :font-family="p.font"
    >
      {{ role.gender }}
    </text>
    <text :x="roleX + 48" y="88" :fill="p.text" font-size="12.5" font-weight="600" :font-family="p.font">
      {{ truncate(doc.name || doc.model || '未填名称', 360, 12.5) }}
    </text>
    <text x="34" y="110" :fill="p.muted" font-size="9.5" :font-family="p.font">
      {{ metaLine }}
    </text>
    <text
      :x="width - 34"
      y="110"
      text-anchor="end"
      :fill="summary.dangling > 0 ? p.error : p.muted"
      font-size="9"
      :font-family="p.font"
    >
      {{ pinMeta }}
    </text>

    <!-- 右上小印章 -->
    <g v-for="(chip, i) in chips" :key="chip.label">
      <rect
        :x="chipStartX + i * 64"
        y="68"
        width="58"
        height="22"
        rx="3"
        :fill="chip.bad ? p.errorSoft : p.panelAlt"
        :stroke="chip.bad ? p.error : p.border"
        stroke-width="0.8"
      />
      <text
        :x="chipStartX + i * 64 + 8"
        y="82.5"
        :fill="chip.bad ? p.error : p.muted"
        font-size="8.5"
        :font-family="p.font"
      >
        {{ chip.label }}
      </text>
      <text
        :x="chipStartX + i * 64 + 50"
        y="84"
        text-anchor="end"
        :fill="chip.bad ? p.error : p.text"
        font-size="11"
        font-weight="700"
        :font-family="p.mono"
      >
        {{ chip.value }}
      </text>
    </g>
  </g>
</template>