<script setup lang="ts">
/**
 * PDF 取图面板（镜像旧版 gpui 的 `pdf_window/`）。
 *
 * 这里只做三件事：把后端渲染出来的 PNG 画到 canvas、让人在页面上拖出若干块、
 * 把**页面比例矩形**（0~1，不是像素）交给 `pdf_attach_rects`。
 * 用比例而不是像素：屏幕上缩放 / 平移成什么样都不影响裁剪结果 —— 后端还会按
 * 2.6 倍重渲染再裁，裁出来的图比屏幕上看到的更清晰。
 *
 * 这个组件跑在**独立窗口**（`label = "pdf"`）里，**不依赖应用外壳**（不读 store、
 * 不 import 视图层）：编号 / 名称 / 页次从 `pdfWindowContext()` 问，主窗口换编号时
 * 后端广播 `carre:pdf-code`，收到后重新问一次上下文（名称和页次跟着换）。
 *
 * 一个标准的「零件图 + 技术条件」常常分在两页上，所以框允许跨页：每块自带
 * `page`，同一个槽位的几块由后端上下拼成一张图，不用翻回去重框。
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref, shallowRef } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'

import { errorText } from '../../api/ipc'
import {
  pdfAttachRects,
  pdfLast,
  pdfOpen,
  pdfPageIndex,
  pdfRender,
  pdfSetOffset,
  pdfWindowContext,
  type PdfSlotBatch
} from '../../api/pdf'
import { toastError, toastOk } from '../../ui/feedback'

/** 槽位顺序（也是 chips 的顺序）。 */
const SLOTS = ['标准件', '技术条件', '规格'] as const
type SlotName = (typeof SLOTS)[number]

/**
 * 三个槽位的强调色：圆点、chip 边框、画布上的框、左上角徽章必须是同一套色，
 * 否则「这块归哪儿」得靠读字。
 *
 * 写在这里而不是 CSS 变量里：颜色要同时喂给 canvas（`fillStyle` / `strokeStyle`）
 * 和 DOM（内联样式），canvas 拿不到 CSS 变量的值还得绕一圈读计算样式。
 */
const SLOT_COLORS: Record<SlotName, string> = {
  标准件: '#4a69bd',
  技术条件: '#2f9e6f',
  规格: '#c8863c'
}

/**
 * 渲染倍率（1 倍 = 72 DPI，2.6 倍 ≈ 187 DPI）。
 *
 * 它同时是**裁剪图的来源分辨率**：技术条件那类小字裁下来还要能看清，低于
 * 2 倍不够用；再高则一次渲染几十兆，翻页会明显卡。后端裁剪用的是同一个倍率，
 * 所以屏幕上这张位图的像素数就是后端要裁的像素数（判断"框太小"用得上）。
 */
const RENDER_SCALE = 2.6

/** 后端裁剪的下限：比例乘回位图像素后小于这个数，它会直接报「框选区域太小」。 */
const MIN_CROP_PX = 6

/** 缩放倍率（相对「整页适应」）的上下限：太小找不到图，太大就剩几个像素。 */
const ZOOM_MIN = 0.2
const ZOOM_MAX = 8

interface Point {
  x: number
  y: number
}

/** 一块裁剪框：`page` 是 0-based 页下标，其余是**页面比例**（0~1，左上原点）。 */
interface CropRect {
  page: number
  x: number
  y: number
  w: number
  h: number
  slot: SlotName
}

// ---------------------------------------------------------------------------
// 状态
// ---------------------------------------------------------------------------

const host = ref<HTMLDivElement | null>(null)
const canvas = ref<HTMLCanvasElement | null>(null)
let ctx2d: CanvasRenderingContext2D | null = null

/** 当前页的位图（2.6 倍渲染的 PNG 解出来的）。shallowRef：几何计算要跟着它变，但位图本身不该被代理。 */
const bitmap = shallowRef<ImageBitmap | null>(null)

const code = ref('')
const name = ref('')
/** 手册印的页次（0 = 没录）。 */
const pageNo = ref(0)
const slot = ref<SlotName>('标准件')

const path = ref('')
const pages = ref(0)
/** 0-based 页下标（界面上一律 +1 显示）。 */
const index = ref(0)
/** 这份 PDF 记的页码偏移：手册页次 = PDF 下标 + 1 + 偏移。 */
const offset = ref(0)

const loading = ref(false)
const rendering = ref(false)
const attaching = ref(false)
/** 渲染 / 打开失败的原文；有它时画布中间压一句话。 */
const errorMessage = ref('')
const status = ref('正在打开 PDF…')

const rects = ref<CropRect[]>([])

/** 画布 CSS 尺寸（由 ResizeObserver 维护）。 */
const cw = ref(1)
const ch = ref(1)

/** 相对「整页适应」的缩放倍率：整页 = 1，所以窗口一变整页自动重新适应。 */
const zoom = ref(1)
const fitMode = ref(true)
/** 显示旋转（只转显示，不改文件）：0 / 90 / 180 / 270，顺时针。 */
const rotation = ref(0)
/** 页面中心相对画布中心的偏移（CSS 像素）。 */
const pan = reactive<Point>({ x: 0, y: 0 })
/** 光标在画布里的位置（CSS 像素），状态栏显示「页内坐标」用。 */
const pointer = ref<Point | null>(null)

type DragMode = 'none' | 'crop' | 'pan'
const dragMode = ref<DragMode>('none')
/** 拖动中的框：起点 / 终点都是页面比例，松手立刻清空（它当场变成实心框）。 */
const cropFrom = ref<Point | null>(null)
const cropTo = ref<Point | null>(null)
/** 右键平移的起点快照。 */
const panFrom = reactive({ x: 0, y: 0, panX: 0, panY: 0 })

