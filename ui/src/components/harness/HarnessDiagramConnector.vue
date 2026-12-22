<script setup lang="ts">
/**
 * 现代线束图 · 接插件护套（SVG 新画板引擎）：
 * 正视图护套（公头舌 / 母头凹）+ 孔位正视图 + 彩色端子引线 + 汇总线 + 护套外标题。
 * 端子线只从已用孔引出，空置 / 预留孔保留孔位标记。
 */
import { computed } from 'vue'

import type { BoardHouse } from '../../ui/harnessBoard/boardModel'
import { CELL_H, CELL_W, HEAD_H, HEAD_PAD } from '../../ui/harnessBoard/boardMetrics'
import type { BoardPalette } from '../../ui/harnessBoard/boardPalette'
import { cavityCell } from '../../ui/harnessBoard/housingTemplate'
import { fitText, pinLabel, pillRadius } from '../../ui/harnessBoard/boardCell'
import {
  diagramPinLineHidden,
  diagramPinLineLook,
  housePillPath,
  houseTitleLines,
  traceStrokeOf
} from '../../ui/harnessBoard/diagramSvg'

const props = withDefaults(
  defineProps<{
    house: BoardHouse
    palette: BoardPalette
    selected: boolean
    /** 当前有聚焦（校验 / 走线追踪）且这台不命中：整台淡显、线不画。 */
    dimmed: boolean
    focusActive: boolean
    hotPins: Set<string> | null
    traceColor: string
    flagged: boolean
    /** 孔位标注：显示孔号与端子线旁的文字；关闭只保留孔位、空置标记与线色。 */
    showPinLabels?: boolean
    /** 结构编辑拖动时，这台护套是合法的改上级落点。 */
    dropTarget?: boolean
  }>(),
  { showPinLabels: true, dropTarget: false }
)

const emit = defineEmits<{
  (e: 'pick-house', id: string): void
  (e: 'pick-pin', id: string, pin: string): void
  (e: 'house-pointerdown', id: string, event: PointerEvent): void
  (e: 'house-dblclick', id: string): void
}>()

const VERTICAL = computed(() => props.house.side !== 'left' && props.house.side !== 'right')
const DIM_ALPHA = 0.2
const DOT_R = 2.6
const RAIL_W = 2.1

function wireColor(color: string): string {
  return props.palette.wire[color] ?? props.palette.wireUnknown
}
function haloEdge(color: string): string {
  const halo = props.palette.halo
  return halo !== null && color === halo.color ? halo.edge : ''
}
function hotColor(): string {
  return traceStrokeOf(props.palette, props.traceColor)
}

const outlinePath = computed(() => housePillPath(props.house))
const flipped = computed(() => props.house.side === 'up' || props.house.side === 'on')
const outlineTransform = computed(() =>
  flipped.value ? `translate(0 ${2 * (props.house.y + props.house.h / 2)}) scale(1 -1)` : undefined
)
const titleLines = computed(() => houseTitleLines(props.house, props.palette))
const cornerRadius = computed(() => pillRadius(props.house))
const showAxisLine = computed(
  () => props.house.grid.rows === 1 && props.house.w - cornerRadius.value * 2 > 8
)

interface PinVisual {
  index: number
  no: string
  state: string
  cx: number
  cy: number
  hot: boolean
  reserved: boolean
}

const pinVisuals = computed<PinVisual[]>(() => {
  const house = props.house
  return house.pins.map((pin, index) => {
    const cell = cavityCell(house.grid, index)
    return {
      index,
      no: pin.no,
      state: pin.state,
      cx: house.x + HEAD_PAD + cell.col * CELL_W + CELL_W / 2,
      cy: house.y + HEAD_H + cell.row * CELL_H + CELL_H / 2,
      hot: props.hotPins?.has(pin.no) ?? false,
      reserved: pin.state === '预留'
    }
  })
})

