<script setup lang="ts">
/**
 * 原理图式线束图层（新 SVG 画板引擎）：
 *
 * - 接插件：原理图表头 + 全孔位表（孔里标孔号 / 线号 / 端子代号 / 线色），公母与防呆在表头；
 * - 分支点 / 并接点 / 搭铁 / 悬空端：统一可移动符号；
 * - 默认整束视图：端子线汇入汇总线、再并入按断面变粗细的束边；
 * - 单线追踪：隐藏总线，从孔位沿束中心线画到终点；经过并接点沿同一电气网络追到全部终点；
 * - 单线模式：极浅淡显 / 隐藏其余 / 只留端点；双色线用双色虚线；单线取中心线。
 */
import { computed } from 'vue'

import { schematicPalette, wireColor } from '../../ui/schematicStyle'
import { wireColorName } from '../../ui/domainColors'
import { mm2Text } from '../../ui/electricForm'
import {
  schematicWireTrace,
  type HarnessSchematicBoard,
  type SchematicEdge,
  type SchematicHouse,
  type SchematicPin,
  type SchematicPoint
} from '../../ui/harnessBoard/schematicModel'

const props = withDefaults(
  defineProps<{
    board: HarnessSchematicBoard
    frame: { x1: number; y1: number; x2: number; y2: number }
    dark?: boolean
    selectedNodeKey?: string
    selectedKeys?: string[]
    selectedEdgeId?: string
    selectedPinKey?: string
    selectedWireId?: string
    wireMode?: 'faint' | 'hide' | 'solo'
    showPinLabels?: boolean
    editStructure?: boolean
    reparentTargetKey?: string
    dragGhost?: SchematicPoint | null
    flagged?: string[]
  }>(),
  {
    dark: false,
    selectedNodeKey: '',
    selectedKeys: () => [],
    selectedEdgeId: '',
    selectedPinKey: '',
    selectedWireId: '',
    wireMode: 'faint',
    showPinLabels: true,
    editStructure: false,
    reparentTargetKey: '',
    dragGhost: null,
    flagged: () => []
  }
)

const emit = defineEmits<{
  (e: 'pick-node', key: string): void
  (e: 'pick-pin', connectorId: string, pinNo: string): void
  (e: 'pick-edge', id: string): void
  (e: 'pick-wire', wireId: string): void
  (e: 'node-pointerdown', payload: { key: string; event: PointerEvent }): void
  (e: 'node-dblclick', key: string): void
  (e: 'context-node', payload: { key: string; event: MouseEvent }): void
  (e: 'context-edge', payload: { id: string; event: MouseEvent }): void
  (e: 'context-wire', payload: { wireId: string; event: MouseEvent }): void
}>()

const pal = computed(() => schematicPalette(props.dark))
const trace = computed(() => (props.selectedWireId ? schematicWireTrace(props.board, props.selectedWireId) : null))
const traced = computed(() => trace.value !== null)
const solo = computed(() => traced.value && props.wireMode === 'solo')
const fadeOthers = computed(() => traced.value && props.wireMode === 'faint')
const traceNodes = computed(() => new Set(trace.value?.endpointNodeKeys ?? []))
const tracePins = computed(() => new Set(trace.value?.endpointPinKeys ?? []))
const traceWireIds = computed(() => new Set(trace.value?.wireIds ?? []))
const selectedKeySet = computed(() => {
  const out = new Set(props.selectedKeys)
  if (props.selectedNodeKey) out.add(props.selectedNodeKey)
  return out
})
const flaggedSet = computed(() => new Set(props.flagged))
const houseByKey = computed(() => new Map(props.board.houses.map((house) => [house.key, house])))
const nodeByKey = computed(() => new Map(props.board.nodes.map((node) => [node.key, node])))

function wireHex(color: string, color2 = ''): string {
  const first = wireColor(color, pal.value.dark)
  if (color2 === '') return first
  return first
}

function pointsAttr(points: SchematicPoint[]): string {
  return points.map((p) => `${p.x},${p.y}`).join(' ')
}

function clipText(text: string, max = 10): string {
  const value = (text ?? '').trim()
  return value.length > max ? `${value.slice(0, max - 1)}…` : value
}

function rowTop(index: number, house: SchematicHouse): number {
  return house.headerH + 6 + index * house.rowH
}

function rowY(index: number, house: SchematicHouse): number {
  return rowTop(index, house) + house.rowH / 2
}

/** 端子线上的线径 + 颜色标注，例如 `0.75mm² 蓝/白`。 */
function wireSpecText(pin: SchematicPin): string {
  const gauge = pin.wire === null ? '' : `${mm2Text(pin.wire)}mm²`
  const first = wireColorName(pin.color) || (pin.color ?? '').trim()
  const second = wireColorName(pin.color2) || (pin.color2 ?? '').trim()
  const color = first === '' ? second : second === '' ? first : `${first}/${second}`
  return [gauge, color].filter((item) => item !== '').join(' ')
}

/** 轴对齐折线整体向左侧法线平移，用于同一束内多根追踪线的并行分轨。 */
function offsetOrthogonalPath(points: SchematicPoint[], distance: number): SchematicPoint[] {
  if (points.length < 2 || Math.abs(distance) < 1e-6) return points
  const normals: SchematicPoint[] = []
  for (let i = 0; i < points.length - 1; i += 1) {
    const dx = points[i + 1].x - points[i].x
    const dy = points[i + 1].y - points[i].y
    if (Math.abs(dx) >= Math.abs(dy)) {
      normals.push({ x: 0, y: dx >= 0 ? 1 : -1 })
    } else {
      normals.push({ x: dy >= 0 ? -1 : 1, y: 0 })
    }
  }
  const shifted = (index: number, point: SchematicPoint): SchematicPoint => ({
    x: point.x + normals[index].x * distance,
    y: point.y + normals[index].y * distance
  })
  const out: SchematicPoint[] = [shifted(0, points[0])]
  for (let i = 1; i < points.length - 1; i += 1) {
    const prevNormal = normals[i - 1]
    const prevPoint = shifted(i - 1, points[i])
    const nextPoint = shifted(i, points[i])
    // 正交拐角：取前一段平移线的法向坐标 + 后一段平移线的切向坐标。
    out.push({
      x: prevNormal.x !== 0 ? prevPoint.x : nextPoint.x,
      y: prevNormal.y !== 0 ? prevPoint.y : nextPoint.y
    })
  }
  out.push(shifted(points.length - 2, points[points.length - 1]))
  return out
}

