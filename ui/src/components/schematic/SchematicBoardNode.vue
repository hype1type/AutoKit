<script setup lang="ts">
/** 原理图单个元件符号：接插件（带孔位行）/ 并接点 / 保险丝 / 搭铁。 */
import { computed } from 'vue'

import type { BoardNode } from '../../ui/schematicBoard'
import { BOARD_HEADER_H, BOARD_ROW_H } from '../../ui/schematicBoardKeys'
import type { SchematicPalette } from '../../ui/schematicStyle'
import { pinKindColor } from '../../ui/schematicStyle'

const props = defineProps<{
  node: BoardNode
  x: number
  y: number
  selected: boolean
  selectedPin: string
  palette: SchematicPalette
  /** block = 模块化图纸卡片：孔位右侧显示对应线号。 */
  variant?: 'default' | 'block'
  wireLabels?: Record<string, string>
}>()

const emit = defineEmits<{
  (e: 'pick-pin', key: string, pin: string): void
}>()

const rowRows = computed(() => (props.node.kind === 'connector' ? props.node.rows : []))
const headerSub = computed(() => {
  const name = props.node.name?.trim()
  const sub = props.node.sub?.trim()
  if (name && sub) return `${name} · ${sub}`
  return name || sub || ''
})
const titleText = computed(() => [props.node.code, props.node.name, props.node.detail].filter(Boolean).join(' · '))

