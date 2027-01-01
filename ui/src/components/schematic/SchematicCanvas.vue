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
  fallbackIssues,
  layoutIsEmpty,
  schematicPalette,
  summarize,
  type SchematicFilters,
  type SchematicSelection
} from '../../ui/schematic'
import { SHEET, buildSchematicSheet } from '../../ui/schematicSheet'
import type { SchematicProjection } from '../../ui/schematicProjection'
import { exportSchematicPng, exportSchematicSvg, schematicSvgMarkup } from '../../ui/schematicExport'
import { clampWheelBurst, wheelZoomFactor } from '../../ui/wheelZoom'
import { usePinchZoom } from '../../composables/usePinchZoom'
import SchematicExtrasSvg from './SchematicExtrasSvg.vue'
import SchematicHeaderSvg from './SchematicHeaderSvg.vue'
import SchematicProjectionSvg from './SchematicProjectionSvg.vue'
import SchematicSheetTitleBlockSvg from './SchematicSheetTitleBlockSvg.vue'
import SchematicSpliceOverlaySvg from './SchematicSpliceOverlaySvg.vue'
import SchematicTerminalViewSvg from './SchematicTerminalViewSvg.vue'
import SchematicToolbar from './SchematicToolbar.vue'
import SchematicWireRow from './SchematicWireRow.vue'

const props = defineProps<{
  doc: SchematicDoc
  selection: SchematicSelection
  /** 画板全屏（平板端）。 */
  fullscreen?: boolean
  /** 第 5 阶段逻辑投影：孔位绑定标记 + 逻辑导线物理路径。 */
  projection?: SchematicProjection | null
}>()

const emit = defineEmits<{
  select: [sel: SchematicSelection]
  drill: [connectorId: string]
  'toggle-full': []
}>()

const filters = defineModel<SchematicFilters>('filters', { required: true })

const svgRef = ref<SVGSVGElement | null>(null)
const viewportRef = ref<HTMLDivElement | null>(null)
const worldLayer = ref<SVGGElement | null>(null)
const viewportSize = ref({ w: 980, h: 560 })
let resizeObserver: ResizeObserver | null = null

const W = SHEET.width
const dark = ref(false)
const exportLight = ref(false)
const exporting = ref(false)
let themeObserver: MutationObserver | null = null

const p = computed(() => schematicPalette(dark.value && !exportLight.value))
const sheet = computed(() => buildSchematicSheet(props.doc, filters.value, props.projection ?? null))
const layout = computed(() => sheet.value.layout)
const metrics = computed(() => sheet.value.metrics)
const worldHeight = computed(() => sheet.value.height)
const summary = computed(() => summarize(props.doc))
const issueTotal = computed(() => fallbackIssues(props.doc).length)
const outlineIds = computed(() => props.doc.outline.map((item) => item.id))
const filtersActive = computed(() => {
  const f = filters.value
  return f.query.trim() !== '' || f.issueOnly || f.kind !== ''
})
const selectedWireId = computed(() => (props.selection?.kind === 'wire' ? props.selection.id : ''))
const selectedPin = computed(() => (props.selection?.kind === 'pin' ? props.selection.pin : ''))
const selectedSpliceId = computed(() => (props.selection?.kind === 'splice' ? props.selection.id : ''))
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

function measureViewport(): { w: number; h: number } {
  const vp = viewportRef.value
  const w = vp !== null && vp.clientWidth > 0 ? vp.clientWidth : 980
  const h = vp !== null && vp.clientHeight > 0 ? vp.clientHeight : 560
  if (viewportSize.value.w !== w || viewportSize.value.h !== h) viewportSize.value = { w, h }
  return { w, h }
}

function fit(): void {
  const { w: cw, h: ch } = measureViewport()
  const h = worldHeight.value
  const z = clamp(Math.min((cw - 40) / W, (ch - 40) / h, 1.08), 0.3, 1.5)
  zoom.value = z
  pan.value = { x: Math.max(20, (cw - W * z) / 2), y: Math.max(14, (ch - h * z) / 2) }
}