const traceLegs = computed(() => {
  const current = trace.value
  if (current === null) return []
  if (current.legs.length <= 1) return current.legs
  const seedIndex = Math.max(
    0,
    current.legs.findIndex((leg) => leg.wireId === props.selectedWireId)
  )
  let plus = 0
  let minus = 0
  return current.legs.map((leg, index) => {
    if (index === seedIndex) return leg
    const lane = plus <= minus ? (plus += 1) : -(minus += 1)
    return { ...leg, points: offsetOrthogonalPath(leg.points, lane * 3.2) }
  })
})

function isSelected(key: string): boolean {
  return selectedKeySet.value.has(key)
}

function isFlagged(houseId: string): boolean {
  return flaggedSet.value.has(houseId)
}

function nodeVisible(key: string): boolean {
  if (solo.value) return false
  if (!traced.value) return true
  if (fadeOthers.value) return true
  return traceNodes.value.has(key)
}

function nodeOpacity(key: string): number {
  if (!traced.value) return 1
  if (fadeOthers.value) return traceNodes.value.has(key) ? 1 : 0.07
  return traceNodes.value.has(key) ? 1 : 0
}

function houseOpacity(house: SchematicHouse): number {
  return nodeOpacity(house.key)
}

function terminalGroupOpacity(): number {
  if (!traced.value) return 1
  return fadeOthers.value ? 0.06 : 0
}

function isTerminalHighlighted(house: SchematicHouse, pin: SchematicPin): boolean {
  if (!traced.value) return false
  if (isSelected(house.key) && props.selectedPinKey === `${house.key}#${pin.no}`) return true
  return tracePins.value.has(`${house.key}#${pin.no}`)
}

function pinTagActive(pin: SchematicPin): boolean {
  return pin.wireId !== '' && (props.selectedWireId === pin.wireId || traceWireIds.value.has(pin.wireId))
}

function pinSelected(house: SchematicHouse, pin: SchematicPin): boolean {
  return props.selectedPinKey === `${house.key}#${pin.no}`
}

function onNodePointerDown(key: string, event: PointerEvent): void {
  emit('node-pointerdown', { key, event })
}

function onNodeClick(key: string): void {
  emit('pick-node', key)
}

function onNodeContext(key: string, event: MouseEvent): void {
  event.preventDefault()
  event.stopPropagation()
  emit('context-node', { key, event })
}

function onEdgeClick(edge: SchematicEdge): void {
  emit('pick-edge', edge.id)
}

function onEdgeContext(edge: SchematicEdge, event: MouseEvent): void {
  event.preventDefault()
  event.stopPropagation()
  emit('context-edge', { id: edge.id, event })
}

function onWireContext(wireId: string, event: MouseEvent): void {
  event.preventDefault()
  event.stopPropagation()
  emit('context-wire', { wireId, event })
}

function onPinPick(house: SchematicHouse, pin: SchematicPin): void {
  emit('pick-pin', house.id, pin.no)
}

function onWirePick(wireId: string): void {
  if (wireId === '') return
  emit('pick-wire', wireId)
}

function railX1(house: SchematicHouse): number {
  if (!house.vertical) return house.railX
  const xs = house.pins.filter((pin) => pin.used).map((pin) => pin.railX)
  return xs.length > 0 ? Math.min(...xs) : house.portX
}

function railX2(house: SchematicHouse): number {
  if (!house.vertical) return house.railX
  const xs = house.pins.filter((pin) => pin.used).map((pin) => pin.railX)
  return xs.length > 0 ? Math.max(...xs) : house.portX
}

function railY1(house: SchematicHouse): number {
  const ys = house.pins.filter((pin) => pin.used).map((pin) => pin.railY)
  return ys.length > 0 ? Math.min(...ys) : house.portY
}

function railY2(house: SchematicHouse): number {
  const ys = house.pins.filter((pin) => pin.used).map((pin) => pin.railY)
  return ys.length > 0 ? Math.max(...ys) : house.portY
}

/** 横放符号的原始宽高（竖放时 house.w / house.h 已交换）。 */
function symW(house: SchematicHouse): number {
  return house.vertical ? house.h : house.w
}

function symH(house: SchematicHouse): number {
  return house.vertical ? house.w : house.h
}

/** 竖放符号绕左上角旋转 -90°，使孔位行变成竖列、文字随符号旋转。 */
function symbolTransform(house: SchematicHouse): string | undefined {
  if (!house.vertical) return undefined
  return `translate(0 ${house.h}) rotate(-90)`
}

function terminalSpecX(house: SchematicHouse, pin: SchematicPin): number {
  if (house.vertical) return pin.x - 4
  return house.leadSide === 'left' ? pin.x - 8 : pin.x + 8
}

function terminalSpecY(house: SchematicHouse, pin: SchematicPin): number {
  if (house.vertical) return (pin.y + pin.railY) / 2
  return pin.y - 4
}

function terminalSpecTransform(house: SchematicHouse, pin: SchematicPin): string | undefined {
  if (!house.vertical) return undefined
  return `rotate(-90 ${terminalSpecX(house, pin)} ${terminalSpecY(house, pin)})`
}

