<script setup lang="ts">
/**
 * 功能分页原理图（只读）：网表 → 分页规划 → SVG。
 *
 * 版式采用「沉浸画布」：左侧窄轨分页、顶部悬浮工具条、右侧本页网络面板、
 * 底部缩略图胶片、左下角图例。页面 / 卡片 / 坐标仍全部由 `planFunctionalPages`
 * 纯函数算好；本组件负责显示、高亮、跳页、缩放与导出。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import type { DrawingMeta } from '../../ui/drawingSheet'
import type { NetKind, ElectricalModel } from '../../ui/electricalModel'
import { exportSchematicPng, exportSchematicSvg, schematicSvgMarkup, withDrawingFrame } from '../../ui/schematicExport'
import {
  FUNC_PAGE_WIDTH,
  planFunctionalPages,
  type FunctionalRow
} from '../../ui/schematicPagePlanner'
import { schematicPalette } from '../../ui/schematicStyle'
import { toastError, toastOk } from '../../ui/feedback'
import { isAndroidClient } from '../../ui/platform'
import { usePinchZoom } from '../../composables/usePinchZoom'
import HigIcon from '../common/HigIcon.vue'
import DrawerPinButton from '../common/DrawerPinButton.vue'
import FunctionalPagePaper from './FunctionalPagePaper.vue'
import FunctionalPageThumb from './FunctionalPageThumb.vue'

const props = defineProps<{
  model: ElectricalModel
  meta: DrawingMeta
}>()

const dark = ref(false)
let themeObserver: MutationObserver | null = null
let resizeObserver: ResizeObserver | null = null

function syncTheme(): void {
  dark.value = document.documentElement.dataset.theme === 'dark'
}

function short(text: string, max: number): string {
  return text.length > max ? `${text.slice(0, Math.max(1, max - 1))}…` : text
}

const plan = computed(() => planFunctionalPages(props.model))
const pageIndex = ref(0)
const activeNet = ref('')
const exporting = ref('')
/** 安卓平板底部 Dock 的「导出」浮层开关（导出 SVG / 导出 PNG 收进右下角）。 */
const exportOpen = ref(false)
const page = computed(() => plan.value.pages[pageIndex.value] ?? null)
const paperRef = ref<InstanceType<typeof FunctionalPagePaper> | null>(null)
const scroller = ref<HTMLElement | null>(null)
const paperCol = ref<HTMLElement | null>(null)
const svgEl = computed<SVGSVGElement | null>(() => paperRef.value?.svgEl ?? null)

/** 安卓平板：画布不是滚动容器，而是「固定自然尺寸纸面 + 平移/缩放变换」，双指捏合直接改视口。 */
const MIN_TOUCH_SCALE = 0.35
const MAX_TOUCH_SCALE = 3
/** 纸面顶部起点：让出顶部工具条（至 104）与图例（116–128）。 */
const PAPER_TOP = 148
const pan = ref({ x: 0, y: 0 })
const dragging = ref(false)
let drag: { id: number; x: number; y: number; px: number; py: number; moved: boolean } | null = null
let suppressClick = false

/** 屏幕跟随界面主题切换浅/深纸；导出时固定浅色纸（与图纸导出口径一致）。 */
const p = computed(() => schematicPalette(dark.value && !exporting.value))
const palSignal = computed(() => (p.value.dark ? p.value.accent : '#1d4ed8'))

// ---------- 缩放：适应画布 / 手动档位 ----------
const ZOOM_STEPS = [0.45, 0.5, 0.6, 0.7, 0.8, 0.9, 1, 1.1, 1.25, 1.4, 1.6, 2, 2.4, 2.8]
const zoomMode = ref<'fit' | number>('fit')
const viewportWidth = ref(0)
/** 安卓平板（方案 B）：画布优先，本页网络默认收起，点右上角按钮再从右侧抽屉展开。 */
const android = isAndroidClient()
const panelOpen = ref(!android)
/** 安卓平板：本页网络抽屉置顶后点画布 / 遮罩不自动收起。 */
const panelPinned = ref(false)

