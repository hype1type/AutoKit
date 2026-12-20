<script setup lang="ts">
/**
 * 泳道视图里的「网络优先」：网络轨道图。
 * 每个网络一张卡，主干在左、分支在右；导线是轨道、线号挂在线路上、端点卡片是站点。
 */
import { computed } from 'vue'

import type { BoardEnd, BoardModel, BoardNet, BoardNode, BoardWire } from '../../ui/schematicBoard'
import { sizeLabel } from '../../ui/schematicBoard'
import {
  NET_CARD_X,
  NET_HEADER_H,
  NET_NODE_H,
  NET_NODE_W,
  type NetTableLayout,
  type NetTableRow,
  type NetTopoNode
} from '../../ui/schematicBoardNetTable'
import type { BoardSelection } from '../../ui/schematicBoardPick'
import { colorText, isWhiteWire, wireColor, wireHalo, type SchematicPalette } from '../../ui/schematicStyle'

const props = defineProps<{
  model: BoardModel
  layout: NetTableLayout
  palette: SchematicPalette
  selection: BoardSelection
  focusNet: string
}>()

const emit = defineEmits<{
  (e: 'pick', selection: BoardSelection): void
  (e: 'focus-net', id: string): void
}>()

const nodeMap = computed(() => new Map(props.model.nodes.map((node) => [node.key, node])))
const wireMap = computed(() => new Map(props.model.wires.map((wire) => [wire.id, wire])))

function netKind(net: BoardNet): 'power' | 'ground' | 'signal' {
  const text = net.signals.join(' ').toUpperCase()
  if (/GND|搭铁|接地|KL31/.test(text)) return 'ground'
  if (/KL30|B\+|BAT|常电|电源|ACC/.test(text)) return 'power'
  return 'signal'
}

function netColor(net: BoardNet): string {
  const kind = netKind(net)
  if (kind === 'power') return props.palette.warn
  if (kind === 'ground') return props.palette.ok
  return props.palette.accent
}

function netKindLabel(net: BoardNet): string {
  const kind = netKind(net)
  return kind === 'power' ? '电源' : kind === 'ground' ? '搭铁' : '信号'
}

function netMark(net: BoardNet): string {
  const kind = netKind(net)
  return kind === 'power' ? '电' : kind === 'ground' ? '地' : '信'
}

function short(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, max - 1)}…` : text
}

function approxWidth(text: string, size: number): number {
  let width = 0
  for (const ch of text) width += ch.charCodeAt(0) > 255 ? size : size * 0.58
  return width
}

function computeNetTitle(net: BoardNet): string {
  const sigs = net.signals.filter(Boolean)
  if (sigs.length === 0) return net.label
  if (sigs.length > 1) return sigs.slice(0, 2).join(' / ')
  const sig = sigs[0].trim()
  let desc = ''
  for (const id of net.wires) {
    const wire = wireMap.value.get(id)
    if (!wire) continue
    for (const end of [wire.from, wire.to]) {
      if (!end.pin) continue
      const row = props.model.pinIndex[`${end.nodeKey}#${end.pin}`]
      if (row && row.signal === sig && row.desc) {
        desc = row.desc.replace(/[（(].*$/, '').trim()
        if (desc) break
      }
    }
    if (desc) break
  }
  if (desc && desc.length <= 10) {
    if (desc.startsWith(sig)) return desc
    return `${sig} ${desc}`.trim()
  }
  const kind = netKind(net)
  if (kind === 'power') return `${sig} 常电`
  if (kind === 'ground') return `${sig} 搭铁`
  return sig
}

const titleByNet = computed(() => {
  const map = new Map<string, string>()
  for (const net of props.model.nets) map.set(net.id, computeNetTitle(net))
  return map
})

function netTitle(net: BoardNet): string {
  return titleByNet.value.get(net.id) ?? net.label
}

const TITLE_X = NET_CARD_X + 54

function kindPillX(row: NetTableRow): number {
  return TITLE_X + approxWidth(netTitle(row.net), 14) + 8
}

