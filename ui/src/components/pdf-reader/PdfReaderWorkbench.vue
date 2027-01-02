<script setup lang="ts">
/**
 * 图纸 · PDF 读图工作台（只读）。
 *
 * 流程：导入矢量 PDF → 读 SHX 批注文字和位置（不改原 PDF）→ 自动裁掉空白 →
 * 左侧按「有序规则链」分类（先命中先归类、互斥排除）→ 右侧只读展示详情 →
 * 点击条目跳转并高亮，同名多处可自由切换。
 *
 * 线号分类不写正则，直接用设置里的端子代号册解析（全匹配优先 + 前缀流水号兜底）。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { ElMessage } from 'element-plus'

import {
  pdfReaderOpen,
  pdfReaderPage,
  pdfReaderRender,
  type PdfReaderPage,
  type PdfReaderRect
} from '../../api/pdf'
import { useTerminalBooks } from '../../composables/useTerminalBooks'
import {
  classifyReaderTexts,
  defaultReaderConfig,
  normalizeReaderConfig,
  ptToMm,
  type ReaderCategoryBucket,
  type ReaderConfig,
  type ReaderGroup,
  type ReaderOccurrence
} from '../../ui/pdfReader'
import PdfReaderRulesDialog from './PdfReaderRulesDialog.vue'

const CONFIG_KEY = 'carre.pdfReader.config.v1'

const { rules: terminalRules, currentBook } = useTerminalBooks()

function loadConfig(): ReaderConfig {
  try {
    const raw = localStorage.getItem(CONFIG_KEY)
    if (!raw) return defaultReaderConfig()
    return normalizeReaderConfig(JSON.parse(raw))
  } catch {
    return defaultReaderConfig()
  }
}

const config = ref<ReaderConfig>(loadConfig())
const rulesOpen = ref(false)
const bookLabel = computed(
  () => (currentBook.value?.name || currentBook.value?.id || '').trim() || '内置 DIN 72552'
)

const filePath = ref('')
const fileName = computed(() => {
  const path = filePath.value
  if (!path) return ''
  const parts = path.split(/[\\/]/)
  return parts[parts.length - 1] || path
})
const pageCount = ref(0)
const pageIndex = ref(0)
const page = ref<PdfReaderPage | null>(null)
const loading = ref(false)
const errorText = ref('')

const leftOpen = ref(true)
const rightOpen = ref(true)
const filterQuery = ref('')
const collapsedIds = ref<string[]>([])
const selectedKey = ref('')
const occIndex = ref(0)

const buckets = computed<ReaderCategoryBucket[]>(() => {
  const meta = page.value
  if (!meta) return []
  return classifyReaderTexts(
    meta.texts,
    config.value.categories,
    terminalRules.value,
    config.value.matchMode
  )
})

const visibleBuckets = computed<ReaderCategoryBucket[]>(() => {
  const q = filterQuery.value.trim().toLowerCase()
  if (!q) return buckets.value
  return buckets.value.map((bucket) => ({
    ...bucket,
    groups: bucket.groups.filter(
      (g) => g.text.toLowerCase().includes(q) || bucket.category.name.toLowerCase().includes(q)
    )
  }))
})

const totalGroups = computed(() => buckets.value.reduce((n, b) => n + b.groups.length, 0))
const totalTexts = computed(() => buckets.value.reduce((n, b) => n + b.total, 0))

const allGroups = computed<ReaderGroup[]>(() => buckets.value.flatMap((b) => b.groups))
const selectedGroup = computed<ReaderGroup | null>(
  () => allGroups.value.find((g) => g.key === selectedKey.value) ?? null
)
const selectedOccurrences = computed<ReaderOccurrence[]>(
  () => selectedGroup.value?.occurrences ?? []
)
const activeOccurrence = computed<ReaderOccurrence | null>(() => {
  const list = selectedOccurrences.value
  if (!list.length) return null
  const idx = Math.min(Math.max(occIndex.value, 0), list.length - 1)
  return list[idx] ?? null
})

watch(selectedGroup, (group) => {
  if (!group) {
    occIndex.value = 0
    return
  }
  if (occIndex.value >= group.occurrences.length) occIndex.value = 0
})

// ----------------------------------------------------------------------
// 图像渲染与视图变换
// ----------------------------------------------------------------------
const viewportEl = ref<HTMLElement | null>(null)
const viewportW = ref(0)
const viewportH = ref(0)
let resizeObserver: ResizeObserver | null = null
// 整页概览图（先出来，保证缩放/平移时永远有底图）
const imageUrl = ref('')
let imageUrlOwner = ''
let renderSeq = 0
let basePixelWidth = 0
// 当前可见区域的高清重绘图（从矢量内容按屏幕像素密度重渲染，放大不糊）
const detailImageUrl = ref('')
const detailView = ref<PdfReaderRect | null>(null)
let detailUrlOwner = ''
let detailSeq = 0
let detailTimer: ReturnType<typeof setTimeout> | null = null
let detailInFlight = false
let detailPending = false
const DETAIL_MIN_ZOOM = 1.35
let pageSeq = 0

const zoom = ref(1)
const panX = ref(0)
const panY = ref(0)
const ZOOM_MIN = 0.35
const ZOOM_MAX = 40

const fitScale = computed(() => {
  const meta = page.value
  if (!meta || !meta.view.w || !meta.view.h) return 1
  const vw = Math.max(viewportW.value - 28, 120)
  const vh = Math.max(viewportH.value - 28, 120)
  return Math.min(vw / meta.view.w, vh / meta.view.h)
})

const layerStyle = computed(() => {
  const meta = page.value
  if (!meta) return {}
  const scale = fitScale.value * zoom.value
  const w = meta.view.w * scale
  const h = meta.view.h * scale
  const left = viewportW.value / 2 - w / 2 + panX.value
  const top = viewportH.value / 2 - h / 2 + panY.value
  return { left: `${left}px`, top: `${top}px`, width: `${w}px`, height: `${h}px` }
})

const detailStyle = computed(() => {
  const meta = page.value
  const dv = detailView.value
  if (!meta || !dv) return null
  const scale = fitScale.value * zoom.value
  return {
    left: `${(dv.x - meta.view.x) * scale}px`,
    top: `${(dv.y - meta.view.y) * scale}px`,
    width: `${dv.w * scale}px`,
    height: `${dv.h * scale}px`
  }
})

const zoomLabel = computed(() => `${Math.round(zoom.value * 100)}%`)

function revokeImageUrl(): void {
  if (imageUrlOwner) {
    URL.revokeObjectURL(imageUrlOwner)
    imageUrlOwner = ''
  }
  imageUrl.value = ''
  basePixelWidth = 0
}

function revokeDetailUrl(): void {
  if (detailUrlOwner) {
    URL.revokeObjectURL(detailUrlOwner)
    detailUrlOwner = ''
  }
  detailImageUrl.value = ''
  detailView.value = null
}

function cancelDetailWork(): void {
  detailSeq += 1
  detailPending = false
  if (detailTimer) {
    clearTimeout(detailTimer)
    detailTimer = null
  }
  revokeDetailUrl()
}

/** 整页概览：分辨率只求适应窗口时清楚，放大后的清晰度交给 detail 重绘。 */
async function renderPageImage(): Promise<void> {
  const meta = page.value
  const path = filePath.value
  if (!meta || !path) {
    revokeImageUrl()
    return
  }
  const seq = ++renderSeq
  try {
    const dpr = window.devicePixelRatio || 1
    const longSide = Math.max(meta.view.w, meta.view.h)
    const desiredLong = Math.min(
      1800,
      Math.max(1200, Math.max(viewportW.value, viewportH.value, 800) * dpr)
    )
    const targetW = Math.max(120, Math.round((desiredLong * meta.view.w) / longSide))
    const buf = await pdfReaderRender(path, meta.index, meta.view, targetW)
    if (seq !== renderSeq || page.value !== meta || filePath.value !== path) return
    basePixelWidth = targetW
    const url = URL.createObjectURL(new Blob([buf], { type: 'image/png' }))
    const old = imageUrlOwner
    imageUrlOwner = url
    imageUrl.value = url
    if (old) URL.revokeObjectURL(old)
    scheduleDetailRender(0)
  } catch (err) {
    if (seq === renderSeq) {
      ElMessage.error(String(err))
    }
  }
}