function togglePanel(): void {
  if (panelOpen.value) {
    closePanel(true)
    return
  }
  panelOpen.value = true
  panelPinned.value = false
}

function closePanel(force = false): void {
  if (!force && panelPinned.value) return
  panelOpen.value = false
  panelPinned.value = false
}

const fitScale = computed(() => {
  const width = viewportWidth.value || 1000
  // 安卓平板：纸面在画布区水平居中（左右对称留出页签轨的安全边距，不再为右侧面板硬留 390）
  const sides = android ? 82 * 2 : 34 + (panelOpen.value ? 304 : 34)
  const avail = Math.max(320, width - sides)
  const fitWidth = android ? Math.min(820, avail) : avail
  return Math.min(1, Math.max(0.45, fitWidth / FUNC_PAGE_WIDTH))
})
const scale = computed(() => (zoomMode.value === 'fit' ? fitScale.value : zoomMode.value))
const paperWidth = computed(() => Math.round(FUNC_PAGE_WIDTH * scale.value))
const zoomLabel = computed(() => `${zoomMode.value === 'fit' ? '适应 ' : ''}${Math.round(scale.value * 100)}%`)

/** 平移边界：纸面最少留 96px 在视口里，免得一把拖飞找不回来。 */
function clampPan(pos: { x: number; y: number }): { x: number; y: number } {
  const el = scroller.value
  if (!android || !el) return pos
  const w = el.clientWidth
  const h = el.clientHeight
  const pw = FUNC_PAGE_WIDTH * scale.value
  const ph = (page.value?.height ?? 800) * scale.value
  const margin = 96
  return {
    x: Math.min(w - margin, Math.max(margin - pw, pos.x)),
    y: Math.min(h - margin, Math.max(margin - ph, pos.y))
  }
}

function centerPaper(): void {
  if (!android) return
  const el = scroller.value
  const width = el?.clientWidth || viewportWidth.value || 1000
  const k = scale.value
  pan.value = clampPan({
    x: Math.round((width - FUNC_PAGE_WIDTH * k) / 2),
    y: PAPER_TOP
  })
}

/** 缩放锚点：点 (px, py) 下的纸面内容保持不动。桌面端仍交给外层滚动容器按宽度布局。 */
function zoomTo(next: number, px?: number, py?: number): void {
  if (!android) {
    zoomMode.value = next
    return
  }
  const el = scroller.value
  const before = scale.value
  const z = Math.min(MAX_TOUCH_SCALE, Math.max(MIN_TOUCH_SCALE, next))
  if (Math.abs(z - before) < 1e-4) return
  const width = el?.clientWidth || viewportWidth.value || 1000
  const height = el?.clientHeight || 800
  const cx = px ?? width / 2
  const cy = py ?? height / 2
  const wx = (cx - pan.value.x) / before
  const wy = (cy - pan.value.y) / before
  zoomMode.value = z
  pan.value = clampPan({ x: cx - wx * z, y: cy - wy * z })
}

function zoomIn(): void {
  const next = ZOOM_STEPS.find((v) => v > scale.value + 0.01)
  if (next !== undefined) zoomTo(next)
}

function zoomOut(): void {
  const prev = [...ZOOM_STEPS].reverse().find((v) => v < scale.value - 0.01)
  if (prev !== undefined) zoomTo(prev)
}

function zoomFit(): void {
  zoomMode.value = 'fit'
  centerPaper()
}

// ── 安卓触摸：单指平移 + 双指捏合缩放（没有滚轮） ──
function onScrollerDown(event: PointerEvent): void {
  if (!android || event.pointerType !== 'touch' || !event.isPrimary) return
  drag = {
    id: event.pointerId,
    x: event.clientX,
    y: event.clientY,
    px: pan.value.x,
    py: pan.value.y,
    moved: false
  }
  suppressClick = false
}

