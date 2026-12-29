<script setup lang="ts">
/** 原理图单个元件符号：接插件 / 独立器件（带端口行）/ 并接点 / 保险丝 / 搭铁。 */
import { computed } from 'vue'

import type { BoardNode } from '../../ui/schematicBoard'
import { BOARD_HEADER_H, BOARD_ROW_H } from '../../ui/schematicBoardKeys'
import { spliceNodeGeometry, type SpliceNodePlan } from '../../ui/schematicBoardSplice'
import { functionalBlockHeight, functionalKindLabel } from '../../ui/deviceFunctional'
import type { SchematicPalette } from '../../ui/schematicStyle'
import { pinKindColor } from '../../ui/schematicStyle'
import { symbolLabel, type SymbolKind } from '../../ui/schematicSymbols'
import SymbolGlyph from '../symbols/SymbolGlyph.vue'
import SchematicSymbol from './SchematicSymbol.vue'

const props = defineProps<{
  node: BoardNode
  x: number
  y: number
  selected: boolean
  /** 锁定节点：不可拖动 / 对齐 / 微调，右上角显示小锁。 */
  locked?: boolean
  selectedPin: string
  palette: SchematicPalette
  /** block = 模块化图纸卡片（保留为变体样式）；所有视图的孔位右侧都显示可点击线号标签。 */
  variant?: 'default' | 'block'
  /** 孔位 key（`节点key#孔号`）→ 该孔接出的导线（通常一根）。 */
  wireTags?: Record<string, { id: string; no: string }[]>
  selectedWireId?: string
  activeWireIds?: string[]
  /** 并接点位于当前追踪通路上时，在节点外圈加提示环。 */
  chainActive?: boolean
  /** 并接点随走线方向自适应的母线朝向与四侧端口数。 */
  splicePlan?: SpliceNodePlan
}>()

const emit = defineEmits<{
  (e: 'pick-pin', key: string, pin: string): void
  (e: 'pick-wire', id: string): void
}>()

const rowRows = computed(() =>
  props.node.kind === 'connector' || props.node.kind === 'device' ? props.node.rows : []
)
const headerSub = computed(() => {
  // AN-08：编号 + 名称必须同时在；名称没填就明确写「未填名称」，不许只留型号
  const name = props.node.name?.trim() || '（未填名称）'
  const sub = props.node.sub?.trim()
  return sub ? `${name} · ${sub}` : name
})
const connectorTraits = computed(() => {
  const meta = props.node.connectorMeta
  if (!meta) return ''
  return [meta.role, meta.viewSide, meta.latch ? `锁扣${meta.latch}` : ''].filter(Boolean).join(' · ')
})
const freeSummary = computed(() => {
  const meta = props.node.connectorMeta
  if (!meta) return ''
  const parts: string[] = []
  if (meta.blank > 0) parts.push(`盲堵 ${meta.blank}`)
  if (meta.reserved > 0) parts.push(`预留 ${meta.reserved}`)
  return parts.join(' · ')
})
const hasFreeSummary = computed(() => freeSummary.value !== '')
const deviceSymbol = computed<SymbolKind | null>(() => {
  const kind = props.node.symbol
  return kind && kind !== 'connector' && (props.node.kind === 'connector' || props.node.kind === 'device') ? kind : null
})
const hasDeviceSymbol = computed(
  () => (props.node.kind === 'connector' || props.node.kind === 'device') && (deviceSymbol.value !== null || !!props.node.symbolDef)
)
const titleText = computed(() =>
  [
    props.node.code,
    props.node.name,
    props.node.symbolDef
      ? `符号 ${props.node.symbolDef.name}`
      : deviceSymbol.value
        ? `符号 ${symbolLabel(deviceSymbol.value)}`
        : '',
    props.node.detail
  ]
    .filter(Boolean)
    .join(' · ')
)

