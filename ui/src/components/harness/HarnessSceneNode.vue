/*
 * 线束图画板节点：
 * - 接插件：编号 / 名称 + 孔位行（孔号、线号、颜色），点孔位或线号标签可定位走线；
 * - 分支点：字母环 + 名称 / 支路数；
 * - 并接点：菱形 + 名称 / 导线数；
 * - 过孔 / 固定点：小卡片。
 */
<script setup lang="ts">
import { computed } from 'vue'

import type { HarnessSceneNode } from '../../ui/harnessBoard/scene'
import { wireColorHex } from '../../ui/domainColors'
import type { SchematicPalette } from '../../ui/schematicStyle'

const props = defineProps<{
  node: HarnessSceneNode
  selected: boolean
  locked?: boolean
  selectedPin?: string
  selectedWireId?: string
  activeWireIds?: string[]
  palette: SchematicPalette
  dimmed?: boolean
}>()

const emit = defineEmits<{
  (e: 'pick-pin', key: string, pin: string): void
  (e: 'pick-wire', id: string): void
}>()

const HEADER_H = 44
const ROW_H = 21

const title = computed(() =>
  [props.node.code, props.node.name, props.node.detail].filter(Boolean).join(' · ')
)
const pinRows = computed(() => props.node.pins)
const rowTop = (index: number): number => HEADER_H + 6 + index * ROW_H
const bodyH = computed(() => props.node.height)
const hiddenText = computed(() => (props.node.hiddenPins > 0 ? `另有 ${props.node.hiddenPins} 个孔位` : ''))
const spliceColor = computed(() => props.palette.accent)
const branchLetters = computed(() => props.node.branch?.letter || props.node.code || '?')
const nodeOpacity = computed(() => (props.dimmed ? 0.25 : 1))

function pinActive(pinNo: string): boolean {
  return props.selectedPin === `${props.node.key}#${pinNo}`
}
function wireActive(id: string): boolean {
  return props.selectedWireId === id || (props.activeWireIds ?? []).includes(id)
}
function colorOf(color: string): string {
  if (!color) return 'transparent'
  return wireColorHex(color, props.palette.dark) || props.palette.borderStrong
}
</script>