let observer: ResizeObserver | null = null
let unlistenCode: UnlistenFn | null = null
/** 渲染请求号：翻页快于渲染完成时，旧结果必须丢掉，否则会把新页覆盖成旧页。 */
let renderRequest = 0
let drawHandle: number | null = null

// ---------------------------------------------------------------------------
// 几何：页面比例 ⇄ 画布坐标
// ---------------------------------------------------------------------------

interface Geometry {
  /** 页面（旋转后）在画布上的中心。 */
  cx: number
  cy: number
  /** 源图 1 像素 → 画布 CSS 像素。 */
  scale: number
  /** 显示旋转，弧度（画布坐标里正角是顺时针）。 */
  rad: number
  /** 旋转后的显示宽高。 */
  dw: number
  dh: number
}

/**
 * 页面在画布上的落点。旋转 + 缩放 + 平移都只在这里算一次，
 * 绘制和「屏幕坐标 → 页面比例」的换算共用它，两边不会各算一套而对不上。
 */
const geometry = computed<Geometry>(() => {
  const bmp = bitmap.value
  const rad = (rotation.value * Math.PI) / 180
  if (!bmp) return { cx: cw.value / 2, cy: ch.value / 2, scale: 1, rad, dw: 0, dh: 0 }
  const swap = rotation.value % 180 !== 0
  const rw = swap ? bmp.height : bmp.width
  const rh = swap ? bmp.width : bmp.height
  // 竖版手册页按宽度适应只会露出中间一段：整页适应要宽高同时装得下
  const fit = Math.min(cw.value / rw, ch.value / rh)
  const scale = fit * zoom.value
  return {
    cx: cw.value / 2 + pan.x,
    cy: ch.value / 2 + pan.y,
    scale,
    rad,
    dw: rw * scale,
    dh: rh * scale
  }
})

/** 页面比例（0~1）→ 画布 CSS 坐标。越界的比例也照算，拖动时把框夹到页面内要用。 */
function pageToScreen(u: number, v: number): Point {
  const bmp = bitmap.value
  if (!bmp) return { x: 0, y: 0 }
  const g = geometry.value
  const lx = (u - 0.5) * bmp.width * g.scale
  const ly = (v - 0.5) * bmp.height * g.scale
  const cos = Math.cos(g.rad)
  const sin = Math.sin(g.rad)
  return { x: g.cx + lx * cos - ly * sin, y: g.cy + lx * sin + ly * cos }
}

/** 画布 CSS 坐标 → 页面比例（可能越界，调用方自己夹到 0~1）。 */
function screenToPage(x: number, y: number): Point {
  const bmp = bitmap.value
  const g = geometry.value
  if (!bmp || g.scale <= 0) return { x: 0, y: 0 }
  const dx = (x - g.cx) / g.scale
  const dy = (y - g.cy) / g.scale
  const cos = Math.cos(-g.rad)
  const sin = Math.sin(-g.rad)
  const lx = dx * cos - dy * sin
  const ly = dx * sin + dy * cos
  return { x: lx / bmp.width + 0.5, y: ly / bmp.height + 0.5 }
}

function clampToPage(point: Point): Point {
  return { x: Math.min(1, Math.max(0, point.x)), y: Math.min(1, Math.max(0, point.y)) }
}

/** 别让页面被整块推出视野之外，不然用户找不到图了。 */
function clampPan(): void {
  const g = geometry.value
  if (g.dw <= 0 || g.dh <= 0) return
  const limitX = Math.max(0, (g.dw - cw.value) / 2) + g.dw * 0.4
  const limitY = Math.max(0, (g.dh - ch.value) / 2) + g.dh * 0.4
  pan.x = Math.min(limitX, Math.max(-limitX, pan.x))
  pan.y = Math.min(limitY, Math.max(-limitY, pan.y))
}

// ---------------------------------------------------------------------------
// 派生显示值
// ---------------------------------------------------------------------------

const pageRects = computed(() => rects.value.filter((rect) => rect.page === index.value))

/** 拖动中的虚线框（页面比例）。松手后为 null —— 不留"选中态"。 */
const liveRect = computed(() => {
  const from = cropFrom.value
  const to = cropTo.value
  if (!from || !to) return null
  return {
    x: Math.min(from.x, to.x),
    y: Math.min(from.y, to.y),
    w: Math.abs(from.x - to.x),
    h: Math.abs(from.y - to.y)
  }
})

interface Badge {
  /** 在 `rects` 里的下标（删除时用）。 */
  index: number
  left: number
  top: number
  label: string
  color: string
}

/** 每块左上角的小徽章：点一下删掉这一块（和旧版一样，不弹确认）。 */
const badges = computed<Badge[]>(() => {
  if (!bitmap.value) return []
  const out: Badge[] = []
  for (const rect of pageRects.value) {
    const pos = pageToScreen(rect.x, rect.y)
    out.push({
      index: rects.value.indexOf(rect),
      left: pos.x,
      top: pos.y,
      label: `${rect.slot} ×`,
      color: SLOT_COLORS[rect.slot]
    })
  }
  return out
})

const title = computed(() =>
  name.value ? `${code.value} · ${name.value}` : code.value || 'PDF 取图'
)

const fileName = computed(() => {
  const full = path.value
  if (!full) return '还没有打开 PDF'
  const parts = full.split(/[\\/]/)
  return parts[parts.length - 1] || full
})

function signed(value: number): string {
  return value >= 0 ? `+${value}` : `${value}`
}

/** 状态栏那句「手册 P? = PDF 第 ? 页」。 */
const pageLine = computed(() => {
  const pdfPage = index.value + 1
  if (pageNo.value > 0) {
    return `手册 P${pageNo.value} → PDF 第 ${pdfPage} 页（偏移 ${signed(offset.value)}）`
  }
  const total = pages.value > 0 ? ` / ${pages.value}` : ''
  return `PDF 第 ${pdfPage} 页${total} · 这个编号没有页次，自己翻到那页再「对齐」`
})