const rail = computed(() => {
  const house = props.house
  let rail = house.rail
  if (props.hotPins !== null) {
    const slots: number[] = []
    for (let i = 0; i < house.pins.length; i += 1) {
      const pin = house.pins[i]
      if (pin === undefined || pin.state !== '已用' || !props.hotPins.has(pin.no)) continue
      const slot = house.slotOf[i] ?? -1
      if (slot >= 0) slots.push(slot)
    }
    const hotDots = slots.map((slot) => house.dots[slot]).filter((at): at is { x: number; y: number } => at !== undefined)
    if (hotDots.length > 0) {
      if (VERTICAL.value) {
        const xs = hotDots.map((at) => at.x)
        if (house.drop !== null) xs.push(house.drop.x)
        rail = {
          x1: Math.min(...xs),
          y1: house.rail.y1,
          x2: Math.max(...xs),
          y2: house.rail.y1
        }
      } else {
        const ys = hotDots.map((at) => at.y)
        ys.push(house.baseY)
        rail = {
          x1: house.rail.x1,
          y1: Math.min(...ys),
          x2: house.rail.x1,
          y2: Math.max(...ys)
        }
      }
    }
  }
  return rail
})

const railVisible = computed(() => {
  if (props.dimmed) return false
  const r = rail.value
  return Math.abs(r.x2 - r.x1) + Math.abs(r.y2 - r.y1) > 1
})

interface TerminalLine {
  key: string
  color: string
  width: number
  opacity: number
  x1: number
  y1: number
  x2: number
  y2: number
  halo: string
  hot: boolean
  label: string
  labelKind: 'vertical' | 'left' | 'right'
  labelX: number
  labelY: number
  dotX: number
  dotY: number
}

const terminalLines = computed<TerminalLine[]>(() => {
  const house = props.house
  const out: TerminalLine[] = []
  for (let i = 0; i < house.pins.length; i += 1) {
    const pin = house.pins[i]
    if (pin === undefined || pin.state !== '已用') continue
    const slot = house.slotOf[i] ?? -1
    const at = slot >= 0 ? house.dots[slot] : undefined
    if (at === undefined) continue
    if (diagramPinLineHidden(house, i)) continue
    const offFeature = house.hit !== null && house.hit[i] === false
    const offFocus = props.dimmed || (props.hotPins !== null && !props.hotPins.has(pin.no))
    const hot = props.hotPins?.has(pin.no) ?? false
    const look = diagramPinLineLook(hot, offFocus ? 'focus' : offFeature ? 'feature' : 'none')
    if (!look.draw) continue
    const color = wireColor(pin.color)
    const vertical = VERTICAL.value
    const x2 = vertical ? at.x : house.rail.x1
    const y2 = vertical ? house.rail.y1 : at.y
    const room = Math.max(Math.abs(at.x - house.rail.x1), Math.abs(at.y - house.rail.y1)) - 8
    const text = fitText(pinLabel(house, i), Math.max(room, 24), 8.5)
    out.push({
      key: `${house.id}:${pin.no}`,
      color,
      width: look.width,
      opacity: look.opacity,
      x1: at.x,
      y1: at.y,
      x2,
      y2,
      halo: haloEdge(color),
      hot,
      label: text,
      labelKind: vertical ? 'vertical' : house.side === 'left' ? 'left' : 'right',
      labelX: vertical ? at.x - 3 : house.side === 'left' ? at.x + 7 : at.x - 7,
      labelY: vertical ? Math.max(at.y, house.rail.y1) - 7 : at.y - 3.5,
      dotX: at.x,
      dotY: at.y
    })
  }
  return out
})

function lineText(line: TerminalLine): string {
  return line.label
}
</script>