/** 当前可见区域（带一圈余量）换算成页面显示坐标。 */
function computeDetailRect(): PdfReaderRect | null {
  const meta = page.value
  if (!meta || !meta.view.w || !meta.view.h) return null
  if (zoom.value < DETAIL_MIN_ZOOM) return null
  if (viewportW.value <= 1 || viewportH.value <= 1) return null
  const scale = fitScale.value * zoom.value
  if (!Number.isFinite(scale) || scale <= 0) return null
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const left = viewportW.value / 2 - dispW / 2 + panX.value
  const top = viewportH.value / 2 - dispH / 2 + panY.value
  const sx0 = Math.max(0, left)
  const sy0 = Math.max(0, top)
  const sx1 = Math.min(viewportW.value, left + dispW)
  const sy1 = Math.min(viewportH.value, top + dispH)
  if (sx1 - sx0 < 2 || sy1 - sy0 < 2) return null
  // 多取一圈，普通拖一下不用马上重渲染；拖出这一圈再由防抖重绘补上。
  const pad = Math.min(90, Math.max(28, Math.max(sx1 - sx0, sy1 - sy0) * 0.08))
  const ex0 = Math.max(left, sx0 - pad)
  const ey0 = Math.max(top, sy0 - pad)
  const ex1 = Math.min(left + dispW, sx1 + pad)
  const ey1 = Math.min(top + dispH, sy1 + pad)
  const maxX = meta.view.x + meta.view.w
  const maxY = meta.view.y + meta.view.h
  const x0 = Math.min(maxX, Math.max(meta.view.x, meta.view.x + (ex0 - left) / scale))
  const y0 = Math.min(maxY, Math.max(meta.view.y, meta.view.y + (ey0 - top) / scale))
  const x1 = Math.min(maxX, Math.max(meta.view.x, meta.view.x + (ex1 - left) / scale))
  const y1 = Math.min(maxY, Math.max(meta.view.y, meta.view.y + (ey1 - top) / scale))
  if (x1 - x0 < 1 || y1 - y0 < 1) return null
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

async function renderDetailImage(): Promise<void> {
  // 同一时间只跑一张高清图：上一张没渲染完时先把新请求记下来，
  // 完成后只按最新视口再画一次，避免连续缩放/拖动把 CPU 堆满。
  if (detailInFlight) {
    detailPending = true
    return
  }
  const meta = page.value
  const path = filePath.value
  if (!meta || !path) {
    cancelDetailWork()
    return
  }
  const rect = computeDetailRect()
  if (!rect) {
    // 缩回适应窗口：高清层撤掉，保留整页概览即可
    detailSeq += 1
    revokeDetailUrl()
    return
  }
  const seq = ++detailSeq
  detailInFlight = true
  try {
    const dpr = window.devicePixelRatio || 1
    const scale = fitScale.value * zoom.value
    const screenW = rect.w * scale
    // 按屏幕物理像素 1:1 重绘就够清楚；再往上加只会白等
    const targetW = Math.max(256, Math.min(3600, Math.round(screenW * dpr)))
    // 如果渲染出来并不比整页底图在这块区域更密，就不必多发一次渲染。
    const basePixelsInRect = basePixelWidth * (rect.w / meta.view.w)
    if (targetW <= basePixelsInRect * 1.12) {
      if (detailView.value) {
        detailSeq += 1
        revokeDetailUrl()
      }
      return
    }
    const buf = await pdfReaderRender(path, meta.index, rect, targetW)
    if (
      seq !== detailSeq ||
      page.value !== meta ||
      filePath.value !== path ||
      zoom.value < DETAIL_MIN_ZOOM
    ) {
      return
    }
    const url = URL.createObjectURL(new Blob([buf], { type: 'image/png' }))
    const old = detailUrlOwner
    detailUrlOwner = url
    detailImageUrl.value = url
    detailView.value = rect
    if (old) URL.revokeObjectURL(old)
  } catch {
    // 高清层失败不打断读图：整页底图还在，界面不弹错误打断操作
  } finally {
    detailInFlight = false
    if (detailPending) {
      detailPending = false
      scheduleDetailRender(30)
    }
  }
}

function scheduleDetailRender(delay = 220): void {
  if (detailTimer) clearTimeout(detailTimer)
  detailTimer = setTimeout(() => {
    detailTimer = null
    void renderDetailImage()
  }, delay)
}

function resetView(): void {
  zoom.value = 1
  panX.value = 0
  panY.value = 0
}

function clampZoom(value: number): number {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, value))
}