const hintText = computed(() => {
  if (errorMessage.value) return errorMessage.value
  if (bitmap.value) return ''
  if (loading.value) return '正在打开 PDF…'
  if (rendering.value) return `正在渲染第 ${index.value + 1} 页…`
  if (!path.value) return '还没有打开 PDF：点上面「打开 PDF…」选一份标准手册'
  return '还没有页面'
})

const note = computed(() => {
  const bmp = bitmap.value
  if (!bmp) return ''
  // 倍率是「屏幕上 1 个源像素占几个 CSS 像素」，所以整页适应用竖版手册时只有 20%~30%，
  // 那个数才是真实的放大倍数（不是相对整页的 100%）。
  const zoomText = `显示 ${Math.round(geometry.value.scale * 100)}%`
  const parts = [`第 ${index.value + 1} 页 · ${bmp.width}×${bmp.height}`]
  parts.push(fitMode.value ? `${zoomText}（整页）` : zoomText)
  const p = pointer.value
  if (p) {
    const ratio = screenToPage(p.x, p.y)
    if (ratio.x >= 0 && ratio.x <= 1 && ratio.y >= 0 && ratio.y <= 1) {
      parts.push(`页内 ${Math.round(ratio.x * bmp.width)}, ${Math.round(ratio.y * bmp.height)}`)
    }
  }
  return parts.join(' · ')
})

function slotCount(slotName: SlotName): number {
  return rects.value.filter((rect) => rect.slot === slotName).length
}

function percent(ratio: number): string {
  return `${(ratio * 100).toFixed(1)}%`
}

// ---------------------------------------------------------------------------
// 绘制
// ---------------------------------------------------------------------------

function cssVar(name: string, fallback: string): string {
  const value = getComputedStyle(document.documentElement).getPropertyValue(name).trim()
  return value || fallback
}

/** `#4a69bd` / `#abc` → `rgba(...)`：画布上的半透明填充只能这么给。 */
function hexToRgba(color: string, alpha: number): string {
  const hex = color.replace('#', '')
  const full =
    hex.length === 3
      ? hex
          .split('')
          .map((ch) => ch + ch)
          .join('')
      : hex
  const value = Number.parseInt(full, 16)
  if (full.length !== 6 || !Number.isFinite(value)) return color
  return `rgba(${(value >> 16) & 0xff}, ${(value >> 8) & 0xff}, ${value & 0xff}, ${alpha})`
}

/** 一帧里可能被调好几次（拖动、缩放），合并成一次 rAF，别一像素画一遍。 */
function scheduleDraw(): void {
  if (drawHandle !== null) return
  drawHandle = requestAnimationFrame(() => {
    drawHandle = null
    draw()
  })
}

function draw(): void {
  const c = ctx2d
  if (!c) return
  const dpr = window.devicePixelRatio || 1
  c.setTransform(dpr, 0, 0, dpr, 0, 0)
  c.clearRect(0, 0, cw.value, ch.value)
  const bmp = bitmap.value
  if (!bmp) return
  const g = geometry.value
  if (g.scale <= 0) return

  /**
   * 画一块框。线宽 / 虚线间隔都得除以 scale：坐标系已经被放大过，
   * 不折回去的话放大时框线会跟着变成粗黑边。
   */
  const paint = (
    rect: { x: number; y: number; w: number; h: number },
    color: string,
    dashed: boolean
  ): void => {
    const x = rect.x * bmp.width
    const y = rect.y * bmp.height
    const w = rect.w * bmp.width
    const h = rect.h * bmp.height
    c.fillStyle = hexToRgba(color, dashed ? 0.12 : 0.16)
    c.fillRect(x, y, w, h)
    c.strokeStyle = color
    c.lineWidth = (dashed ? 1.5 : 1.2) / g.scale
    c.setLineDash(dashed ? [6 / g.scale, 4 / g.scale] : [])
    c.strokeRect(x, y, w, h)
  }

  c.save()
  // 坐标系搬到页面上（含旋转 + 缩放 + 平移）：之后一律用「页面像素」说话
  c.translate(g.cx, g.cy)
  c.rotate(g.rad)
  c.scale(g.scale, g.scale)
  c.translate(-bmp.width / 2, -bmp.height / 2)

  c.imageSmoothingEnabled = true
  c.drawImage(bmp, 0, 0)

  // 白纸压在浅底上，不描边看不出页面边界
  c.strokeStyle = 'rgba(0, 0, 0, 0.22)'
  c.lineWidth = 1 / g.scale
  c.setLineDash([])
  c.strokeRect(0, 0, bmp.width, bmp.height)

  // 已提交的框只画当前页的（别的页上的框翻回去才看得见）
  for (const rect of pageRects.value) paint(rect, SLOT_COLORS[rect.slot], false)

  // 拖动中的虚线框：松手就没了，所以只在这里画
  const live = liveRect.value
  if (live) paint(live, cssVar('--accent', '#4a69bd'), true)

  c.setLineDash([])
  c.restore()
}

/** 画布尺寸跟着容器走；位图按 devicePixelRatio 放大，不然高分屏上糊。 */
function applySize(): void {
  const cv = canvas.value
  const el = host.value
  if (!cv || !el || !el.clientWidth || !el.clientHeight) return
  const rect = cv.getBoundingClientRect()
  const w = Math.max(1, rect.width)
  const h = Math.max(1, rect.height)
  cw.value = w
  ch.value = h
  const dpr = window.devicePixelRatio || 1
  cv.width = Math.max(1, Math.round(w * dpr))
  cv.height = Math.max(1, Math.round(h * dpr))
  scheduleDraw()
}

// ---------------------------------------------------------------------------
// 打开 / 渲染
// ---------------------------------------------------------------------------

