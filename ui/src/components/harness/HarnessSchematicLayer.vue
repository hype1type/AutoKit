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

import { pinKindColor, schematicPalette, wireColor, wireHalo } from '../../ui/schematicStyle'
import { pathTouchesBoxes } from '../../ui/orthoRoute'
import { wireColorName } from '../../ui/domainColors'
import { mm2Text } from '../../ui/connectorLibraryForm'
import type { HarnessViewMode } from '../../ui/harnessBoard/harnessViewMode'
import {
  schematicWireTrace,
  type HarnessSchematicBoard,
  type SchematicBundlePort,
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
    /** 结构编辑的连线模式：点选源节点 → 目标上级，不改变图层数据归属。 */
    connectMode?: boolean
    connectSourceKey?: string
    connectTargetKeys?: string[]
    /** 线束图视图：schematic 原理图式全孔位卡片；bundle 紧凑接插件简图 + 束线。 */
    viewMode?: HarnessViewMode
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
    connectMode: false,
    connectSourceKey: '',
    connectTargetKeys: () => [],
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
const view = computed<HarnessViewMode>(() => props.viewMode ?? props.board.viewMode ?? 'schematic')
const trace = computed(() =>
  view.value === 'schematic' && props.selectedWireId
    ? schematicWireTrace(props.board, props.selectedWireId)
    : null
)
const traced = computed(() => trace.value !== null)
const solo = computed(() => traced.value && props.wireMode === 'solo')
const fadeOthers = computed(() => traced.value && props.wireMode === 'faint')
const traceNodes = computed(() => new Set(trace.value?.endpointNodeKeys ?? []))
const tracePins = computed(() => new Set(trace.value?.endpointPinKeys ?? []))
const traceWireIds = computed(() => new Set(trace.value?.wireIds ?? []))
/** 追踪路径经过的并接点：任何单线模式下都要保留显示，不能跟着其它元素一起藏掉。 */
const traceJunctionKeys = computed(() => new Set(trace.value?.junctionKeys ?? []))
const selectedKeySet = computed(() => {
  const out = new Set(props.selectedKeys)
  if (props.selectedNodeKey) out.add(props.selectedNodeKey)
  return out
})
const flaggedSet = computed(() => new Set(props.flagged))
const connectTargetSet = computed(() => new Set(props.connectTargetKeys))
const houseByKey = computed(() => new Map(props.board.houses.map((house) => [house.key, house])))
const nodeByKey = computed(() => new Map(props.board.nodes.map((node) => [node.key, node])))

function wireHex(color: string, color2 = ''): string {
  const first = wireColor(color, pal.value.dark)
  if (color2 === '') return first
  return first
}

/** 端子线底衬：白线在浅色纸、黑线在深色纸上与底色几乎一致，必须靠对比描边才看得见。 */
function terminalHalo(color: string, color2 = ''): string {
  const first = wireHalo(wireColor(color, pal.value.dark), pal.value)
  if (first === pal.value.borderStrong) return first
  if (color2 === '') return first
  return wireHalo(wireColor(color2, pal.value.dark), pal.value) === pal.value.borderStrong
    ? pal.value.borderStrong
    : first
}

function pointsAttr(points: SchematicPoint[]): string {
  return points.map((p) => `${p.x},${p.y}`).join(' ')
}

function clipText(text: string, max = 10): string {
  const value = (text ?? '').trim()
  return value.length > max ? `${value.slice(0, max - 1)}…` : value
}

function rowTop(index: number, house: SchematicHouse): number {
  // 与原理图接插件同一套行几何：表头下直接排孔位行，底部留白由 PAD 承担。
  return house.headerH + index * house.rowH
}

function rowY(index: number, house: SchematicHouse): number {
  return rowTop(index, house) + house.rowH / 2
}

/** 束线视图的接插件简图：孔号按 1 / 2 列排布，与模型里的 pin.x / pin.y 同几何。 */
function bundleCols(house: SchematicHouse): number {
  return house.pins.length > 2 ? 2 : 1
}

function bundleCellW(house: SchematicHouse): number {
  return (house.w - 16) / bundleCols(house)
}

function bundleCellX(house: SchematicHouse, index: number): number {
  const cols = bundleCols(house)
  return 8 + (index % cols) * bundleCellW(house) + bundleCellW(house) / 2
}

function bundleCellY(house: SchematicHouse, index: number): number {
  return house.headerH + Math.floor(index / bundleCols(house)) * house.rowH + house.rowH / 2
}

/** 接插件公母文字（表头胶囊徽标）。 */
function genderLabel(house: SchematicHouse): string {
  return house.gender === 'male' ? '公头' : house.gender === 'female' ? '母头' : '未填'
}

function genderBadgeFill(house: SchematicHouse): string {
  return house.gender === 'female' ? pal.value.accentSoft : house.gender === 'male' ? pal.value.warnSoft : pal.value.chipBg
}

function genderBadgeStroke(house: SchematicHouse): string {
  return house.gender === 'female' ? pal.value.accentBorder : house.gender === 'male' ? pal.value.warn : pal.value.border
}

function genderBadgeText(house: SchematicHouse): string {
  return house.gender === 'female' ? pal.value.accentDeep : house.gender === 'male' ? pal.value.warn : pal.value.muted
}

/** 防呆 / 锁扣标注（与公母徽标一起放在表头）。 */
function connectorTraitText(house: SchematicHouse): string {
  if (house.pinMap !== '') return `防呆 ${house.pinMap}`
  if (house.latch !== '') return `锁扣 ${house.latch}`
  return ''
}

function wireTagWidth(no: string): number {
  return Math.max(34, Math.min(84, no.length * 5.8 + 12))
}

function wireTagLeft(house: SchematicHouse, pin: SchematicPin): number {
  return house.w - 8 - wireTagWidth(pin.wireNo)
}

/** 上 / 下出线：卡片不旋转，端子线与汇总线沿竖直方向排布。 */
function isTopBottomExit(house: SchematicHouse): boolean {
  return house.exitSide === 'up' || house.exitSide === 'down'
}

/** 端点颜色：已接线的端点用线色，与端子线 / 主束颜色连续；空置孔画空心灰点。 */
function endpointFill(pin: SchematicPin): string {
  if (!pin.used) return pal.value.paper
  if (pin.color || pin.color2) return wireHex(pin.color, pin.color2)
  return pinKindColor(pin.kind, pal.value)
}

function endpointStroke(pin: SchematicPin): string {
  return pin.used ? pal.value.paper : pal.value.faint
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
  // 束线图追踪只显示端口到端口，不再做多线并轨偏移（偏移会把端点挪进接插件简图内）。
  if (props.viewMode === 'bundle') return current.legs
  if (current.legs.length <= 1) return current.legs
  const houseBoxes = props.board.houses.map((house) => ({
    x1: house.x,
    y1: house.y,
    x2: house.x + house.w,
    y2: house.y + house.h
  }))
  const seedIndex = Math.max(
    0,
    current.legs.findIndex((leg) => leg.wireId === props.selectedWireId)
  )
  let plus = 0
  let minus = 0
  return current.legs.map((leg, index) => {
    if (index === seedIndex) return leg
    const lane = plus <= minus ? (plus += 1) : -(minus += 1)
    const shifted = offsetOrthogonalPath(leg.points, lane * 3.2)
    // 并轨平移后若会碰到接插件符号，就保持原路径，绝不让线压到卡片上。
    return { ...leg, points: pathTouchesBoxes(shifted, houseBoxes) ? leg.points : shifted }
  })
})