function zoomAround(factor: number, px: number, py: number): void {
  const meta = page.value
  if (!meta) return
  const oldZoom = zoom.value
  const nextZoom = clampZoom(oldZoom * factor)
  if (Math.abs(nextZoom - oldZoom) < 1e-4) return
  const ratio = nextZoom / oldZoom
  const oldScale = fitScale.value * oldZoom
  const dispW = meta.view.w * oldScale
  const dispH = meta.view.h * oldScale
  const cx = viewportW.value / 2
  const cy = viewportH.value / 2
  const oldLeft = cx - dispW / 2 + panX.value
  const oldTop = cy - dispH / 2 + panY.value
  const newDispW = dispW * ratio
  const newDispH = dispH * ratio
  panX.value = px - (px - oldLeft) * ratio - cx + newDispW / 2
  panY.value = py - (py - oldTop) * ratio - cy + newDispH / 2
  zoom.value = nextZoom
}

function onWheel(event: WheelEvent): void {
  if (!page.value) return
  event.preventDefault()
  const rect = viewportEl.value?.getBoundingClientRect()
  if (!rect) return
  const px = event.clientX - rect.left
  const py = event.clientY - rect.top
  const factor = event.deltaY < 0 ? 1.12 : 1 / 1.12
  zoomAround(factor, px, py)
}

function zoomBy(factor: number): void {
  zoomAround(factor, viewportW.value / 2, viewportH.value / 2)
}

// 拖动平移（单指 / 鼠标左键）与双指捏合缩放
const dragging = ref(false)
let dragStartX = 0
let dragStartY = 0
let dragPanX = 0
let dragPanY = 0
let activePointerId: number | null = null
const activePointers = new Map<number, { x: number; y: number }>()
let pinching = false
let pinchStartDist = 1
let pinchStartZoom = 1
let pinchStartOx = 0
let pinchStartOy = 0

function beginPinch(): void {
  const meta = page.value
  if (!meta) return
  const pts = [...activePointers.values()]
  if (pts.length < 2) return
  const [a, b] = pts
  const scale = fitScale.value * zoom.value
  if (!Number.isFinite(scale) || scale <= 0) return
  const rect = viewportEl.value?.getBoundingClientRect()
  const midX = (a.x + b.x) / 2 - (rect?.left ?? 0)
  const midY = (a.y + b.y) / 2 - (rect?.top ?? 0)
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const left = viewportW.value / 2 - dispW / 2 + panX.value
  const top = viewportH.value / 2 - dispH / 2 + panY.value
  pinchStartDist = Math.max(1, Math.hypot(a.x - b.x, a.y - b.y))
  pinchStartZoom = zoom.value
  pinchStartOx = (midX - left) / scale
  pinchStartOy = (midY - top) / scale
  pinching = true
  dragging.value = false
  activePointerId = null
}

function updatePinch(): void {
  const meta = page.value
  if (!meta || !pinching) return
  const pts = [...activePointers.values()]
  if (pts.length < 2) return
  const [a, b] = pts
  const rect = viewportEl.value?.getBoundingClientRect()
  const midX = (a.x + b.x) / 2 - (rect?.left ?? 0)
  const midY = (a.y + b.y) / 2 - (rect?.top ?? 0)
  const dist = Math.max(1, Math.hypot(a.x - b.x, a.y - b.y))
  const nextZoom = clampZoom(pinchStartZoom * (dist / pinchStartDist))
  const scale = fitScale.value * nextZoom
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const left = midX - pinchStartOx * scale
  const top = midY - pinchStartOy * scale
  panX.value = left - (viewportW.value / 2 - dispW / 2)
  panY.value = top - (viewportH.value / 2 - dispH / 2)
  zoom.value = nextZoom
}

function onPointerDown(event: PointerEvent): void {
  if (event.pointerType === 'mouse' && event.button !== 0) return
  if (!page.value) return
  // 右下角缩放工具条在画布里面，别把它的点击当成拖动画布
  const target = event.target as Element | null
  if (target?.closest?.('.rd-zoom')) return
  activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
  try {
    viewportEl.value?.setPointerCapture(event.pointerId)
  } catch {
    /* 某些环境不支持捕获，不影响后续事件 */
  }
  if (activePointers.size >= 2) {
    beginPinch()
    return
  }
  dragging.value = true
  activePointerId = event.pointerId
  dragStartX = event.clientX
  dragStartY = event.clientY
  dragPanX = panX.value
  dragPanY = panY.value
}

function onPointerMove(event: PointerEvent): void {
  if (!activePointers.has(event.pointerId)) return
  activePointers.set(event.pointerId, { x: event.clientX, y: event.clientY })
  if (pinching && activePointers.size >= 2) {
    updatePinch()
    return
  }
  if (!dragging.value || event.pointerId !== activePointerId) return
  panX.value = dragPanX + (event.clientX - dragStartX)
  panY.value = dragPanY + (event.clientY - dragStartY)
}

function onPointerUp(event: PointerEvent): void {
  activePointers.delete(event.pointerId)
  try {
    viewportEl.value?.releasePointerCapture(event.pointerId)
  } catch {
    /* 指针可能已释放 */
  }
  if (activePointers.size < 2) pinching = false
  if (activePointers.size === 1 && page.value) {
    // 松开一根手指后，剩下那根接着拖，不跳回原位
    const [id, pos] = [...activePointers.entries()][0]
    dragging.value = true
    activePointerId = id
    dragStartX = pos.x
    dragStartY = pos.y
    dragPanX = panX.value
    dragPanY = panY.value
    return
  }
  if (activePointers.size === 0) {
    dragging.value = false
    activePointerId = null
    if (page.value) scheduleDetailRender(120)
  }
}

// 双指缩放时浏览器/系统不再用右键菜单或手势滚动干扰
function onContextMenu(event: MouseEvent): void {
  if (page.value) event.preventDefault()
}

// 视图变化后延迟补一张高清图；正在拖动 / 捏合中不排渲染，松手后再补
watch([zoom, panX, panY, viewportW, viewportH], () => {
  if (!page.value) return
  if (dragging.value || pinching || activePointers.size > 0) return
  scheduleDetailRender()
})

function focusOccurrence(occurrence: ReaderOccurrence | null, zoomIn = true): void {
  const meta = page.value
  if (!meta || !occurrence) return
  if (zoomIn && zoom.value < 1.8) zoom.value = 1.8
  const scale = fitScale.value * zoom.value
  const dispW = meta.view.w * scale
  const dispH = meta.view.h * scale
  const r = occurrence.item.rect
  const cx = (r.x + r.w / 2 - meta.view.x) * scale
  const cy = (r.y + r.h / 2 - meta.view.y) * scale
  panX.value = dispW / 2 - cx
  panY.value = dispH / 2 - cy
}