async function renderPage(): Promise<void> {
  if (!path.value) return
  const request = renderRequest + 1
  renderRequest = request
  const target = index.value
  rendering.value = true
  try {
    const bytes = await pdfRender(path.value, target, RENDER_SCALE)
    if (request !== renderRequest) return
    const next = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
    if (request !== renderRequest) {
      next.close()
      return
    }
    bitmap.value?.close()
    bitmap.value = next
    errorMessage.value = ''
    scheduleDraw()
  } catch (err) {
    if (request !== renderRequest) return
    // 旧页的图不能留在新页上：框是照着新页框的，配旧图会裁错地方
    bitmap.value?.close()
    bitmap.value = null
    errorMessage.value = `第 ${target + 1} 页渲染失败：${errorText(err)}`
    toastError(err, 'PDF 渲染失败')
    scheduleDraw()
  } finally {
    if (request === renderRequest) rendering.value = false
  }
}

async function loadPdf(target: string): Promise<void> {
  loading.value = true
  errorMessage.value = ''
  status.value = '正在打开 PDF…'
  try {
    const info = await pdfOpen(target)
    path.value = info.path
    pages.value = info.pages
    offset.value = info.offset
    // 框是照着上一份 PDF 框的：换文件就作废，别把 A 的框挂到 B 上
    rects.value = []
    cropFrom.value = null
    cropTo.value = null
    bitmap.value?.close()
    bitmap.value = null
    // 打开就翻到这个编号的页次（封面 / 目录 / 前言在前面，不跳就得自己翻几十页）
    const targetIndex =
      pageNo.value > 0 ? await pdfPageIndex(pageNo.value, info.offset, info.pages) : null
    index.value = Math.min(
      Math.max(0, targetIndex ?? info.lastPage ?? 0),
      Math.max(0, info.pages - 1)
    )
    fitPage()
    await renderPage()
    status.value = pageLine.value
    toastOk(`已打开 PDF：${fileName.value}（${info.pages} 页）`)
  } catch (err) {
    errorMessage.value = `PDF 打不开：${errorText(err)}`
    status.value = '换一份 PDF 试试（点上面「打开 PDF…」）'
    toastError(err, '打开 PDF 失败')
  } finally {
    loading.value = false
  }
}

async function pickPdf(): Promise<void> {
  try {
    const picked = await open({
      multiple: false,
      filters: [{ name: 'PDF', extensions: ['pdf'] }]
    })
    if (!picked || Array.isArray(picked)) return
    await loadPdf(picked)
  } catch (err) {
    toastError(err, '打开 PDF 失败')
  }
}

// ---------------------------------------------------------------------------
// 翻页 / 页次校准
// ---------------------------------------------------------------------------

async function gotoPage(next: number): Promise<void> {
  if (pages.value === 0) return
  const target = Math.min(Math.max(0, next), pages.value - 1)
  if (target === index.value && bitmap.value) return
  index.value = target
  // 换页重新按「整页」适应：手册是竖版，沿用上一页的缩放常常只看得见半页
  fitPage()
  errorMessage.value = ''
  status.value = pageLine.value
  await renderPage()
}

/** 上一页 / 下一页；一次一档的是翻页键，PageUp / PageDown 是一次 5 档。 */
function go(delta: number): void {
  if (pages.value === 0) return
  void gotoPage(index.value + delta)
}

/** 翻到这个编号的页次（手册印的页号 → PDF 下标）。 */
async function jumpToPageNo(): Promise<void> {
  if (pages.value === 0) {
    status.value = '还没有打开 PDF'
    return
  }
  try {
    const target =
      pageNo.value > 0 ? await pdfPageIndex(pageNo.value, offset.value, pages.value) : null
    if (target === null) {
      status.value = '这个编号没有页次，或者页次落在文件外面'
      return
    }
    await gotoPage(target)
    status.value = pageLine.value
  } catch (err) {
    toastError(err, '换算页次失败')
  }
}

/** 校准：把当前这一页认作「手册 P{页次}」，以后打开同一份 PDF 自动对上。 */
async function calibrate(): Promise<void> {
  if (!path.value) {
    status.value = '还没有打开 PDF'
    return
  }
  if (pageNo.value <= 0) {
    status.value = '这个编号没有页次，校准不了（在目录里「编辑条目」补一下页次）'
    return
  }
  try {
    offset.value = await pdfSetOffset(path.value, index.value + 1 - pageNo.value)
    status.value = `已校准：手册 P${pageNo.value} = PDF 第 ${index.value + 1} 页（这份 PDF 以后都按这个偏移）`
    toastOk(`页码偏移已记为 ${signed(offset.value)}`)
  } catch (err) {
    toastError(err, '保存页码偏移失败')
  }
}

/** 偏移 ±1：改完顺手跳到「页次」现在指向的那一页，看得出改没改对。 */
async function nudgeOffset(delta: number): Promise<void> {
  if (!path.value) {
    status.value = '还没有打开 PDF'
    return
  }
  try {
    offset.value = await pdfSetOffset(path.value, offset.value + delta)
    if (pageNo.value <= 0) {
      status.value = `偏移已改成 ${signed(offset.value)}（这个编号没有页次，跳不了）`
      return
    }
    const target = await pdfPageIndex(pageNo.value, offset.value, pages.value)
    if (target === null) {
      status.value = `偏移 ${signed(offset.value)} 时页次 P${pageNo.value} 落在文件外面了（共 ${pages.value} 页）`
      return
    }
    await gotoPage(target)
    status.value = `偏移 ${signed(offset.value)} → 跳到 PDF 第 ${target + 1} 页`
  } catch (err) {
    toastError(err, '调整页码偏移失败')
  }
}

// ---------------------------------------------------------------------------
// 缩放 / 旋转
// ---------------------------------------------------------------------------

function fitPage(): void {
  fitMode.value = true
  zoom.value = 1
  pan.x = 0
  pan.y = 0
  scheduleDraw()
}