<template>
  <g
    :transform="`translate(${node.x} ${node.y})`"
    class="harness-scene-node"
    :class="{ selected, locked, dimmed }"
    :data-node="node.key"
    :opacity="nodeOpacity"
  >
    <title>{{ title }}</title>

    <!-- 接插件卡片 -->
    <template v-if="node.kind === 'connector'">
      <rect
        :width="node.width"
        :height="bodyH"
        rx="10"
        :fill="palette.panel"
        :stroke="selected ? palette.accent : palette.borderStrong"
        :stroke-width="selected ? 2 : 1.2"
      />
      <path
        :d="`M 1 11 Q 1 1 11 1 H ${node.width - 11} Q ${node.width - 1} 1 ${node.width - 1} 11 V ${HEADER_H} H 1 Z`"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
      />
      <line :x1="1" :y1="HEADER_H" :x2="node.width - 1" :y2="HEADER_H" :stroke="palette.border" stroke-width="1" />
      <text :x="12" :y="19" :fill="palette.text" font-size="12" font-weight="700" class="code">
        {{ node.code }}
      </text>
      <text
        :x="node.width - 10"
        :y="18"
        text-anchor="end"
        :fill="palette.muted"
        font-size="9.5"
      >
        {{ node.sub }}
      </text>
      <text :x="12" :y="35" :fill="palette.muted" font-size="10" class="node-name">
        {{ node.name }}
      </text>
      <rect
        v-if="locked"
        :x="node.width - 22"
        y="6"
        width="14"
        height="14"
        rx="3"
        :fill="palette.panel"
        :stroke="palette.borderStrong"
        stroke-width="0.8"
      />
      <text :x="node.width - 15" y="16.5" text-anchor="middle" :fill="palette.muted" font-size="9">锁</text>

      <g v-for="(pin, index) in pinRows" :key="pin.no">
        <rect
          :x="6"
          :y="rowTop(index) - 2"
          :width="node.width - 12"
          :height="ROW_H - 2"
          rx="4"
          :fill="pinActive(pin.no) ? palette.accentSoft : 'transparent'"
          class="pin-row"
          @click.stop="emit('pick-pin', node.key, pin.no)"
        />
        <circle
          :cx="16"
          :cy="rowTop(index) + 8"
          r="3.2"
          :fill="colorOf(pin.color)"
          :stroke="palette.borderStrong"
          stroke-width="0.6"
        />
        <text
          :x="25"
          :y="rowTop(index) + 12"
          :fill="palette.text"
          font-size="10"
          font-weight="600"
          class="mono pin-no"
          @click.stop="emit('pick-pin', node.key, pin.no)"
        >{{ pin.no }}</text>
        <text
          v-if="pin.signal"
          :x="52"
          :y="rowTop(index) + 12"
          :fill="pin.hit === false ? palette.muted : palette.muted"
          font-size="9"
        >{{ pin.signal.length > 9 ? `${pin.signal.slice(0, 8)}…` : pin.signal }}</text>
        <g
          v-if="pin.wireNo"
          class="wire-tag"
          @click.stop="pin.wireId && emit('pick-wire', pin.wireId)"
        >
          <rect
            :x="node.width - 84"
            :y="rowTop(index) + 1"
            width="72"
            height="16"
            rx="4"
            :fill="wireActive(pin.wireId) ? palette.accentSoft : palette.panelAlt"
            :stroke="wireActive(pin.wireId) ? palette.accent : palette.border"
            stroke-width="0.8"
          />
          <text
            :x="node.width - 48"
            :y="rowTop(index) + 12.5"
            text-anchor="middle"
            :fill="pin.hit === false ? palette.muted : palette.text"
            font-size="9"
            class="mono"
          >{{ pin.wireNo }}</text>
        </g>
        <text
          v-else
          :x="node.width - 12"
          :y="rowTop(index) + 12"
          text-anchor="end"
          :fill="palette.muted"
          font-size="9"
        >{{ pin.state || '空置' }}</text>
      </g>
      <text
        v-if="hiddenText"
        :x="node.width / 2"
        :y="bodyH - 8"
        text-anchor="middle"
        :fill="palette.muted"
        font-size="9"
      >{{ hiddenText }}</text>
    </template>

    <!-- 分支点 -->
    <template v-else-if="node.kind === 'branch'">
      <rect
        :width="node.width"
        :height="bodyH"
        rx="10"
        :fill="palette.panel"
        :stroke="selected ? palette.accent : palette.borderStrong"
        :stroke-width="selected ? 2 : 1.2"
      />
      <circle
        :cx="30"
        :cy="bodyH / 2"
        r="15"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
        :stroke="selected ? palette.accent : palette.borderStrong"
        stroke-width="1.4"
      />
      <text
        :x="30"
        :y="bodyH / 2 + 4.5"
        text-anchor="middle"
        :fill="palette.accent"
        font-size="14"
        font-weight="800"
      >{{ branchLetters }}</text>
      <text :x="56" :y="28" :fill="palette.text" font-size="11.5" font-weight="700">
        {{ node.name }}
      </text>
      <text :x="56" :y="45" :fill="palette.muted" font-size="9.5">{{ node.detail }}</text>
      <text :x="56" :y="61" :fill="palette.muted" font-size="9">{{ node.sub }}</text>
    </template>

    <!-- 并接点 -->
    <template v-else-if="node.kind === 'splice'">
      <rect
        :width="node.width"
        :height="bodyH"
        rx="10"
        :fill="palette.panel"
        :stroke="selected ? palette.accent : palette.borderStrong"
        :stroke-width="selected ? 2 : 1.2"
      />
      <polygon
        :points="`28,${bodyH / 2 - 15} 43,${bodyH / 2} 28,${bodyH / 2 + 15} 13,${bodyH / 2}`"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
        :stroke="spliceColor"
        stroke-width="1.5"
      />
      <text :x="56" :y="28" :fill="palette.text" font-size="11.5" font-weight="700">
        并接点 {{ node.name }}
      </text>
      <text :x="56" :y="45" :fill="palette.muted" font-size="9.5">{{ node.sub }}</text>
      <text :x="56" :y="60" :fill="palette.muted" font-size="8.5" class="mono">
        {{ node.splice?.wires.slice(0, 3).join(' / ') || '—' }}
      </text>
    </template>

    <!-- 过孔 / 固定点 -->
    <template v-else>
      <rect
        :width="node.width"
        :height="bodyH"
        rx="9"
        :fill="palette.panel"
        :stroke="selected ? palette.accent : palette.borderStrong"
        :stroke-width="selected ? 2 : 1.1"
        stroke-dasharray="5 3"
      />
      <text :x="12" :y="23" :fill="palette.text" font-size="10.5" font-weight="700">{{ node.code }}</text>
      <text :x="12" :y="40" :fill="palette.muted" font-size="9">{{ node.sub }}</text>
      <text :x="12" :y="54" :fill="palette.muted" font-size="8.5">{{ node.detail }}</text>
    </template>
  </g>
</template>

<style scoped>
.code,
.mono {
  font-family: var(--font-mono);
}
text {
  user-select: none;
}
.pin-row,
.pin-no,
.wire-tag {
  cursor: pointer;
}
.wire-tag:hover text {
  fill: var(--accent, #4a69bd);
}
.harness-scene-node {
  cursor: move;
}
</style>