const fn = computed(() => (props.node.kind === 'connector' && props.node.functional?.kind ? props.node.functional : null))
const fnKindText = computed(() => {
  if (fn.value?.kind === 'relay') return '继电器功能回路'
  if (fn.value?.kind === 'switch') return '开关档位导通'
  if (fn.value?.kind === 'fuseBox') return '配电盒对外端口'
  return fn.value?.kind ? `${functionalKindLabel(fn.value.kind)} · 对外端口` : ''
})
const spliceCode = computed(() => short(props.node.code, 8))
/** 并接点名牌随编号收窄，不再固定撑满整块；短编号不会顶着一个大空胶囊。 */
const spliceLabelW = computed(() =>
  Math.max(44, Math.min(props.node.width - 20, spliceCode.value.length * 7.2 + 20))
)
const spliceLabelX = computed(() => (props.node.width - spliceLabelW.value) / 2)
const spliceCounts = computed(() => props.node.splicePorts ?? { inCount: 1, outCount: 1 })
const spliceGeo = computed(() =>
  spliceNodeGeometry(
    props.node.width,
    props.node.height,
    props.splicePlan ?? {
      orientation: 'vertical',
      sideCounts: {
        left: spliceCounts.value.inCount,
        right: spliceCounts.value.outCount,
        top: 0,
        bottom: 0
      }
    }
  )
)
const splicePorts = computed(() =>
  (['left', 'right', 'top', 'bottom'] as const).flatMap((side) =>
    spliceGeo.value.sides[side].map((point, index) => ({
      key: `${side}-${index}`,
      side,
      x: point.x,
      y: point.y
    }))
  )
)
const spliceSpine = computed(() => {
  const geo = spliceGeo.value
  if (geo.orientation === 'horizontal') {
    const xs = splicePorts.value.map((port) => port.x)
    return {
      x1: xs.length ? Math.min(...xs) : geo.barX + 6,
      y1: geo.centerY,
      x2: xs.length ? Math.max(...xs) : geo.barRight - 6,
      y2: geo.centerY
    }
  }
  const ys = splicePorts.value.map((port) => port.y)
  return {
    x1: geo.centerX,
    y1: ys.length ? Math.min(...ys) : geo.bodyTop + 4,
    x2: geo.centerX,
    y2: ys.length ? Math.max(...ys) : geo.bodyBottom - 4
  }
})
const spliceSub = computed(() => `${spliceCounts.value.inCount} 进 · ${spliceCounts.value.outCount} 出`)
const spliceSubY = computed(() => Math.min(props.node.height - 4, spliceGeo.value.bodyBottom + 15))
const fnY = computed(() => BOARD_HEADER_H + Math.max(1, rowRows.value.length) * BOARD_ROW_H + 2)
const fnH = computed(() => functionalBlockHeight(fn.value ?? undefined))

function bindText(port: string): string {
  const list = props.node.portBinds?.[port]
  return list && list.length ? list.join(' / ') : '未绑孔'
}

/** 接插件的孔位行点击选孔；独立器件的端口行不选孔，让点击冒泡去选中整张器件卡。 */
function clickRow(pin: string, event: MouseEvent): void {
  if (props.node.kind !== 'connector' || !pin) return
  event.stopPropagation()
  emit('pick-pin', props.node.key, pin)
}

function positionText(pos: { name?: string; closed?: [string, string][] }): string {
  const pairs = (pos.closed ?? []).map(([a, b]) => `${a}→${b}`).join(' ')
  return pairs || '断开'
}

function short(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, max - 1)}…` : text
}

function wireTagsAt(pin: string): { id: string; no: string }[] {
  return props.wireTags?.[`${props.node.key}#${pin}`] ?? []
}

function tagWidth(no: string): number {
  return Math.max(34, Math.min(84, no.length * 5.8 + 12))
}

/** 多根线落在同一个孔时从右向左排，第一枚贴齐孔位行右边缘。 */
function tagLeft(tags: { id: string; no: string }[], index: number): number {
  let cursor = props.node.width - 8
  for (let i = 0; i < index; i++) cursor -= tagWidth(tags[i].no) + 3
  return cursor - tagWidth(tags[index].no)
}