function isSelected(key: string): boolean {
  return selectedKeySet.value.has(key)
}

function isFlagged(houseId: string): boolean {
  return flaggedSet.value.has(houseId)
}

function nodeVisible(key: string): boolean {
  if (solo.value) return traceJunctionKeys.value.has(key)
  if (!traced.value) return true
  if (fadeOthers.value) return true
  return traceNodes.value.has(key) || traceJunctionKeys.value.has(key)
}

function nodeOpacity(key: string): number {
  if (!traced.value) return 1
  const active = traceNodes.value.has(key) || traceJunctionKeys.value.has(key)
  if (solo.value) return traceJunctionKeys.value.has(key) ? 1 : 0
  if (fadeOthers.value) return active ? 1 : 0.07
  return active ? 1 : 0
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

/** 汇总线范围：左 / 右出线为竖线，上 / 下出线为横线；只连到最外侧端子线与端口，不向外多留线头。 */
function railX1(house: SchematicHouse): number {
  if (!isTopBottomExit(house)) return house.railX
  const xs = house.pins.filter((pin) => pin.used).map((pin) => pin.railX)
  return xs.length > 0 ? Math.min(house.portX, ...xs) : house.portX
}

function railX2(house: SchematicHouse): number {
  if (!isTopBottomExit(house)) return house.railX
  const xs = house.pins.filter((pin) => pin.used).map((pin) => pin.railX)
  return xs.length > 0 ? Math.max(house.portX, ...xs) : house.portX
}

function railY1(house: SchematicHouse): number {
  if (isTopBottomExit(house)) return house.portY
  const ys = house.pins.filter((pin) => pin.used).map((pin) => pin.railY)
  return ys.length > 0 ? Math.min(house.portY, ...ys) : house.portY
}

function railY2(house: SchematicHouse): number {
  if (isTopBottomExit(house)) return house.portY
  const ys = house.pins.filter((pin) => pin.used).map((pin) => pin.railY)
  return ys.length > 0 ? Math.max(house.portY, ...ys) : house.portY
}

function terminalSpecX(house: SchematicHouse, pin: SchematicPin): number {
  if (isTopBottomExit(house)) return pin.x - 6
  return house.leadSide === 'left' ? pin.x - 8 : pin.x + 8
}

function terminalSpecY(house: SchematicHouse, pin: SchematicPin): number {
  if (isTopBottomExit(house)) return (pin.y + pin.railY) / 2
  return pin.y - 5
}

function terminalSpecTransform(house: SchematicHouse, pin: SchematicPin): string | undefined {
  if (!isTopBottomExit(house)) return undefined
  return `rotate(-90 ${terminalSpecX(house, pin)} ${terminalSpecY(house, pin)})`
}

function terminalSpecAnchor(house: SchematicHouse): 'start' | 'middle' | 'end' {
  if (isTopBottomExit(house)) return 'middle'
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
  anchor: 'start' | 'middle' | 'end'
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
    const bits = [`${house.code}-${pin.no}`]
    if (pin.wireNo) bits.push(pin.wireNo)
    if (pin.signal) bits.push(pin.signal)
    if (isTopBottomExit(house)) {
      // 上 / 下出线时端点落在顶 / 底边，标注放在卡片外侧（上方 / 下方）避免压住孔位表。
      const up = house.exitSide === 'up'
      out.push({
        key: pinKey,
        x: pin.x,
        y: pin.y,
        text: bits.join(' · '),
        color: wireHex(pin.color, pin.color2),
        anchor: 'middle',
        tx: pin.x,
        ty: pin.y + (up ? -10 : 17)
      })
      continue
    }
    const left = house.leadSide === 'left'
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
    // 并接点显示完整节点卡片，不再叠一个只留端点用的圆点标记。
    if (traceJunctionKeys.value.has(key)) continue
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

interface PortLabelLayout {
  x: number
  y: number
  w: number
  h: number
  textX: number
  textY: number
  text: string
}

const portLabelByKey = computed<Map<string, PortLabelLayout>>(() => {
  const out = new Map<string, PortLabelLayout>()
  const counts = new Map<string, number>()
  for (const port of props.board.bundlePorts) {
    counts.set(port.connectorKey, (counts.get(port.connectorKey) ?? 0) + 1)
  }
  for (const port of props.board.bundlePorts) {
    const show = isSelected(port.connectorKey) || (counts.get(port.connectorKey) ?? 0) > 1 || port.name !== '出线口'
    if (!show) continue
    const text = clipText(port.name || '出线口', 8)
    const w = Math.max(24, text.length * 8.2 + 8)
    const h = 13
    let x = port.x - w / 2
    let y = port.y + 10
    if (port.side === 'left') {
      x = port.x - 10 - w
      y = port.y - h / 2
    } else if (port.side === 'right') {
      x = port.x + 10
      y = port.y - h / 2
    } else if (port.side === 'up') {
      y = port.y - 10 - h
    }
    out.set(port.key, { x, y, w, h, textX: x + w / 2, textY: y + 9.6, text })
  }
  return out
})

const PORT_SIDE_LABELS: Record<SchematicBundlePort['side'], string> = {
  left: '向左',
  right: '向右',
  up: '向上',
  down: '向下'
}

function portSideLabel(side: SchematicBundlePort['side']): string {
  return PORT_SIDE_LABELS[side] ?? side
}

function hasPortLabel(port: SchematicBundlePort): boolean {
  return portLabelByKey.value.has(port.key)
}

function portLabel(port: SchematicBundlePort): PortLabelLayout {
  return (
    portLabelByKey.value.get(port.key) ?? {
      x: port.x,
      y: port.y,
      w: 0,
      h: 0,
      textX: port.x,
      textY: port.y,
      text: ''
    }
  )
}

const reparentTarget = computed(() => {
  if (props.reparentTargetKey === '') return null
  return nodeByKey.value.get(props.reparentTargetKey) ?? null
})

const legendItems = computed<{ label: string; kind: string }[]>(() =>
  view.value === 'bundle'
    ? [
        { label: '接插件', kind: 'connector' },
        { label: '分支点', kind: 'branch' },
        { label: '并接点', kind: 'splice' },
        { label: '搭铁', kind: 'ground' },
        { label: '悬空', kind: 'float' },
        { label: '束线', kind: 'bundle' },
        { label: '出线口', kind: 'port' }
      ]
    : [
        { label: '接插件', kind: 'connector' },
        { label: '分支点', kind: 'branch' },
        { label: '并接点', kind: 'splice' },
        { label: '搭铁', kind: 'ground' },
        { label: '悬空', kind: 'float' },
        { label: '束 / 端子线', kind: 'bundle' },
        { label: '单线追踪', kind: 'wire' }
      ]
)
</script>

<template>
  <g class="hsl-layer" :class="{ 'is-tracing': traced, 'is-connecting': connectMode, 'view-bundle': view === 'bundle', [`wire-${wireMode}`]: traced }" :data-view-mode="view">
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
          <template v-else-if="item.kind === 'port'">
            <circle cx="8" cy="13" r="4" fill="none" :stroke="pal.accentBorder" stroke-width="0.9" />
            <circle cx="8" cy="13" r="1.8" :fill="pal.accent" />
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

    <!-- 出线口绘制关系：只表示图纸连接，不参与电气模型 -->
    <g v-if="!traced" class="hsl-bundle-links">
      <template v-for="link in board.bundlePortLinks" :key="link.id">
        <g v-if="nodeVisible(link.connectorKey) && nodeVisible(link.targetKey)" class="hsl-bundle-link" :class="{ active: isSelected(link.connectorKey) }">
          <polyline
            :points="pointsAttr(link.points)"
            fill="none"
            :stroke="isSelected(link.connectorKey) ? pal.accent : pal.accentBorder"
            :stroke-width="isSelected(link.connectorKey) ? 1.8 : 1.25"
            stroke-dasharray="4 3"
            stroke-linecap="round"
            stroke-linejoin="round"
            opacity="0.76"
            pointer-events="none"
          />
          <circle :cx="link.mid.x" :cy="link.mid.y" r="2.1" :fill="pal.panel" :stroke="pal.accentBorder" stroke-width="0.9" pointer-events="none" />
        </g>
      </template>
    </g>

    <!-- 端子线：孔位 → 汇总线；汇总线再接入束边端口 -->
    <g v-if="!solo && view === 'schematic'" class="hsl-terminals" :opacity="terminalGroupOpacity()">
      <template v-for="house in board.houses" :key="`term:${house.key}`">
        <g v-if="houseHasTerminals(house)">
          <!-- 每根已用孔的端子线 -->
          <template v-for="pin in house.pins" :key="`t:${house.key}:${pin.no}`">
            <g v-if="pin.used" class="hsl-terminal" :data-wire-id="pin.wireId">
              <line
                class="hsl-terminal-halo"
                :x1="pin.x"
                :y1="pin.y"
                :x2="pin.railX"
                :y2="pin.railY"
                :stroke="terminalHalo(pin.color, pin.color2)"
                stroke-width="4.4"
                stroke-linecap="round"
                pointer-events="none"
              />
              <line
                :x1="pin.x"
                :y1="pin.y"
                :x2="pin.railX"
                :y2="pin.railY"
                :stroke="wireHex(pin.color)"
                stroke-width="1.7"
                stroke-linecap="round"
              />
              <line
                v-if="pin.color2 !== ''"
                :x1="pin.x"
                :y1="pin.y"
                :x2="pin.railX"
                :y2="pin.railY"
                :stroke="wireHex(pin.color2)"
                stroke-width="1.7"
                stroke-dasharray="7 6"
                stroke-linecap="butt"
                pointer-events="none"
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
                :class="{ vertical: isTopBottomExit(house) }"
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
          <!-- 汇总线：左 / 右出线为竖线，上 / 下出线为横线 -->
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
        </g>
      </template>
    </g>

    <!-- 接插件：原理图式表头 + 全孔位表 -->
    <template v-for="house in board.houses" :key="house.key">
      <g
        v-if="nodeVisible(house.key)"
        class="hsl-node hsl-house"
        :class="{ selected: isSelected(house.key), flagged: isFlagged(house.id), 'connect-source': connectSourceKey === house.key, 'connect-target': connectTargetSet.has(house.key), dimmed: traced && fadeOthers && !traceNodes.has(house.key) }"
        :transform="`translate(${house.x} ${house.y})`"
        :data-exit="house.exitSide"
        :data-view="view"
        :opacity="houseOpacity(house)"
        :data-node="house.key"
        @pointerdown.stop="onNodePointerDown(house.key, $event)"
        @click.stop="onNodeClick(house.key)"
        @dblclick.stop="emit('node-dblclick', house.key)"
        @contextmenu="onNodeContext(house.key, $event)"
      >
        <title>{{ house.code }} · {{ house.name || house.model || '接插件' }}｜{{ house.gender === 'male' ? '公头' : house.gender === 'female' ? '母头' : '公母未填' }}｜防呆：{{ house.pinMap || house.latch || '未填' }}</title>
        <!-- 接插件符号本体：方案 B 四向共用同一张卡片（圆角卡片 + 表头 + 全孔位表），不旋转、不改变尺寸 -->
        <g v-if="view === 'schematic'" class="hsl-house-symbol">
        <rect
          :width="house.w"
          :height="house.h"
          rx="10"
          :fill="pal.panel"
          :stroke="isSelected(house.key) ? pal.accent : isFlagged(house.id) ? pal.error : pal.borderStrong"
          :stroke-width="isSelected(house.key) ? 2 : 1.2"
          class="hsl-house-body"
        />
        <path
          :d="`M 1 11 Q 1 1 11 1 H ${house.w - 11} Q ${house.w - 1} 1 ${house.w - 1} 11 V ${house.headerH} H 1 Z`"
          :fill="isSelected(house.key) ? pal.accentSoft : pal.panelAlt"
          pointer-events="none"
        />
        <line x1="1" :y1="house.headerH" :x2="house.w - 1" :y2="house.headerH" :stroke="pal.border" stroke-width="1" pointer-events="none" />

        <!-- 表头：编号 / 防呆 / 公母徽标 / 名称 / 完整型号 -->
        <text x="11" y="18" :fill="pal.text" font-size="12.5" font-weight="700" :font-family="pal.mono" pointer-events="none">
          {{ clipText(house.code, 10) }}
        </text>
        <text
          v-if="connectorTraitText(house) !== ''"
          :x="house.w - 45"
          y="18"
          text-anchor="end"
          :fill="pal.muted"
          font-size="8.2"
          :font-family="pal.font"
          pointer-events="none"
        >{{ clipText(connectorTraitText(house), 8) }}</text>
        <g pointer-events="none">
          <rect
            :x="house.w - 39"
            y="6"
            width="30"
            height="15"
            rx="7.5"
            :fill="genderBadgeFill(house)"
            :stroke="genderBadgeStroke(house)"
            stroke-width="0.9"
          />
          <text
            :x="house.w - 24"
            y="16.8"
            text-anchor="middle"
            :fill="genderBadgeText(house)"
            font-size="8.2"
            font-weight="700"
            :font-family="pal.font"
          >{{ genderLabel(house) }}</text>
        </g>
        <text x="11" y="33" :fill="pal.muted" font-size="9.2" :font-family="pal.font" pointer-events="none">
          {{ clipText(house.name || '（未填名称）', 11) }}
        </text>
        <text
          :x="house.w - 9"
          y="33"
          text-anchor="end"
          :fill="house.model !== '' ? pal.muted : pal.faint"
          font-size="8.2"
          font-weight="600"
          :font-family="pal.font"
          pointer-events="none"
        >{{ `型号 ${house.model !== '' ? clipText(house.model, 16) : '未填'}` }}</text>

        <!-- 孔位行：与原理图同款行高 / 孔格 / 线号胶囊，四向固定 6 行不折叠空置孔 -->
        <g
          v-for="(pin, index) in house.pins"
          :key="pin.no"
          class="hsl-pin-row"
          :class="{ selected: pinSelected(house, pin), active: isTerminalHighlighted(house, pin) }"
          :opacity="pin.hit ? 1 : 0.34"
          @pointerdown.stop
          @click.stop="onPinPick(house, pin)"
        >
          <title>{{ `${pin.no} · ${pin.signal || '未填'} · ${pin.desc || '无功能说明'}` }}</title>
          <rect
            x="0"
            :y="rowTop(index, house)"
            :width="house.w"
            :height="house.rowH"
            :fill="pinSelected(house, pin) ? pal.accentSoft : 'transparent'"
            class="row-hit"
          />
          <!-- 孔格 -->
          <rect
            x="8"
            :y="rowTop(index, house) + 3"
            width="19"
            height="16"
            rx="4"
            :fill="pal.chipBg"
          />
          <text
            v-if="showPinLabels"
            x="17.5"
            :y="rowTop(index, house) + 14.6"
            text-anchor="middle"
            :fill="pal.text"
            font-size="9.5"
            :font-family="pal.mono"
          >{{ clipText(pin.no, 3) }}</text>

          <!-- 端子代号（信号） -->
          <text
            v-if="showPinLabels"
            x="33"
            :y="rowTop(index, house) + 14.6"
            :fill="pin.signal || pin.desc ? pal.text : pal.faint"
            font-size="9.8"
            :font-family="pal.font"
          >{{ clipText(pin.signal || pin.desc || (pin.used ? pin.state : '空置'), 14) }}</text>

          <!-- 线号胶囊：与原理图一样右对齐 -->
          <g
            v-if="showPinLabels && pin.wireNo !== ''"
            class="hsl-wire-tag pin-wire-tag"
            :class="{ selected: pinSelected(house, pin), active: pinTagActive(pin) }"
            :transform="`translate(${wireTagLeft(house, pin)} ${rowTop(index, house) + 3})`"
            @pointerdown.stop
            @click.stop="onWirePick(pin.wireId)"
          >
            <title>{{ pinTagActive(pin) ? '点击追踪' : '点击查看' }} {{ pin.wireNo }} 通路</title>
            <rect
              :width="wireTagWidth(pin.wireNo)"
              height="16"
              rx="8"
              :fill="pinTagActive(pin) ? pal.accent : pal.chipBg"
              :stroke="pinTagActive(pin) ? pal.accent : pal.border"
              stroke-width="0.9"
            />
            <text
              :x="wireTagWidth(pin.wireNo) / 2"
              y="11.3"
              text-anchor="middle"
              :fill="pinTagActive(pin) ? pal.paper : pal.muted"
              font-size="8.6"
              font-weight="700"
              :font-family="pal.mono"
            >{{ clipText(pin.wireNo, 7) }}</text>
          </g>
          <!-- 彩色端点：四向只换端点位置，卡片与行内容不变。左 / 右出线在左右两侧，上 / 下出线沿顶 / 底边均布 -->
          <template v-if="!isTopBottomExit(house)">
            <circle
              class="hsl-endpoint"
              cx="0"
              :cy="rowY(index, house)"
              r="2.7"
              :fill="endpointFill(pin)"
              :stroke="endpointStroke(pin)"
              stroke-width="1"
              pointer-events="none"
            />
            <circle
              class="hsl-endpoint"
              :cx="house.w"
              :cy="rowY(index, house)"
              r="2.7"
              :fill="endpointFill(pin)"
              :stroke="endpointStroke(pin)"
              stroke-width="1"
              pointer-events="none"
            />
          </template>
          <circle
            v-else
            class="hsl-endpoint"
            :cx="pin.x - house.x"
            :cy="pin.y - house.y"
            r="2.7"
            :fill="endpointFill(pin)"
            :stroke="endpointStroke(pin)"
            stroke-width="1"
            pointer-events="none"
          />
        </g>
        </g>
        <!-- 束线视图：接插件简图（编号 / 型号 / 孔号格），不画端子线、汇总线与孔位表 -->
        <g v-else class="hsl-house-symbol hsl-house-simple">
          <rect
            :width="house.w"
            :height="house.h"
            rx="6"
            :fill="pal.panel"
            :stroke="isSelected(house.key) ? pal.accent : isFlagged(house.id) ? pal.error : pal.borderStrong"
            :stroke-width="isSelected(house.key) ? 2 : 1.2"
            class="hsl-house-body"
          />
          <path
            :d="`M 1 6 Q 1 1 6 1 H ${house.w - 6} Q ${house.w - 1} 1 ${house.w - 1} 6 V ${house.headerH} H 1 Z`"
            :fill="isSelected(house.key) ? pal.accentSoft : pal.panelAlt"
            pointer-events="none"
          />
          <line x1="1" :y1="house.headerH" :x2="house.w - 1" :y2="house.headerH" :stroke="pal.border" stroke-width="1" pointer-events="none" />
          <text x="8" y="14" :fill="pal.text" font-size="10.8" font-weight="700" :font-family="pal.mono" pointer-events="none">
            {{ clipText(house.code, 12) }}
          </text>
          <g pointer-events="none">
            <rect
              :x="house.w - 31"
              y="5"
              width="24"
              height="13"
              rx="6.5"
              :fill="genderBadgeFill(house)"
              :stroke="genderBadgeStroke(house)"
              stroke-width="0.9"
            />
            <text
              :x="house.w - 19"
              y="14.4"
              text-anchor="middle"
              :fill="genderBadgeText(house)"
              font-size="7.8"
              font-weight="700"
              :font-family="pal.font"
            >{{ house.gender === 'male' ? '公头' : house.gender === 'female' ? '母头' : '未填' }}</text>
          </g>
          <text x="8" y="28" :fill="pal.muted" font-size="8.4" :font-family="pal.font" pointer-events="none">
            {{ clipText(house.model || house.name || '（未填型号）', 23) }}
          </text>
          <g
            v-for="(pin, index) in house.pins"
            :key="`bp:${pin.no}`"
            class="hsl-simple-pin"
            :opacity="pin.used ? 1 : 0.38"
            pointer-events="none"
          >
            <title>{{ `${pin.no} · ${pin.signal || '未填'} · ${pin.desc || '无功能说明'}` }}</title>
            <rect
              :x="bundleCellX(house, index) - bundleCellW(house) / 2 + 3"
              :y="bundleCellY(house, index) - 7"
              :width="bundleCellW(house) - 6"
              height="14"
              rx="3"
              :fill="pal.chipBg"
            />
            <text
              :x="bundleCellX(house, index)"
              :y="bundleCellY(house, index) + 3.2"
              text-anchor="middle"
              :fill="pal.text"
              font-size="8.8"
              :font-family="pal.mono"
            >{{ clipText(pin.no, 4) }}</text>
          </g>
        </g>
      </g>
    </template>

    <!-- 出线口：默认每个接插件一个，额外口由图纸布局维护 -->
    <g v-if="!traced" class="hsl-bundle-ports">
      <template v-for="port in board.bundlePorts" :key="port.key">
        <g
          v-if="nodeVisible(port.connectorKey)"
          class="hsl-port"
          :class="{ active: isSelected(port.connectorKey), auto: port.auto }"
          :transform="`translate(${port.x} ${port.y})`"
          @pointerdown.stop
          @click.stop="onNodeClick(port.connectorKey)"
          @contextmenu.stop.prevent="onNodeContext(port.connectorKey, $event)"
        >
          <title>{{ port.name }}｜出线口｜{{ port.auto ? '默认跟随出线方向' : portSideLabel(port.side) }}{{ port.links.length > 0 ? `｜图纸连线 ${port.links.length}` : '' }}</title>
          <circle
            :r="view === 'bundle' ? 3.4 : 5.2"
            fill="none"
            :stroke="isSelected(port.connectorKey) ? pal.accent : pal.accentBorder"
            stroke-width="1"
            :opacity="isSelected(port.connectorKey) ? 0.9 : 0.55"
          />
          <circle
            :r="view === 'bundle' ? 1.9 : 2.6"
            :fill="isSelected(port.connectorKey) ? pal.accent : pal.panel"
            :stroke="pal.accentBorder"
            stroke-width="1"
          />
          <template v-if="hasPortLabel(port)">
            <g class="hsl-port-label" pointer-events="none">
              <rect
                :x="portLabel(port).x - port.x"
                :y="portLabel(port).y - port.y"
                :width="portLabel(port).w"
                :height="portLabel(port).h"
                rx="4"
                :fill="pal.panel"
                :stroke="isSelected(port.connectorKey) ? pal.accent : pal.border"
                stroke-width="0.7"
              />
              <text
                :x="portLabel(port).textX - port.x"
                :y="portLabel(port).textY - port.y"
                text-anchor="middle"
                :fill="isSelected(port.connectorKey) ? pal.accent : pal.muted"
                font-size="8.2"
                :font-family="pal.font"
              >{{ portLabel(port).text }}</text>
            </g>
          </template>
        </g>
      </template>
    </g>

    <!-- 分支点 / 过孔 / 固定点 -->
    <template v-for="branch in board.branches" :key="branch.key">
      <g
        v-if="nodeVisible(branch.key)"
        class="hsl-node hsl-branch"
        :class="{ selected: isSelected(branch.key), 'connect-source': connectSourceKey === branch.key, 'connect-target': connectTargetSet.has(branch.key), dimmed: traced && fadeOthers && !traceNodes.has(branch.key) }"
        :transform="`translate(${branch.x} ${branch.y})`"
        :opacity="nodeOpacity(branch.key)"
        :data-node="branch.key"
        @pointerdown.stop="onNodePointerDown(branch.key, $event)"
        @click.stop="onNodeClick(branch.key)"
        @dblclick.stop="emit('node-dblclick', branch.key)"
        @contextmenu="onNodeContext(branch.key, $event)"
      >
        <title>{{ branch.name }}｜{{ branch.kind }}｜进 {{ branch.pass }} 根 · 分 {{ branch.own }} · 沿 {{ branch.along }}</title>
        <!-- 透明热区：分支点图形本身只有 20px 左右，触摸长按 / 右键时给手指留出更大的命中范围 -->
        <circle class="hsl-hit" cx="0" cy="0" r="20" fill="transparent" pointer-events="all" />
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
          :x="marker.anchor === 'end' ? marker.tx - (marker.text.length * 5.2 + 10) : marker.anchor === 'middle' ? marker.tx - (marker.text.length * 5.2 + 10) / 2 : marker.tx - 4"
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

.hsl-layer.is-connecting .hsl-node {
  cursor: crosshair;
}

.hsl-node.connect-target {
  filter: drop-shadow(0 0 3px var(--accent, #4a69bd));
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

.hsl-port {
  cursor: pointer;
}
</style>