function short(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, max - 1)}…` : text
}
</script>

<template>
  <g :transform="`translate(${x} ${y})`" class="board-node" :data-node="node.key">
    <title>{{ titleText }}</title>

    <!-- 接插件：表头 + 孔位行 -->
    <template v-if="node.kind === 'connector'">
      <rect
        :width="node.width"
        :height="node.height"
        rx="10"
        :fill="palette.panel"
        :stroke="selected ? palette.accent : palette.borderStrong"
        :stroke-width="selected ? 2 : 1.2"
        class="node-body"
      />
      <path
        :d="`M 1 11 Q 1 1 11 1 H ${node.width - 11} Q ${node.width - 1} 1 ${node.width - 1} 11 V ${BOARD_HEADER_H} H 1 Z`"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
      />
      <line :x1="1" :y1="BOARD_HEADER_H" :x2="node.width - 1" :y2="BOARD_HEADER_H" :stroke="palette.border" stroke-width="1" />
      <text x="11" y="18" :fill="palette.text" font-size="12.5" font-weight="700" class="mono">{{ short(node.code, 10) }}</text>
      <text x="11" y="33" :fill="palette.muted" font-size="9.5">{{ short(headerSub, 24) }}</text>

      <g v-for="(row, idx) in rowRows" :key="`${row.pin}:${idx}`">
        <title>{{ row.pin ? `${row.pin} · ${row.signal || '未填'} · ${row.desc || '无功能说明'}` : '未接线' }}</title>
        <rect
          x="0"
          :y="BOARD_HEADER_H + idx * BOARD_ROW_H"
          :width="node.width"
          :height="BOARD_ROW_H"
          :fill="row.pin && selectedPin === row.pin ? palette.accentSoft : 'transparent'"
          class="row-hit"
          @click.stop="row.pin && emit('pick-pin', node.key, row.pin)"
        />
        <template v-if="row.pin">
          <rect
            x="8"
            :y="BOARD_HEADER_H + idx * BOARD_ROW_H + 3"
            width="19"
            height="16"
            rx="4"
            :fill="palette.chipBg"
          />
          <text
            x="17.5"
            :y="BOARD_HEADER_H + idx * BOARD_ROW_H + 14.6"
            text-anchor="middle"
            :fill="palette.text"
            font-size="9.5"
            class="mono"
          >{{ short(row.pin, 3) }}</text>
          <text
            x="33"
            :y="BOARD_HEADER_H + idx * BOARD_ROW_H + 14.6"
            :fill="row.signal ? palette.text : palette.faint"
            font-size="9.8"
          >{{ short(row.signal || row.desc || '—', variant === 'block' ? 13 : 18) }}</text>
          <text
            v-if="variant === 'block' && wireLabels?.[`${node.key}#${row.pin}`]"
            :x="node.width - 9"
            :y="BOARD_HEADER_H + idx * BOARD_ROW_H + 14.4"
            text-anchor="end"
            :fill="palette.muted"
            font-size="8.4"
            class="mono"
          >{{ short(wireLabels[`${node.key}#${row.pin}`], 8) }}</text>
          <text
            v-else-if="variant === 'block' && (row.fuse || row.ground)"
            :x="node.width - 9"
            :y="BOARD_HEADER_H + idx * BOARD_ROW_H + 14.4"
            text-anchor="end"
            :fill="palette.warn"
            font-size="8.4"
          >归属</text>
          <circle cx="0" :cy="BOARD_HEADER_H + idx * BOARD_ROW_H + BOARD_ROW_H / 2" r="2.7" :fill="pinKindColor(row.kind, palette)" />
          <circle :cx="node.width" :cy="BOARD_HEADER_H + idx * BOARD_ROW_H + BOARD_ROW_H / 2" r="2.7" :fill="pinKindColor(row.kind, palette)" />
        </template>
        <text
          v-else
          x="12"
          :y="BOARD_HEADER_H + idx * BOARD_ROW_H + 14.6"
          :fill="palette.faint"
          font-size="10"
        >未接线</text>
      </g>
    </template>

    <!-- 并接点：实心节点 + 名称 -->
    <template v-else-if="node.kind === 'splice'">
      <rect
        x="14"
        y="-10"
        :width="node.width - 28"
        height="19"
        rx="9.5"
        :fill="palette.panel"
        :stroke="selected ? palette.accent : palette.border"
        stroke-width="1"
      />
      <text
        :x="node.width / 2"
        y="3.2"
        text-anchor="middle"
        :fill="palette.text"
        font-size="10"
        font-weight="700"
        class="mono"
      >{{ short(node.code, 8) }}</text>
      <circle
        :cx="node.width / 2"
        cy="20"
        r="6.4"
        :fill="palette.junction"
        :stroke="selected ? palette.accent : palette.paper"
        :stroke-width="selected ? 2.4 : 1.6"
      />
      <circle :cx="node.width / 2" cy="20" r="2.1" :fill="palette.paper" />
    </template>

    <!-- 保险丝 -->
    <template v-else-if="node.kind === 'fuse'">
      <rect
        :width="node.width"
        :height="node.height"
        rx="9"
        :fill="palette.panel"
        :stroke="selected ? palette.accent : palette.borderStrong"
        :stroke-width="selected ? 2 : 1.2"
        class="node-body"
      />
      <rect x="10" y="10" width="4" :height="node.height - 20" rx="2" :fill="palette.warn" />
      <text x="22" y="23" :fill="palette.text" font-size="12.5" font-weight="700" class="mono">{{ short(node.code, 9) }}</text>
      <text x="22" y="40" :fill="palette.muted" font-size="10">{{ short(node.sub, 20) }}</text>
      <text x="22" y="55" :fill="palette.faint" font-size="9.5">{{ short(node.name, 22) }}</text>
      <circle cx="0" :cy="node.height / 2" r="3" :fill="palette.warn" />
      <circle :cx="node.width" :cy="node.height / 2" r="3" :fill="palette.warn" />
    </template>

    <!-- 接地点 -->
    <template v-else>
      <line :x1="node.width / 2" y1="0" :x2="node.width / 2" y2="20" :stroke="selected ? palette.accent : palette.ok" stroke-width="2" />
      <line :x1="node.width / 2 - 18" y1="20" :x2="node.width / 2 + 18" y2="20" :stroke="selected ? palette.accent : palette.ok" stroke-width="2.2" />
      <line :x1="node.width / 2 - 12" y1="27" :x2="node.width / 2 + 12" y2="27" :stroke="selected ? palette.accent : palette.ok" stroke-width="2.2" />
      <line :x1="node.width / 2 - 6" y1="34" :x2="node.width / 2 + 6" y2="34" :stroke="selected ? palette.accent : palette.ok" stroke-width="2.2" />
      <rect
        x="14"
        y="43"
        :width="node.width - 28"
        height="24"
        rx="7"
        :fill="selected ? palette.accentSoft : palette.panel"
        :stroke="selected ? palette.accent : palette.border"
        stroke-width="1"
      />
      <text :x="node.width / 2" y="59" text-anchor="middle" :fill="palette.text" font-size="10.5" font-weight="700" class="mono">{{ short(node.code, 10) }}</text>
    </template>
  </g>
</template>

<style scoped>
.board-node {
  cursor: grab;
}
.board-node:active {
  cursor: grabbing;
}
.mono {
  font-family: var(--font-mono);
}
.node-body {
  filter: drop-shadow(0 2px 4px rgba(0, 0, 0, 0.12));
}
.row-hit:hover {
  fill: var(--hover-bg, rgba(127, 155, 224, 0.12));
}
text {
  user-select: none;
  pointer-events: none;
}
.row-hit {
  cursor: pointer;
}
</style>