function terminalSpecAnchor(house: SchematicHouse): 'start' | 'middle' | 'end' {
  if (house.vertical) return 'middle'
  return house.leadSide === 'left' ? 'end' : 'start'
}

function houseHasTerminals(house: SchematicHouse): boolean {
  return house.pins.some((pin) => pin.used)
}

function edgeStroke(edge: SchematicEdge): string {
  return props.selectedEdgeId === edge.id ? pal.value.accent : pal.value.text
}

function edgeWidth(edge: SchematicEdge): number {
  return props.selectedEdgeId === edge.id ? Math.max(3, edge.width + 1.2) : edge.width
}

function groundSymbolPath(x: number, y: number): string {
  return `M ${x} ${y} H ${x + 16} M ${x + 3} ${y + 5} H ${x + 13} M ${x + 6} ${y + 10} H ${x + 10}`
}

const wireLabel = computed<{ x: number; y: number; text: string } | null>(() => {
  const id = props.selectedWireId
  if (id === '') return null
  const wire = props.board.wireById.get(id)
  if (wire === undefined) return null
  const bits = [wire.no || '（缺线号）']
  if (wire.color) bits.push(wire.color + (wire.color2 ? `/${wire.color2}` : ''))
  if (wire.wire !== null) bits.push(`${(wire.wire / 100).toFixed(2)} mm²`)
  return { x: wire.labelAt.x, y: wire.labelAt.y, text: bits.join(' · ') }
})

interface SoloPinMarker {
  key: string
  x: number
  y: number
  text: string
  color: string
  anchor: 'start' | 'end'
  tx: number
  ty: number
}

const soloPinMarkers = computed<SoloPinMarker[]>(() => {
  const out: SoloPinMarker[] = []
  if (!solo.value || trace.value === null) return out
  for (const pinKey of trace.value.endpointPinKeys) {
    const split = pinKey.lastIndexOf('#')
    if (split < 0) continue
    const houseKey = pinKey.slice(0, split)
    const pinNo = pinKey.slice(split + 1)
    const house = houseByKey.value.get(houseKey)
    const pin = house?.pins.find((item) => item.no === pinNo)
    if (house === undefined || pin === undefined) continue
    const left = house.leadSide === 'left'
    const bits = [`${house.code}-${pin.no}`]
    if (pin.wireNo) bits.push(pin.wireNo)
    if (pin.signal) bits.push(pin.signal)
    out.push({
      key: pinKey,
      x: pin.x,
      y: pin.y,
      text: bits.join(' · '),
      color: wireHex(pin.color, pin.color2),
      anchor: left ? 'end' : 'start',
      tx: pin.x + (left ? -12 : 12),
      ty: pin.y + 3
    })
  }
  return out
})

interface SoloNodeMarker {
  key: string
  x: number
  y: number
  text: string
}

const soloNodeMarkers = computed<SoloNodeMarker[]>(() => {
  const out: SoloNodeMarker[] = []
  if (!solo.value || trace.value === null) return out
  for (const key of trace.value.endpointNodeKeys) {
    if (houseByKey.value.has(key)) continue
    const node = nodeByKey.value.get(key)
    if (node === undefined) continue
    out.push({ key, x: node.cx, y: node.cy, text: node.label })
  }
  return out
})

const traceJunctionDots = computed(() => {
  if (trace.value === null) return []
  const out: { key: string; x: number; y: number; label: string }[] = []
  for (const key of trace.value.junctionKeys) {
    const node = nodeByKey.value.get(key)
    if (node === undefined) continue
    out.push({ key, x: node.cx, y: node.cy, label: node.label })
  }
  return out
})

const reparentTarget = computed(() => {
  if (props.reparentTargetKey === '') return null
  return nodeByKey.value.get(props.reparentTargetKey) ?? null
})

const legendItems: { label: string; kind: string }[] = [
  { label: '接插件', kind: 'connector' },
  { label: '分支点', kind: 'branch' },
  { label: '并接点', kind: 'splice' },
  { label: '搭铁', kind: 'ground' },
  { label: '悬空', kind: 'float' },
  { label: '束 / 端子线', kind: 'bundle' },
  { label: '单线追踪', kind: 'wire' }
]
</script>

