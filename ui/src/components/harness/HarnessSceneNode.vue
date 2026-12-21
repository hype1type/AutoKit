<script setup lang="ts">
/**
 * 线束图节点：
 * - 接插件：两种显示模式
 *   · terminal   「端子线」：护套孔位 + 彩色端子引线 + 汇总线（当前线束图风格）
 *   · schematic  「原理图」：孔位表，不画端子引线，孔格内标线号 / 信号等信息
 * - 分支点 / 并接点 / 过孔 / 固定点：结构化卡片。
 */
import { computed } from 'vue'

import type { HarnessSceneNode } from '../../ui/harnessBoard/scene'
import { wireColorHex } from '../../ui/domainColors'
import type { SchematicPalette } from '../../ui/schematicStyle'

const props = withDefaults(
  defineProps<{
    node: HarnessSceneNode
    selected: boolean
    locked?: boolean
    selectedPin?: string
    selectedWireId?: string
    activeWireIds?: string[]
    palette: SchematicPalette
    dimmed?: boolean
    displayMode?: 'terminal' | 'schematic'
    dropTarget?: boolean
  }>(),
  { displayMode: 'schematic' }
)

const emit = defineEmits<{
  (e: 'pick-pin', key: string, pin: string): void
  (e: 'pick-wire', id: string): void
}>()

const HEADER_H = 44
const ROW_H = 21
const ROW_TOP = HEADER_H + 6

const title = computed(() =>
  [props.node.code, props.node.name, props.node.detail].filter(Boolean).join(' · ')
)
const pinRows = computed(() => props.node.pins)
const rowTop = (index: number): number => ROW_TOP + index * ROW_H
const rowY = (index: number): number => rowTop(index) + 8
const bodyH = computed(() => props.node.height)
const hiddenText = computed(() => (props.node.hiddenPins > 0 ? `另有 ${props.node.hiddenPins} 个孔位` : ''))
const spliceColor = computed(() => props.palette.accent)
const branchLetters = computed(() => props.node.branch?.letter || props.node.code || '?')
const nodeOpacity = computed(() => (props.dimmed ? 0.22 : 1))
const terminalMode = computed(() => props.displayMode === 'terminal')
const railX = computed(() => props.node.width - 20)

/** 有线的孔：端子线模式下画引线、汇总线只连接这些孔。 */
function pinHasWire(index: number): boolean {
  const pin = pinRows.value[index]
  if (!pin) return false
  return pin.state === '已用' || pin.wireNo !== '' || pin.wireId !== ''
}
function pinActive(pinNo: string): boolean {
  return props.selectedPin === `${props.node.key}#${pinNo}`
}
function wireActive(id: string): boolean {
  return props.selectedWireId === id || (props.activeWireIds ?? []).includes(id)
}
function colorOf(color: string): string {
  if (!color) return props.palette.wireFallback || props.palette.borderStrong
  return wireColorHex(color, props.palette.dark) || props.palette.wireFallback || props.palette.borderStrong
}
function terminalColor(index: number): string {
  const pin = pinRows.value[index]
  return colorOf(pin?.color ?? '')
}
function clip(text: string, max = 12): string {
  const value = (text ?? '').trim()
  return value.length > max ? `${value.slice(0, max - 1)}…` : value
}
const railRange = computed(() => {
  const ys: number[] = []
  for (let i = 0; i < pinRows.value.length; i += 1) {
    if (pinHasWire(i)) ys.push(rowY(i))
  }
  if (ys.length === 0) return null
  return { y1: Math.min(...ys), y2: Math.max(...ys) }
})
const terminalRows = computed(() =>
  pinRows.value.map((pin, index) => ({
    pin,
    index,
    y: rowY(index),
    top: rowTop(index),
    used: pinHasWire(index),
    wire: wireActive(pin.wireId),
    active: pinActive(pin.no),
    signal: clip(pin.signal || '', 8),
    wireNo: pin.wireNo || ''
  }))
)
</script>