/** 缩放到绝对值 next 并保持视口内点 (px, py) 下的图面不动。 */
function zoomTo(next: number, px: number, py: number): void {
  const before = zoom.value
  const z = clamp(next, 0.3, 3)
  if (z === before) return
  const wx = (px - pan.value.x) / before
  const wy = (py - pan.value.y) / before
  zoom.value = z
  pan.value = { x: px - wx * z, y: py - wy * z }
}

function zoomAt(factor: number, cx?: number, cy?: number): void {
  const { w: cw, h: ch } = measureViewport()
  const px = cx ?? cw / 2
  const py = cy ?? ch / 2
  zoomTo(zoom.value * factor, px, py)
}

function actualSize(): void {
  zoom.value = 1
  pan.value = { x: 20, y: 16 }
}

let wheelRaf = 0
let wheelPending: { factor: number; px: number; py: number } | null = null
function flushWheel(): void {
  wheelRaf = 0
  const pending = wheelPending
  wheelPending = null
  if (!pending) return
  zoomAt(clampWheelBurst(pending.factor), pending.px, pending.py)
}
function onWheel(event: WheelEvent): void {
  const vp = viewportRef.value
  if (vp === null) return
  const factor = wheelZoomFactor(event.deltaY, event.deltaMode)
  if (!Number.isFinite(factor) || factor === 1) return
  const rect = vp.getBoundingClientRect()
  const px = event.clientX - rect.left
  const py = event.clientY - rect.top
  if (wheelPending) {
    wheelPending.factor *= factor
    wheelPending.px = px
    wheelPending.py = py
  } else {
    wheelPending = { factor, px, py }
  }
  if (!wheelRaf) wheelRaf = requestAnimationFrame(flushWheel)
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

// 平板触摸：双指捏合缩放 / 平移（没有滚轮）
/** 直接写入视口：双指捏合期间由手势层直接改 DOM，松手后一次性同步到这里。 */
function setViewport(nextZoom: number, nextPan: { x: number; y: number }): void {
  zoom.value = clamp(nextZoom, 0.3, 3)
  pan.value = nextPan
}

usePinchZoom({
  target: () => viewportRef.value,
  enabled: () => !exporting.value,
  getZoom: () => zoom.value,
  getPan: () => pan.value,
  minZoom: 0.3,
  maxZoom: 3,
  zoomAtPoint: zoomTo,
  panBy: (dx, dy) => {
    pan.value = { x: pan.value.x + dx, y: pan.value.y + dy }
  },
  setViewport,
  previewEl: () => viewportRef.value?.querySelector('.world-layer') ?? null,
  onPinchStart: () => {
    drag = null
    dragging.value = false
  }
})

// ── 导出（先把浅色纸版本序列化下来，再弹保存框） ──
async function doExport(kind: 'svg' | 'png'): Promise<void> {
  const svg = svgRef.value
  if (svg === null || exporting.value) return
  exporting.value = true
  exportLight.value = true
  await nextTick()
  let markup = ''
  try {
    markup = schematicSvgMarkup(svg, W, worldHeight.value)
  } catch (err) {
    toastError(err, '生成导出文件')
    exportLight.value = false
    exporting.value = false
    return
  }
  exportLight.value = false
  exporting.value = false
  const base = `接线图-${props.doc.code || '未命名'}${props.doc.name ? `-${props.doc.name}` : ''}`
  try {
    if (kind === 'svg') {
      const path = await exportSchematicSvg(markup, base)
      if (path !== null) toastOk(`已导出 SVG 矢量图（可无损放大）：${path}`)
    } else {
      const res = await exportSchematicPng(markup, base, W, worldHeight.value)
      if (res !== null) toastOk(`已导出 PNG（${Math.round(res.bytes / 1024)} KB）：${res.path}`)
    }
  } catch (err) {
    toastError(err, kind === 'svg' ? '导出 SVG' : '导出 PNG')
  }
}

// 画面始终是「视口大小 viewBox + SVG 内世界层平移缩放」：
// 放大时 SVG 引擎按屏幕像素重新矢量绘制，文字和线条不会糊；导出时再切回完整世界尺寸。
// 世界层 transform 用独立 watch 直接写 DOM，不绑在模板里：缩放拖动时不再让整棵接线图 VNode 重渲染。
const svgSize = computed(() =>
  exporting.value ? { w: W, h: worldHeight.value } : viewportSize.value
)
function applyWorldTransform(): void {
  const el = worldLayer.value
  if (el === null) return
  if (exporting.value) {
    el.removeAttribute('transform')
    return
  }
  el.setAttribute('transform', `translate(${pan.value.x} ${pan.value.y}) scale(${zoom.value})`)
}
watch([zoom, pan, exporting, worldLayer], applyWorldTransform, { immediate: true, flush: 'post' })
const viewportBox = { zoom }

// ── 选中定位：搜索/检查器选中一行后，若它不在视口里就把画布平移过去 ──
function selectionY(): number | null {
  const sel = props.selection
  if (sel === null) return null
  const lay = layout.value
  if (sel.kind === 'wire') return lay.wireRows.find((r) => r.row.wire.id === sel.id)?.y ?? null
  if (sel.kind === 'pin') return lay.extras.find((r) => r.pin.no === sel.pin)?.y ?? null
  if (sel.kind === 'splice') return lay.splices.find((g) => g.id === sel.id)?.y ?? null
  if (sel.kind === 'issue') {
    const hit = fallbackIssues(props.doc).find((issue) => issue.id === sel.id)
    if (hit?.targetKind === 'wire') return lay.wireRows.find((r) => r.row.wire.id === hit.target)?.y ?? null
    if (hit?.targetKind === 'pin') return lay.extras.find((r) => r.pin.no === hit.target)?.y ?? null
  }
  return null
}

function revealSelection(): void {
  const vp = viewportRef.value
  const y = selectionY()
  if (vp === null || y === null) return
  const cw = vp.clientWidth
  const ch = vp.clientHeight
  if (cw <= 0 || ch <= 0) return
  const z = zoom.value
  const top = (0 - pan.value.y) / z
  const bottom = (ch - pan.value.y) / z
  // 行高 40，上下各留半行 + 一点呼吸距离
  const pad = 38 / z
  if (y < top + pad || y > bottom - pad) {
    pan.value = { ...pan.value, y: ch / 2 - y * z }
  }
  const sx1 = pan.value.x
  const sx2 = pan.value.x + W * z
  if (sx2 < 80 || sx1 > cw - 80) {
    pan.value = { ...pan.value, x: (cw - W * z) / 2 }
  }
}

// ── 键盘快捷键：+ / - 缩放、0 适应、1 原始大小、方向键平移、Esc 取消选中 ──
function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (el === null) return false
  const tag = el.tagName
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable
}

