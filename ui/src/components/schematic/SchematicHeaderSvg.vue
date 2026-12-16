<script setup lang="ts">
/** 回路图页头（画在 SVG 里，导出时一起带走）。 */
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

const roleX = computed(() => 46 + textWidth(props.doc.code || '—', 21) + 14)
const role = computed(() => roleInfo(props.doc.role))
const metaLine = computed(() => {
  const d = props.doc
  return truncate(
    `型号 ${d.model || '—'} · 孔数 ${d.cavities} · 器件 ${d.device || '未挂载'} · 配对件 ${d.mate || '未填'}`,
    660,
    11.5
  )
})
const statsLine1 = computed(
  () => `线 ${props.summary.lines} · 并接点 ${props.summary.splices} · 问题 ${props.summary.errors + props.summary.warns}`
)
const statsLine2 = computed(
  () => `备用 ${props.summary.spare} · 空置 ${props.summary.empty} · 悬空 ${props.summary.dangling}`
)
</script>

<template>
  <g class="doc-head">
    <rect
      x="26"
      y="16"
      :width="width - 52"
      height="84"
      rx="12"
      :fill="p.panel"
      :stroke="p.border"
      stroke-width="1"
    />
    <text x="46" y="47" :fill="p.text" font-size="21" font-weight="700" :font-family="p.font">
      {{ doc.code || '未编号' }}
    </text>
    <rect
      :x="roleX"
      y="29"
      width="48"
      height="21"
      rx="10.5"
      :fill="p.accentSoft"
      :stroke="p.accentBorder"
      stroke-width="1"
    />
    <text
      :x="roleX + 24"
      y="43.5"
      text-anchor="middle"
      :fill="p.accentDeep"
      font-size="10.5"
      font-weight="600"
      :font-family="p.font"
    >
      {{ role.gender }}
    </text>
    <text :x="roleX + 58" y="46" :fill="p.text" font-size="14" font-weight="600" :font-family="p.font">
      {{ truncate(doc.name || doc.model || '未填名称', 260, 14) }}
    </text>
    <text x="46" y="73" :fill="p.muted" font-size="11.5" :font-family="p.font">
      {{ metaLine }}
    </text>
    <text
      :x="width - 46"
      y="44"
      text-anchor="end"
      :fill="summary.errors > 0 ? p.error : p.muted"
      font-size="11.5"
      font-weight="600"
      :font-family="p.font"
    >
      {{ statsLine1 }}
    </text>
    <text :x="width - 46" y="68" text-anchor="end" :fill="p.muted" font-size="11.5" :font-family="p.font">
      {{ statsLine2 }}
    </text>
  </g>
</template>