// ----------------------------------------------------------------------
// 文件 / 页加载
// ----------------------------------------------------------------------
function resetPageState(): void {
  selectedKey.value = ''
  occIndex.value = 0
  filterQuery.value = ''
  collapsedIds.value = []
  resetView()
  cancelDetailWork()
}

async function loadPage(index: number): Promise<void> {
  if (!filePath.value) return
  const seq = ++pageSeq
  loading.value = true
  errorText.value = ''
  try {
    const meta = await pdfReaderPage(filePath.value, index, config.value.marginMm)
    if (seq !== pageSeq) return
    page.value = meta
    pageIndex.value = index
    revokeImageUrl()
    resetPageState()
    await nextTick()
    await renderPageImage()
  } catch (err) {
    if (seq === pageSeq) {
      errorText.value = String(err)
      page.value = null
      ElMessage.error(errorText.value)
    }
  } finally {
    if (seq === pageSeq) loading.value = false
  }
}

async function openPdf(path: string): Promise<void> {
  filePath.value = path
  pageCount.value = 0
  pageIndex.value = 0
  page.value = null
  revokeImageUrl()
  resetPageState()
  loading.value = true
  errorText.value = ''
  try {
    const info = await pdfReaderOpen(path)
    pageCount.value = info.pages
    if (!info.pages) {
      throw new Error('这份 PDF 里没有页')
    }
    await loadPage(0)
  } catch (err) {
    errorText.value = String(err)
    loading.value = false
    ElMessage.error(errorText.value)
  }
}

async function pickPdf(): Promise<void> {
  try {
    const picked = await openDialog({
      multiple: false,
      directory: false,
      filters: [{ name: 'PDF 图纸', extensions: ['pdf'] }]
    })
    const path = Array.isArray(picked) ? picked[0] : picked
    if (typeof path === 'string' && path) await openPdf(path)
  } catch (err) {
    ElMessage.error(String(err))
  }
}

async function changePage(delta: number): Promise<void> {
  if (!pageCount.value) return
  const next = (pageIndex.value + delta + pageCount.value) % pageCount.value
  if (next === pageIndex.value) return
  await loadPage(next)
}

// ----------------------------------------------------------------------
// 左侧分类与选中交互
// ----------------------------------------------------------------------
function isCollapsed(id: string): boolean {
  return collapsedIds.value.includes(id)
}

function toggleCategory(id: string): void {
  if (isCollapsed(id)) collapsedIds.value = collapsedIds.value.filter((x) => x !== id)
  else collapsedIds.value = [...collapsedIds.value, id]
}

async function selectGroup(group: ReaderGroup): Promise<void> {
  selectedKey.value = group.key
  occIndex.value = 0
  if (!rightOpen.value) rightOpen.value = true
  await nextTick()
  focusOccurrence(group.occurrences[0])
}

async function stepOccurrence(delta: number): Promise<void> {
  const list = selectedOccurrences.value
  if (list.length <= 1) return
  const next = (occIndex.value + delta + list.length) % list.length
  occIndex.value = next
  await nextTick()
  focusOccurrence(list[next])
}

async function jumpToOccurrence(index: number): Promise<void> {
  const list = selectedOccurrences.value
  if (!list[index]) return
  occIndex.value = index
  await nextTick()
  focusOccurrence(list[index])
}

function boxStyle(occurrence: ReaderOccurrence): Record<string, string> {
  const meta = page.value
  if (!meta) return {}
  const r = occurrence.item.rect
  const left = Math.max(0, Math.min(100, ((r.x - meta.view.x) / meta.view.w) * 100))
  const top = Math.max(0, Math.min(100, ((r.y - meta.view.y) / meta.view.h) * 100))
  const width = Math.max(0, Math.min(100 - left, (r.w / meta.view.w) * 100))
  const height = Math.max(0, Math.min(100 - top, (r.h / meta.view.h) * 100))
  return {
    left: `${left}%`,
    top: `${top}%`,
    width: `${width}%`,
    height: `${height}%`
  }
}

function isActiveOccurrence(occurrence: ReaderOccurrence): boolean {
  const active = activeOccurrence.value
  return !!active && active.item.id === occurrence.item.id
}

function coordText(occurrence: ReaderOccurrence | null): string {
  if (!occurrence) return '—'
  const r = occurrence.item.rect
  const cx = ptToMm(r.x + r.w / 2)
  const cy = ptToMm(r.y + r.h / 2)
  return `X ${cx.toFixed(1)} mm · Y ${cy.toFixed(1)} mm · ${ptToMm(r.w).toFixed(1)} × ${ptToMm(r.h).toFixed(1)} mm`
}

function ruleWireText(wire?: number | null): string {
  if (typeof wire !== 'number' || !Number.isFinite(wire) || wire <= 0) return '—'
  return `${(wire / 100).toFixed(2)} mm²`
}

function saveRules(next: ReaderConfig): void {
  const prevMargin = config.value.marginMm
  config.value = next
  try {
    localStorage.setItem(CONFIG_KEY, JSON.stringify(next))
  } catch {
    /* 本地存储不可用就只在本次生效，不挡读图 */
  }
  if (page.value && Math.abs(prevMargin - next.marginMm) > 1e-6) {
    void loadPage(pageIndex.value)
  }
}

// 尺寸监听：viewport 只会在打开 PDF 之后出现，所以 ref 变化时重新挂
function observeViewport(el: HTMLElement | null): void {
  resizeObserver?.disconnect()
  if (!el) return
  if (!resizeObserver) {
    resizeObserver = new ResizeObserver((entries) => {
      const box = entries[0]?.contentRect
      if (!box) return
      viewportW.value = Math.max(0, box.width)
      viewportH.value = Math.max(0, box.height)
    })
  }
  resizeObserver.observe(el)
  const rect = el.getBoundingClientRect()
  viewportW.value = Math.max(0, rect.width)
  viewportH.value = Math.max(0, rect.height)
}
watch(viewportEl, (el) => observeViewport(el), { flush: 'post' })
onMounted(() => observeViewport(viewportEl.value))

onBeforeUnmount(() => {
  resizeObserver?.disconnect()
  resizeObserver = null
  renderSeq += 1
  pageSeq += 1
  cancelDetailWork()
  revokeImageUrl()
})
</script>