/** 以画布上某个点为锚点缩放：锚点底下的页面内容不动，眼睛才不丢位置。 */
function zoomAt(factor: number, anchorX: number, anchorY: number): void {
  if (!bitmap.value) return
  const anchor = screenToPage(anchorX, anchorY)
  fitMode.value = false
  zoom.value = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, zoom.value * factor))
  const after = pageToScreen(anchor.x, anchor.y)
  pan.x += anchorX - after.x
  pan.y += anchorY - after.y
  clampPan()
  scheduleDraw()
}

function zoomStep(direction: number): void {
  zoomAt(direction > 0 ? 1.25 : 0.8, cw.value / 2, ch.value / 2)
}

function rotate(): void {
  if (rects.value.length > 0) {
    // 框存的是比例，转完还是"对的那块"，但用户会以为框跟着画面转没了 —— 跟旧版一样先拦住
    status.value = '先清空裁剪框再旋转（转了之后框的位置就对不上了）'
    return
  }
  rotation.value = (rotation.value + 90) % 360
  // 宽高对调了，重新按整页适应，不然只剩半页在外面
  fitPage()
  status.value = '已顺着时针转 90°'
}

// ---------------------------------------------------------------------------
// 框选 / 平移
// ---------------------------------------------------------------------------

function localPoint(event: MouseEvent): Point {
  const rect = canvas.value?.getBoundingClientRect()
  if (!rect) return { x: 0, y: 0 }
  return { x: event.clientX - rect.left, y: event.clientY - rect.top }
}

function onPointerDown(event: PointerEvent): void {
  if (!bitmap.value) return
  const p = localPoint(event)
  if (event.button === 0) {
    // 左键拖 = 框一块（徽章上的 pointerdown 自己 stop，不会走到这儿）
    dragMode.value = 'crop'
    const start = clampToPage(screenToPage(p.x, p.y))
    cropFrom.value = start
    cropTo.value = start
  } else if (event.button === 2) {
    // 右键拖 = 移动画面（左键被框选占了，旧版也是这个分工）
    dragMode.value = 'pan'
    panFrom.x = p.x
    panFrom.y = p.y
    panFrom.panX = pan.x
    panFrom.panY = pan.y
  } else {
    return
  }
  canvas.value?.setPointerCapture(event.pointerId)
}

function onPointerMove(event: PointerEvent): void {
  const p = localPoint(event)
  pointer.value = p
  if (dragMode.value === 'crop') {
    cropTo.value = clampToPage(screenToPage(p.x, p.y))
    scheduleDraw()
    return
  }
  if (dragMode.value === 'pan') {
    pan.x = panFrom.panX + (p.x - panFrom.x)
    pan.y = panFrom.panY + (p.y - panFrom.y)
    clampPan()
    scheduleDraw()
  }
}

function endCapture(pointerId: number): void {
  const cv = canvas.value
  if (cv?.hasPointerCapture(pointerId)) cv.releasePointerCapture(pointerId)
}

function onPointerUp(event: PointerEvent): void {
  const mode = dragMode.value
  dragMode.value = 'none'
  endCapture(event.pointerId)
  if (mode !== 'crop') return
  const live = liveRect.value
  // 松手立刻收掉虚线框：它当场变成下面那块实心框，不留任何"选中态"
  cropFrom.value = null
  cropTo.value = null
  if (live) commitRect(live)
  scheduleDraw()
}

/** 指针被系统收走（切窗口、触摸被抢）：按取消处理，别留一个跟手的半拉框。 */
function cancelDrag(): void {
  dragMode.value = 'none'
  cropFrom.value = null
  cropTo.value = null
  scheduleDraw()
}

function onPointerLeave(): void {
  pointer.value = null
}

function commitRect(rect: { x: number; y: number; w: number; h: number }): void {
  const bmp = bitmap.value
  if (!bmp) return
  // 位图就是后端 2.6 倍渲染出来的那一张：比例乘回去就是它要裁的像素数
  if (rect.w * bmp.width < MIN_CROP_PX || rect.h * bmp.height < MIN_CROP_PX) return
  rects.value.push({ page: index.value, ...rect, slot: slot.value })
  const size = `${percent(rect.w)}×${percent(rect.h)}`
  status.value = `第 ${rects.value.length} 块 → ${slot.value}（${size}）· 同一槽位的多块会上下拼成一张`
}

/** 滚轮到底能滚多远：页面超出画布的那一半（不足一屏就是 0，滚不动）。 */
const overflow = computed(() => {
  const g = geometry.value
  return {
    x: Math.max(0, (g.dw - cw.value) / 2),
    y: Math.max(0, (g.dh - ch.value) / 2)
  }
})

function onWheel(event: WheelEvent): void {
  if (!bitmap.value) return
  if (event.ctrlKey || event.metaKey) {
    // Ctrl + 滚轮 = 缩放：以光标为锚点，跟图片查看器手感一致
    const p = localPoint(event)
    if (event.deltaY !== 0) zoomAt(event.deltaY > 0 ? 0.87 : 1.15, p.x, p.y)
    return
  }
  // 滚轮 = 上下滚动这一页（跟右侧图片查看器同一手感），不再翻页 —— 翻页交给 ← / →。
  const span = overflow.value
  if (span.x <= 0 && span.y <= 0) {
    // 整页模式下页面本来就全在视野里，滚也没得滚：说一声，省得以为滚轮坏了
    status.value = '整页已经都看得见，没有可滚的部分；Ctrl+滚轮或 ＋ 放大之后就能滚'
    return
  }
  // deltaMode 1 = 「行」（部分鼠标 / 触控板），2 = 「页」，统一折算成像素
  const unit = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? ch.value : 1
  pan.x = Math.min(span.x, Math.max(-span.x, pan.x - event.deltaX * unit))
  pan.y = Math.min(span.y, Math.max(-span.y, pan.y - event.deltaY * unit))
  scheduleDraw()
}

// ---------------------------------------------------------------------------
// 槽位 / 清单 / 挂图
// ---------------------------------------------------------------------------