function onScrollerMove(event: PointerEvent): void {
  if (drag === null || drag.id !== event.pointerId) return
  const dx = event.clientX - drag.x
  const dy = event.clientY - drag.y
  if (!drag.moved && Math.hypot(dx, dy) < 4) return
  drag.moved = true
  dragging.value = true
  pan.value = clampPan({ x: drag.px + dx, y: drag.py + dy })
}

function onScrollerUp(event: PointerEvent): void {
  if (drag === null || drag.id !== event.pointerId) return
  if (drag.moved) {
    // 拖动结束后的那一下 click 不能当成点网络标号
    suppressClick = true
    window.setTimeout(() => {
      suppressClick = false
    }, 0)
  }
  drag = null
  dragging.value = false
}

function onScrollerClickCapture(event: MouseEvent): void {
  if (!suppressClick) return
  suppressClick = false
  event.stopPropagation()
  event.preventDefault()
}

usePinchZoom({
  target: () => scroller.value,
  enabled: () => android && !exporting.value && !!page.value,
  getZoom: () => scale.value,
  getPan: () => pan.value,
  minZoom: MIN_TOUCH_SCALE,
  maxZoom: MAX_TOUCH_SCALE,
  zoomAtPoint: (next, px, py) => zoomTo(next, px, py),
  panBy: (dx, dy) => {
    pan.value = clampPan({ x: pan.value.x + dx, y: pan.value.y + dy })
  },
  setViewport: (nextZoom, nextPan) => {
    zoomMode.value = Math.min(MAX_TOUCH_SCALE, Math.max(MIN_TOUCH_SCALE, nextZoom))
    pan.value = clampPan(nextPan)
  },
  previewEl: () => paperCol.value,
  previewStyle: true,
  onPinchStart: () => {
    drag = null
    dragging.value = false
  }
})

const paperColStyle = computed(() =>
  android
    ? { transform: `translate(${pan.value.x}px, ${pan.value.y}px) scale(${scale.value})` }
    : undefined
)

function measure(): void {
  if (!scroller.value) return
  const width = scroller.value.clientWidth
  const changed = width !== viewportWidth.value
  viewportWidth.value = width
  if (android && (changed || zoomMode.value === 'fit')) {
    if (zoomMode.value === 'fit') centerPaper()
  }
}

onMounted(() => {
  syncTheme()
  themeObserver = new MutationObserver(syncTheme)
  themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
  measure()
  void nextTick(measure)
  if (typeof ResizeObserver !== 'undefined') {
    resizeObserver = new ResizeObserver(measure)
    if (scroller.value) resizeObserver.observe(scroller.value)
  }
})

onBeforeUnmount(() => {
  themeObserver?.disconnect()
  themeObserver = null
  resizeObserver?.disconnect()
  resizeObserver = null
})

watch(
  () => props.model,
  () => {
    pageIndex.value = 0
    activeNet.value = ''
    resetScroll()
  }
)

function resetScroll(): void {
  if (android) {
    // 安卓用变换视口：换页后把纸面重新对齐到顶部居中，缩放档位保留
    void nextTick(centerPaper)
    return
  }
  void nextTick(() => {
    if (!scroller.value) return
    scroller.value.scrollTop = 0
    scroller.value.scrollLeft = 0
  })
}

function goPage(index: number): void {
  if (index < 0 || index >= plan.value.pages.length) return
  pageIndex.value = index
  activeNet.value = ''
  resetScroll()
}

function goPageNo(no: number): void {
  const idx = plan.value.pages.findIndex((item) => item.pageNo === no)
  if (idx >= 0) goPage(idx)
}

function goRef(ref: string): void {
  const no = Number(ref.replace(/^P/, ''))
  if (Number.isFinite(no)) goPageNo(no)
}

function toggleNet(netId: string): void {
  if (!netId) return
  activeNet.value = activeNet.value === netId ? '' : netId
}

