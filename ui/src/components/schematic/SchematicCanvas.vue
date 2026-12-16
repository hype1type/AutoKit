<script setup lang="ts">
/**
 * 回路图画布：SVG 世界坐标 + 缩放平移 + 导出 + 图内筛选。
 *
 * 所有图形都用内联属性着色（不吃外部 CSS），这样导出的 SVG 才是完整独立的文件。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type { SchematicDoc } from '../../api/schematic'
import { toastError, toastOk } from '../../ui/feedback'
import {
  SCHEMATIC_GEOM,
  buildSchematicLayout,
  fallbackIssues,
  layoutIsEmpty,
  schematicPalette,
  summarize,
  type LayoutSpliceGroup,
  type SchematicFilters,
  type SchematicSelection
} from '../../ui/schematic'
import { exportSchematicPng, exportSchematicSvg, schematicSvgMarkup } from '../../ui/schematicExport'
import SchematicExtrasSvg from './SchematicExtrasSvg.vue'
import SchematicHeaderSvg from './SchematicHeaderSvg.vue'
import SchematicToolbar from './SchematicToolbar.vue'
import SchematicWireRow from './SchematicWireRow.vue'

const props = defineProps<{
  doc: SchematicDoc
  selection: SchematicSelection
}>()

const emit = defineEmits<{
  select: [sel: SchematicSelection]
  drill: [connectorId: string]
}>()

const filters = defineModel<SchematicFilters>('filters', { required: true })

const svgRef = ref<SVGSVGElement | null>(null)
const viewportRef = ref<HTMLDivElement | null>(null)

const W = SCHEMATIC_GEOM.width
const dark = ref(false)
const exportLight = ref(false)
const exporting = ref(false)
let themeObserver: MutationObserver | null = null

const p = computed(() => schematicPalette(dark.value && !exportLight.value))
const layout = computed(() => buildSchematicLayout(props.doc, filters.value))
const summary = computed(() => summarize(props.doc))
const issueTotal = computed(() => fallbackIssues(props.doc).length)
const outlineIds = computed(() => props.doc.outline.map((item) => item.id))
const filtersActive = computed(() => {
  const f = filters.value
  return f.query.trim() !== '' || f.issueOnly || f.kind !== ''
})
const selectedWireId = computed(() => (props.selection?.kind === 'wire' ? props.selection.id : ''))
const selectedPin = computed(() => (props.selection?.kind === 'pin' ? props.selection.pin : ''))
const hasRows = computed(() => props.doc.rows.length === 0 && filtersActive.value === false)

function clearFilters(): void {
  filters.value = { query: '', issueOnly: false, kind: '' }
}

function syncTheme(): void {
  dark.value = document.documentElement.getAttribute('data-theme') === 'dark'
}

// ── 缩放与平移 ──
const zoom = ref(1)
const pan = ref({ x: 24, y: 12 })
const dragging = ref(false)
let drag: { x: number; y: number; px: number; py: number } | null = null

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value))
}

function fit(): void {
  const vp = viewportRef.value
  const cw = vp !== null && vp.clientWidth > 0 ? vp.clientWidth : 980
  const ch = vp !== null && vp.clientHeight > 0 ? vp.clientHeight : 560
  const z = clamp(Math.min((cw - 32) / layout.value.width, (ch - 32) / layout.value.height, 1.15), 0.3, 1.5)
  zoom.value = z
  pan.value = { x: (cw - layout.value.width * z) / 2, y: Math.max(12, (ch - layout.value.height * z) / 2) }
}

function zoomAt(factor: number, cx?: number, cy?: number): void {
  const vp = viewportRef.value
  const px = cx ?? (vp !== null && vp.clientWidth > 0 ? vp.clientWidth / 2 : 480)
  const py = cy ?? (vp !== null && vp.clientHeight > 0 ? vp.clientHeight / 2 : 280)
  const before = zoom.value
  const next = clamp(before * factor, 0.3, 3)
  if (next === before) return
  const wx = (px - pan.value.x) / before
  const wy = (py - pan.value.y) / before
  zoom.value = next
  pan.value = { x: px - wx * next, y: py - wy * next }
}

function actualSize(): void {
  zoom.value = 1
  pan.value = { x: 20, y: 16 }
}

function onWheel(event: WheelEvent): void {
  const vp = viewportRef.value
  if (vp === null) return
  const rect = vp.getBoundingClientRect()
  zoomAt(event.deltaY < 0 ? 1.12 : 1 / 1.12, event.clientX - rect.left, event.clientY - rect.top)
}

function onPointerDown(event: PointerEvent): void {
  const target = event.target as Element | null
  if (target !== null && target.closest('[data-interactive]') !== null) return
  if (event.button !== 0) return
  drag = { x: event.clientX, y: event.clientY, px: pan.value.x, py: pan.value.y }
  dragging.value = true
  const el = event.currentTarget as HTMLElement | null
  el?.setPointerCapture?.(event.pointerId)
}

function onPointerMove(event: PointerEvent): void {
  if (drag === null) return
  pan.value = { x: drag.px + event.clientX - drag.x, y: drag.py + event.clientY - drag.y }
}

function onPointerUp(event: PointerEvent): void {
  if (drag === null) return
  drag = null
  dragging.value = false
  const el = event.currentTarget as HTMLElement | null
  el?.releasePointerCapture?.(event.pointerId)
}

// ── 导出（先把浅色纸版本序列化下来，再弹保存框） ──
async function doExport(kind: 'svg' | 'png'): Promise<void> {
  const svg = svgRef.value
  if (svg === null || exporting.value) return
  exporting.value = true
  exportLight.value = true
  await nextTick()
  let markup = ''
  try {
    markup = schematicSvgMarkup(svg, layout.value.width, layout.value.height)
  } catch (err) {
    toastError(err, '生成导出文件')
    exportLight.value = false
    exporting.value = false
    return
  }
  exportLight.value = false
  exporting.value = false
  const base = `回路图-${props.doc.code || '未命名'}${props.doc.name ? `-${props.doc.name}` : ''}`
  try {
    if (kind === 'svg') {
      const path = await exportSchematicSvg(markup, base)
      if (path !== null) toastOk(`已导出 SVG 矢量图（可无损放大）：${path}`)
    } else {
      const res = await exportSchematicPng(markup, base, layout.value.width, layout.value.height)
      if (res !== null) toastOk(`已导出 PNG（${Math.round(res.bytes / 1024)} KB）：${res.path}`)
    }
  } catch (err) {
    toastError(err, kind === 'svg' ? '导出 SVG' : '导出 PNG')
  }
}

// ── 选中态与并接点 ──
function isSpliceSel(group: LayoutSpliceGroup): boolean {
  return props.selection?.kind === 'splice' && props.selection.id === group.id
}

onMounted(() => {
  syncTheme()
  themeObserver = new MutationObserver(syncTheme)
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
  void nextTick(fit)
})

onBeforeUnmount(() => {
  themeObserver?.disconnect()
})

watch(
  () => props.doc.connector,
  () => {
    void nextTick(fit)
  }
)
</script>

<template>
  <section class="schematic-canvas">
    <SchematicToolbar
      v-model:filters="filters"
      :zoom="zoom"
      :exporting="exporting"
      :issue-total="issueTotal"
      :filters-active="filtersActive"
      @zoom-in="zoomAt(1.15)"
      @zoom-out="zoomAt(1 / 1.15)"
      @fit="fit"
      @actual="actualSize"
      @export-svg="doExport('svg')"
      @export-png="doExport('png')"
      @clear="clearFilters"
    />
    <div
      ref="viewportRef"
      class="canvas-viewport"
      :class="{ dragging }"
      @wheel.prevent="onWheel"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointercancel="onPointerUp"
    >
      <div class="stage" :style="{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }">
        <svg
          ref="svgRef"
          class="schematic-svg"
          xmlns="http://www.w3.org/2000/svg"
          :width="layout.width"
          :height="layout.height"
          :viewBox="`0 0 ${layout.width} ${layout.height}`"
        >
          <rect
            class="canvas-bg"
            x="0"
            y="0"
            :width="layout.width"
            :height="layout.height"
            rx="12"
            :fill="p.paper"
            :stroke="p.border"
            stroke-width="1"
            @click="emit('select', null)"
          />

          <SchematicHeaderSvg :doc="doc" :p="p" :summary="summary" :width="W" />

          <SchematicWireRow
            v-for="r in layout.wireRows"
            :key="r.key"
            :row="r"
            :p="p"
            :width="W"
            :selected="selectedWireId === r.row.wire.id"
            :outline-ids="outlineIds"
            @select="(id) => emit('select', { kind: 'wire', id })"
            @drill="(id) => emit('drill', id)"
          />

          <!-- 并接点汇流：同一点的多根线汇到一根竖线 + 一枚圆点 -->
          <g
            v-for="g in layout.splices"
            :key="g.id"
            class="splice-group"
            data-interactive="1"
            style="cursor: pointer"
            @click.stop="emit('select', { kind: 'splice', id: g.id })"
          >
            <title>并接点 {{ g.label }} · {{ g.wires }} 路（点击查看全部分支）</title>
            <line
              v-if="g.yBottom > g.yTop"
              :x1="g.x"
              :y1="g.yTop"
              :x2="g.x"
              :y2="g.yBottom"
              :stroke="p.junction"
              stroke-width="2"
              stroke-linecap="round"
            />
            <circle v-if="isSpliceSel(g)" :cx="g.x" :cy="g.y" r="14" fill="none" :stroke="p.accent" stroke-width="2.5" />
            <circle class="junction" :cx="g.x" :cy="g.y" r="6.5" :fill="p.junction" :stroke="p.paper" stroke-width="2" />
            <text :x="g.x + 18" :y="g.y - 3" :fill="p.text" font-size="12" font-weight="700" :font-family="p.font">
              {{ g.label }} · {{ g.wires }} 路
            </text>
            <text :x="g.x + 18" :y="g.y + 12" :fill="p.muted" font-size="10" :font-family="p.font">
              点击查看 {{ g.branches.length }} 路分支
            </text>
          </g>

          <SchematicExtrasSvg
            :extras="layout.extras"
            :p="p"
            :width="W"
            :selected-pin="selectedPin"
            @select="(pin) => emit('select', { kind: 'pin', pin })"
          />

          <!-- 筛选后没有命中 -->
          <g v-if="layoutIsEmpty(layout)" pointer-events="none">
            <text :x="W / 2" :y="layout.height / 2 - 8" text-anchor="middle" :fill="p.muted" font-size="14" font-weight="600" :font-family="p.font">
              没有符合当前条件的导线或孔位
            </text>
            <text :x="W / 2" :y="layout.height / 2 + 14" text-anchor="middle" :fill="p.faint" font-size="11.5" :font-family="p.font">
              清空搜索或筛选条件后重试
            </text>
          </g>

          <!-- 这只接插件还没接线 -->
          <g v-if="hasRows" pointer-events="none">
            <text :x="W / 2" :y="layout.height / 2 - 8" text-anchor="middle" :fill="p.muted" font-size="14" font-weight="600" :font-family="p.font">
              这只接插件还没有接线
            </text>
            <text :x="W / 2" :y="layout.height / 2 + 14" text-anchor="middle" :fill="p.faint" font-size="11.5" :font-family="p.font">
              在导线表里补线后刷新，回路图会自动更新
            </text>
          </g>
        </svg>
      </div>
    </div>

    <div class="status-bar">
      <span>滚轮缩放 · 拖拽空白平移 · 点击导线 / 并接点 / 备用孔查看详情</span>
      <span class="status-stats">
        {{ doc.code }} · {{ summary.lines }} 根线 · {{ summary.errors }} 错误 / {{ summary.warns }} 警告
      </span>
    </div>
  </section>
</template>

<style scoped>
.schematic-canvas {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  height: 100%;
  background: var(--bg);
}
.canvas-viewport {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
  overflow: hidden;
  cursor: grab;
  background:
    radial-gradient(circle, color-mix(in srgb, var(--border) 55%, transparent) 1px, transparent 1px) 0 0 / 18px 18px,
    var(--bg);
  touch-action: none;
}
.canvas-viewport.dragging {
  cursor: grabbing;
}
.stage {
  position: absolute;
  left: 0;
  top: 0;
  transform-origin: 0 0;
  will-change: transform;
}
.schematic-svg {
  display: block;
  border-radius: 12px;
  box-shadow: 0 4px 18px var(--shadow);
  user-select: none;
}
.schematic-svg text {
  user-select: none;
}
.status-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 5px 12px;
  border-top: 1px solid var(--border);
  background: var(--toolbar-bg);
  color: var(--muted);
  font-size: 11px;
  flex-wrap: wrap;
}
.status-stats {
  font-family: var(--font-mono);
  white-space: nowrap;
}
</style>