function isSlot(value: string): value is SlotName {
  return (SLOTS as readonly string[]).includes(value)
}

function selectSlot(next: SlotName): void {
  slot.value = next
  status.value = `之后框的区域归到「${next}」`
}

function chipStyle(item: SlotName): Record<string, string> {
  if (slot.value !== item) return {}
  // 选中的那个：边框和底色都用它自己的色，一眼看出"后面框的归哪儿"
  const color = SLOT_COLORS[item]
  return { borderColor: color, background: hexToRgba(color, 0.14) }
}

function removeRect(globalIndex: number): void {
  if (globalIndex < 0 || globalIndex >= rects.value.length) return
  rects.value.splice(globalIndex, 1)
  status.value = `已删掉第 ${globalIndex + 1} 块`
  scheduleDraw()
}

function undoRect(): void {
  const removed = rects.value.pop()
  status.value = removed ? `已撤回一块（${removed.slot}）` : '还没有框过区域'
  scheduleDraw()
}

function clearRects(): void {
  rects.value = []
  status.value = '已清空裁剪框'
  scheduleDraw()
}

/**
 * 生成并挂图：按槽位分组交给后端 —— 同一槽位的几块在那边上下拼成一张图，
 * 文件名固定 `{编号}-{槽位}-裁剪.png`，重裁就是覆盖上一张。
 */
async function attachRects(): Promise<void> {
  if (attaching.value) return
  if (!path.value) {
    status.value = '还没有打开 PDF：点上面「打开 PDF…」选一份标准手册'
    return
  }
  if (rects.value.length === 0) {
    status.value = '还没有框任何区域：在页面上拖一下'
    return
  }
  if (!code.value) {
    status.value = '编号是空的，不知道挂给谁'
    return
  }
  attaching.value = true
  status.value = `正在合成 ${rects.value.length} 块…`
  try {
    const batches: PdfSlotBatch[] = SLOTS.map((slotName) => ({
      slot: slotName,
      rects: rects.value
        .filter((rect) => rect.slot === slotName)
        .map((rect) => ({ page: rect.page, x: rect.x, y: rect.y, w: rect.w, h: rect.h }))
    })).filter((batch) => batch.rects.length > 0)

    const rows = await pdfAttachRects(
      code.value,
      path.value,
      pageNo.value > 0 ? pageNo.value : null,
      batches
    )
    rects.value = []
    scheduleDraw()
    status.value = `已挂上：${rows
      .map((row) => `${row.slot} ← ${row.width}×${row.height}（${row.count} 块）`)
      .join(' · ')}`
    toastOk(`已挂上：${rows.map((row) => row.slot).join('、')}`)
    // 广播给目录窗口，它收到后重新读这一条的挂图状态（同页的组员也一起更新）。
    // 广播失败不影响结果：图已经挂上去了，别把成功报成失败。
    for (const row of rows) {
      try {
        await emit('carre:image-attached', { code: code.value, slot: row.slot })
      } catch {
        /* 事件通道不可用就算了 */
      }
    }
  } catch (err) {
    // 失败时框必须留着：重新框一遍几十秒就没了
    status.value = `挂图失败：${errorText(err)}（框还留着，可以再试一次）`
    toastError(err, '生成并挂图失败')
  } finally {
    attaching.value = false
  }
}

// ---------------------------------------------------------------------------
// 上下文 / 键盘 / 生命周期
// ---------------------------------------------------------------------------

async function refreshContext(): Promise<void> {
  try {
    const context = await pdfWindowContext()
    if (context.code) code.value = context.code
    name.value = context.name
    pageNo.value = context.pageNo
    if (isSlot(context.slot)) slot.value = context.slot
    // 独立窗口的标题由前端维护：主窗口换编号时后端不会再设一次
    document.title = context.code ? `PDF 取图 · ${context.code}` : 'PDF 取图'
  } catch {
    /* 取不到上下文就先空着：自己开一份 PDF 也照样能框、能挂 */
  }
}

/** 主窗口换了编号（窗口已经开着时后端只广播事件，不再建窗口）。 */
async function applyCode(next: string, nextSlot?: string): Promise<void> {
  const target = next.trim().toUpperCase()
  if (!target && !nextSlot) return
  // 框是照着旧编号那页框出来的：换编号就作废，别把 A 的框挂到 B 上
  rects.value = []
  cropFrom.value = null
  cropTo.value = null
  await refreshContext()
  if (pages.value === 0) {
    status.value = '正在打开 PDF…（加载完会跳到这个编号的页次）'
    return
  }
  const targetIndex =
    pageNo.value > 0 ? await pdfPageIndex(pageNo.value, offset.value, pages.value) : null
  await gotoPage(targetIndex ?? 0)
  status.value = pageLine.value
  scheduleDraw()
}

async function closeWindow(): Promise<void> {
  try {
    await getCurrentWindow().close()
  } catch (err) {
    toastError(err, '关闭窗口失败')
  }
}

function onKeyDown(event: KeyboardEvent): void {
  const target = event.target as HTMLElement | null
  // 输入框里敲 0 / r 是打字，不是快捷键
  if (
    target &&
    (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)
  ) {
    return
  }
  const ctrl = event.ctrlKey || event.metaKey
  switch (event.key) {
    case 'Escape':
      if (rects.value.length > 0) {
        rects.value = []
        scheduleDraw()
        status.value = '已清空裁剪框（再按一次 Esc 关窗口）'
      } else {
        void closeWindow()
      }
      break
    case 'ArrowLeft':
      event.preventDefault()
      go(-1)
      break
    case 'PageUp':
      event.preventDefault()
      go(-5)
      break
    case 'ArrowRight':
      event.preventDefault()
      go(1)
      break
    case 'PageDown':
      event.preventDefault()
      go(5)
      break
    case '+':
    case '=':
      event.preventDefault()
      zoomStep(1)
      break
    case '-':
    case '_':
      event.preventDefault()
      zoomStep(-1)
      break
    case '0':
      event.preventDefault()
      fitPage()
      break
    case 'r':
    case 'R':
      if (!ctrl) rotate()
      break
    default:
      break
  }
}