// ---------- 网络与连接点 ----------
interface NetEndpoint {
  pageNo: number
  pageTitle: string
  symbolTitle: string
  row: FunctionalRow
}

const endpointsByNet = computed(() => {
  const map = new Map<string, NetEndpoint[]>()
  for (const item of plan.value.pages) {
    for (const symbol of item.symbols) {
      for (const row of symbol.rows) {
        if (!row.netId) continue
        const list = map.get(row.netId) ?? []
        list.push({ pageNo: item.pageNo, pageTitle: item.title, symbolTitle: symbol.title, row })
        map.set(row.netId, list)
      }
    }
  }
  return map
})

const currentNets = computed(() => {
  const map = new Map<string, { id: string; label: string; kind: NetKind; wires: string[] }>()
  for (const symbol of page.value?.symbols ?? []) {
    for (const row of symbol.rows) {
      if (!row.netId || map.has(row.netId)) continue
      map.set(row.netId, {
        id: row.netId,
        label: row.netLabel || row.netId,
        kind: row.netKind || 'signal',
        wires: row.wires
      })
    }
  }
  return [...map.values()]
})

const activeInfo = computed(() => {
  const id = activeNet.value
  if (!id) return null
  const endpoints = endpointsByNet.value.get(id) ?? []
  const first = endpoints[0]
  const onPage = page.value?.symbols.flatMap((symbol) => symbol.rows).find((row) => row.netId === id)
  const label = onPage?.netLabel || first?.row.netLabel || id
  const kind: NetKind = onPage?.netKind || first?.row.netKind || 'signal'
  const wires = [...new Set(endpoints.flatMap((item) => item.row.wires))]
  const pageCount = new Set(endpoints.map((item) => item.pageNo)).size
  return { id, label, kind, wires, endpoints, pageCount }
})

function netCount(netId: string): number {
  return endpointsByNet.value.get(netId)?.length ?? 0
}

function isCurrentPage(no: number): boolean {
  return page.value?.pageNo === no
}

/** 从网络面板点连接点：跳到那一页并保留该网络高亮。 */
function goEndpoint(no: number, netId: string): void {
  const idx = plan.value.pages.findIndex((item) => item.pageNo === no)
  if (idx < 0) return
  pageIndex.value = idx
  activeNet.value = netId
  resetScroll()
}

function netTone(): { power: string; ground: string; signal: string } {
  const pal = p.value
  return {
    power: pal.warn,
    ground: pal.ok,
    signal: pal.dark ? pal.accent : '#1d4ed8'
  }
}

function netColor(kind: string): string {
  const tone = netTone()
  if (kind === 'power') return tone.power
  if (kind === 'ground') return tone.ground
  return tone.signal
}

function netBg(kind: string): string {
  const pal = p.value
  if (kind === 'power') return pal.warnSoft
  if (kind === 'ground') return pal.dark ? `color-mix(in srgb, ${pal.ok} 18%, transparent)` : '#dcfce7'
  return pal.dark ? pal.accentSoft : '#e0e7ff'
}

function pageTone(kind: string): string {
  if (kind === 'power') return p.value.warn
  if (kind === 'ground') return p.value.ok
  if (kind === 'connector') return p.value.junction
  if (kind === 'logical') return p.value.dark ? '#c4b5fd' : '#7c3aed'
  return p.value.accent
}

function netKindText(kind: string): string {
  if (kind === 'power') return '电源'
  if (kind === 'ground') return '搭铁'
  return '信号'
}

function pageKindText(kind: string): string {
  if (kind === 'power') return '电源'
  if (kind === 'ground') return '搭铁'
  if (kind === 'connector') return '针脚表'
  if (kind === 'logical') return '显式导线'
  return '信号'
}

/** 导出：固定浅色纸 + 拼正式图框，文件名带当前页号与页名。 */
function pageMeta(): DrawingMeta {
  const current = page.value
  return {
    ...props.meta,
    title: `${props.meta.title} · ${current?.title ?? ''}`,
    page: current?.pageNo ?? 1,
    pages: plan.value.total
  }
}