<template>
  <div class="reader-workbench">
    <div class="rd-bar">
      <button type="button" class="rd-btn primary" :disabled="loading" @click="pickPdf">
        打开 PDF
      </button>
      <span class="rd-file" :title="filePath">{{ fileName || '未导入图纸' }}</span>
      <template v-if="pageCount > 0">
        <span class="rd-sep" />
        <button type="button" class="rd-btn slim" :disabled="loading || pageCount <= 1" @click="changePage(-1)">‹</button>
        <span class="rd-page">第 {{ pageIndex + 1 }} / {{ pageCount }} 页</span>
        <button type="button" class="rd-btn slim" :disabled="loading || pageCount <= 1" @click="changePage(1)">›</button>
        <span v-if="page?.trimmed" class="rd-chip" title="已按内容自动裁掉多余空白">已自动裁边</span>
        <span v-if="page" class="rd-meta">
          批注 {{ totalTexts }} 条 · 分组 {{ totalGroups }} 个
        </span>
      </template>
      <span class="rd-fill" />
      <button
        type="button"
        class="rd-btn"
        :class="{ on: leftOpen }"
        :aria-pressed="leftOpen"
        title="显示 / 收起左侧分类"
        @click="leftOpen = !leftOpen"
      >分类</button>
      <button
        type="button"
        class="rd-btn"
        :class="{ on: rightOpen }"
        :aria-pressed="rightOpen"
        title="显示 / 收起右侧信息"
        @click="rightOpen = !rightOpen"
      >信息</button>
      <button type="button" class="rd-btn" @click="rulesOpen = true">分类规则</button>
    </div>

    <div class="rd-main">
      <!-- 左栏：分类 -->
      <aside v-if="leftOpen" class="rd-left">
        <div class="rd-search">
          <input
            v-model="filterQuery"
            type="search"
            placeholder="筛选文字 / 分类…"
            spellcheck="false"
          />
          <button
            v-if="filterQuery"
            type="button"
            class="clear-btn"
            title="清空筛选"
            @click="filterQuery = ''"
          >×</button>
        </div>
        <div v-if="!page" class="rd-side-empty">导入 PDF 后在这里分类显示</div>
        <div v-else class="rd-cats">
          <section
            v-for="bucket in visibleBuckets"
            :key="bucket.category.id"
            class="rd-cat"
          >
            <button
              type="button"
              class="rd-cat-head"
              @click="toggleCategory(bucket.category.id)"
            >
              <span class="caret" :class="{ closed: isCollapsed(bucket.category.id) }">▸</span>
              <span class="cat-name">{{ bucket.category.name }}</span>
              <span v-if="bucket.category.kind === 'terminal'" class="cat-tag">端子</span>
              <span v-else-if="bucket.category.kind === 'fallback'" class="cat-tag muted">兜底</span>
              <span class="cat-count">{{ bucket.groups.length }} 组 / {{ bucket.total }} 处</span>
            </button>
            <div v-if="!isCollapsed(bucket.category.id)" class="rd-groups">
              <div v-if="!bucket.groups.length" class="rd-cat-empty">无匹配</div>
              <button
                v-for="group in bucket.groups"
                :key="group.key"
                type="button"
                class="rd-group"
                :class="{ active: selectedKey === group.key }"
                :title="group.text"
                @click="selectGroup(group)"
              >
                <span class="group-text">{{ group.text }}</span>
                <span class="group-side">
                  <span
                    v-if="group.terminal?.mode === 'prefix'"
                    class="match-tag prefix"
                    :title="`前缀匹配：${group.terminal.prefix} + 流水号 ${group.terminal.serial}`"
                  >前缀</span>
                  <span v-else-if="group.terminal" class="match-tag">全匹配</span>
                  <span class="group-count">{{ group.occurrences.length }}</span>
                </span>
              </button>
            </div>
          </section>
        </div>
      </aside>

      <!-- 中间：图纸 -->
      <section class="rd-stage">
        <div
          v-if="!page"
          class="rd-empty"
        >
          <div class="empty-title">导入矢量 PDF 开始读图</div>
          <p>读取 AutoCAD SHX 批注里的文字和框选位置，自动裁掉图纸四周空白；不修改原 PDF。</p>
          <button type="button" class="rd-btn primary" :disabled="loading" @click="pickPdf">
            选择 PDF 文件
          </button>
          <p v-if="errorText" class="empty-error">{{ errorText }}</p>
        </div>

        <div
          v-else
          ref="viewportEl"
          class="rd-viewport"
          :class="{ dragging }"
          @wheel.prevent="onWheel"
          @contextmenu="onContextMenu"
          @pointerdown="onPointerDown"
          @pointermove="onPointerMove"
          @pointerup="onPointerUp"
          @pointercancel="onPointerUp"
        >
          <div class="rd-layer" :style="layerStyle">
            <img
              v-if="imageUrl"
              class="rd-page-img"
              :src="imageUrl"
              alt="PDF 图纸页面"
              draggable="false"
            />
            <img
              v-if="detailImageUrl && detailStyle"
              class="rd-page-detail"
              :style="detailStyle"
              :src="detailImageUrl"
              alt=""
              draggable="false"
            />
            <div
              v-for="occ in selectedOccurrences"
              :key="`${occ.item.id}-${occ.item.text}`"
              class="rd-box"
              :class="{ active: isActiveOccurrence(occ) }"
              :style="boxStyle(occ)"
            >
              <span v-if="isActiveOccurrence(occ)" class="rd-box-label">{{ occ.item.text }}</span>
            </div>
          </div>

          <div v-if="loading || !imageUrl" class="rd-loading">
            <span class="spinner" />
            {{ loading ? '正在读取 PDF…' : '正在渲染图纸…' }}
          </div>

          <div class="rd-zoom" @pointerdown.stop @wheel.stop.prevent @contextmenu.stop>
            <button type="button" title="缩小" @click="zoomBy(1 / 1.25)">−</button>
            <span class="zoom-val" title="当前缩放">{{ zoomLabel }}</span>
            <button type="button" title="放大" @click="zoomBy(1.25)">＋</button>
            <button type="button" class="fit-btn" title="适应窗口" @click="resetView">适应</button>
          </div>
        </div>
      </section>

      <!-- 右栏：信息 -->
      <aside v-if="rightOpen" class="rd-right">
        <div class="rd-right-head">
          <strong>信息展示</strong>
          <span v-if="page" class="rd-right-sub">第 {{ page.index + 1 }} 页 · 只读</span>
        </div>

        <div v-if="!page" class="rd-side-empty">选择左侧条目后在这里查看详情</div>
        <div v-else-if="!selectedGroup" class="rd-side-empty">
          点击左侧分类里的文字，跳转到图纸位置并高亮框选。
        </div>
        <div v-else class="rd-detail">
          <div class="detail-card">
            <div class="detail-cat">
              {{ buckets.find((b) => b.category.id === selectedGroup?.categoryId)?.category.name || '未分类' }}
            </div>
            <div class="detail-text">{{ selectedGroup.text }}</div>
            <div class="detail-count">
              共 {{ selectedOccurrences.length }} 处出现
            </div>
          </div>

          <div v-if="selectedGroup.terminal" class="detail-card term-card">
            <div class="card-title">端子代号解析</div>
            <div class="term-row">
              <span class="term-kv">
                <small>匹配方式</small>
                <strong>
                  {{ selectedGroup.terminal.mode === 'prefix' ? '前缀匹配' : '全匹配' }}
                </strong>
              </span>
              <span class="term-kv">
                <small>命中依据</small>
                <strong>{{ selectedGroup.terminal.how === 'code' ? '正名' : '别名' }}</strong>
              </span>
            </div>
            <div v-if="selectedGroup.terminal.mode === 'prefix'" class="prefix-explain">
              按 <b>{{ selectedGroup.terminal.prefix }}</b> 匹配，后面
              <b>{{ selectedGroup.terminal.serial }}</b> 视为流水号
            </div>
            <dl class="term-dl">
              <div>
                <dt>端子代号</dt>
                <dd>{{ selectedGroup.terminal.rule.code }}</dd>
              </div>
              <div>
                <dt>功能名称</dt>
                <dd>{{ selectedGroup.terminal.rule.desc || '—' }}</dd>
              </div>
              <div>
                <dt>出处分组</dt>
                <dd>{{ selectedGroup.terminal.rule.standard || '—' }}</dd>
              </div>
              <div v-if="selectedGroup.terminal.rule.kind">
                <dt>类型</dt>
                <dd>{{ selectedGroup.terminal.rule.kind }}</dd>
              </div>
              <div v-if="selectedGroup.terminal.rule.dir">
                <dt>方向</dt>
                <dd>{{ selectedGroup.terminal.rule.dir }}</dd>
              </div>
              <div>
                <dt>线径</dt>
                <dd>{{ ruleWireText(selectedGroup.terminal.rule.wire) }}</dd>
              </div>
              <div v-if="selectedGroup.terminal.rule.aliases?.length">
                <dt>别名</dt>
                <dd>{{ selectedGroup.terminal.rule.aliases.join(' / ') }}</dd>
              </div>
              <div v-if="selectedGroup.terminal.rule.note">
                <dt>说明</dt>
                <dd>{{ selectedGroup.terminal.rule.note }}</dd>
              </div>
            </dl>
          </div>

          <div class="detail-card">
            <div class="card-title">出现位置</div>
            <div class="occ-nav">
              <button
                type="button"
                class="occ-btn"
                :disabled="selectedOccurrences.length <= 1"
                @click="stepOccurrence(-1)"
              >‹ 上一处</button>
              <span class="occ-pos">{{ occIndex + 1 }} / {{ selectedOccurrences.length }}</span>
              <button
                type="button"
                class="occ-btn"
                :disabled="selectedOccurrences.length <= 1"
                @click="stepOccurrence(1)"
              >下一处 ›</button>
            </div>
            <div class="occ-list">
              <button
                v-for="(occ, idx) in selectedOccurrences"
                :key="occ.item.id"
                type="button"
                class="occ-item"
                :class="{ active: idx === occIndex }"
                @click="jumpToOccurrence(idx)"
              >
                <span class="occ-no">{{ idx + 1 }}</span>
                <span class="occ-coord">{{ coordText(occ) }}</span>
              </button>
            </div>
            <div class="active-coord">
              当前框：{{ coordText(activeOccurrence) }}
            </div>
          </div>
        </div>
      </aside>
    </div>

    <PdfReaderRulesDialog
      v-model="rulesOpen"
      :config="config"
      :book-label="bookLabel"
      @save="saveRules"
    />
  </div>