function nudgePan(dx: number, dy: number): void {
  const vp = viewportRef.value
  const step = vp !== null && vp.clientWidth > 0 ? Math.max(32, Math.round(vp.clientWidth * 0.08)) : 48
  pan.value = { x: pan.value.x + dx * step, y: pan.value.y + dy * step }
}

function onKeydown(event: KeyboardEvent): void {
  if (event.ctrlKey || event.metaKey || event.altKey) return
  if (isTyping(event.target)) return
  if (event.key === '+' || event.key === '=') {
    event.preventDefault()
    zoomAt(1.15)
  } else if (event.key === '-' || event.key === '_') {
    event.preventDefault()
    zoomAt(1 / 1.15)
  } else if (event.key === '0') {
    event.preventDefault()
    fit()
  } else if (event.key === '1') {
    event.preventDefault()
    actualSize()
  } else if (event.key === 'Escape') {
    if (props.selection !== null) emit('select', null)
  } else if (event.key === 'ArrowLeft') {
    event.preventDefault()
    nudgePan(1, 0)
  } else if (event.key === 'ArrowRight') {
    event.preventDefault()
    nudgePan(-1, 0)
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    nudgePan(0, 1)
  } else if (event.key === 'ArrowDown') {
    event.preventDefault()
    nudgePan(0, -1)
  }
}