function exportName(ext: string): string {
  const raw = `${props.model.harnessCode}-P${page.value?.pageNo ?? 1}-${page.value?.title ?? '原理图'}`
  return `${raw.replace(/[\\/:*?"<>|]/g, '_')}.${ext}`
}

async function exportSvg(): Promise<void> {
  if (!page.value || !svgEl.value || exporting.value) return
  exporting.value = 'svg'
  try {
    await nextTick()
    const svg = svgEl.value
    if (!svg) return
    const raw = schematicSvgMarkup(svg, page.value.width, page.value.height)
    const framed = withDrawingFrame(raw, page.value.width, page.value.height, pageMeta())
    const path = await exportSchematicSvg(framed.markup, exportName('svg'))
    if (path) toastOk(`已导出 ${path}`)
  } catch (error) {
    toastError(error, '导出功能原理图 SVG 失败')
  } finally {
    exporting.value = ''
  }
}

async function exportPng(): Promise<void> {
  if (!page.value || !svgEl.value || exporting.value) return
  exporting.value = 'png'
  try {
    await nextTick()
    const svg = svgEl.value
    if (!svg) return
    const raw = schematicSvgMarkup(svg, page.value.width, page.value.height)
    const framed = withDrawingFrame(raw, page.value.width, page.value.height, pageMeta())
    const res = await exportSchematicPng(framed.markup, exportName('png'), framed.width, framed.height)
    if (res) toastOk(`已导出 ${res.path}`)
  } catch (error) {
    toastError(error, '导出功能原理图 PNG 失败')
  } finally {
    exporting.value = ''
  }
}
</script>

