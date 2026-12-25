<script setup lang="ts">
/**
 * 功能原理图的轻量缩略图：只画纸面骨架（页眉 + 卡片 + 行 + 网络色条），
 * 不重复整张 SVG 的文本节点。用于底部胶片 / 图册缩略图，页数多时也不卡。
 */
import { computed } from 'vue'

import type { SchematicPalette } from '../../ui/schematicStyle'
import { FUNC_CARD_HEADER, FUNC_ROW_H, type FunctionalPage } from '../../ui/schematicPagePlanner'

const props = defineProps<{
  page: FunctionalPage
  palette: SchematicPalette
}>()

const p = computed(() => props.palette)

function pageTone(kind: string): string {
  if (kind === 'power') return p.value.warn
  if (kind === 'ground') return p.value.ok
  if (kind === 'connector') return p.value.junction
  if (kind === 'logical') return p.value.dark ? '#c4b5fd' : '#7c3aed'
  return p.value.accent
}

function netTone(kind: string): string {
  if (kind === 'power') return p.value.warn
  if (kind === 'ground') return p.value.ok
  return p.value.accent
}
</script>

<template>
  <svg
    class="func-thumb"
    :viewBox="`0 0 ${page.width} ${page.height}`"
    preserveAspectRatio="xMidYMid meet"
    xmlns="http://www.w3.org/2000/svg"
    aria-hidden="true"
  >
    <rect x="0" y="0" :width="page.width" :height="page.height" :fill="p.paper" />
    <rect x="12" y="12" :width="page.width - 24" :height="page.height - 24" fill="none" :stroke="p.border" stroke-width="1.2" />
    <rect x="12" y="12" :width="page.width - 24" height="52" :fill="p.panelAlt" />
    <rect x="24" y="24" width="8" height="28" rx="4" :fill="pageTone(page.kind)" />
    <text x="42" y="44" :fill="p.text" font-size="28" font-weight="700">{{ page.title }}</text>
    <rect :x="page.width - 112" y="24" width="86" height="26" rx="13" :fill="p.chipBg" />
    <text :x="page.width - 69" y="42" text-anchor="middle" :fill="p.muted" font-size="17" font-family="Consolas, monospace">P{{ page.pageNo }}</text>

    <g v-for="sym in page.symbols" :key="sym.id" :transform="`translate(${sym.x} ${sym.y})`">
      <rect :width="sym.width" :height="sym.height" rx="8" :fill="p.panel" :stroke="p.border" stroke-width="1.4" />
      <rect x="1" y="1" :width="sym.width - 2" :height="FUNC_CARD_HEADER - 1" rx="7" :fill="p.panelAlt" />
      <rect x="10" y="11" width="24" height="24" rx="5" :fill="p.chipBg" />
      <rect x="44" y="13" width="110" height="10" rx="3" :fill="p.text" opacity=".55" />
      <rect x="44" y="30" width="170" height="7" rx="3" :fill="p.faint" opacity=".4" />
      <template v-for="(row, idx) in sym.rows" :key="`${row.label}:${idx}`">
        <rect
          x="10"
          :y="FUNC_CARD_HEADER + idx * FUNC_ROW_H + 5"
          width="56"
          height="14"
          rx="3"
          :fill="p.chipBg"
        />
        <rect
          x="76"
          :y="FUNC_CARD_HEADER + idx * FUNC_ROW_H + 8"
          width="78"
          height="7"
          rx="2.5"
          :fill="p.muted"
          opacity=".45"
        />
        <template v-if="row.netId">
          <rect
            x="322"
            :y="FUNC_CARD_HEADER + idx * FUNC_ROW_H + 5"
            :width="row.crossPages.length ? 132 : 184"
            height="14"
            rx="4"
            :fill="netTone(row.netKind)"
            opacity=".78"
          />
        </template>
      </template>
    </g>
    <line x1="12" :y1="page.height - 42" :x2="page.width - 12" :y2="page.height - 42" :stroke="p.border" stroke-width="1.2" />
  </svg>
</template>

<style scoped>
.func-thumb {
  display: block;
  width: 100%;
  height: 100%;
}
</style>