<template>
  <g
    class="hd-connector"
    :class="{ selected, dimmed, 'drop-target': dropTarget }"
    :data-diagram-house="house.id"
    :opacity="dimmed ? DIM_ALPHA : 1"
    @click.stop="emit('pick-house', house.id)"
    @pointerdown="emit('house-pointerdown', house.id, $event)"
    @dblclick.stop="emit('house-dblclick', house.id)"
  >
    <title>{{ house.code }} {{ house.name }} · {{ house.model || '未填型号' }} · {{ house.cavities }} 孔</title>

    <!-- 护套外轮廓（含公头舌 / 母头凹） -->
    <path
      :d="outlinePath"
      :transform="outlineTransform"
      :fill="palette.houseFill"
      :stroke="selected ? palette.accent : house.gender === 'male' ? palette.ink : palette.muted"
      :stroke-width="selected ? 2.4 : house.gender === 'male' ? 1.7 : 1.5"
      class="hd-shell"
    />
    <!-- 选中框（与旧线束图一致的虚线强调框） -->
    <rect
      v-if="selected"
      :x="house.x - 5"
      :y="house.y - 5"
      :width="house.w + 10"
      :height="house.h + 10"
      rx="4"
      fill="none"
      :stroke="palette.accent"
      stroke-width="1.4"
      stroke-dasharray="5 3"
      pointer-events="none"
    />

    <!-- 改上级落点高亮 -->
    <rect
      v-if="dropTarget"
      :x="house.x - 8"
      :y="house.y - 8"
      :width="house.w + 16"
      :height="house.h + 16"
      rx="6"
      fill="none"
      :stroke="palette.accent"
      stroke-width="2.4"
      stroke-dasharray="6 3"
      pointer-events="none"
    />

    <!-- 单排孔中轴结构线 -->
    <line
      v-if="showAxisLine"
      :x1="house.x + cornerRadius"
      :x2="house.x + house.w - cornerRadius"
      :y1="house.y + house.h / 2"
      :y2="house.y + house.h / 2"
      :stroke="palette.pinEdge"
      stroke-width="1"
      pointer-events="none"
    />

    <!-- 端子引线 -->
    <g v-for="line in terminalLines" :key="line.key" :opacity="line.opacity" pointer-events="none">
      <line
        v-if="line.hot"
        :x1="line.x1"
        :y1="line.y1"
        :x2="line.x2"
        :y2="line.y2"
        :stroke="hotColor()"
        :stroke-width="line.width * 2.6"
        opacity="0.26"
      />
      <line
        v-if="line.halo !== ''"
        :x1="line.x1"
        :y1="line.y1"
        :x2="line.x2"
        :y2="line.y2"
        :stroke="line.halo"
        :stroke-width="line.width + 1.1"
      />
      <line
        :x1="line.x1"
        :y1="line.y1"
        :x2="line.x2"
        :y2="line.y2"
        :stroke="line.color"
        :stroke-width="line.width"
      />
      <g v-if="line.halo !== ''">
        <circle
          :cx="line.dotX"
          :cy="line.dotY"
          :r="DOT_R + 0.6"
          :fill="line.color"
          :stroke="line.halo"
          stroke-width="0.9"
        />
      </g>
      <circle v-else :cx="line.dotX" :cy="line.dotY" :r="DOT_R" :fill="line.color" />
      <text
        v-if="showPinLabels && lineText(line) !== ''"
        :transform="line.labelKind === 'vertical' ? `translate(${line.labelX} ${line.labelY}) rotate(-90)` : undefined"
        :x="line.labelKind === 'vertical' ? 0 : line.labelX"
        :y="line.labelKind === 'vertical' ? 0 : line.labelY"
        :text-anchor="line.labelKind === 'right' ? 'end' : 'start'"
        :fill="palette.muted"
        font-size="8.5"
        font-family="Consolas, 'Microsoft YaHei', monospace"
      >{{ lineText(line) }}</text>
    </g>

    <!-- 汇总线 -->
    <template v-if="railVisible">
      <line
        :x1="rail.x1"
        :y1="rail.y1"
        :x2="rail.x2"
        :y2="rail.y2"
        :stroke="palette.ink"
        :stroke-width="RAIL_W"
        stroke-linecap="round"
        pointer-events="none"
      />
      <line
        v-if="hotPins !== null"
        :x1="rail.x1"
        :y1="rail.y1"
        :x2="rail.x2"
        :y2="rail.y2"
        :stroke="hotColor()"
        :stroke-width="Math.max(RAIL_W / 2.4, 1.2)"
        stroke-linecap="round"
        pointer-events="none"
      />
    </template>

    <!-- 孔位正视图 -->
    <g
      v-for="pin in pinVisuals"
      :key="pin.no"
      class="hd-pin"
      @click.stop="emit('pick-pin', house.id, pin.no)"
    >
      <template v-if="pin.state === '已用'">
        <circle
          :cx="pin.cx"
          :cy="pin.cy"
          r="8"
          :fill="pin.hot && focusActive ? palette.hotFill : palette.sheet"
          :stroke="pin.hot && focusActive ? hotColor() : house.gender === 'male' ? palette.muted : palette.pinEdge"
          :stroke-width="pin.hot && focusActive ? 2.1 : 1.2"
          class="hd-pin-hole"
        />
        <text
          v-if="showPinLabels"
          :x="pin.cx"
          :y="pin.cy + 3"
          text-anchor="middle"
          :fill="palette.ink"
          font-size="8.5"
          font-family="Consolas, 'Microsoft YaHei', monospace"
        >{{ pin.no }}</text>
      </template>
      <template v-else-if="pin.reserved">
        <circle
          :cx="pin.cx"
          :cy="pin.cy"
          r="7"
          fill="none"
          :stroke="palette.freePin"
          stroke-width="1.1"
          stroke-dasharray="2.2 1.8"
        />
        <text
          v-if="showPinLabels"
          :x="pin.cx"
          :y="pin.cy + 3"
          text-anchor="middle"
          :fill="palette.muted"
          font-size="7"
          font-family="Consolas, 'Microsoft YaHei', monospace"
        >{{ pin.no }}</text>
      </template>
      <template v-else>
        <line :x1="pin.cx - 3.6" :y1="pin.cy - 3.6" :x2="pin.cx + 3.6" :y2="pin.cy + 3.6" :stroke="palette.freePin" stroke-width="1.1" />
        <line :x1="pin.cx + 3.6" :y1="pin.cy - 3.6" :x2="pin.cx - 3.6" :y2="pin.cy + 3.6" :stroke="palette.freePin" stroke-width="1.1" />
        <rect :x="pin.cx + 2.6" :y="pin.cy + 2.6" width="3.4" height="3.4" :fill="palette.muted" />
        <text
          v-if="showPinLabels"
          :x="pin.cx - 9"
          :y="pin.cy - 6"
          text-anchor="start"
          :fill="palette.muted"
          font-size="6.5"
          font-family="Consolas, 'Microsoft YaHei', monospace"
        >{{ pin.no }}</text>
      </template>
    </g>

    <!-- 编号 / 名称 / 型号 -->
    <g pointer-events="none">
      <text
        v-for="(line, idx) in titleLines"
        :key="idx"
        :x="line.x"
        :y="line.y"
        :text-anchor="line.anchor"
        :fill="line.fill"
        :font-size="line.size"
        :font-weight="line.weight"
        font-family="Consolas, 'Microsoft YaHei', monospace"
      >{{ line.text }}</text>
    </g>

    <!-- 电气校验错误角标 -->
    <path
      v-if="flagged"
      :d="`M ${house.x + house.w - 7} ${house.y - 1} L ${house.x + house.w + 1} ${house.y - 1} L ${house.x + house.w + 1} ${house.y + 5} Z`"
      :fill="palette.danger"
      pointer-events="none"
    />
  </g>
</template>

<style scoped>
.hd-connector {
  cursor: pointer;
}
.hd-connector.selected .hd-shell {
  filter: drop-shadow(0 0 3px var(--color-accent, #4a69bd));
}
.hd-pin {
  cursor: pointer;
}
</style>