<template>
  <div class="func-view">
    <!-- 左侧窄轨：按类别分组的页按钮 -->
    <nav class="fn-rail" aria-label="功能原理图分页">
      <span class="fn-rail-cap">图册</span>
      <template v-for="(item, idx) in plan.pages" :key="item.id">
        <span v-if="idx > 0 && item.kind !== plan.pages[idx - 1].kind" class="fn-rail-sep" />
        <button
          type="button"
          class="fn-rail-page"
          role="tab"
          :aria-selected="idx === pageIndex"
          :aria-label="`第 ${item.pageNo} 页 ${item.title}`"
          :class="{ active: idx === pageIndex }"
          :title="`P${item.pageNo} · ${item.title}（${pageKindText(item.kind)}）`"
          @click="goPage(idx)"
        >
          <span class="fn-rail-no mono">P{{ item.pageNo }}</span>
          <i class="fn-rail-dot" :style="{ background: pageTone(item.kind) }" />
        </button>
      </template>
      <span v-if="plan.pages.length === 0" class="fn-rail-empty">—</span>
    </nav>

    <main class="fn-main" :class="{ 'with-panel': panelOpen }">
      <!-- 顶部悬浮工具条 -->
      <header class="fn-top">
        <button
          type="button"
          class="fn-icon-btn"
          :disabled="pageIndex <= 0"
          title="上一页"
          aria-label="上一页"
          @click="goPage(pageIndex - 1)"
        >
          <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M10 3 5 8l5 5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>
        </button>
        <span class="fn-pageno mono">P{{ page?.pageNo ?? 1 }} / {{ plan.total }}</span>
        <div class="fn-title">
          <b>{{ page?.title || '暂无页面' }}</b>
          <small>{{ page?.subtitle || '补接插件孔位和导线后自动生成' }}</small>
        </div>
        <button
          type="button"
          class="fn-icon-btn"
          :disabled="pageIndex >= plan.pages.length - 1"
          title="下一页"
          aria-label="下一页"
          @click="goPage(pageIndex + 1)"
        >
          <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="m6 3 5 5-5 5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>
        </button>

        <span class="fn-top-sep" />

        <div class="fn-zoom" role="group" aria-label="缩放">
          <button type="button" class="fn-icon-btn" title="缩小" aria-label="缩小" @click="zoomOut">−</button>
          <button type="button" class="fn-zoom-label mono" title="适应窗口" @click="zoomFit">{{ zoomLabel }}</button>
          <button type="button" class="fn-icon-btn" title="放大" aria-label="放大" @click="zoomIn">+</button>
        </div>

        <span class="fn-top-sep" />

        <button type="button" class="fn-btn" :disabled="!page || !!exporting" @click="exportSvg">
          {{ exporting === 'svg' ? '导出中…' : '导出 SVG' }}
        </button>
        <button type="button" class="fn-btn" :disabled="!page || !!exporting" @click="exportPng">
          {{ exporting === 'png' ? '导出中…' : '导出 PNG' }}
        </button>
      </header>

      <!-- 网络面板开关 -->
      <button
        type="button"
        class="fn-toggle"
        :class="{ open: panelOpen }"
        :aria-expanded="panelOpen"
        :title="panelOpen ? '收起网络面板' : '展开网络面板'"
        @click="togglePanel"
      >
        <svg viewBox="0 0 16 16" width="13" height="13" aria-hidden="true"><rect x="1.8" y="2.8" width="12.4" height="10.4" rx="2" fill="none" stroke="currentColor" stroke-width="1.3"/><line x1="10" y1="3" x2="10" y2="13" stroke="currentColor" stroke-width="1.3"/></svg>
        <span>本页网络</span>
        <b class="mono">{{ currentNets.length }}</b>
        <svg class="fn-toggle-caret" viewBox="0 0 16 16" width="12" height="12" aria-hidden="true"><path d="m4 6 4 4 4-4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>
      </button>

      <!-- 面板收起时保留高亮提示与清除入口 -->
      <div v-if="!panelOpen && activeInfo" class="fn-active-badge">
        <i class="fn-dot" :style="{ background: netColor(activeInfo.kind) }" />
        <span>高亮 <b class="mono">{{ activeInfo.label }}</b></span>
        <button type="button" @click="activeNet = ''">清除</button>
      </div>

      <!-- 可滚动画布（桌面滚动；安卓为平移/缩放画布） -->
      <div
        ref="scroller"
        class="fn-scroll"
        :class="{ 'with-panel': panelOpen, dragging }"
        @pointerdown="onScrollerDown"
        @pointermove="onScrollerMove"
        @pointerup="onScrollerUp"
        @pointercancel="onScrollerUp"
        @click.capture="onScrollerClickCapture"
      >
        <div class="fn-scroll-inner">
          <!-- 安卓平板：图例跟着纸面走（Demo 里在纸面内部上方），不再独立浮条压在画布上 -->
          <div v-if="android" class="fn-legend" aria-label="图例">
            <div class="fn-legend-items">
              <span><i class="fn-dot" :style="{ background: p.warn }" />电源</span>
              <span><i class="fn-dot" :style="{ background: p.ok }" />搭铁</span>
              <span><i class="fn-dot" :style="{ background: palSignal }" />信号</span>
            </div>
            <span class="fn-legend-tip">点标号高亮 · →Pn 跳页</span>
          </div>
          <template v-if="page">
            <div ref="paperCol" class="fn-paper-col" :style="paperColStyle">
              <div class="fn-paper" :style="{ width: `${android ? FUNC_PAGE_WIDTH : paperWidth}px` }">
                <FunctionalPagePaper
                  ref="paperRef"
                  :page="page"
                  :palette="p"
                  :active-net="activeNet"
                  :total="plan.total"
                  :harness-code="model.harnessCode"
                  :harness-name="model.harnessName"
                  @toggle-net="toggleNet"
                  @go-ref="goRef"
                />
              </div>
              <p v-if="page.symbols.length === 0" class="empty-page">这一页暂时没有符号，补充导线或孔位后会自动生成。</p>
            </div>
          </template>
          <p v-else class="empty-page fn-empty-canvas">暂时没有可生成的功能原理图数据：先补接插件孔位和导线。</p>
        </div>
      </div>

      <!-- 安卓平板：网络面板为浮层抽屉，带遮罩，点空白处收起 -->
      <div v-if="android && panelOpen && !panelPinned" class="fn-scrim" @click="closePanel()"></div>
      <!-- 右侧本页网络面板 -->
      <aside v-if="panelOpen" class="fn-panel" aria-label="本页网络">
        <div class="fn-panel-head">
          <div>
            <b>本页网络</b>
            <small>{{ page?.title || '—' }} · {{ currentNets.length }} 个</small>
          </div>
          <div v-if="android || activeNet" class="fn-panel-actions">
            <button v-if="activeNet" type="button" class="fn-clear" @click="activeNet = ''">清除高亮</button>
            <DrawerPinButton
              v-if="android"
              :pinned="panelPinned"
              @toggle="panelPinned = !panelPinned"
            />
            <button v-if="android" type="button" class="fn-panel-close" title="关闭网络面板" aria-label="关闭网络面板" @click="closePanel(true)">
              <HigIcon name="close" :size="20" />
            </button>
          </div>
        </div>

        <div class="fn-net-list">
          <button
            v-for="net in currentNets"
            :key="net.id"
            type="button"
            class="fn-net-item"
            :class="{ active: activeNet === net.id }"
            :title="`${net.label}${net.wires.length ? ` · 线号 ${net.wires.join(' / ')}` : ''}`"
            @click="toggleNet(net.id)"
          >
            <i class="fn-dot" :style="{ background: netColor(net.kind) }" />
            <span class="fn-net-label mono">{{ net.label }}</span>
            <small>{{ netCount(net.id) }} 点 · {{ netKindText(net.kind) }}</small>
          </button>
          <p v-if="currentNets.length === 0" class="fn-panel-empty">本页没有网络标号</p>
        </div>

        <div class="fn-net-detail">
          <template v-if="activeInfo">
            <div class="fn-net-hero">
              <div class="fn-hero-top">
                <i class="fn-dot" :style="{ background: netColor(activeInfo.kind) }" />
                <b class="mono">{{ activeInfo.label }}</b>
                <span
                  class="fn-kind-tag"
                  :style="{ color: netColor(activeInfo.kind), background: netBg(activeInfo.kind), borderColor: netColor(activeInfo.kind) }"
                >{{ netKindText(activeInfo.kind) }}</span>
              </div>
              <div class="fn-hero-meta">{{ activeInfo.endpoints.length }} 个连接点 · {{ activeInfo.pageCount }} 页</div>
              <div v-if="activeInfo.wires.length" class="fn-wires">
                <span>线号</span>
                <code v-for="wire in activeInfo.wires" :key="wire" class="mono">{{ wire }}</code>
              </div>
            </div>

            <div class="fn-ep-title">连接点</div>
            <div class="fn-ep-list">
              <button
                v-for="(ep, i) in activeInfo.endpoints"
                :key="`${ep.pageNo}:${ep.symbolTitle}:${ep.row.label}:${i}`"
                type="button"
                class="fn-ep"
                :class="{ current: isCurrentPage(ep.pageNo) }"
                :title="`${ep.row.label} · ${ep.symbolTitle} · ${ep.row.signal || ep.row.detail || ''}`"
                @click="goEndpoint(ep.pageNo, activeInfo.id)"
              >
                <i class="fn-dot" :style="{ background: netColor(activeInfo.kind) }" />
                <span class="fn-ep-main">
                  <b class="mono">{{ ep.row.label }}</b>
                  <small>{{ ep.symbolTitle }} · {{ short(ep.row.signal || ep.row.detail || '—', 14) }}</small>
                </span>
                <span class="fn-ep-page mono">{{ isCurrentPage(ep.pageNo) ? '当前页' : `P${ep.pageNo}` }}</span>
              </button>
            </div>
          </template>
          <div v-else class="fn-empty-detail">
            <div class="fn-empty-icon">◈</div>
            <p>点击上方网络，或点纸面上的网络标号<br />查看连接点、线号并高亮同网络</p>
          </div>
        </div>
      </aside>

      <!-- 左下角图例（桌面端；安卓端已随纸面放进滚动区） -->
      <div v-if="!android" class="fn-legend" aria-label="图例">
        <div class="fn-legend-items">
          <span><i class="fn-dot" :style="{ background: p.warn }" />电源</span>
          <span><i class="fn-dot" :style="{ background: p.ok }" />搭铁</span>
          <span><i class="fn-dot" :style="{ background: palSignal }" />信号</span>
        </div>
        <span class="fn-legend-tip">点标号高亮 · →Pn 跳页</span>
      </div>

      <!-- 安卓平板：底部玻璃 Dock（缩放 / 适应 / 导出），导出选项收在右下角浮层 -->
      <template v-if="android">
        <div class="fn-dock glass" role="toolbar" aria-label="功能图操作">
          <button type="button" class="fn-dock-btn ibtn" title="缩小" aria-label="缩小" @click="zoomOut">
            <HigIcon name="minus" :size="19" />
          </button>
          <span class="fn-dock-zoom mono">{{ Math.round(scale * 100) }}%</span>
          <button type="button" class="fn-dock-btn ibtn" title="放大" aria-label="放大" @click="zoomIn">
            <HigIcon name="plus" :size="19" />
          </button>
          <span class="fn-dock-sep" />
          <button type="button" class="fn-dock-btn" title="适应窗口" @click="zoomFit">适应</button>
          <span class="fn-dock-sep" />
          <button
            type="button"
            class="fn-dock-btn"
            :class="{ on: exportOpen }"
            title="导出当前页"
            :aria-expanded="exportOpen"
            aria-haspopup="menu"
            @click="exportOpen = !exportOpen"
          ><HigIcon name="download" :size="17" />导出 <HigIcon name="chev" :size="15" /></button>
          <template v-if="exportOpen">
            <div class="fn-export-pop glass" role="menu" aria-label="导出当前页">
              <div class="menu-title">导出当前页</div>
              <button
                type="button"
                class="menu-item"
                :disabled="!page || !!exporting"
                @click="exportOpen = false; exportSvg()"
              >
                <HigIcon name="download" :size="18" />
                <span>{{ exporting === 'svg' ? '导出中…' : '导出 SVG' }}</span>
              </button>
              <button
                type="button"
                class="menu-item"
                :disabled="!page || !!exporting"
                @click="exportOpen = false; exportPng()"
              >
                <HigIcon name="image" :size="18" />
                <span>{{ exporting === 'png' ? '导出中…' : '导出 PNG' }}</span>
              </button>
            </div>
          </template>
        </div>
        <div v-if="exportOpen" class="fn-export-mask" @click="exportOpen = false"></div>
      </template>

      <!-- 底部缩略图胶片 -->
      <div class="fn-film" role="tablist" aria-label="页面缩略图">
        <button
          v-for="(item, idx) in plan.pages"
          :key="item.id"
          type="button"
          role="tab"
          class="fn-film-item"
          :aria-selected="idx === pageIndex"
          :class="{ active: idx === pageIndex }"
          :title="`P${item.pageNo} · ${item.title}`"
          @click="goPage(idx)"
        >
          <span class="fn-film-thumb">
            <FunctionalPageThumb :page="item" :palette="p" />
          </span>
          <span class="fn-film-meta">
            <span class="fn-film-no mono">P{{ item.pageNo }}</span>
            <b>{{ short(item.title, 8) }}</b>
          </span>
        </button>
      </div>
    </main>
  </div>
</template>

<style scoped src="./FunctionalSchematicView.css"></style>