function tagActive(id: string): boolean {
  return (props.activeWireIds ?? []).includes(id)
}
</script>

<template>
  <g :transform="`translate(${x} ${y})`" class="board-node" :class="{ locked }" :data-node="node.key">
    <title>{{ titleText }}</title>

    <!-- 接插件 / 独立器件：表头 + 孔位（端口）行 -->
    <template v-if="node.kind === 'connector' || node.kind === 'device'">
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
      <SymbolGlyph
        v-if="node.symbolDef"
        :sym="node.symbolDef"
        :x="8"
        :y="7"
        :size="18"
        :style="{ color: palette.text }"
        class="node-symbol"
      />
      <SchematicSymbol
        v-else-if="deviceSymbol"
        :kind="deviceSymbol"
        :x="8"
        :y="7"
        :size="18"
        :palette="palette"
        :selected="selected"
        class="node-symbol"
      />
      <text :x="hasDeviceSymbol ? 31 : 11" y="18" :fill="palette.text" font-size="12.5" font-weight="700" class="mono">{{ short(node.code, 10) }}</text>
      <text
        v-if="connectorTraits !== ''"
        :x="node.width - 9"
        y="18"
        text-anchor="end"
        :fill="palette.muted"
        font-size="8.4"
      >{{ short(connectorTraits, 14) }}</text>
      <text x="11" y="33" :fill="palette.muted" font-size="9.5">{{ short(headerSub, hasFreeSummary ? 16 : 24) }}</text>
      <text
        v-if="hasFreeSummary"
        :x="node.width - 9"
        y="33"
        text-anchor="end"
        :fill="palette.faint"
        font-size="8.4"
      >{{ freeSummary }}</text>

      <g v-for="(row, idx) in rowRows" :key="`${row.pin}:${idx}`">
        <title>{{ row.pin ? `${row.pin} · ${row.signal || '未填'} · ${row.desc || '无功能说明'}${row.bind ? ` · 绑定 ${row.bind}` : ''}` : '未接线' }}</title>
        <rect
          x="0"
          :y="BOARD_HEADER_H + idx * BOARD_ROW_H"
          :width="node.width"
          :height="BOARD_ROW_H"
          :fill="row.pin && selectedPin === row.pin ? palette.accentSoft : 'transparent'"
          class="row-hit"
          @click="clickRow(row.pin, $event)"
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
          <g v-if="wireTagsAt(row.pin).length > 0" class="pin-wire-tags">
            <g
              v-for="(tag, ti) in wireTagsAt(row.pin)"
              :key="tag.id"
              class="pin-wire-tag"
              :class="{ selected: selectedWireId === tag.id, active: tagActive(tag.id) }"
              :transform="`translate(${tagLeft(wireTagsAt(row.pin), ti)} ${BOARD_HEADER_H + idx * BOARD_ROW_H + 3})`"
              @pointerdown.stop
              @click.stop="emit('pick-wire', tag.id)"
            >
              <title>{{ selectedWireId === tag.id ? '点击收起' : '点击追踪' }} {{ tag.no }} 通路（沿并接点查到最终孔位）</title>
              <rect
                :width="tagWidth(tag.no)"
                height="16"
                rx="8"
                :fill="selectedWireId === tag.id ? palette.accent : tagActive(tag.id) ? palette.accentSoft : palette.chipBg"
                :stroke="selectedWireId === tag.id || tagActive(tag.id) ? palette.accent : palette.border"
                stroke-width="0.9"
              />
              <text
                :x="tagWidth(tag.no) / 2"
                y="11.3"
                text-anchor="middle"
                :fill="selectedWireId === tag.id ? palette.paper : tagActive(tag.id) ? palette.accent : palette.muted"
                font-size="8.6"
                font-weight="700"
                class="mono"
              >{{ short(tag.no, 7) }}</text>
            </g>
          </g>
          <text
            v-else-if="variant === 'block' && (row.fuse || row.ground)"
            :x="node.width - 9"
            :y="BOARD_HEADER_H + idx * BOARD_ROW_H + 14.4"
            text-anchor="end"
            :fill="palette.warn"
            font-size="8.4"
          >归属</text>
          <text
            v-else-if="row.bind"
            :x="node.width - 9"
            :y="BOARD_HEADER_H + idx * BOARD_ROW_H + 14.4"
            text-anchor="end"
            :fill="palette.accent"
            font-size="8.2"
            class="mono"
          >{{ short(row.bind, 11) }}</text>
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

      <!-- 2.2 功能回路：把器件对外功能（线圈→触点 / 开关档位 / 配电盒端口）画在卡片内 -->
      <g v-if="fn && fnH > 0" class="fn-block" :data-functional="fn.kind">
        <rect
          x="6"
          :y="fnY"
          :width="node.width - 12"
          :height="fnH - 4"
          rx="7"
          :fill="palette.panelAlt"
          :stroke="palette.border"
          stroke-width="1"
        />
        <text x="13" :y="fnY + 13" :fill="palette.muted" font-size="8.4" font-weight="700">{{ fnKindText }}</text>
        <text :x="node.width - 13" :y="fnY + 13" text-anchor="end" :fill="palette.faint" font-size="7.6" class="mono">
          {{ short(fn.ports?.map((p) => p.id).join(' ') || '未定义端口', 26) }}
        </text>

        <!-- 继电器：线圈 + 公共端 / 常开 / 常闭 -->
        <template v-if="fn.kind === 'relay'">
          <g v-for="(link, i) in fn.links ?? []" :key="link.id || i">
            <title>{{ `${link.id}: 线圈 ${link.coilA}/${link.coilB} · 公共 ${link.common} · 常开 ${link.no || '—'} · 常闭 ${link.nc || '—'}` }}</title>
            <rect
              x="14"
              :y="fnY + 20 + i * 36"
              width="52"
              height="19"
              rx="3"
              :fill="palette.chipBg"
              :stroke="palette.accent"
              stroke-width="1"
            />
            <text x="18" :y="fnY + 33 + i * 36" :fill="palette.text" font-size="8.6" class="mono">{{ short(link.coilA || '—', 3) }}</text>
            <text x="62" :y="fnY + 33 + i * 36" text-anchor="end" :fill="palette.text" font-size="8.6" class="mono">{{ short(link.coilB || '—', 3) }}</text>
            <line x1="66" :y1="fnY + 29.5 + i * 36" x2="128" :y2="fnY + 29.5 + i * 36" :stroke="palette.text" stroke-width="1.2" />
            <circle cx="128" :cy="fnY + 29.5 + i * 36" r="2" :fill="palette.text" />
            <line
              :x1="128"
              :y1="fnY + 29.5 + i * 36"
              x2="154"
              :y2="fnY + 21 + i * 36"
              :stroke="palette.text"
              stroke-width="1.5"
              stroke-linecap="round"
            />
            <circle cx="156" :cy="fnY + 20 + i * 36" r="1.8" fill="none" :stroke="palette.text" stroke-width="1.2" />
            <circle v-if="link.nc" cx="156" :cy="fnY + 38 + i * 36" r="1.8" fill="none" :stroke="palette.text" stroke-width="1.2" />
            <text x="128" :y="fnY + 22 + i * 36" text-anchor="middle" :fill="palette.muted" font-size="7.2" class="mono">{{ short(link.common || '—', 3) }}</text>
            <text x="172" :y="fnY + 22 + i * 36" :fill="palette.muted" font-size="7.6" class="mono">NO {{ short(link.no || '—', 4) }}</text>
            <text v-if="link.nc" x="172" :y="fnY + 41 + i * 36" :fill="palette.faint" font-size="7.6" class="mono">NC {{ short(link.nc, 4) }}</text>
            <text x="224" :y="fnY + 33 + i * 36" text-anchor="end" :fill="palette.accent" font-size="6.8" class="mono">
              {{ short(`${bindText(link.coilA)} ${bindText(link.coilB)}`, 16) }}
            </text>
          </g>
        </template>

        <!-- 开关：一档一行，画出触点并列出导通对 -->
        <template v-else-if="fn.kind === 'switch'">
          <g v-for="(pos, i) in fn.positions ?? []" :key="pos.id || i">
            <title>{{ `${pos.name || pos.id}: ${positionText(pos)}` }}</title>
            <circle cx="19" :cy="fnY + 30 + i * 20" r="1.6" fill="none" :stroke="palette.text" stroke-width="1.2" />
            <circle cx="35" :cy="fnY + 30 + i * 20" r="1.6" fill="none" :stroke="palette.text" stroke-width="1.2" />
            <line
              x1="20"
              :y1="fnY + 29 + i * 20"
              x2="34"
              :y2="fnY + 23 + i * 20"
              :stroke="(pos.closed?.length ?? 0) ? palette.text : palette.faint"
              stroke-width="1.4"
              stroke-linecap="round"
            />
            <text x="44" :y="fnY + 33 + i * 20" :fill="palette.text" font-size="8.6">{{ short(pos.name || pos.id || `档位${i + 1}`, 8) }}</text>
            <text x="92" :y="fnY + 33 + i * 20" :fill="(pos.closed?.length ?? 0) ? palette.accent : palette.faint" font-size="8.2" class="mono">
              {{ short(positionText(pos), 18) }}
            </text>
          </g>
        </template>

        <!-- 配电盒：对外端口 + 各端口绑到哪个孔 -->
        <template v-else>
          <g v-for="(port, i) in fn.ports ?? []" :key="port.id || i">
            <rect
              :x="14 + (i % 2) * 108"
              :y="fnY + 20 + Math.floor(i / 2) * 18"
              width="100"
              height="15"
              rx="3"
              :fill="palette.chipBg"
              :stroke="palette.border"
              stroke-width="0.8"
            />
            <text
              :x="18 + (i % 2) * 108"
              :y="fnY + 30.6 + Math.floor(i / 2) * 18"
              :fill="palette.text"
              font-size="7.6"
              class="mono"
            >{{ short(`${port.id}·${port.name || port.role || ''}`, 13) }}</text>
          </g>
        </template>
      </g>
    </template>

    <!-- 并接点：方案 A 总线柱（左右独立端口 + 中间 spine + 小圆角名牌） -->
    <template v-else-if="node.kind === 'splice'">
      <line
        :x1="node.width / 2"
        y1="8"
        :x2="node.width / 2"
        :y2="spliceGeo.bodyTop"
        :stroke="selected ? palette.accent : palette.borderStrong"
        stroke-width="1"
      />
      <rect
        :x="spliceLabelX"
        y="-12"
        :width="spliceLabelW"
        height="20"
        rx="3.5"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
        :stroke="selected ? palette.accent : palette.borderStrong"
        :stroke-width="selected ? 1.5 : 1"
        class="splice-label"
      />
      <text
        :x="node.width / 2"
        y="2.4"
        text-anchor="middle"
        :fill="selected ? palette.accent : palette.text"
        font-size="10"
        font-weight="700"
        class="mono"
      >{{ spliceCode }}</text>
      <rect
        v-if="chainActive"
        :x="spliceGeo.barX - 5"
        :y="spliceGeo.bodyTop - 5"
        :width="spliceGeo.barRight - spliceGeo.barX + 10"
        :height="spliceGeo.bodyHeight + 10"
        rx="15"
        fill="none"
        :stroke="palette.warn"
        stroke-width="1.8"
        stroke-dasharray="4 3"
      />
      <rect
        :x="spliceGeo.barX"
        :y="spliceGeo.bodyTop"
        :width="spliceGeo.barRight - spliceGeo.barX"
        :height="spliceGeo.bodyHeight"
        rx="14"
        :fill="selected ? palette.accentSoft : palette.panelAlt"
        :stroke="selected ? palette.accent : palette.junction"
        stroke-width="1.5"
        class="splice-body"
      />
      <line
        :x1="spliceSpine.x1"
        :y1="spliceSpine.y1"
        :x2="spliceSpine.x2"
        :y2="spliceSpine.y2"
        :stroke="selected ? palette.accent : palette.junction"
        stroke-width="1.6"
        class="splice-spine"
      />
      <circle
        v-for="port in splicePorts"
        :key="port.key"
        :cx="port.x"
        :cy="port.y"
        r="4"
        :fill="
          selected
            ? palette.accent
            : port.side === 'left' || port.side === 'top'
              ? palette.junction
              : palette.panel
        "
        :stroke="selected ? palette.accent : palette.junction"
        stroke-width="1.4"
        :class="[
          'splice-port',
          `splice-port-${port.side}`,
          port.side === 'left' ? 'splice-port-in' : port.side === 'right' ? 'splice-port-out' : ''
        ]"
      />
      <text
        :x="node.width / 2"
        :y="spliceSubY"
        text-anchor="middle"
        :fill="palette.muted"
        font-size="7.4"
        class="mono splice-summary"
      >{{ spliceSub }}</text>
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
      <SchematicSymbol kind="fuse" :x="10" :y="node.height / 2 - 11" :size="22" :palette="palette" :selected="selected" />
      <text x="40" y="23" :fill="palette.text" font-size="12.5" font-weight="700" class="mono">{{ short(node.code, 9) }}</text>
      <text x="40" y="40" :fill="palette.muted" font-size="10">{{ short(node.sub, 15) }}</text>
      <text x="40" y="55" :fill="palette.faint" font-size="9.5">{{ short(node.name, 17) }}</text>
      <circle cx="0" :cy="node.height / 2" r="3" :fill="palette.warn" />
      <circle :cx="node.width" :cy="node.height / 2" r="3" :fill="palette.warn" />
    </template>

    <!-- 接地点 -->
    <template v-else>
      <SchematicSymbol
        kind="ground"
        :x="node.width / 2 - 20"
        :y="1"
        :size="40"
        :palette="palette"
        :selected="selected"
        :color="selected ? palette.accent : palette.ok"
      />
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

    <g
      v-if="locked"
      class="node-lock"
      :transform="`translate(${node.width - 8} ${node.kind === 'splice' ? 6 : 8})`"
    >
      <title>已锁定：右键或 Ctrl+L 解锁</title>
      <circle r="7.5" :fill="palette.panelAlt" :stroke="palette.border" stroke-width="0.9" />
      <path d="M -2.4 -0.4 v -2.1 a 2.4 2.4 0 0 1 4.8 0 v 2.1" fill="none" :stroke="palette.muted" stroke-width="1.25" />
      <rect x="-3.2" y="-0.4" width="6.4" height="5.1" rx="1.1" :fill="palette.muted" />
    </g>
  </g>
</template>

<style scoped>
.board-node {
  cursor: grab;
}
.board-node:active {
  cursor: grabbing;
}
.board-node.locked,
.board-node.locked:active {
  cursor: default;
}
.mono {
  font-family: var(--font-mono);
}
.node-body {
  filter: drop-shadow(0 2px 4px rgba(0, 0, 0, 0.12));
}
.row-hit:hover {
  fill: var(--color-row-hover, rgba(127, 155, 224, 0.12));
}
text {
  user-select: none;
  pointer-events: none;
}
.row-hit {
  cursor: pointer;
}
.pin-wire-tag {
  cursor: pointer;
}
.pin-wire-tag:hover rect {
  filter: brightness(0.97);
}
</style>