onMounted(async () => {
  if (canvas.value) ctx2d = canvas.value.getContext('2d')
  applySize()
  observer = new ResizeObserver(applySize)
  if (host.value) observer.observe(host.value)
  window.addEventListener('keydown', onKeyDown)

  await refreshContext()
  try {
    unlistenCode = await listen<{ code?: string; slot?: string }>('carre:pdf-code', (event) => {
      void applyCode(event.payload?.code ?? '', event.payload?.slot)
    })
  } catch {
    /* 事件不可用就只靠窗口标题里的编号 */
  }

  // 上次打开过哪份 PDF 就接着用（旧版也是这个行为，进来就能框）
  try {
    const last = await pdfLast()
    if (last) {
      await loadPdf(last)
    } else {
      status.value = '还没有打开 PDF：点上面「打开 PDF…」选一份标准手册'
    }
  } catch {
    status.value = '还没有打开 PDF：点上面「打开 PDF…」选一份标准手册'
  }
  scheduleDraw()
})

onBeforeUnmount(() => {
  observer?.disconnect()
  observer = null
  if (drawHandle !== null) {
    cancelAnimationFrame(drawHandle)
    drawHandle = null
  }
  unlistenCode?.()
  unlistenCode = null
  window.removeEventListener('keydown', onKeyDown)
  bitmap.value?.close()
  bitmap.value = null
  ctx2d = null
})
</script>

<template>
  <div class="pane">
    <!-- 标题行：编号·名称 + 文件名（页数）+ 打开 / 关闭 -->
    <header class="head">
      <div class="row head-row">
        <span class="title">{{ title }}</span>
        <span class="file" :title="path">{{ fileName }}{{ pages > 0 ? `（${pages} 页）` : '' }}</span>
        <span class="fill" />
        <el-button @click="pickPdf">打开 PDF…</el-button>
        <el-button @click="closeWindow">关闭</el-button>
      </div>

      <!-- 翻页与页次校准 -->
      <div class="row head-row">
        <el-button :disabled="index <= 0" @click="go(-1)">◀ 上一页</el-button>
        <span class="page mono">PDF {{ pages > 0 ? index + 1 : '—' }}</span>
        <el-button :disabled="pages === 0 || index >= pages - 1" @click="go(1)">下一页 ▶</el-button>
        <span class="sep" />
        <el-button :disabled="pages === 0" @click="jumpToPageNo">回到页次</el-button>
        <el-button :disabled="!path" @click="calibrate">对齐到本页</el-button>
        <el-button :disabled="!path" @click="nudgeOffset(-1)">偏移 −</el-button>
        <el-button :disabled="!path" @click="nudgeOffset(1)">偏移 ＋</el-button>
      </div>

      <!-- 缩放 / 旋转 + 操作提示 + 页次说明 -->
      <div class="row head-row">
        <el-button :type="fitMode ? 'primary' : 'default'" @click="fitPage">整页</el-button>
        <el-button @click="zoomStep(-1)">－</el-button>
        <el-button @click="zoomStep(1)">＋</el-button>
        <el-button @click="rotate">旋转</el-button>
        <span class="sep" />
        <span class="tip">滚轮上下滚动 · Ctrl+滚轮缩放 · ←/→ 翻页</span>
        <span class="fill" />
        <span class="page-line">{{ pageLine }}</span>
      </div>
    </header>

    <div class="body">
      <!-- 画布：左键拖框 / 右键拖平移 / 滚轮上下滚动或缩放 -->
      <div ref="host" class="canvas-host" :class="{ panning: dragMode === 'pan' }">
        <canvas
          ref="canvas"
          @pointerdown="onPointerDown"
          @pointermove="onPointerMove"
          @pointerup="onPointerUp"
          @pointercancel="cancelDrag"
          @pointerleave="onPointerLeave"
          @wheel.prevent="onWheel"
          @contextmenu.prevent
        />
        <!-- 每块的左上角徽章：点一下就删掉这一块 -->
        <button
          v-for="badge in badges"
          :key="badge.index"
          type="button"
          class="badge"
          :style="{
            left: `${badge.left}px`,
            top: `${badge.top}px`,
            background: badge.color
          }"
          :title="`删掉这块（${badge.label}）`"
          @pointerdown.stop
          @click.stop="removeRect(badge.index)"
        >{{ badge.label }}</button>
        <div v-if="hintText" class="canvas-hint">{{ hintText }}</div>
      </div>

      <!-- 右侧面板：槽位 + 已框清单 + 生成并挂图 -->
      <aside class="panel">
        <div class="section-title">挂到哪个槽位</div>
        <div class="chips">
          <button
            v-for="item in SLOTS"
            :key="item"
            type="button"
            class="chip"
            :class="{ active: slot === item }"
            :style="chipStyle(item)"
            @click="selectSlot(item)"
          >
            <span class="dot" :style="{ background: SLOT_COLORS[item] }" />
            <span>{{ item }}</span>
            <span
              v-if="slotCount(item) > 0"
              class="chip-count"
              :style="{ background: SLOT_COLORS[item] }"
            >{{ slotCount(item) }}</span>
          </button>
        </div>

        <div class="count">已框 {{ rects.length }} 块</div>

        <el-scrollbar class="rect-scroll">
          <div class="rect-list">
            <p v-if="rects.length === 0" class="rect-empty">在页面上拖出要裁的区域；同一槽位的多块会上下拼成一张图</p>
            <div v-for="(rect, i) in rects" :key="i" class="rect-row">
              <span class="bar" :style="{ background: SLOT_COLORS[rect.slot] }" />
              <span class="rect-text">P{{ rect.page + 1 }} · {{ rect.slot }} · {{ percent(rect.w) }}×{{ percent(rect.h) }}</span>
              <button type="button" class="rect-del" title="删掉这块" @click="removeRect(i)">×</button>
            </div>
          </div>
        </el-scrollbar>

        <el-button
          type="primary"
          class="attach"
          :loading="attaching"
          :disabled="attaching"
          @click="attachRects"
        >{{ attaching ? '正在合成…' : '生成并挂图' }}</el-button>

        <div class="row">
          <el-button class="half" @click="undoRect">撤销</el-button>
          <el-button class="half" @click="clearRects">清空</el-button>
        </div>

        <div class="tip tail">左键拖＝框区域 · 右键拖＝移动画面 · 滚轮＝上下滚动 · Ctrl+滚轮＝缩放 · ←/→ 翻页</div>
      </aside>
    </div>

    <!-- 底部：状态 + 缩放 / 页内坐标 -->
    <footer class="status">
      <span class="status-text">{{ status }}</span>
      <span class="fill" />
      <span class="note">{{ note }}</span>
    </footer>
  </div>