<template>
  <g
    :transform="`translate(${node.x} ${node.y})`"
    class="harness-scene-node"
    :class="[`kind-${node.kind}`, `mode-${displayMode}`, { selected, locked, dimmed, 'drop-target': dropTarget }]"
    :data-node="node.key"
    :data-display="displayMode"
    :opacity="nodeOpacity"
  >
    <title>{{ title }}</title>

    <rect
      v-if="dropTarget"
      class="drop-ring"
      x="-7"
      y="-7"
      :width="node.width + 14"
      :height="node.height + 14"
      rx="15"
      fill="none"
      :stroke="palette.accent"
      stroke-width="2.4"
      stroke-dasharray="7 4"
      pointer-events="none"
    />

    <!-- 接插件 -->
    <template v-if="node.kind === 'connector'">
      <rect
        x="1.5"
        y="3"
        :width="node.width"
        :height="bodyH"
        rx="11"
        :fill="palette.shadow"
        opacity="0.18"
        pointer-events="none"
      />
      <rect
        :width="node.width"
        :height="bodyH"
        rx="11"
        :fill="palette.panel"
        :stroke="selected || dropTarget ? palette.accent : palette.borderStrong"
        :stroke-width="selected || dropTarget ? 2 : 1.1"
      />
      <path
        :d="`M 1 12 Q 1 1 12 1 H ${node.width - 12} Q ${node.width - 1} 1 ${node.width - 1} 12 V ${HEADER_H} H 1 Z`"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
      />
      <rect x="1" y="12" width="4" :height="HEADER_H - 12" :fill="palette.accent" :opacity="selected ? 1 : 0.65" />
      <line :x1="1" :y1="HEADER_H" :x2="node.width - 1" :y2="HEADER_H" :stroke="palette.border" stroke-width="1" />
      <text :x="12" :y="19" :fill="palette.text" font-size="12" font-weight="700" class="code">
        {{ node.code }}
      </text>
      <text
        :x="node.width - 10"
        :y="18"
        text-anchor="end"
        :fill="palette.muted"
        font-size="9"
      >
        {{ node.sub }}
      </text>
      <text :x="12" :y="35" :fill="palette.muted" font-size="9.5" class="node-name">
        {{ node.name }}
      </text>
      <rect
        v-if="locked"
        :x="node.width - 22"
        y="5"
        width="14"
        height="14"
        rx="3"
        :fill="palette.panel"
        :stroke="palette.borderStrong"
        stroke-width="0.8"
      />
      <text :x="node.width - 15" y="15.5" text-anchor="middle" :fill="palette.muted" font-size="8.5">锁</text>

      <!-- 端子线模式：孔位 + 彩色端子引线 + 汇总线 -->
      <template v-if="terminalMode">
        <line
          v-if="node.pins.length > 0"
          :x1="railX"
          :y1="railRange ? Math.min(railRange.y1, bodyH / 2) : HEADER_H + 8"
          :x2="railX"
          :y2="railRange ? Math.max(railRange.y2, bodyH / 2) : bodyH - 12"
          :stroke="palette.border"
          stroke-width="1"
          opacity="0.4"
          stroke-dasharray="3 3"
        />
        <template v-if="railRange">
          <line
            :x1="railX"
            :y1="Math.min(railRange.y1, bodyH / 2)"
            :x2="railX"
            :y2="Math.max(railRange.y2, bodyH / 2)"
            :stroke="palette.text"
            stroke-width="2.2"
            stroke-linecap="round"
          />
          <line
            :x1="railX"
            :y1="bodyH / 2"
            :x2="node.width"
            :y2="bodyH / 2"
            :stroke="palette.text"
            stroke-width="2.2"
            stroke-linecap="round"
          />
        </template>
        <g
          v-for="row in terminalRows"
          :key="row.pin.no"
          class="pin-row"
          @click.stop="emit('pick-pin', node.key, row.pin.no)"
        >
          <circle
            :cx="19"
            :cy="row.y"
            r="6.4"
            :fill="row.used ? colorOf(row.pin.color) : palette.paper"
            :stroke="row.active ? palette.accent : row.used ? palette.borderStrong : palette.border"
            :stroke-width="row.active ? 1.8 : 1"
          />
          <text
            :x="19"
            :y="row.y + 2.8"
            text-anchor="middle"
            :fill="row.used ? '#ffffff' : palette.faint"
            font-size="7.5"
            font-weight="700"
          >{{ row.pin.no }}</text>
          <template v-if="row.used">
            <text :x="30" :y="row.y + 3" :fill="palette.muted" font-size="8.5">
              {{ row.signal || row.pin.state }}
            </text>
            <path
              :d="`M 92 ${row.y} H ${railX - 6} Q ${railX} ${row.y} ${railX} ${row.y - 5}`"
              fill="none"
              :stroke="row.wire ? palette.accent : terminalColor(row.index)"
              :stroke-width="row.wire ? 2.2 : 1.5"
              stroke-linecap="round"
            />
            <circle
              :cx="railX"
              :cy="row.y"
              r="2.4"
              :fill="terminalColor(row.index)"
              :stroke="palette.panel"
              stroke-width="0.8"
            />
            <g
              v-if="row.wireNo || row.pin.wireId"
              class="wire-tag"
              :class="{ active: row.wire }"
              @click.stop="row.pin.wireId && emit('pick-wire', row.pin.wireId)"
            >
              <rect
                :x="103"
                :y="row.y - 8.5"
                :width="Math.max(46, row.wireNo.length * 5.6 + 12)"
                height="15"
                rx="4"
                :fill="row.wire || row.active ? palette.accentSoft : palette.panelAlt"
                :stroke="row.wire || row.active ? palette.accent : palette.border"
                stroke-width="0.75"
              />
              <text
                :x="110"
                :y="row.y + 2.5"
                :fill="row.wire || row.active ? palette.accent : palette.text"
                font-size="8.5"
                font-weight="600"
                class="mono"
              >{{ row.wireNo || '未接线号' }}</text>
            </g>
            <line
              :x1="30"
              :y1="row.y + 7"
              :x2="node.width - 78"
              :y2="row.y + 7"
              :stroke="palette.border"
              stroke-width="0.6"
              opacity="0.55"
            />
          </template>
          <template v-else>
            <text :x="31" :y="row.y + 3" :fill="palette.faint" font-size="8.5">空置</text>
            <line :x1="22" :y1="row.y - 4" :x2="26" :y2="row.y + 4" :stroke="palette.faint" stroke-width="0.8" />
            <line :x1="26" :y1="row.y - 4" :x2="22" :y2="row.y + 4" :stroke="palette.faint" stroke-width="0.8" />
          </template>
        </g>
        <text
          v-if="hiddenText"
          :x="node.width / 2"
          :y="bodyH - 8"
          text-anchor="middle"
          :fill="palette.muted"
          font-size="8.5"
        >{{ hiddenText }}</text>
      </template>

      <!-- 原理图模式：孔位表，孔格内标线号 / 信号等信息 -->
      <template v-else>
        <g
          v-for="(pin, index) in pinRows"
          :key="pin.no"
          class="pin-row"
          @click.stop="emit('pick-pin', node.key, pin.no)"
        >
          <rect
            :x="6"
            :y="rowTop(index) - 1"
            :width="node.width - 12"
            :height="ROW_H - 1"
            rx="5"
            :fill="pinActive(pin.no) ? palette.accentSoft : palette.panelAlt"
            :stroke="pinActive(pin.no) ? palette.accent : palette.border"
            stroke-width="0.65"
            class="pin-row"
            @click.stop="emit('pick-pin', node.key, pin.no)"
          />
          <rect
            :x="9"
            :y="rowTop(index)"
            width="19"
            height="17"
            rx="4"
            :fill="palette.paper"
            :stroke="pin.hit === false ? palette.border : palette.borderStrong"
            stroke-width="0.85"
            class="pin-hole"
            @click.stop="emit('pick-pin', node.key, pin.no)"
          />
          <circle
            :cx="18.5"
            :cy="rowY(index)"
            r="2.4"
            :fill="pin.wireNo ? colorOf(pin.color) : 'transparent'"
            :stroke="pin.wireNo ? palette.borderStrong : palette.faint"
            stroke-width="0.55"
          />
          <text
            :x="18.5"
            :y="rowTop(index) + 6.2"
            text-anchor="middle"
            :fill="palette.text"
            font-size="7"
            font-weight="700"
            class="mono"
            @click.stop="emit('pick-pin', node.key, pin.no)"
          >{{ pin.no }}</text>
          <text
            :x="34"
            :y="rowY(index) + 3.2"
            :fill="pin.hit === false ? palette.muted : palette.text"
            font-size="8.8"
          >{{ clip(pin.signal || pin.state || '空置', 9) }}</text>
          <g
            v-if="pin.wireNo"
            class="wire-tag"
            :class="{ active: wireActive(pin.wireId) }"
            @click.stop="pin.wireId && emit('pick-wire', pin.wireId)"
          >
            <rect
              :x="node.width - 92"
              :y="rowTop(index) + 1"
              width="80"
              height="15"
              rx="4"
              :fill="wireActive(pin.wireId) ? palette.accentSoft : palette.panel"
              :stroke="wireActive(pin.wireId) ? palette.accent : palette.border"
              stroke-width="0.75"
            />
            <text
              :x="node.width - 52"
              :y="rowY(index) + 2.6"
              text-anchor="middle"
              :fill="pin.hit === false ? palette.muted : palette.text"
              font-size="8.6"
              font-weight="600"
              class="mono"
            >{{ pin.wireNo }}</text>
          </g>
          <text
            v-else
            :x="node.width - 12"
            :y="rowY(index) + 3"
            text-anchor="end"
            :fill="palette.muted"
            font-size="8.6"
          >{{ pin.state || '空置' }}</text>
        </g>
        <text
          v-if="hiddenText"
          :x="node.width / 2"
          :y="bodyH - 8"
          text-anchor="middle"
          :fill="palette.muted"
          font-size="8.5"
        >{{ hiddenText }}</text>
      </template>
    </template>

    <!-- 分支点 -->
    <template v-else-if="node.kind === 'branch'">
      <rect
        x="1.5"
        y="3"
        :width="node.width"
        :height="bodyH"
        rx="11"
        :fill="palette.shadow"
        opacity="0.15"
        pointer-events="none"
      />
      <rect
        :width="node.width"
        :height="bodyH"
        rx="11"
        :fill="palette.panel"
        :stroke="selected || dropTarget ? palette.accent : palette.borderStrong"
        :stroke-width="selected || dropTarget ? 2 : 1.1"
      />
      <circle
        :cx="30"
        :cy="bodyH / 2"
        r="16"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
        :stroke="selected ? palette.accent : palette.borderStrong"
        stroke-width="1.5"
      />
      <text
        :x="30"
        :y="bodyH / 2 + 5"
        text-anchor="middle"
        :fill="palette.accent"
        font-size="15"
        font-weight="800"
      >{{ branchLetters }}</text>
      <text :x="58" :y="27" :fill="palette.text" font-size="11.5" font-weight="700">
        {{ node.name }}
      </text>
      <text :x="58" :y="44" :fill="palette.muted" font-size="9.4">{{ node.detail }}</text>
      <text :x="58" :y="60" :fill="palette.muted" font-size="8.8">{{ node.sub }}</text>
    </template>

    <!-- 并接点 -->
    <template v-else-if="node.kind === 'splice'">
      <rect
        x="1.5"
        y="3"
        :width="node.width"
        :height="bodyH"
        rx="11"
        :fill="palette.shadow"
        opacity="0.15"
        pointer-events="none"
      />
      <rect
        :width="node.width"
        :height="bodyH"
        rx="11"
        :fill="palette.panel"
        :stroke="selected || dropTarget ? palette.accent : palette.borderStrong"
        :stroke-width="selected || dropTarget ? 2 : 1.1"
      />
      <polygon
        :points="`28,${bodyH / 2 - 15} 43,${bodyH / 2} 28,${bodyH / 2 + 15} 13,${bodyH / 2}`"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
        :stroke="spliceColor"
        stroke-width="1.5"
      />
      <text :x="56" :y="27" :fill="palette.text" font-size="11.5" font-weight="700">
        并接点 {{ node.name }}
      </text>
      <text :x="56" :y="44" :fill="palette.muted" font-size="9.4">{{ node.sub }}</text>
      <text :x="56" :y="59" :fill="palette.muted" font-size="8.4" class="mono">
        {{ node.splice?.wires.slice(0, 3).join(' / ') || '—' }}
      </text>
    </template>

    <!-- 过孔 / 固定点 -->
    <template v-else>
      <rect
        x="1.5"
        y="3"
        :width="node.width"
        :height="bodyH"
        rx="10"
        :fill="palette.shadow"
        opacity="0.13"
        pointer-events="none"
      />
      <rect
        :width="node.width"
        :height="bodyH"
        rx="10"
        :fill="palette.panel"
        :stroke="selected || dropTarget ? palette.accent : palette.borderStrong"
        :stroke-width="selected || dropTarget ? 2 : 1.1"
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
.pin-hole,
.wire-tag {
  cursor: pointer;
}
.wire-tag:hover text {
  fill: var(--accent, #4a69bd);
}
.harness-scene-node {
  cursor: move;
}
.harness-scene-node.drop-target {
  cursor: copy;
}
</style>
