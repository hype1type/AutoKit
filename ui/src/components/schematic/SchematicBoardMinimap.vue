<script setup lang="ts">
/** 画板右下角小地图：缩略显示节点和当前视口，点击 / 拖动可快速平移舞台。 */
import { computed, onBeforeUnmount, ref, type Ref } from 'vue'

import type { BoardModel } from '../../ui/schematicBoard'
import type { BoardPositions } from '../../ui/schematicBoardLayout'
import type { SchematicPalette } from '../../ui/schematicStyle'
import {
  minimapFrame,
  minimapToWorld,
  viewportWorldRect,
  worldToMinimap
} from '../../ui/boardMinimap'

const W = 148
const H = 96
const PAD = 5

const props = defineProps<{
  model?: BoardModel
  /** 公共画板场景节点（线束图等非 BoardModel 画板）。传了它就不看 model。 */
  nodes?: { key: string; kind: string; width: number; height: number }[]
  positions: BoardPositions
  bounds: { width: number; height: number }
  pan?: { x: number; y: number }
  zoom?: number
  /** 稳定引用盒：父工作台 / 舞台不再直接读取缩放值，小地图自己订阅平移与缩放。 */
  viewportBox?: {
    pan: Readonly<Ref<{ x: number; y: number }>>
    zoom: Readonly<Ref<number>>
  }
  stageSize: { w: number; h: number }
  palette: SchematicPalette
  selectedKeys: string[]
}>()

const emit = defineEmits<{ (e: 'center', point: { x: number; y: number }): void }>()

const svgRef = ref<SVGSVGElement | null>(null)
const clipId = `mm-clip-${Math.random().toString(36).slice(2, 8)}`
const dragging = ref(false)

const frame = computed(() => minimapFrame(props.bounds, { width: W, height: H }, PAD))
const selected = computed(() => new Set(props.selectedKeys))

const miniNodes = computed(() => {
  const f = frame.value
  const source = props.nodes ?? props.model?.nodes ?? []
  return source
    .map((node) => {
      const pos = props.positions[node.key]
      if (!pos) return null
      const p = worldToMinimap({ x: pos.x, y: pos.y }, f)
      return {
        key: node.key,
        kind: node.kind,
        x: p.x,
        y: p.y,
        width: Math.max(3, node.width * f.scale),
        height: Math.max(2.5, node.height * f.scale),
        selected: selected.value.has(node.key)
      }
    })
    .filter((item): item is NonNullable<typeof item> => item !== null)
})

const viewPan = computed(() => props.viewportBox?.pan.value ?? props.pan ?? { x: 0, y: 0 })
const viewZoom = computed(() => props.viewportBox?.zoom.value ?? props.zoom ?? 1)
const viewRect = computed(() => {
  const world = viewportWorldRect(viewPan.value, viewZoom.value, props.stageSize)
  const f = frame.value
  const p = worldToMinimap({ x: world.x, y: world.y }, f)
  return {
    x: p.x,
    y: p.y,
    width: world.width * f.scale,
    height: world.height * f.scale
  }
})

function eventPoint(event: PointerEvent): { x: number; y: number } {
  const svg = svgRef.value
  if (!svg) return { x: 0, y: 0 }
  const rect = svg.getBoundingClientRect()
  if (rect.width <= 0 || rect.height <= 0) return { x: 0, y: 0 }
  return {
    x: ((event.clientX - rect.left) / rect.width) * W,
    y: ((event.clientY - rect.top) / rect.height) * H
  }
}

function centerAt(event: PointerEvent): void {
  const world = minimapToWorld(eventPoint(event), frame.value)
  emit('center', world)
}

function onWindowMove(event: PointerEvent): void {
  if (!dragging.value) return
  centerAt(event)
}

function stopDrag(): void {
  dragging.value = false
  window.removeEventListener('pointermove', onWindowMove)
  window.removeEventListener('pointerup', stopDrag)
  window.removeEventListener('pointercancel', stopDrag)
}

function onPointerDown(event: PointerEvent): void {
  if (event.button !== 0) return
  event.preventDefault()
  event.stopPropagation()
  dragging.value = true
  centerAt(event)
  window.addEventListener('pointermove', onWindowMove)
  window.addEventListener('pointerup', stopDrag)
  window.addEventListener('pointercancel', stopDrag)
}

onBeforeUnmount(stopDrag)
</script>

<template>
  <div class="board-minimap" :class="{ dragging }" title="点击或拖动小地图快速定位" @pointerdown.stop @click.stop @contextmenu.stop>
    <div class="minimap-inner">
      <svg ref="svgRef" :width="W" :height="H" :viewBox="`0 0 ${W} ${H}`" @pointerdown="onPointerDown">
      <defs>
        <clipPath :id="clipId">
          <rect :x="PAD" :y="PAD" :width="W - PAD * 2" :height="H - PAD * 2" rx="5" />
        </clipPath>
      </defs>
      <rect
        x="0.5"
        y="0.5"
        :width="W - 1"
        :height="H - 1"
        rx="10"
        :fill="palette.panelAlt"
        :stroke="palette.borderStrong"
        stroke-width="1"
      />
      <rect
        :x="PAD"
        :y="PAD"
        :width="W - PAD * 2"
        :height="H - PAD * 2"
        rx="5"
        :fill="palette.panel"
        :stroke="palette.border"
        stroke-width="0.7"
      />
      <g :clip-path="`url(#${clipId})`">
        <rect
          v-for="item in miniNodes"
          :key="item.key"
          :x="item.x"
          :y="item.y"
          :width="item.width"
          :height="item.height"
          rx="1"
          :fill="item.selected ? palette.accent : item.kind === 'connector' || item.kind === 'device' ? palette.accentSoft : palette.muted"
          :opacity="item.kind === 'connector' || item.kind === 'device' ? 0.9 : 0.75"
        />
        <rect
          :x="viewRect.x"
          :y="viewRect.y"
          :width="viewRect.width"
          :height="viewRect.height"
          :fill="palette.accent"
          fill-opacity="0.09"
          :stroke="palette.accent"
          stroke-width="1.3"
          pointer-events="none"
        />
      </g>
      </svg>
    </div>
  </div>
</template>

<style scoped>
.board-minimap {
  position: absolute;
  right: 14px;
  bottom: 26px;
  z-index: 8;
  cursor: crosshair;
  user-select: none;
  touch-action: none;
}
.minimap-inner {
  overflow: hidden;
  border-radius: var(--radius-panel);
  box-shadow: var(--shadow-overlay);
  opacity: 0.56;
  transition: opacity 0.35s ease, transform 0.25s ease, box-shadow 0.25s ease;
  transform-origin: right bottom;
}
.board-minimap:hover .minimap-inner,
.board-minimap.dragging .minimap-inner {
  opacity: 1;
  transform: scale(1.04);
  box-shadow: var(--shadow-lg);
}
.board-minimap svg {
  display: block;
  border-radius: var(--radius-panel);
}
</style>