</template>

<style scoped>
.pane {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--bg);
  color: var(--text);
  font-size: 13px;
}

/* ---------- 顶栏：三行，跟旧版 gpui 一致 ---------- */

.head {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 4px;
  padding: 8px 12px;
  background: var(--panel);
  border-bottom: 1px solid var(--border);
}

.head-row {
  gap: 6px;
}

.title {
  flex: none;
  font-size: 13px;
  font-weight: 700;
}

.file {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-size: 11px;
  color: var(--muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.page {
  flex: none;
  padding: 0 6px;
  font-size: 12px;
  color: var(--text);
}

.sep {
  flex: none;
  width: 1px;
  height: 16px;
  margin: 0 2px;
  background: var(--border);
}

.tip {
  font-size: 10px;
  color: var(--hint-text);
  white-space: nowrap;
}

.page-line {
  flex: none;
  max-width: 50%;
  overflow: hidden;
  font-size: 11px;
  color: var(--muted);
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* ---------- 主体：画布 + 右侧面板 ---------- */

.body {
  display: flex;
  flex: 1;
  min-height: 0;
}

.canvas-host {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  margin: 8px;
  background: var(--toolbar-bg);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
  cursor: crosshair;
}

.canvas-host.panning {
  cursor: grabbing;
}

canvas {
  position: absolute;
  inset: 0;
  display: block;
  /* canvas 是「替换元素」：只写 inset 不会像 div 那样被撑开（auto 宽高会退回 300×150），
     所以这里必须把 CSS 尺寸显式给成 100%，位图分辨率交给 JS 按 dpr 设。 */
  width: 100%;
  height: 100%;
  /* 触屏 / 触控笔拖动交给 pointer 事件自己处理，别被系统的滚动手势抢走 */
  touch-action: none;
}

/* 徽章固定在框的左上角（跟旧版一样）；超出画布的部分被 overflow 裁掉 */
.badge {
  position: absolute;
  display: flex;
  align-items: center;
  height: 16px;
  padding: 0 4px;
  font-family: inherit;
  font-size: 10px;
  font-weight: 700;
  line-height: 16px;
  color: var(--text-on-accent);
  white-space: nowrap;
  cursor: pointer;
  border: 0;
  border-radius: var(--radius-sm);
  opacity: 0.92;
}

.badge:hover {
  opacity: 1;
}

.canvas-hint {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 0 24px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--muted);
  text-align: center;
  pointer-events: none;
}

.panel {
  display: flex;
  flex: none;
  flex-direction: column;
  gap: 8px;
  width: 226px;
  min-height: 0;
  padding: 8px;
  background: var(--panel);
  border-left: 1px solid var(--border);
}

.section-title {
  font-size: 11px;
  font-weight: 600;
  color: var(--muted);
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.chip {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 3px 8px;
  font-family: inherit;
  font-size: 12px;
  color: var(--text);
  cursor: pointer;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.chip:hover {
  background: var(--row-hover);
}

.chip.active {
  font-weight: 600;
}

.dot {
  flex: none;
  width: 8px;
  height: 8px;
  border-radius: 50%;
}

.chip-count {
  min-width: 14px;
  padding: 0 3px;
  font-size: 10px;
  line-height: 14px;
  color: var(--text-on-accent);
  text-align: center;
  border-radius: 7px;
}

.count {
  font-size: 11px;
  color: var(--muted);
}

.rect-scroll {
  flex: 1;
  min-height: 0;
}

.rect-list {
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding-right: 2px;
}

.rect-empty {
  margin: 0;
  font-size: 11px;
  line-height: 1.6;
  color: var(--hint-text);
}

.rect-row {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 2px 0;
}

.bar {
  flex: none;
  width: 3px;
  height: 14px;
  border-radius: 2px;
}

.rect-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  font-family: var(--font-mono);
  font-size: 11px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.rect-del {
  flex: none;
  width: 16px;
  height: 16px;
  padding: 0;
  font-family: inherit;
  font-size: 12px;
  line-height: 1;
  color: var(--muted);
  cursor: pointer;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: var(--radius-sm);
}

.rect-del:hover {
  color: var(--danger);
  border-color: var(--danger);
}

.attach {
  width: 100%;
}

.half {
  flex: 1;
}

.tail {
  line-height: 1.5;
  white-space: normal;
}

/* ---------- 状态栏 ---------- */

.status {
  display: flex;
  flex: none;
  align-items: center;
  gap: 8px;
  padding: 4px 12px;
  font-size: 11px;
  color: var(--muted);
  background: var(--panel);
  border-top: 1px solid var(--border);
}

.status-text {
  flex: none;
  max-width: 62%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.note {
  flex: none;
  font-family: var(--font-mono);
  white-space: nowrap;
}
</style>