function kindPillW(row: NetTableRow): number {
  return approxWidth(netKindLabel(row.net), 9.5) + 12
}

function netSubtitle(row: NetTableRow): string {
  const title = netTitle(row.net)
  if (row.net.label && row.net.label !== title) return `分配点 ${row.net.label}`
  const signals = row.net.signals.filter(Boolean)
  return signals.length > 0 ? signals.join(' · ') : '未填端子代号'
}

function fmtM(mm: number): string {
  return mm > 0 ? `${(mm / 1000).toFixed(2)} m` : '—'
}

interface EndDisplay {
  title: string
  chip: string
  sub: string
  splice: boolean
  tip: string
}

function endDisplay(node: NetTopoNode): EndDisplay {
  const graphNode: BoardNode | undefined = nodeMap.value.get(node.end.nodeKey)
  const code = graphNode?.code || node.end.nodeKey
  if (node.end.pin) {
    const row = props.model.pinIndex[`${node.end.nodeKey}#${node.end.pin}`]
    const signal = row?.signal || ''
    const desc = (row?.desc || '').replace(/[（(].*$/, '').trim()
    const subParts = [graphNode?.name || '', desc && desc !== graphNode?.name ? desc : ''].filter(Boolean)
    const sub = subParts.length > 0 ? subParts.join(' · ') : graphNode?.sub || '—'
    return {
      title: short(`${code} · ${node.end.pin}`, 12),
      chip: signal || '孔位',
      sub: short(sub, 15),
      splice: false,
      tip: `${code}.${node.end.pin}${signal ? ` · ${signal}` : ''}${desc ? ` · ${desc}` : ''}`
    }
  }
  if (node.kind === 'splice' || graphNode?.kind === 'splice') {
    return {
      title: code,
      chip: '并接点',
      sub: short(`汇流点 · ${node.degree} 根线`, 15),
      splice: true,
      tip: `${code} · 并接点 · ${node.degree} 根线`
    }
  }
  const chip = node.kind === 'fuse' ? '保险丝' : node.kind === 'ground' ? '搭铁' : '节点'
  return {
    title: short(code, 12),
    chip,
    sub: short(graphNode?.name || '', 15),
    splice: false,
    tip: `${code}${graphNode?.name ? ` · ${graphNode.name}` : ''}`
  }
}

function nodeSelected(node: NetTopoNode): boolean {
  const sel = props.selection
  if (!sel) return false
  if (node.end.pin) {
    return sel.kind === 'pin' && sel.key === node.end.nodeKey && sel.pin === node.end.pin
  }
  return sel.kind === 'node' && sel.key === node.end.nodeKey
}

function nodeSelection(node: NetTopoNode): BoardSelection {
  return node.end.pin
    ? { kind: 'pin', key: node.end.nodeKey, pin: node.end.pin }
    : { kind: 'node', key: node.end.nodeKey }
}

function wireSelected(id: string): boolean {
  return props.selection?.kind === 'wire' && props.selection.id === id
}

function wireStroke(wire: BoardWire, name = wire.color): string {
  return wireColor(name, props.palette.dark)
}

function wireOutline(wire: BoardWire): string {
  return wireHalo(wireStroke(wire), props.palette)
}

function wireOutlineWidth(wire: BoardWire): number {
  return isWhiteWire(wireStroke(wire)) ? 4.2 : 6
}

function edgeTooltip(wire: BoardWire): string {
  const endLabel = (end: BoardEnd) => {
    const node = nodeMap.value.get(end.nodeKey)
    const code = node?.code || end.nodeKey
    return end.pin ? `${code}.${end.pin}` : code
  }
  const size = wire.size === null ? '线径未填' : `${sizeLabel(wire.size)} mm²`
  const len = wire.lengthMm === null ? '长度未填' : `${wire.lengthMm} mm`
  return `${wire.no || '—'} · ${colorText(wire.color, wire.color2)} · ${size} · ${len} · ${endLabel(wire.from)} → ${endLabel(wire.to)}`
}
</script>

<template>
  <g class="net-table">
    <g
      v-for="row in layout.rows"
      :key="row.net.id"
      class="net-row"
      :data-net="row.net.id"
      :opacity="focusNet && focusNet !== row.net.id ? 0.32 : 1"
    >
      <!-- 卡片 -->
      <rect
        :x="NET_CARD_X"
        :y="row.y"
        :width="layout.width - NET_CARD_X * 2"
        :height="row.height"
        rx="14"
        :fill="palette.panel"
        :stroke="focusNet === row.net.id ? netColor(row.net) : palette.border"
        :stroke-width="focusNet === row.net.id ? 1.8 : 1"
        class="net-row-hit"
        @click="emit('focus-net', row.net.id)"
      />
      <rect
        :x="NET_CARD_X"
        :y="row.y + 12"
        width="4"
        :height="row.height - 24"
        rx="2"
        :fill="netColor(row.net)"
        opacity="0.85"
        pointer-events="none"
      />
      <line
        :x1="NET_CARD_X"
        :y1="row.y + NET_HEADER_H"
        :x2="layout.width - NET_CARD_X"
        :y2="row.y + NET_HEADER_H"
        :stroke="palette.border"
        stroke-width="0.8"
        pointer-events="none"
      />

      <!-- 卡片头 -->
      <rect
        :x="NET_CARD_X + 16"
        :y="row.y + 12"
        width="28"
        height="28"
        rx="8"
        :fill="netColor(row.net)"
        opacity="0.14"
        pointer-events="none"
      />
      <rect
        :x="NET_CARD_X + 16"
        :y="row.y + 12"
        width="28"
        height="28"
        rx="8"
        fill="none"
        :stroke="netColor(row.net)"
        stroke-opacity="0.4"
        stroke-width="0.9"
        pointer-events="none"
      />
      <text
        :x="NET_CARD_X + 30"
        :y="row.y + 30.5"
        text-anchor="middle"
        :fill="netColor(row.net)"
        font-size="12.5"
        font-weight="700"
        :font-family="palette.font"
        pointer-events="none"
      >{{ netMark(row.net) }}</text>
      <text
        :x="TITLE_X"
        :y="row.y + 23"
        :fill="palette.text"
        font-size="14"
        font-weight="700"
        :font-family="palette.font"
        pointer-events="none"
      >{{ netTitle(row.net) }}</text>
      <rect
        :x="kindPillX(row)"
        :y="row.y + 10"
        :width="kindPillW(row)"
        height="17"
        rx="6"
        :fill="netColor(row.net)"
        opacity="0.14"
        pointer-events="none"
      />
      <text
        :x="kindPillX(row) + kindPillW(row) / 2"
        :y="row.y + 21.5"
        text-anchor="middle"
        :fill="netColor(row.net)"
        font-size="9.5"
        font-weight="600"
        :font-family="palette.font"
        pointer-events="none"
      >{{ netKindLabel(row.net) }}</text>
      <text
        :x="TITLE_X"
        :y="row.y + 40"
        :fill="palette.muted"
        font-size="10"
        :font-family="palette.font"
        pointer-events="none"
      >{{ netSubtitle(row) }}</text>
      <text
        :x="layout.width - NET_CARD_X - 18"
        :y="row.y + 22"
        text-anchor="end"
        :fill="palette.muted"
        font-size="10.5"
        :font-family="palette.mono"
        pointer-events="none"
      >{{ row.wires.length }} 根线 · {{ fmtM(row.totalMm) }}</text>

      <!-- 导线轨道 -->
      <g
        v-for="edge in row.edges"
        :key="edge.wire.id"
        class="topo-edge-group"
        @click.stop="emit('pick', { kind: 'wire', id: edge.wire.id })"
      >
        <title>{{ edgeTooltip(edge.wire) }}</title>
        <path
          :d="edge.d"
          fill="none"
          :stroke="wireOutline(edge.wire)"
          :stroke-width="wireOutlineWidth(edge.wire)"
          stroke-linecap="round"
          pointer-events="none"
        />
        <path
          :d="edge.d"
          fill="none"
          :stroke="wireStroke(edge.wire)"
          :stroke-width="wireSelected(edge.wire.id) ? 3.4 : 2.4"
          stroke-linecap="round"
          pointer-events="none"
        />
        <path
          v-if="edge.wire.color2"
          :d="edge.d"
          fill="none"
          :stroke="wireStroke(edge.wire, edge.wire.color2)"
          stroke-width="1.3"
          stroke-dasharray="5 4"
          pointer-events="none"
        />
        <path
          :d="edge.d"
          fill="none"
          stroke="transparent"
          stroke-width="18"
          pointer-events="stroke"
          style="cursor: pointer"
        />
        <rect
          :x="edge.labelX - edge.labelW / 2"
          :y="edge.labelY - 9"
          :width="edge.labelW"
          height="18"
          rx="5"
          :fill="wireSelected(edge.wire.id) ? palette.accentSoft : palette.panel"
          :stroke="wireSelected(edge.wire.id) ? palette.accent : palette.border"
          stroke-width="1"
          pointer-events="none"
        />
        <text
          :x="edge.labelX"
          :y="edge.labelY + 3.5"
          text-anchor="middle"
          :fill="wireSelected(edge.wire.id) ? palette.accent : palette.muted"
          font-size="9.5"
          font-weight="700"
          :font-family="palette.mono"
          pointer-events="none"
        >{{ edge.wire.no || '—' }}</text>
      </g>

      <!-- 端点站点 -->
      <g
        v-for="node in row.nodes"
        :key="node.key"
        class="topo-node"
        :class="{ splice: node.kind === 'splice' || nodeMap.get(node.end.nodeKey)?.kind === 'splice' }"
        @click.stop="emit('pick', nodeSelection(node))"
      >
        <title>{{ endDisplay(node).tip }}</title>
        <rect
          :x="node.x - NET_NODE_W / 2"
          :y="node.y - NET_NODE_H / 2"
          :width="NET_NODE_W"
          :height="NET_NODE_H"
          rx="11"
          :fill="node.kind === 'splice' || nodeMap.get(node.end.nodeKey)?.kind === 'splice' ? palette.warnSoft : palette.panel"
          :stroke="nodeSelected(node) ? palette.accent : node.kind === 'splice' || nodeMap.get(node.end.nodeKey)?.kind === 'splice' ? palette.warn : palette.border"
          :stroke-width="nodeSelected(node) ? 2 : 1.1"
          :stroke-dasharray="(node.kind === 'splice' || nodeMap.get(node.end.nodeKey)?.kind === 'splice') && !nodeSelected(node) ? '4 3' : undefined"
          stroke-opacity="0.7"
        />
        <text
          :x="node.x - NET_NODE_W / 2 + 12"
          :y="node.y - NET_NODE_H / 2 + 21"
          :fill="palette.text"
          font-size="12"
          font-weight="700"
          :font-family="palette.mono"
          pointer-events="none"
        >{{ endDisplay(node).title }}</text>
        <text
          :x="node.x + NET_NODE_W / 2 - 11"
          :y="node.y - NET_NODE_H / 2 + 20"
          text-anchor="end"
          :fill="endDisplay(node).splice ? palette.warn : palette.muted"
          font-size="9"
          font-weight="600"
          :font-family="endDisplay(node).splice ? palette.font : palette.mono"
          pointer-events="none"
        >{{ endDisplay(node).chip }}</text>
        <text
          :x="node.x - NET_NODE_W / 2 + 12"
          :y="node.y - NET_NODE_H / 2 + 38"
          :fill="palette.muted"
          font-size="9.8"
          :font-family="palette.font"
          pointer-events="none"
        >{{ endDisplay(node).sub }}</text>
      </g>
    </g>

    <text
      v-if="layout.rows.length === 0"
      :x="layout.width / 2"
      y="240"
      text-anchor="middle"
      :fill="palette.muted"
      :font-family="palette.font"
      font-size="14"
    >这条线束还没有可聚合的网络</text>
  </g>
</template>

<style scoped>
.net-row-hit,
.topo-edge-group,
.topo-node {
  cursor: pointer;
}
text {
  user-select: none;
  pointer-events: none;
}
</style>