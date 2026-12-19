<script setup lang="ts">
/**
 * 2.1 标准电气符号图形（GB/T 4728 / IEC 60617 简化画法）。
 *
 * 只画符号本体（24×24 坐标系，按 size 缩放），不带名称文字；放在节点卡片、
 * 图例或表头里共用同一套图形，避免保险丝/搭铁/继电器各写一份。
 */
import { computed } from 'vue'

import type { SymbolKind } from '../../ui/schematicSymbols'
import type { SchematicPalette } from '../../ui/schematicStyle'

const props = defineProps<{
  kind: SymbolKind
  x?: number
  y?: number
  size?: number
  palette: SchematicPalette
  color?: string
  selected?: boolean
}>()

const stroke = computed(() => props.color ?? (props.selected ? props.palette.accent : props.palette.text))
const scale = computed(() => (props.size ?? 22) / 24)
const tr = computed(() => `translate(${props.x ?? 0} ${props.y ?? 0}) scale(${scale.value})`)
const fill = computed(() => props.palette.panel)
</script>

<template>
  <g :transform="tr" class="schematic-symbol" :data-symbol="kind">
    <template v-if="kind === 'fuse'">
      <line x1="2" y1="12" x2="22" y2="12" :stroke="stroke" stroke-width="1.7" stroke-linecap="round" />
      <rect x="7" y="7.5" width="10" height="9" rx="1" :fill="fill" :stroke="stroke" stroke-width="1.7" />
      <line x1="7" y1="12" x2="17" y2="12" :stroke="stroke" stroke-width="1.3" />
    </template>

    <template v-else-if="kind === 'ground'">
      <line x1="12" y1="2" x2="12" y2="10" :stroke="stroke" stroke-width="1.8" stroke-linecap="round" />
      <line x1="2" y1="10" x2="22" y2="10" :stroke="stroke" stroke-width="2" stroke-linecap="round" />
      <line x1="6" y1="15" x2="18" y2="15" :stroke="stroke" stroke-width="2" stroke-linecap="round" />
      <line x1="9.5" y1="20" x2="14.5" y2="20" :stroke="stroke" stroke-width="2" stroke-linecap="round" />
    </template>

    <template v-else-if="kind === 'relay'">
      <rect x="2" y="12" width="9" height="8" rx="1" :fill="fill" :stroke="stroke" stroke-width="1.6" />
      <line x1="11" y1="16" x2="20" y2="6" :stroke="stroke" stroke-width="1.6" stroke-linecap="round" />
      <circle cx="4.2" cy="16" r="1.2" :fill="stroke" />
      <circle cx="8.8" cy="16" r="1.2" :fill="stroke" />
      <circle cx="20" cy="6" r="1.7" :fill="fill" :stroke="stroke" stroke-width="1.4" />
      <line x1="20" y1="3.5" x2="20" y2="1" :stroke="stroke" stroke-width="1.5" />
    </template>

    <template v-else-if="kind === 'switch'">
      <line x1="2" y1="17" x2="5" y2="17" :stroke="stroke" stroke-width="1.7" stroke-linecap="round" />
      <line x1="19" y1="17" x2="22" y2="17" :stroke="stroke" stroke-width="1.7" stroke-linecap="round" />
      <circle cx="5.5" cy="17" r="1.5" :fill="fill" :stroke="stroke" stroke-width="1.4" />
      <circle cx="18.5" cy="17" r="1.5" :fill="fill" :stroke="stroke" stroke-width="1.4" />
      <line x1="6.2" y1="16.2" x2="17" y2="6.5" :stroke="stroke" stroke-width="1.7" stroke-linecap="round" />
    </template>

    <template v-else-if="kind === 'lamp'">
      <circle cx="12" cy="12" r="8.5" :fill="fill" :stroke="stroke" stroke-width="1.7" />
      <line x1="6.2" y1="6.2" x2="17.8" y2="17.8" :stroke="stroke" stroke-width="1.5" />
      <line x1="17.8" y1="6.2" x2="6.2" y2="17.8" :stroke="stroke" stroke-width="1.5" />
    </template>

    <template v-else-if="kind === 'motor'">
      <circle cx="12" cy="12" r="8.5" :fill="fill" :stroke="stroke" stroke-width="1.7" />
      <text x="12" y="15.6" text-anchor="middle" :fill="stroke" font-size="10.5" font-weight="700" font-family="Consolas, monospace">M</text>
    </template>

    <template v-else-if="kind === 'controller'">
      <rect x="4" y="5" width="16" height="14" rx="2" :fill="fill" :stroke="stroke" stroke-width="1.7" />
      <line x1="1.5" y1="9" x2="4" y2="9" :stroke="stroke" stroke-width="1.4" />
      <line x1="1.5" y1="15" x2="4" y2="15" :stroke="stroke" stroke-width="1.4" />
      <line x1="20" y1="9" x2="22.5" y2="9" :stroke="stroke" stroke-width="1.4" />
      <line x1="20" y1="15" x2="22.5" y2="15" :stroke="stroke" stroke-width="1.4" />
      <rect x="8" y="9.5" width="8" height="5" rx="1" fill="none" :stroke="stroke" stroke-width="1.3" />
    </template>

    <template v-else-if="kind === 'battery'">
      <line x1="4" y1="7" x2="20" y2="7" :stroke="stroke" stroke-width="1.8" stroke-linecap="round" />
      <line x1="9" y1="12" x2="15" y2="12" :stroke="stroke" stroke-width="2.4" stroke-linecap="round" />
      <line x1="4" y1="17" x2="20" y2="17" :stroke="stroke" stroke-width="1.8" stroke-linecap="round" />
      <line x1="2" y1="12" x2="6" y2="12" :stroke="stroke" stroke-width="1.2" />
      <line x1="18" y1="12" x2="22" y2="12" :stroke="stroke" stroke-width="1.2" />
    </template>

    <template v-else-if="kind === 'load'">
      <rect x="5" y="5" width="14" height="14" rx="1.5" :fill="fill" :stroke="stroke" stroke-width="1.7" />
      <line x1="8" y1="16" x2="16" y2="8" :stroke="stroke" stroke-width="1.5" stroke-linecap="round" />
    </template>

    <template v-else>
      <rect x="3" y="5" width="18" height="14" rx="2" :fill="fill" :stroke="stroke" stroke-width="1.7" />
      <circle cx="8.5" cy="10.5" r="1.3" :fill="stroke" />
      <circle cx="15.5" cy="10.5" r="1.3" :fill="stroke" />
      <circle cx="8.5" cy="14.5" r="1.3" :fill="stroke" />
      <circle cx="15.5" cy="14.5" r="1.3" :fill="stroke" />
    </template>
  </g>
</template>