onMounted(() => {
  syncTheme()
  themeObserver = new MutationObserver(syncTheme)
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
  window.addEventListener('keydown', onKeydown)
  if (typeof ResizeObserver !== 'undefined') {
    resizeObserver = new ResizeObserver(() => {
      measureViewport()
    })
    if (viewportRef.value !== null) resizeObserver.observe(viewportRef.value)
  }
  void nextTick(fit)
})

onBeforeUnmount(() => {
  themeObserver?.disconnect()
  resizeObserver?.disconnect()
  window.removeEventListener('keydown', onKeydown)
  if (wheelRaf) {
    cancelAnimationFrame(wheelRaf)
    wheelRaf = 0
    wheelPending = null
  }
})

watch(
  () => props.selection,
  () => {
    void nextTick(revealSelection)
  }
)

watch(
  () => props.doc.connector,
  () => {
    void nextTick(() => {
      fit()
      revealSelection()
    })
  }
)

// 逻辑投影数据异步到达（卡片数从 0 变有）时，重新适应整张纸，避免投影区落在视口外。
watch(
  () => sheet.value.projection?.cards.length ?? 0,
  (next, prev) => {
    if (next !== prev) void nextTick(fit)
  }
)
</script>

<template>
  <section class="schematic-canvas">
    <SchematicToolbar
      v-model:filters="filters"
      :zoom-box="viewportBox"
      :exporting="exporting"
      :issue-total="issueTotal"
      :filters-active="filtersActive"
      :fullscreen="Boolean(fullscreen)"
      @zoom-in="zoomAt(1.15)"
      @zoom-out="zoomAt(1 / 1.15)"
      @fit="fit"
      @actual="actualSize"
      @export-svg="doExport('svg')"
      @export-png="doExport('png')"
      @clear="clearFilters"
      @toggle-full="emit('toggle-full')"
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
      <svg
        ref="svgRef"
        class="schematic-svg"
        xmlns="http://www.w3.org/2000/svg"
        :width="svgSize.w"
        :height="svgSize.h"
        :viewBox="`0 0 ${svgSize.w} ${svgSize.h}`"
        preserveAspectRatio="xMinYMin meet"
      >
        <g ref="worldLayer" class="world-layer">
          <rect
            class="canvas-bg"
            x="0"
            y="0"
            :width="W"
            :height="worldHeight"
            rx="8"
            :fill="p.paper"
            :stroke="p.border"
            stroke-width="1"
            @click="emit('select', null)"
          />
          <rect
            class="sheet-frame"
            x="16"
            y="16"
            :width="W - 32"
            :height="worldHeight - 32"
            fill="none"
            :stroke="p.borderStrong"
            stroke-width="1.2"
            pointer-events="none"
          />

          <SchematicHeaderSvg :doc="doc" :p="p" :summary="summary" :width="W" />

          <SchematicTerminalViewSvg
            :doc="doc"
            :p="p"
            :metrics="metrics"
            :selected-wire-id="selectedWireId"
            :selected-pin="selectedPin"
            :marks="projection?.pins"
            @select="(sel) => emit('select', sel)"
          />

          <!-- 接线表头 -->
          <g class="table-head" pointer-events="none">
            <rect
              x="34"
              :y="metrics.tableHeadY"
              width="932"
              :height="26"
              :fill="p.panelAlt"
              :stroke="p.border"
              stroke-width="0.8"
            />
            <line
              x1="306"
              :y1="metrics.tableHeadY"
              x2="306"
              :y2="metrics.tableHeadY + 26"
              :stroke="p.border"
              stroke-width="0.8"
            />
            <line
              x1="650"
              :y1="metrics.tableHeadY"
              x2="650"
              :y2="metrics.tableHeadY + 26"
              :stroke="p.border"
              stroke-width="0.8"
            />
            <text x="46" :y="metrics.tableHeadY + 16.5" :fill="p.muted" font-size="9.5" font-weight="600" :font-family="p.font">
              孔位 / 信号
            </text>
            <text x="318" :y="metrics.tableHeadY + 16.5" :fill="p.muted" font-size="9.5" font-weight="600" :font-family="p.font">
              导线 / 线号
            </text>
            <text x="666" :y="metrics.tableHeadY + 16.5" :fill="p.muted" font-size="9.5" font-weight="600" :font-family="p.font">
              对端 / 并接点
            </text>
          </g>

          <SchematicWireRow
            v-for="r in layout.wireRows"
            :key="r.key"
            :row="r"
            :p="p"
            :width="W"
            :selected="selectedWireId === r.row.wire.id"
            :outline-ids="outlineIds"
            :pin-mark="projection?.pins[r.row.near.no]"
            @select="(id) => emit('select', { kind: 'wire', id })"
            @drill="(id) => emit('drill', id)"
          />

          <!-- 并接点汇流：同组导线汇到竖线与圆点，右列挂可点击的分支卡 -->
          <SchematicSpliceOverlaySvg
            :groups="layout.splices"
            :p="p"
            :selected-id="selectedSpliceId"
            @select="(id) => emit('select', { kind: 'splice', id })"
          />

          <SchematicExtrasSvg
            :extras="layout.extras"
            :p="p"
            :width="W"
            :selected-pin="selectedPin"
            :marks="projection?.pins"
            @select="(pin) => emit('select', { kind: 'pin', pin })"
          />

          <SchematicProjectionSvg
            v-if="sheet.projection"
            :layout="sheet.projection"
            :p="p"
          />

          <!-- 筛选后没有命中 -->
          <g v-if="layoutIsEmpty(layout)" pointer-events="none">
            <text :x="W / 2" :y="sheet.bodyEmptyY - 8" text-anchor="middle" :fill="p.muted" font-size="13" font-weight="600" :font-family="p.font">
              没有符合当前条件的导线或孔位
            </text>
            <text :x="W / 2" :y="sheet.bodyEmptyY + 12" text-anchor="middle" :fill="p.faint" font-size="10.5" :font-family="p.font">
              清空搜索或筛选条件后重试
            </text>
          </g>

          <!-- 这只接插件还没接线 -->
          <g v-if="hasRows" pointer-events="none">
            <text :x="W / 2" :y="sheet.bodyEmptyY - 8" text-anchor="middle" :fill="p.muted" font-size="13" font-weight="600" :font-family="p.font">
              这只接插件还没有接线
            </text>
            <text :x="W / 2" :y="sheet.bodyEmptyY + 12" text-anchor="middle" :fill="p.faint" font-size="10.5" :font-family="p.font">
              在「导线」模块补线后刷新，接线图会自动更新
            </text>
          </g>

          <SchematicSheetTitleBlockSvg
            :doc="doc"
            :p="p"
            :summary="summary"
            :width="W"
            :title-top="sheet.titleTop"
          />
        </g>
      </svg>
    </div>

    <div class="status-bar">
      <span>滚轮缩放 · 拖拽空白平移 · 点击端子孔位 / 导线 / 并接点 / 备用孔查看详情</span>
      <span class="status-stats">
        {{ doc.code }} · {{ summary.lines }} 根线 · {{ summary.errors }} 错误 / {{ summary.warns }} 警告
      </span>
    </div>
  </section>
</template>

<style scoped>
.schematic-canvas {
  position: relative;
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
.schematic-svg {
  position: absolute;
  inset: 0;
  display: block;
  width: 100%;
  height: 100%;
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
  font-size: var(--font-size-xs);
  flex-wrap: wrap;
}
.status-stats {
  font-family: var(--font-mono);
  white-space: nowrap;
}
/* 安卓平板：底部操作条已悬浮，状态栏文案不占画布高度 */
html.is-android .status-bar {
  display: none;
}
</style>