</template>

<style scoped>
.reader-workbench {
  --rd-bg: #f3f5f9;
  --rd-panel: #ffffff;
  --rd-panel-2: #fafbfd;
  --rd-hover: #f3f6fb;
  --rd-line: #e0e5ee;
  --rd-line-soft: #ecf0f5;
  --rd-text: #1d2433;
  --rd-text2: #3b4557;
  --rd-muted: #697589;
  --rd-faint: #98a3b3;
  --rd-accent: #4a69bd;
  --rd-accent-soft: #eaf0fb;
  --rd-accent-border: #c6d5f3;
  --rd-accent-ink: #34509b;
  --rd-ok: #2c8860;
  --rd-ok-soft: #e9f6ef;
  --rd-warn: #aa7318;
  --rd-warn-soft: #fff6e5;
  --rd-mono: Consolas, 'Cascadia Mono', 'Courier New', monospace;

  flex: 1;
  min-height: 0;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--rd-bg);
  color: var(--rd-text);
  font-size: 13px;
  line-height: 1.45;
}
:global(:root[data-theme='dark']) .reader-workbench {
  --rd-bg: #11141a;
  --rd-panel: #1b1f27;
  --rd-panel-2: #171b22;
  --rd-hover: #222834;
  --rd-line: #2e3542;
  --rd-line-soft: #262c37;
  --rd-text: #e7ebf3;
  --rd-text2: #cbd3df;
  --rd-muted: #95a0b2;
  --rd-faint: #6f7a8c;
  --rd-accent: #7f9be0;
  --rd-accent-soft: #243152;
  --rd-accent-border: #3e5280;
  --rd-accent-ink: #abc2f5;
  --rd-ok: #76c99d;
  --rd-ok-soft: #1c3328;
  --rd-warn: #efb454;
  --rd-warn-soft: #332b1b;
}
.rd-bar {
  flex: none;
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 42px;
  padding: 6px 12px;
  border-bottom: 1px solid var(--rd-line);
  background: var(--rd-panel);
  box-sizing: border-box;
  flex-wrap: wrap;
}
.rd-btn {
  height: 28px;
  padding: 0 11px;
  border: 1px solid var(--rd-line);
  border-radius: 6px;
  background: var(--rd-panel);
  color: var(--rd-text2);
  font-size: 12px;
  cursor: pointer;
  white-space: nowrap;
}
.rd-btn:hover:not(:disabled) {
  border-color: var(--rd-accent);
  color: var(--rd-accent-ink);
}
.rd-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.rd-btn.primary {
  background: var(--rd-accent);
  border-color: var(--rd-accent);
  color: #fff;
}
.rd-btn.primary:hover:not(:disabled) {
  color: #fff;
  filter: brightness(1.04);
}
.rd-btn.on {
  background: var(--rd-accent-soft);
  border-color: var(--rd-accent-border);
  color: var(--rd-accent-ink);
}
.rd-btn.slim {
  width: 28px;
  padding: 0;
  font-size: 15px;
  line-height: 1;
}
.rd-file {
  max-width: 260px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-weight: 600;
  color: var(--rd-text);
}
.rd-sep {
  width: 1px;
  height: 18px;
  background: var(--rd-line);
}
.rd-page {
  font-size: 12px;
  color: var(--rd-text2);
  white-space: nowrap;
}
.rd-chip {
  padding: 1px 7px;
  border-radius: 999px;
  background: var(--rd-ok-soft);
  color: var(--rd-ok);
  font-size: 11px;
  white-space: nowrap;
}
.rd-meta {
  font-size: 12px;
  color: var(--rd-muted);
  white-space: nowrap;
}
.rd-fill {
  flex: 1;
  min-width: 4px;
}
.rd-main {
  flex: 1;
  min-height: 0;
  display: flex;
  position: relative;
}
.rd-left {
  width: 272px;
  flex: none;
  display: flex;
  flex-direction: column;
  border-right: 1px solid var(--rd-line);
  background: var(--rd-panel);
  min-height: 0;
}
.rd-right {
  width: 310px;
  flex: none;
  display: flex;
  flex-direction: column;
  border-left: 1px solid var(--rd-line);
  background: var(--rd-panel);
  min-height: 0;
}
.rd-search {
  position: relative;
  padding: 8px 10px;
  border-bottom: 1px solid var(--rd-line-soft);
  flex: none;
}
.rd-search input {
  width: 100%;
  box-sizing: border-box;
  height: 28px;
  padding: 0 24px 0 8px;
  border: 1px solid var(--rd-line);
  border-radius: 6px;
  background: var(--rd-panel-2);
  color: var(--rd-text);
  font-size: 12px;
  outline: none;
}
.rd-search input:focus {
  border-color: var(--rd-accent);
  background: var(--rd-panel);
}
.clear-btn {
  position: absolute;
  right: 15px;
  top: 13px;
  width: 18px;
  height: 18px;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--rd-muted);
  cursor: pointer;
  line-height: 1;
}
.rd-side-empty {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px 18px;
  color: var(--rd-muted);
  text-align: center;
  font-size: 12px;
  line-height: 1.7;
}
.rd-cats {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 6px 6px 14px;
}
.rd-cat {
  margin-bottom: 4px;
}
.rd-cat-head {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 5px;
  padding: 6px 6px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--rd-text);
  cursor: pointer;
  text-align: left;
}
.rd-cat-head:hover {
  background: var(--rd-hover);
}
.caret {
  display: inline-block;
  width: 12px;
  font-size: 11px;
  color: var(--rd-muted);
  transform: rotate(90deg);
  transition: transform 0.12s;
}
.caret.closed {
  transform: rotate(0deg);
}
.cat-name {
  font-weight: 600;
  font-size: 12px;
}
.cat-tag {
  font-size: 10px;
  padding: 0 4px;
  border-radius: 3px;
  background: var(--rd-accent-soft);
  color: var(--rd-accent-ink);
}
.cat-tag.muted {
  background: var(--rd-hover);
  color: var(--rd-muted);
}
.cat-count {
  margin-left: auto;
  font-size: 11px;
  color: var(--rd-faint);
  white-space: nowrap;
}
.rd-groups {
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 1px 0 4px 14px;
}
.rd-cat-empty {
  padding: 4px 8px 6px;
  font-size: 11px;
  color: var(--rd-faint);
}
.rd-group {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 7px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
  color: var(--rd-text2);
  cursor: pointer;
  text-align: left;
}
.rd-group:hover {
  background: var(--rd-hover);
}
.rd-group.active {
  background: var(--rd-accent-soft);
  border-color: var(--rd-accent-border);
  color: var(--rd-accent-ink);
}
.group-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12px;
}
.group-side {
  display: flex;
  align-items: center;
  gap: 4px;
  flex: none;
}
.group-count {
  min-width: 16px;
  padding: 0 4px;
  border-radius: 999px;
  background: var(--rd-hover);
  color: var(--rd-muted);
  font-size: 10px;
  text-align: center;
}
.rd-group.active .group-count {
  background: var(--rd-panel);
}
.match-tag {
  font-size: 10px;
  padding: 0 4px;
  border-radius: 3px;
  background: var(--rd-ok-soft);
  color: var(--rd-ok);
  white-space: nowrap;
}
.match-tag.prefix {
  background: var(--rd-warn-soft);
  color: var(--rd-warn);
}
.rd-stage {
  flex: 1;
  min-width: 0;
  min-height: 0;
  position: relative;
  background:
    radial-gradient(circle, rgba(120, 135, 160, 0.16) 1px, transparent 1px) 0 0 / 18px 18px,
    var(--rd-bg);
}
.rd-empty {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 10px;
  padding: 24px;
  text-align: center;
  color: var(--rd-muted);
}
.empty-title {
  font-size: 16px;
  font-weight: 600;
  color: var(--rd-text);
}
.rd-empty p {
  margin: 0;
  max-width: 460px;
  font-size: 12px;
  line-height: 1.7;
}
.empty-error {
  color: #d24a41;
}
.rd-viewport {
  position: absolute;
  inset: 0;
  overflow: hidden;
  cursor: grab;
  touch-action: none;
  user-select: none;
}
.rd-viewport.dragging {
  cursor: grabbing;
}
.rd-layer {
  position: absolute;
  background: #fff;
  box-shadow: 0 12px 30px rgba(25, 35, 55, 0.14);
  box-sizing: border-box;
}
.rd-page-img {
  width: 100%;
  height: 100%;
  display: block;
  pointer-events: none;
  user-select: none;
  -webkit-user-drag: none;
}
/* 当前可见区按矢量内容重渲染的高清层：绝对定位盖在概览图对应子区域上 */
.rd-page-detail {
  position: absolute;
  max-width: none;
  display: block;
  pointer-events: none;
  user-select: none;
  -webkit-user-drag: none;
  image-rendering: auto;
}
.rd-box {
  position: absolute;
  box-sizing: border-box;
  border: 1.5px dashed rgba(232, 121, 47, 0.78);
  background: rgba(232, 121, 47, 0.08);
  border-radius: 2px;
  pointer-events: none;
}
.rd-box.active {
  border: 2px solid #e5452f;
  background: rgba(229, 69, 47, 0.18);
  box-shadow:
    0 0 0 2px rgba(255, 255, 255, 0.8),
    0 0 12px rgba(229, 69, 47, 0.45);
}
.rd-box-label {
  position: absolute;
  left: 0;
  bottom: 100%;
  margin-bottom: 2px;
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  padding: 1px 5px;
  border-radius: 3px;
  background: #e5452f;
  color: #fff;
  font-size: 11px;
  line-height: 1.5;
}
.rd-loading {
  position: absolute;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 14px;
  border: 1px solid var(--rd-line);
  border-radius: 8px;
  background: var(--rd-panel);
  color: var(--rd-muted);
  font-size: 12px;
  box-shadow: 0 4px 14px rgba(25, 35, 55, 0.08);
  pointer-events: none;
}
.spinner {
  width: 14px;
  height: 14px;
  border: 2px solid var(--rd-line);
  border-top-color: var(--rd-accent);
  border-radius: 50%;
  animation: rd-spin 0.9s linear infinite;
}
@keyframes rd-spin {
  to {
    transform: rotate(360deg);
  }
}
.rd-zoom {
  position: absolute;
  right: 14px;
  bottom: 14px;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 3px;
  border: 1px solid var(--rd-line);
  border-radius: 8px;
  background: color-mix(in srgb, var(--rd-panel) 92%, transparent);
  box-shadow: 0 4px 14px rgba(25, 35, 55, 0.1);
  z-index: 2;
}
.rd-zoom button {
  min-width: 26px;
  height: 26px;
  padding: 0 6px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--rd-text2);
  font-size: 14px;
  cursor: pointer;
}
.rd-zoom button:hover {
  background: var(--rd-hover);
}
.rd-zoom .fit-btn {
  font-size: 11px;
}
.zoom-val {
  min-width: 42px;
  text-align: center;
  font-size: 11px;
  color: var(--rd-muted);
  font-variant-numeric: tabular-nums;
}
.rd-right-head {
  flex: none;
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 10px 12px 8px;
  border-bottom: 1px solid var(--rd-line-soft);
}
.rd-right-head strong {
  font-size: 13px;
}
.rd-right-sub {
  font-size: 11px;
  color: var(--rd-muted);
}
.rd-detail {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 10px 12px 18px;
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.detail-card {
  border: 1px solid var(--rd-line-soft);
  border-radius: 8px;
  background: var(--rd-panel-2);
  padding: 10px 12px;
}
.detail-cat {
  font-size: 11px;
  color: var(--rd-muted);
  margin-bottom: 4px;
}
.detail-text {
  font-size: 17px;
  font-weight: 700;
  word-break: break-all;
  color: var(--rd-text);
}
.detail-count {
  margin-top: 5px;
  font-size: 11px;
  color: var(--rd-muted);
}
.card-title {
  font-size: 12px;
  font-weight: 600;
  color: var(--rd-text);
  margin-bottom: 8px;
}
.term-card {
  border-color: var(--rd-accent-border);
  background: var(--rd-accent-soft);
}
.term-row {
  display: flex;
  gap: 10px;
  margin-bottom: 8px;
}
.term-kv {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 1px;
  padding: 5px 8px;
  border-radius: 6px;
  background: var(--rd-panel);
}
.term-kv small {
  font-size: 10px;
  color: var(--rd-muted);
}
.term-kv strong {
  font-size: 13px;
  color: var(--rd-accent-ink);
}
.prefix-explain {
  margin-bottom: 8px;
  padding: 6px 8px;
  border-radius: 6px;
  background: var(--rd-warn-soft);
  color: var(--rd-warn);
  font-size: 12px;
  line-height: 1.5;
}
.term-dl {
  margin: 0;
  display: flex;
  flex-direction: column;
  gap: 5px;
}
.term-dl > div {
  display: flex;
  gap: 10px;
  font-size: 12px;
}
.term-dl dt {
  flex: none;
  width: 62px;
  color: var(--rd-muted);
}
.term-dl dd {
  margin: 0;
  min-width: 0;
  flex: 1;
  word-break: break-word;
  color: var(--rd-text2);
}
.occ-nav {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 8px;
}
.occ-btn {
  flex: 1;
  height: 26px;
  border: 1px solid var(--rd-line);
  border-radius: 6px;
  background: var(--rd-panel);
  color: var(--rd-text2);
  font-size: 11px;
  cursor: pointer;
}
.occ-btn:hover:not(:disabled) {
  border-color: var(--rd-accent);
  color: var(--rd-accent-ink);
}
.occ-btn:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.occ-pos {
  min-width: 44px;
  text-align: center;
  font-size: 11px;
  color: var(--rd-muted);
  font-variant-numeric: tabular-nums;
}
.occ-list {
  display: flex;
  flex-direction: column;
  gap: 3px;
  max-height: 190px;
  overflow: auto;
}
.occ-item {
  display: flex;
  align-items: center;
  gap: 7px;
  width: 100%;
  padding: 4px 6px;
  border: 1px solid transparent;
  border-radius: 5px;
  background: transparent;
  color: var(--rd-text2);
  font-size: 11px;
  text-align: left;
  cursor: pointer;
}
.occ-item:hover {
  background: var(--rd-hover);
}
.occ-item.active {
  background: var(--rd-accent-soft);
  border-color: var(--rd-accent-border);
  color: var(--rd-accent-ink);
}
.occ-no {
  flex: none;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--rd-hover);
  font-size: 10px;
  line-height: 16px;
  text-align: center;
}
.occ-item.active .occ-no {
  background: var(--rd-accent);
  color: #fff;
}
.occ-coord {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}
.active-coord {
  margin-top: 8px;
  padding-top: 7px;
  border-top: 1px dashed var(--rd-line);
  font-size: 11px;
  color: var(--rd-muted);
  line-height: 1.5;
  font-variant-numeric: tabular-nums;
}
@media (max-width: 900px) {
  .rd-left,
  .rd-right {
    position: absolute;
    top: 0;
    bottom: 0;
    z-index: 4;
    box-shadow: 0 8px 26px rgba(20, 30, 50, 0.18);
  }
  .rd-left {
    left: 0;
    width: min(76vw, 280px);
  }
  .rd-right {
    right: 0;
    width: min(80vw, 300px);
  }
  .rd-file {
    max-width: 150px;
  }
  .rd-meta {
    display: none;
  }
}
</style>