<template>
  <g class="hsl-layer" :class="{ 'is-tracing': traced, [`wire-${wireMode}`]: traced }">
    <!-- 图例 -->
    <g v-if="!traced" class="hsl-legend" :transform="`translate(${frame.x1 + 24} ${frame.y2 - 42})`" pointer-events="none">
      <rect x="0" y="0" width="562" height="26" rx="6" :fill="pal.panel" :stroke="pal.border" stroke-width="0.8" />
      <text x="9" y="17" :fill="pal.muted" font-size="9.5" :font-family="pal.font">图例</text>
      <template v-for="(item, index) in legendItems" :key="item.kind">
        <g :transform="`translate(${44 + index * 72} 0)`">
          <template v-if="item.kind === 'connector'">
            <rect x="0" y="8" width="16" height="10" rx="2.5" :fill="pal.panelAlt" :stroke="pal.borderStrong" stroke-width="0.9" />
            <line x1="4" y1="11" x2="12" y2="11" :stroke="pal.muted" stroke-width="0.8" />
            <line x1="4" y1="14" x2="12" y2="14" :stroke="pal.muted" stroke-width="0.8" />
          </template>
          <template v-else-if="item.kind === 'branch'">
            <circle cx="8" cy="13" r="5" :fill="pal.panel" :stroke="pal.borderStrong" stroke-width="1" />
            <circle cx="8" cy="13" r="1.8" :fill="pal.text" />
          </template>
          <template v-else-if="item.kind === 'splice'">
            <rect x="0" y="7" width="16" height="12" rx="3" :fill="pal.accentSoft" :stroke="pal.accent" stroke-width="0.8" />
            <circle cx="8" cy="13" r="2" :fill="pal.accent" />
          </template>
          <template v-else-if="item.kind === 'ground'">
            <path :d="groundSymbolPath(0, 9)" :stroke="pal.ok" stroke-width="1.4" fill="none" />
          </template>
          <template v-else-if="item.kind === 'float'">
            <rect x="0" y="8" width="16" height="10" rx="4" fill="none" :stroke="pal.borderStrong" stroke-width="0.9" stroke-dasharray="3 2" />
            <circle cx="8" cy="13" r="2" fill="none" :stroke="pal.muted" stroke-width="0.8" />
          </template>
          <template v-else-if="item.kind === 'bundle'">
            <line x1="0" y1="13" x2="16" y2="13" :stroke="pal.text" stroke-width="3" stroke-linecap="round" />
          </template>
          <template v-else>
            <line x1="0" y1="13" x2="16" y2="13" :stroke="pal.accent" stroke-width="2.2" stroke-linecap="round" />
            <circle cx="8" cy="13" r="2.2" :fill="pal.panel" :stroke="pal.accent" stroke-width="1" />
          </template>
          <text x="21" y="16.5" :fill="pal.muted" font-size="9.2" :font-family="pal.font">{{ item.label }}</text>
        </g>
      </template>
    </g>

    <!-- 束边（默认整束视图；单线追踪时隐藏总线） -->
    <g v-if="!traced" class="hsl-edges">
      <g v-for="edge in board.edges" :key="edge.id" class="hsl-edge" :class="{ selected: selectedEdgeId === edge.id }">
        <polyline
          :points="pointsAttr(edge.points)"
          fill="none"
          :stroke="edgeStroke(edge)"
          :stroke-width="edgeWidth(edge)"
          stroke-linecap="round"
          stroke-linejoin="round"
          opacity="0.92"
        />
        <polyline
          :points="pointsAttr(edge.points)"
          fill="none"
          stroke="transparent"
          :stroke-width="Math.max(12, edge.width + 6)"
          pointer-events="stroke"
          class="hsl-edge-hit"
          @pointerdown.stop
          @click.stop="onEdgeClick(edge)"
          @contextmenu="onEdgeContext(edge, $event)"
        />
        <g v-if="edge.label !== null" pointer-events="none">
          <rect
            :x="edge.label.x - 25"
            :y="edge.label.y - 9"
            width="50"
            height="13"
            rx="4"
            :fill="pal.paper"
            :stroke="pal.border"
            stroke-width="0.6"
            opacity="0.92"
          />
          <text
            :x="edge.label.x"
            :y="edge.label.y + 1.5"
            text-anchor="middle"
            :fill="pal.muted"
            font-size="8.6"
            :font-family="pal.mono"
          >{{ edge.label.text }}</text>
        </g>
      </g>
    </g>

    <!-- 端子线：孔位 → 汇总线；汇总线再接入束边端口 -->
    <g v-if="!solo" class="hsl-terminals" :opacity="terminalGroupOpacity()">
      <template v-for="house in board.houses" :key="`term:${house.key}`">
        <g v-if="houseHasTerminals(house)">
          <!-- 每根已用孔的端子线 -->
          <template v-for="pin in house.pins" :key="`t:${house.key}:${pin.no}`">
            <g v-if="pin.used" class="hsl-terminal">
              <line
                :x1="pin.x"
                :y1="pin.y"
                :x2="pin.railX"
                :y2="pin.railY"
                :stroke="wireHex(pin.color, pin.color2)"
                stroke-width="1.7"
                stroke-linecap="round"
              />
              <line
                :x1="pin.x"
                :y1="pin.y"
                :x2="pin.railX"
                :y2="pin.railY"
                stroke="transparent"
                stroke-width="10"
                pointer-events="stroke"
                @pointerdown.stop
                @click.stop="onWirePick(pin.wireId)"
              />
              <!-- 端子线标注：线径 + 线色 -->
              <text
                v-if="wireSpecText(pin) !== ''"
                class="hsl-terminal-spec"
                :class="{ vertical: house.vertical }"
                :x="terminalSpecX(house, pin)"
                :y="terminalSpecY(house, pin)"
                :transform="terminalSpecTransform(house, pin)"
                :text-anchor="terminalSpecAnchor(house)"
                :fill="pal.muted"
                :stroke="pal.paper"
                stroke-width="2.2"
                paint-order="stroke"
                font-size="7.3"
                :font-family="pal.mono"
                pointer-events="none"
              >{{ wireSpecText(pin) }}</text>
              <circle
                v-if="isTerminalHighlighted(house, pin)"
                :cx="pin.x"
                :cy="pin.y"
                r="4"
                :fill="wireHex(pin.color, pin.color2)"
                :stroke="pal.panel"
                stroke-width="1.2"
              />
            </g>
          </template>
          <!-- 汇总线：横放为竖线，竖放为横线 -->
          <line
            class="hsl-summary-rail"
            :data-node="house.key"
            :x1="railX1(house)"
            :y1="railY1(house)"
            :x2="railX2(house)"
            :y2="railY2(house)"
            :stroke="pal.text"
            stroke-width="2"
            stroke-linecap="round"
            opacity="0.9"
          />
          <circle :cx="house.portX" :cy="house.portY" r="2.3" :fill="pal.text" />
        </g>
      </template>
    </g>

    <!-- 接插件：原理图式表头 + 全孔位表 -->
    <template v-for="house in board.houses" :key="house.key">
      <g
        v-if="nodeVisible(house.key)"
        class="hsl-node hsl-house"
        :class="{ selected: isSelected(house.key), vertical: house.vertical, flagged: isFlagged(house.id), dimmed: traced && fadeOthers && !traceNodes.has(house.key) }"
        :transform="`translate(${house.x} ${house.y})`"
        :data-vertical="String(house.vertical)"
        :opacity="houseOpacity(house)"
        :data-node="house.key"
        @pointerdown.stop="onNodePointerDown(house.key, $event)"
        @click.stop="onNodeClick(house.key)"
        @dblclick.stop="emit('node-dblclick', house.key)"
        @contextmenu="onNodeContext(house.key, $event)"
      >
        <title>{{ house.code }} · {{ house.name || house.model || '接插件' }}｜{{ house.gender === 'male' ? '公头' : house.gender === 'female' ? '母头' : '公母未填' }}｜防呆：{{ house.pinMap || house.latch || '未填' }}</title>
        <!-- 接插件符号本体：上 / 下出线时整体竖放旋转，孔位列与文字方向一并跟随 -->
        <g class="hsl-house-symbol" :transform="symbolTransform(house)">
        <rect
          :width="symW(house)"
          :height="symH(house)"
          rx="10"
          :fill="pal.panel"
          :stroke="isSelected(house.key) ? pal.accent : isFlagged(house.id) ? pal.error : pal.borderStrong"
          :stroke-width="isSelected(house.key) ? 2.1 : 1.1"
          class="hsl-house-body"
        />
        <path
          :d="`M 1 10 Q 1 1 10 1 H ${symW(house) - 10} Q ${symW(house) - 1} 1 ${symW(house) - 1} 10 V ${house.headerH} H 1 Z`"
          :fill="isSelected(house.key) ? pal.accentSoft : pal.panelAlt"
          pointer-events="none"
        />
        <line x1="1" :y1="house.headerH" :x2="symW(house) - 1" :y2="house.headerH" :stroke="pal.border" stroke-width="0.9" pointer-events="none" />
        <rect x="1" y="8" width="3.5" :height="house.headerH - 12" rx="1.5" :fill="isSelected(house.key) ? pal.accent : pal.accentBorder" opacity="0.8" pointer-events="none" />

        <!-- 表头：编号 / 名称 / 公母 / 防呆 -->
        <text x="10" y="17" :fill="pal.text" font-size="12" font-weight="700" :font-family="pal.mono" pointer-events="none">
          {{ clipText(house.code, 9) }}
        </text>
        <g pointer-events="none">
          <rect
            :x="symW(house) - 22"
            y="6"
            width="16"
            height="14"
            rx="4"
            :fill="house.gender === 'male' ? pal.accentSoft : house.gender === 'female' ? pal.warnSoft : pal.chipBg"
            :stroke="house.gender === null ? pal.border : house.gender === 'male' ? pal.accentBorder : pal.warn"
            stroke-width="0.7"
          />
          <text
            :x="symW(house) - 14"
            y="16"
            text-anchor="middle"
            :fill="house.gender === 'male' ? pal.accent : house.gender === 'female' ? pal.warn : pal.muted"
            font-size="7.6"
            font-weight="700"
            :font-family="pal.font"
          >{{ house.gender === 'male' ? '公' : house.gender === 'female' ? '母' : '—' }}</text>
          <rect
            :x="symW(house) - 82"
            y="6"
            width="56"
            height="14"
            rx="4"
            :fill="pal.chipBg"
            :stroke="pal.border"
            stroke-width="0.6"
          />
          <text
            :x="symW(house) - 54"
            y="15.8"
            text-anchor="middle"
            :fill="pal.muted"
            font-size="7.3"
            :font-family="pal.font"
          >{{ `防呆 ${clipText(house.pinMap || house.latch || '—', 5)}` }}</text>
        </g>
        <text x="10" y="32" :fill="pal.muted" font-size="9.2" :font-family="pal.font" pointer-events="none">
          {{ clipText(house.name || house.model || '未填名称', 12) }}
        </text>
        <text
          :x="symW(house) - 8"
          y="32"
          text-anchor="end"
          :fill="pal.faint"
          font-size="8.2"
          :font-family="pal.font"
          pointer-events="none"
        >{{ clipText(house.model, 11) }}</text>

        <!-- 孔位行：全部显示，不折叠空置孔 -->
        <g
          v-for="(pin, index) in house.pins"
          :key="pin.no"
          class="hsl-pin-row"
          :class="{ selected: pinSelected(house, pin), active: isTerminalHighlighted(house, pin) }"
          :opacity="pin.hit ? 1 : 0.34"
          @pointerdown.stop
          @click.stop="onPinPick(house, pin)"
        >
          <rect
            x="5"
            :y="rowTop(index, house) - 1"
            :width="symW(house) - 10"
            :height="house.rowH - 2"
            rx="4"
            :fill="pinSelected(house, pin) ? pal.accentSoft : pin.used ? pal.panelAlt : 'transparent'"
            :stroke="pinSelected(house, pin) ? pal.accent : 'none'"
            stroke-width="0.7"
          />
          <!-- 孔格 -->
          <rect
            x="8"
            :y="rowTop(index, house) + 1.5"
            width="18"
            :height="house.rowH - 4"
            rx="3.5"
            :fill="pal.paper"
            :stroke="pin.used ? pal.borderStrong : pal.border"
            stroke-width="0.8"
          />
          <text
            v-if="showPinLabels"
            x="17"
            :y="rowY(index, house) + 3"
            text-anchor="middle"
            :fill="pin.used ? pal.text : pal.muted"
            font-size="8.2"
            font-weight="700"
            :font-family="pal.mono"
          >{{ clipText(pin.no, 3) }}</text>

          <!-- 端子代号 -->
          <text
            v-if="showPinLabels"
            x="32"
            :y="rowY(index, house) + 3"
            text-anchor="start"
            :fill="pin.signal || pin.desc ? pal.muted : pal.faint"
            font-size="8.2"
            :font-family="pal.font"
          >{{ clipText(pin.signal || pin.desc || (pin.used ? pin.state : '空置'), 6) }}</text>

          <!-- 线号标签 -->
          <g v-if="showPinLabels && pin.wireNo !== ''" class="hsl-wire-tag" @pointerdown.stop @click.stop="onWirePick(pin.wireId)">
            <rect
              x="96"
              :y="rowTop(index, house) + 2"
              width="56"
              :height="house.rowH - 5"
              rx="4"
              :fill="pinTagActive(pin) ? pal.accent : pal.paper"
              :stroke="pinTagActive(pin) ? pal.accent : pal.border"
              stroke-width="0.6"
            />
            <text
              x="124"
              :y="rowY(index, house) + 2.7"
              text-anchor="middle"
              :fill="pinTagActive(pin) ? pal.paper : pal.text"
              font-size="8"
              font-weight="700"
              :font-family="pal.mono"
            >{{ clipText(pin.wireNo, 8) }}</text>
          </g>
          <!-- 线色圆点 -->
          <template v-if="pin.used && (pin.color || pin.color2)">
            <circle
              :cx="pin.color2 ? 162 : 167"
              :cy="rowY(index, house)"
              r="3"
              :fill="wireHex(pin.color)"
              :stroke="pal.paper"
              stroke-width="0.7"
            />
            <circle
              v-if="pin.color2"
              :cx="170"
              :cy="rowY(index, house)"
              r="3"
              :fill="wireHex(pin.color2)"
              :stroke="pal.paper"
              stroke-width="0.7"
            />
          </template>
          <line
            v-if="index < house.pins.length - 1"
            x1="8"
            :y1="rowTop(index + 1, house) - 1"
            :x2="symW(house) - 8"
            :y2="rowTop(index + 1, house) - 1"
            :stroke="pal.border"
            stroke-width="0.45"
            opacity="0.55"
            pointer-events="none"
          />
        </g>
        </g>

        <!-- 尾部端口（出线方向侧） -->
        <circle
          v-if="house.pins.some((pin) => pin.used)"
          :cx="house.exitSide === 'left' ? 0 : house.exitSide === 'right' ? house.w : house.w / 2"
          :cy="house.exitSide === 'up' ? 0 : house.exitSide === 'down' ? house.h : house.portY - house.y"
          r="3"
          :fill="pal.panel"
          :stroke="pal.text"
          stroke-width="1.3"
          pointer-events="none"
        />
      </g>
    </template>

    <!-- 分支点 / 过孔 / 固定点 -->
    <template v-for="branch in board.branches" :key="branch.key">
      <g
        v-if="nodeVisible(branch.key)"
        class="hsl-node hsl-branch"
        :class="{ selected: isSelected(branch.key), dimmed: traced && fadeOthers && !traceNodes.has(branch.key) }"
        :transform="`translate(${branch.x} ${branch.y})`"
        :opacity="nodeOpacity(branch.key)"
        :data-node="branch.key"
        @pointerdown.stop="onNodePointerDown(branch.key, $event)"
        @click.stop="onNodeClick(branch.key)"
        @dblclick.stop="emit('node-dblclick', branch.key)"
        @contextmenu="onNodeContext(branch.key, $event)"
      >
        <title>{{ branch.name }}｜{{ branch.kind }}｜进 {{ branch.pass }} 根 · 分 {{ branch.own }} · 沿 {{ branch.along }}</title>
        <template v-if="branch.kind === '固定点'">
          <rect
            x="-10"
            y="-10"
            width="20"
            height="20"
            rx="4"
            :fill="pal.panel"
            :stroke="isSelected(branch.key) ? pal.accent : pal.borderStrong"
            :stroke-width="isSelected(branch.key) ? 2 : 1.2"
          />
          <rect x="-3.5" y="-3.5" width="7" height="7" rx="1.5" :fill="pal.text" />
        </template>
        <template v-else-if="branch.kind === '过孔'">
          <polygon
            points="0,-12 12,0 0,12 -12,0"
            :fill="pal.panel"
            :stroke="isSelected(branch.key) ? pal.accent : pal.borderStrong"
            :stroke-width="isSelected(branch.key) ? 2 : 1.2"
          />
          <circle cx="0" cy="0" r="3" :fill="pal.text" />
        </template>
        <template v-else>
          <circle
            cx="0"
            cy="0"
            r="11"
            :fill="isSelected(branch.key) ? pal.accentSoft : pal.panel"
            :stroke="isSelected(branch.key) ? pal.accent : pal.borderStrong"
            :stroke-width="isSelected(branch.key) ? 2.1 : 1.25"
          />
          <circle cx="0" cy="0" r="3.2" :fill="isSelected(branch.key) ? pal.accent : pal.junction" />
        </template>
        <text
          x="0"
          y="-16"
          text-anchor="middle"
          :fill="isSelected(branch.key) ? pal.accent : pal.text"
          font-size="10"
          font-weight="700"
          :font-family="pal.mono"
          pointer-events="none"
        >{{ branch.short }}</text>
        <text
          v-if="branch.remark !== ''"
          x="0"
          y="23"
          text-anchor="middle"
          :fill="pal.muted"
          font-size="8"
          :font-family="pal.font"
          pointer-events="none"
        >{{ clipText(branch.remark, 10) }}</text>
      </g>
    </template>

    <!-- 并接点 -->
    <template v-for="splice in board.splices" :key="splice.key">
      <g
        v-if="nodeVisible(splice.key)"
        class="hsl-node hsl-splice"
        :class="{ selected: isSelected(splice.key), dimmed: traced && fadeOthers && !traceNodes.has(splice.key) }"
        :transform="`translate(${splice.x - splice.w / 2} ${splice.y - splice.h / 2})`"
        :opacity="nodeOpacity(splice.key)"
        :data-node="splice.key"
        @pointerdown.stop="onNodePointerDown(splice.key, $event)"
        @click.stop="onNodeClick(splice.key)"
        @dblclick.stop="emit('node-dblclick', splice.key)"
        @contextmenu="onNodeContext(splice.key, $event)"
      >
        <title>{{ splice.name }}｜并接点｜锚点 {{ splice.at || '未定位' }}｜进 {{ splice.incoming }} 根 · 出 {{ splice.outgoing }} 根</title>
        <rect
          :width="splice.w"
          :height="splice.h"
          rx="8"
          :fill="pal.panel"
          :stroke="isSelected(splice.key) ? pal.accent : pal.accentBorder"
          :stroke-width="isSelected(splice.key) ? 2.1 : 1.2"
        />
        <path
          :d="`M 1 8 Q 1 1 8 1 H ${splice.w - 8} Q ${splice.w - 1} 1 ${splice.w - 1} 8 V 17 H 1 Z`"
          :fill="pal.accentSoft"
          pointer-events="none"
        />
        <text x="8" y="12.6" :fill="pal.accent" font-size="10" font-weight="700" :font-family="pal.mono" pointer-events="none">
          {{ clipText(splice.name, 8) }}
        </text>
        <text :x="splice.w - 8" y="12.3" text-anchor="end" :fill="pal.muted" font-size="7.6" :font-family="pal.font" pointer-events="none">并接</text>
        <text :x="splice.w / 2" y="30.5" text-anchor="middle" :fill="pal.muted" font-size="8.4" :font-family="pal.mono" pointer-events="none">
          {{ `进${splice.incoming} → 出${splice.outgoing}` }}
        </text>
        <circle cx="0" :cy="splice.h / 2" r="3" :fill="pal.panel" :stroke="pal.accent" stroke-width="1.1" pointer-events="none" />
        <circle :cx="splice.w" :cy="splice.h / 2" r="3" :fill="pal.panel" :stroke="pal.accent" stroke-width="1.1" pointer-events="none" />
      </g>
    </template>

    <!-- 搭铁 -->
    <template v-for="ground in board.grounds" :key="ground.key">
      <g
        v-if="nodeVisible(ground.key)"
        class="hsl-node hsl-ground"
        :class="{ selected: isSelected(ground.key), dimmed: traced && fadeOthers && !traceNodes.has(ground.key) }"
        :transform="`translate(${ground.x - ground.w / 2} ${ground.y - ground.h / 2})`"
        :opacity="nodeOpacity(ground.key)"
        :data-node="ground.key"
        @pointerdown.stop="onNodePointerDown(ground.key, $event)"
        @click.stop="onNodeClick(ground.key)"
        @contextmenu="onNodeContext(ground.key, $event)"
      >
        <title>搭铁 {{ ground.code }}{{ ground.place ? ` · ${ground.place}` : '' }}{{ ground.kind ? ` · ${ground.kind}` : '' }}</title>
        <rect
          :width="ground.w"
          :height="ground.h"
          rx="8"
          :fill="pal.panel"
          :stroke="isSelected(ground.key) ? pal.accent : pal.borderStrong"
          :stroke-width="isSelected(ground.key) ? 2.1 : 1.2"
        />
        <rect x="1" y="1" width="4" :height="ground.h - 2" rx="2" :fill="pal.ok" opacity="0.7" pointer-events="none" />
        <text x="11" y="15" :fill="pal.text" font-size="10" font-weight="700" :font-family="pal.mono" pointer-events="none">
          {{ clipText(ground.code, 7) }}
        </text>
        <text x="11" y="29" :fill="pal.muted" font-size="8.2" :font-family="pal.font" pointer-events="none">
          {{ clipText(ground.place || ground.kind || '搭铁点', 8) }}
        </text>
        <path :d="groundSymbolPath(ground.w - 28, 11)" :stroke="pal.ok" stroke-width="1.5" fill="none" pointer-events="none" />
        <circle :cx="ground.w" :cy="ground.h / 2" r="3" :fill="pal.panel" :stroke="pal.ok" stroke-width="1.1" pointer-events="none" />
      </g>
    </template>

    <!-- 悬空 / 未接端 -->
    <template v-for="float in board.floats" :key="float.key">
      <g
        v-if="nodeVisible(float.key)"
        class="hsl-node hsl-float"
        :class="{ selected: isSelected(float.key), dimmed: traced && fadeOthers && !traceNodes.has(float.key) }"
        :transform="`translate(${float.x - float.w / 2} ${float.y - float.h / 2})`"
        :opacity="nodeOpacity(float.key)"
        :data-node="float.key"
        @pointerdown.stop="onNodePointerDown(float.key, $event)"
        @click.stop="onNodeClick(float.key)"
        @contextmenu="onNodeContext(float.key, $event)"
      >
        <title>{{ float.label }}｜悬空端</title>
        <rect
          :width="float.w"
          :height="float.h"
          rx="8"
          fill="none"
          :stroke="isSelected(float.key) ? pal.accent : pal.borderStrong"
          :stroke-width="isSelected(float.key) ? 2 : 1.2"
          stroke-dasharray="5 3"
        />
        <rect :width="float.w" :height="float.h" rx="8" :fill="pal.panel" opacity="0.86" pointer-events="none" />
        <circle cx="12" :cy="float.h / 2" r="3.4" fill="none" :stroke="pal.muted" stroke-width="1.1" pointer-events="none" />
        <text x="22" :y="float.h / 2 + 3.2" :fill="pal.text" font-size="9.2" :font-family="pal.font" pointer-events="none">
          {{ clipText(float.label, 9) }}
        </text>
        <text :x="float.w - 7" :y="float.h / 2 + 3" text-anchor="end" :fill="pal.faint" font-size="8" :font-family="pal.font" pointer-events="none">悬空</text>
      </g>
    </template>

    <!-- 单线追踪：只留端点模式 -->
    <g v-if="solo" class="hsl-solo-markers">
      <template v-for="marker in soloPinMarkers" :key="marker.key">
        <circle :cx="marker.x" :cy="marker.y" r="4.8" :fill="marker.color" :stroke="pal.panel" stroke-width="1.4" />
        <rect
          :x="marker.anchor === 'end' ? marker.tx - (marker.text.length * 5.2 + 10) : marker.tx - 4"
          :y="marker.ty - 10"
          :width="marker.text.length * 5.2 + 10"
          height="15"
          rx="4"
          :fill="pal.panel"
          :stroke="pal.borderStrong"
          stroke-width="0.7"
        />
        <text
          :x="marker.tx"
          :y="marker.ty + 1"
          :text-anchor="marker.anchor"
          :fill="pal.text"
          font-size="8.6"
          :font-family="pal.mono"
        >{{ marker.text }}</text>
      </template>
      <template v-for="marker in soloNodeMarkers" :key="marker.key">
        <circle :cx="marker.x" :cy="marker.y" r="5" :fill="pal.accentSoft" :stroke="pal.accent" stroke-width="1.4" />
        <text :x="marker.x" :y="marker.y - 10" text-anchor="middle" :fill="pal.accent" font-size="9" font-weight="700" :font-family="pal.mono">
          {{ clipText(marker.text, 10) }}
        </text>
      </template>
    </g>

    <!-- 单线追踪：选中的同一电气网络 -->
    <g v-if="trace" class="hsl-trace">
      <template v-for="leg in traceLegs" :key="leg.wireId">
        <g
          class="hsl-trace-leg"
          :class="{ selected: leg.wireId === selectedWireId }"
          :data-wire="leg.wireId"
          @pointerdown.stop
          @click.stop="onWirePick(leg.wireId)"
          @contextmenu="onWireContext(leg.wireId, $event)"
        >
          <polyline
            :points="pointsAttr(leg.points)"
            fill="none"
            :stroke="pal.paper"
            stroke-width="6.2"
            stroke-linecap="round"
            stroke-linejoin="round"
            opacity="0.92"
            pointer-events="none"
          />
          <polyline
            v-if="leg.wireId === selectedWireId"
            :points="pointsAttr(leg.points)"
            fill="none"
            :stroke="pal.accent"
            stroke-width="7"
            stroke-linecap="round"
            stroke-linejoin="round"
            opacity="0.22"
            pointer-events="none"
          />
          <template v-if="leg.color2 !== ''">
            <polyline
              :points="pointsAttr(leg.points)"
              fill="none"
              :stroke="wireHex(leg.color)"
              stroke-width="2.8"
              stroke-linecap="butt"
              stroke-dasharray="8 7"
              pointer-events="none"
            />
            <polyline
              :points="pointsAttr(leg.points)"
              fill="none"
              :stroke="wireHex(leg.color2)"
              stroke-width="2.8"
              stroke-linecap="butt"
              stroke-dasharray="8 7"
              stroke-dashoffset="8"
              pointer-events="none"
            />
          </template>
          <polyline
            v-else
            :points="pointsAttr(leg.points)"
            fill="none"
            :stroke="wireHex(leg.color)"
            :stroke-width="leg.wireId === selectedWireId ? 3.2 : 2.4"
            stroke-linecap="round"
            stroke-linejoin="round"
            pointer-events="none"
          />
          <polyline
            :points="pointsAttr(leg.points)"
            fill="none"
            stroke="transparent"
            stroke-width="12"
            pointer-events="stroke"
          />
        </g>
      </template>
      <!-- 并接点高亮 -->
      <g v-for="dot in traceJunctionDots" :key="`dot:${dot.key}`" pointer-events="none">
        <circle :cx="dot.x" :cy="dot.y" r="6" :fill="pal.panel" :stroke="pal.accent" stroke-width="2" />
        <circle :cx="dot.x" :cy="dot.y" r="2.4" :fill="pal.accent" />
      </g>
      <!-- 选中线标签 -->
      <g v-if="wireLabel !== null" pointer-events="none">
        <rect
          :x="wireLabel.x - Math.max(42, wireLabel.text.length * 2.8)"
          :y="wireLabel.y - 27"
          :width="Math.max(84, wireLabel.text.length * 5.6)"
          height="18"
          rx="6"
          :fill="pal.panel"
          :stroke="pal.accent"
          stroke-width="0.9"
        />
        <text
          :x="wireLabel.x"
          :y="wireLabel.y - 14.5"
          text-anchor="middle"
          :fill="pal.text"
          font-size="9"
          font-weight="600"
          :font-family="pal.mono"
        >{{ wireLabel.text }}</text>
      </g>
    </g>

    <!-- 改上级 / 改锚点拖拽落点 -->
    <g v-if="reparentTarget !== null" class="hsl-drop" pointer-events="none">
      <rect
        :x="reparentTarget.x - 8"
        :y="reparentTarget.y - 8"
        :width="reparentTarget.w + 16"
        :height="reparentTarget.h + 16"
        rx="12"
        fill="none"
        :stroke="pal.accent"
        stroke-width="2.4"
        stroke-dasharray="7 4"
      />
    </g>
    <g v-if="dragGhost !== null" class="hsl-ghost" :transform="`translate(${dragGhost.x} ${dragGhost.y})`" pointer-events="none">
      <line x1="-10" y1="0" x2="10" y2="0" :stroke="pal.accent" stroke-width="1.6" stroke-dasharray="3 2" />
      <line x1="0" y1="-10" x2="0" y2="10" :stroke="pal.accent" stroke-width="1.6" stroke-dasharray="3 2" />
      <circle cx="0" cy="0" r="9" fill="none" :stroke="pal.accent" stroke-width="1.4" />
    </g>
  </g>
</template>

<style scoped>
.hsl-node {
  cursor: pointer;
}

.hsl-node.dimmed {
  pointer-events: none;
}

.hsl-pin-row {
  cursor: pointer;
}

.hsl-wire-tag {
  cursor: pointer;
}

.hsl-edge-hit {
  cursor: pointer;
}

.hsl-trace-leg {
  cursor: pointer;
}

.hsl-ghost,
.hsl-drop {
  pointer-events: none;
}
</style>