<script setup lang="ts">
/**
 * 功能原理图的一页纸面：只负责把规划器算好的页面画成 SVG。
 * 交互（点网络高亮 / 点跨页引用跳页）只抛事件，不碰父组件的状态；
 * 导出要的是这个 SVG 本体，所以通过 defineExpose 把元素交给父组件。
 */
import { computed, ref } from 'vue'

import type { SchematicPalette } from '../../ui/schematicStyle'
import {
  FUNC_CARD_HEADER,
  FUNC_ROW_H,
  type FunctionalPage,
  type FunctionalSymbol
} from '../../ui/schematicPagePlanner'
import SchematicSymbol from './SchematicSymbol.vue'

const props = defineProps<{
  page: FunctionalPage
  palette: SchematicPalette
  total: number
  harnessCode: string
  harnessName: string
  activeNet: string
}>()

const emit = defineEmits<{
  (e: 'toggle-net', netId: string): void
  (e: 'go-ref', ref: string): void
}>()

const svgEl = ref<SVGSVGElement | null>(null)
defineExpose({ svgEl })

function short(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, Math.max(1, max - 1))}…` : text
}

const p = computed(() => props.palette)

const netTone = computed(() => {
  const pal = p.value
  return {
    power: pal.warn,
    powerBg: pal.warnSoft,
    ground: pal.ok,
    groundBg: pal.dark ? `color-mix(in srgb, ${pal.ok} 18%, transparent)` : '#dcfce7',
    signal: pal.dark ? pal.accent : '#1d4ed8',
    signalBg: pal.dark ? pal.accentSoft : '#e0e7ff'
  }
})

function rowDim(rowNetId: string): number {
  if (!props.activeNet) return 1
  return rowNetId === props.activeNet ? 1 : 0.28
}

function netText(label: string, wires: string[]): string {
  const list = wires.slice(0, 3).join('/')
  return list ? `${label} · ${list}` : label
}

function netColor(kind: string): string {
  if (kind === 'power') return netTone.value.power
  if (kind === 'ground') return netTone.value.ground
  return netTone.value.signal
}

function netBg(kind: string): string {
  if (kind === 'power') return netTone.value.powerBg
  if (kind === 'ground') return netTone.value.groundBg
  return netTone.value.signalBg
}

function iconKind(symbol: FunctionalSymbol): 'connector' | 'relay' | 'switch' | 'fuse' | 'ground' | 'load' {
  if (symbol.kind === 'connector') return 'connector'
  if (symbol.kind === 'fuse') return 'fuse'
  if (symbol.kind === 'ground') return 'ground'
  if (symbol.kind === 'logical') return 'connector'
  if (symbol.subtitle.includes('继电器')) return 'relay'
  if (symbol.subtitle.includes('开关')) return 'switch'
  if (symbol.subtitle.includes('fuseBox')) return 'fuse'
  return 'load'
}

function pageTone(kind: string): string {
  if (kind === 'power') return p.value.warn
  if (kind === 'ground') return p.value.ok
  if (kind === 'connector') return p.value.muted
  if (kind === 'logical') return p.value.dark ? '#c4b5fd' : '#7c3aed'
  return p.value.accent
}

function toggleNet(netId: string): void {
  if (netId) emit('toggle-net', netId)
}
</script>

<template>
  <svg
    ref="svgEl"
    class="func-svg"
    :style="{ background: p.paper }"
    :data-functional-page="page.kind"
    :viewBox="`0 0 ${page.width} ${page.height}`"
    :width="page.width"
    :height="page.height"
    xmlns="http://www.w3.org/2000/svg"
    font-family="Microsoft YaHei, Consolas, sans-serif"
  >
    <rect x="0" y="0" :width="page.width" :height="page.height" :fill="p.paper" />
    <rect x="12" y="12" :width="page.width - 24" :height="page.height - 24" fill="none" :stroke="p.border" stroke-width="1" />

    <!-- 页眉 -->
    <rect x="12" y="12" :width="page.width - 24" height="56" :fill="p.panelAlt" />
    <line x1="12" y1="68" :x2="page.width - 12" y2="68" :stroke="p.border" stroke-width="1" />
    <rect x="24" y="27" width="6" height="28" rx="3" :fill="pageTone(page.kind)" />
    <text x="40" y="40" :fill="p.text" font-size="20" font-weight="700">{{ page.title }}</text>
    <text x="40" y="57" :fill="p.muted" font-size="10.5">{{ page.subtitle }}</text>
    <text :x="page.width - 26" y="38" text-anchor="end" :fill="p.text" font-size="14" font-weight="700" class="mono">
      P{{ page.pageNo }} / {{ total }}
    </text>
    <text :x="page.width - 26" y="56" text-anchor="end" :fill="p.muted" font-size="10">
      {{ harnessCode }} {{ harnessName }}
    </text>

    <!-- 符号卡片 -->
    <g
      v-for="sym in page.symbols"
      :key="sym.id"
      :transform="`translate(${sym.x} ${sym.y})`"
      :data-fn-symbol="sym.kind"
      :data-symbol-title="sym.title"
    >
      <title>{{ `${sym.title} · ${sym.subtitle}` }}</title>
      <rect
        :width="sym.width"
        :height="sym.height"
        rx="8"
        :fill="p.panel"
        :stroke="p.border"
        stroke-width="1.2"
      />
      <path
        :d="`M 1 9 Q 1 1 9 1 H ${sym.width - 9} Q ${sym.width - 1} 1 ${sym.width - 1} 9 V ${FUNC_CARD_HEADER} H 1 Z`"
        :fill="p.panelAlt"
      />
      <line x1="1" :y1="FUNC_CARD_HEADER" :x2="sym.width - 1" :y2="FUNC_CARD_HEADER" :stroke="p.border" stroke-width="1" />
      <SchematicSymbol
        :kind="iconKind(sym)"
        :x="10"
        :y="11"
        :size="24"
        :palette="p"
        :selected="false"
      />
      <text x="42" y="22" :fill="p.text" font-size="13" font-weight="700" class="mono">{{ short(sym.title, 26) }}</text>
      <text x="42" y="37" :fill="p.muted" font-size="9">{{ short(sym.subtitle, 62) }}</text>

      <g
        v-for="(row, idx) in sym.rows"
        :key="`${row.label}:${idx}:${row.netId}`"
        :transform="`translate(0 ${FUNC_CARD_HEADER + idx * FUNC_ROW_H})`"
        :opacity="rowDim(row.netId)"
        :data-fn-row="row.label"
        :data-net-id="row.netId"
      >
        <!-- 孔号 / 端口号（保留完整「接插件.孔」如 HX01.5） -->
        <rect x="8" y="2" width="62" height="17" rx="4" :fill="p.chipBg" />
        <text x="39" y="14" text-anchor="middle" :fill="p.text" font-size="8.2" class="mono">{{ short(row.label, 10) }}</text>
        <!-- 端子代号 / 名称 -->
        <text x="76" y="14" :fill="row.signal ? p.text : p.faint" font-size="9.8">
          {{ short(row.signal || '—', 13) }}
        </text>
        <!-- 说明 / 绑定 -->
        <text x="170" y="14" :fill="p.faint" font-size="8.2">{{ short(row.detail, 22) }}</text>

        <template v-if="row.netId">
          <!-- 短线 + 网络标号 -->
          <line x1="316" y1="10.5" x2="342" y2="10.5" :stroke="netColor(row.netKind)" stroke-width="1.4" />
          <circle cx="316" cy="10.5" r="2" :fill="netColor(row.netKind)" />
          <g class="net-chip" @click.stop="toggleNet(row.netId)">
            <title>{{ `${row.netLabel}${row.wires.length ? ` · 线号 ${row.wires.join(' / ')}` : ''}（点击高亮同网络）` }}</title>
            <rect
              x="342"
              y="2"
              :width="row.crossPages.length ? 142 : 190"
              height="17"
              rx="4"
              :fill="netBg(row.netKind)"
              :stroke="netColor(row.netKind)"
              :stroke-width="activeNet === row.netId ? 1.8 : 0.8"
            />
            <text x="348" y="14" :fill="netColor(row.netKind)" font-size="8.8" class="mono">
              {{ short(netText(row.netLabel, row.wires), row.crossPages.length ? 20 : 27) }}
            </text>
          </g>
          <text
            v-if="row.crossPages.length"
            :x="sym.width - 8"
            y="14"
            text-anchor="end"
            :fill="p.accent"
            font-size="8.2"
            class="cross-ref mono"
            @click.stop="emit('go-ref', row.crossPages[0])"
          >→{{ short(row.crossPages.join(','), 5) }}</text>
        </template>
        <text v-else x="342" y="14" :fill="p.faint" font-size="8.6">未接线</text>
      </g>
    </g>

    <!-- 页脚 -->
    <line x1="12" :y1="page.height - 44" :x2="page.width - 12" :y2="page.height - 44" :stroke="p.border" stroke-width="1" />
    <text x="26" :y="page.height - 24" :fill="p.muted" font-size="9.5">
      读图：短线接到网络标号（同标号即同网络）；→Pn 为跨页引用，点击可跳页；点击网络标号高亮同网络
    </text>
    <text :x="page.width - 26" :y="page.height - 24" text-anchor="end" :fill="p.faint" font-size="9">
      {{ harnessCode }} · 功能原理图 · 共 {{ total }} 页
    </text>
  </svg>
</template>

<style scoped>
.func-svg {
  display: block;
  width: 100%;
  height: auto;
  border-radius: var(--radius-control);
  box-shadow: var(--shadow-lg, 0 8px 28px rgba(24, 38, 66, 0.14));
}
.func-svg .mono {
  font-family: Consolas, 'Microsoft YaHei', monospace;
}
.net-chip {
  cursor: pointer;
}
.cross-ref {
  cursor: pointer;
  text-decoration: underline;
}
</style>