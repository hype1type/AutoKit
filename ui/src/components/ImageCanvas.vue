<script setup lang="ts">
/**
 * 图片查看器（旧版 image_view/ 的 canvas 版）。
 *
 * 迁移文档 §5.1：原生 <canvas> + 手写交互，不引重型图片库。旋转角仍然存在
 * core（`image_rotation.json`）—— 组件只负责「显示成什么样」和「用户想转多少」，
 * 落盘由父组件调 `set_rotation`。
 *
 * 交互：
 *  - Ctrl + 滚轮缩放（以光标为中心）；滚轮平移
 *  - 左键拖动平移；双击适应窗口
 *  - 旋转 90° 步进 / 适应窗口 / 1:1
 *  - 放大镜：跟随光标，3 倍
 *  - 裁剪：进入裁剪模式后拖框，回传**显示坐标系**里的矩形（后端按同一旋转角裁）
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import { imageBytes } from '../api/image'
import { errorText } from '../api/ipc'

const props = defineProps<{
  /** 图片文件路径；空 = 这个槽位还没有图。 */
  src: string | null
  /** 存在 core 里的旋转角（0/90/180/270）。 */
  rotation: number
  title: string
  /** 是否显示放大镜（小图不用）。 */
  magnifier?: boolean
  /**
   * 是否处于裁剪模式（由父组件拥有的「裁剪会话」，旧版 `CatalogState::crop`）。
   *
   * 裁剪模式是**跨栏**的（技术条件和规格可以一起裁），所以模式开关放父组件，
   * 这里只负责「拖一块出来，把框交给父组件」。
   */
  cropMode?: boolean
  /**
   * 重新读盘的信号。
   *
   * 裁剪 / 撤回 / 从历史回滚之后**文件路径没变**（同一个 `{编号}-{槽位}-裁剪.png`
   * 被原地覆盖），只改 `src` 是看不出变化的。父组件把这个数字加一，这里就重读一次。
   */
  revision?: number
  /** 已经提交的裁剪框（**转正后**的像素坐标），画在图上，带组号徽章。 */
  cropMarks?: CropMark[]
}>()

/** 一个已提交的裁剪框（画在图上的标记）。 */
export interface CropMark {
  x: number
  y: number
  w: number
  h: number
  /** 边框颜色（按目标槽位区分）。 */
  color: string
  /** 徽章上的字（组号）。 */
  label: string
}

const emit = defineEmits<{
  (e: 'rotate', degrees: number): void
  /** 框完一块：矩形用**转正后**的像素坐标（后端也按转正后的图裁）。 */
  (e: 'crop', rect: { x: number; y: number; w: number; h: number }): void
  /** 点框左上角的组号徽章：把这块轮到下一组。 */
  (e: 'crop-badge', index: number): void
  /** HUD 上的裁剪按钮：进出裁剪模式。 */
  (e: 'toggle-crop'): void
  (e: 'preview'): void
  (e: 'status', message: string): void
  (e: 'error', message: string): void
}>()

/** 双击 = 看大图（旧版是图片栏标题上的「看大图」按钮，这里两种都留）。 */
function onDoubleClick() {
  if (bitmap) emit('preview')
}

const host = ref<HTMLDivElement | null>(null)
const canvas = ref<HTMLCanvasElement | null>(null)

let bitmap: ImageBitmap | null = null
let ctx: CanvasRenderingContext2D | null = null
let observer: ResizeObserver | null = null
let frame = 0

const cw = ref(1)
const ch = ref(1)
const scale = ref(1)
const tx = ref(0)
const ty = ref(0)
const rot = ref(props.rotation || 0)
const loading = ref(false)
const error = ref('')

const cropMode = computed(() => props.cropMode === true)
/** 参考线（旧版 H 加横线 / V 加竖线 / C 清）：画在鼠标位置，用来比尺寸。 */
const guideH = ref<number | null>(null)
const guideV = ref<number | null>(null)
/** 光标在源图上的坐标（旧版每栏底部的读数）。 */
const readout = ref('')
const dragging = ref(false)
const selecting = ref(false)
/**
 * 正在拖的裁剪框：两端都存在**转正后位图的像素坐标**里（不是屏幕坐标）。
 *
 * 为什么不能存屏幕坐标：长图要一边滚一边拉，滚轮会把画面挪走，屏幕坐标锚不住
 * 一开始点的那一点 —— 框会跟着画面漂，长图根本框不准。存像素坐标以后，
 * 滚轮滚到哪儿，框的上沿都还钉在原处，松手算出来的就是那一整段。
 */
const selStart = ref<{ x: number; y: number } | null>(null)
const selEnd = ref<{ x: number; y: number } | null>(null)
const pointer = ref<{ x: number; y: number } | null>(null)
/** 钉住的十字（转正后位图像素）：单击图片钉住、再点一次松开（旧版「单击固定」）。 */
const pinnedPoint = ref<{ x: number; y: number } | null>(null)
/** 十字参考带的半宽（旧版 18px 宽的带，所以半宽 9）。 */
const BAND_HALF = 9
/** 定位方框的半边长（旧版 LOCATOR = 11）。 */
const LOCATOR = 11
/** 这次按下累计移动了多少像素（用来区分「拖动平移」和「单击钉十字」，旧版阈值 3px）。 */
let dragDist = 0

/**
 * 有没有图。
 *
 * **必须是 ref**：`bitmap` 是普通变量（ImageBitmap 不需要响应式），computed 读它
 * 不会建立依赖 —— 一开始是 false 就永远是 false，HUD 上的旋转/适应按钮会被
 * 永久禁用（用户看到的就是「按钮在那儿但没功能」）。
 */
const hasImage = ref(false)
const zoomText = computed(() => `${Math.round(scale.value * 100)}%`)

/** 正在拖的裁剪框（**转正后位图的像素坐标**）。 */
const selRect = computed(() => {
  const a = selStart.value
  const b = selEnd.value
  if (!a || !b) return null
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(a.x - b.x),
    h: Math.abs(a.y - b.y)
  }
})

function rotatedSize() {
  const w = bitmap?.width ?? 0
  const h = bitmap?.height ?? 0
  return rot.value % 180 === 0 ? { w, h } : { w: h, h: w }
}

/**
 * 默认视图：**按宽度适应**（旧版 `ImagePane` 的基准就是 `min(视宽/图宽, 1) * zoom`）。
 *
 * 为什么不是「整页装进窗口」：标准件手册的图多是竖长条 + 高清扫描，整页装下来字小到
 * 看不清；按宽度铺满、纵向超出的部分靠滚轮上下看，才是看扫描件的正常姿势。
 * 纵向超出时**贴顶**（先看页首），没超出才居中。
 */
function fit() {
  if (!bitmap) return
  const { w, h } = rotatedSize()
  if (w === 0 || h === 0) return
  scale.value = Math.min(cw.value / w, 1) * 0.98
  tx.value = 0
  const shownH = h * scale.value
  ty.value = shownH <= ch.value ? 0 : (shownH - ch.value) / 2
  schedule()
}

/** 别让图被拖出视野：允许拖到「只剩一小条」的程度，再多就拉回来。 */
function clampPan() {
  const { w, h } = rotatedSize()
  if (w === 0 || h === 0) return
  const shownW = w * scale.value
  const shownH = h * scale.value
  // 图比画布大时，最多拖到边对齐；图比画布小时不允许拖（留白就好）
  const maxX = Math.max(0, (shownW - cw.value) / 2) + 40
  const maxY = Math.max(0, (shownH - ch.value) / 2) + 40
  tx.value = Math.min(maxX, Math.max(-maxX, tx.value))
  ty.value = Math.min(maxY, Math.max(-maxY, ty.value))
}

function actualSize() {
  scale.value = 1
  tx.value = 0
  ty.value = 0
  clampPan()
  schedule()
}

function zoomAt(factor: number, atX: number, atY: number) {
  const next = Math.min(16, Math.max(0.05, scale.value * factor))
  const k = next / scale.value
  const cx = cw.value / 2 + tx.value
  const cy = ch.value / 2 + ty.value
  // 让光标下面那个点缩放前后不动：t' = p - (p - t) * k
  tx.value = atX - (atX - cx) * k - cw.value / 2
  ty.value = atY - (atY - cy) * k - ch.value / 2
  scale.value = next
  clampPan()
  schedule()
}

/** 屏幕坐标 → 源图像素坐标（已按旋转角反算）。 */
function screenToSource(sx: number, sy: number) {
  if (!bitmap) return { x: 0, y: 0 }
  const cx = cw.value / 2 + tx.value
  const cy = ch.value / 2 + ty.value
  const rad = (-rot.value * Math.PI) / 180
  const dx = sx - cx
  const dy = sy - cy
  const rx = dx * Math.cos(rad) - dy * Math.sin(rad)
  const ry = dx * Math.sin(rad) + dy * Math.cos(rad)
  return { x: rx / scale.value + bitmap.width / 2, y: ry / scale.value + bitmap.height / 2 }
}

function schedule() {
  if (frame) return
  frame = requestAnimationFrame(() => {
    frame = 0
    draw()
  })
}

function draw() {
  if (!canvas.value || !ctx) return
  const dpr = window.devicePixelRatio || 1
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  ctx.clearRect(0, 0, cw.value, ch.value)

  if (!bitmap) {
    ctx.fillStyle = 'transparent'
    return
  }

  const cx = cw.value / 2 + tx.value
  const cy = ch.value / 2 + ty.value
  const rad = (rot.value * Math.PI) / 180

  ctx.imageSmoothingEnabled = scale.value < 2
  ctx.save()
  ctx.translate(cx, cy)
  ctx.rotate(rad)
  ctx.scale(scale.value, scale.value)
  ctx.drawImage(bitmap, -bitmap.width / 2, -bitmap.height / 2, bitmap.width, bitmap.height)
  ctx.restore()

  // 顺序和旧版一致：十字带 → 参考线 → 已提交的裁剪框 → 正在拖的选区 → 放大镜。
  // 裁剪框必须压在十字带上面，不然边界被高亮带盖住就判断不了。
  drawCrosshair()
  drawGuides()
  drawMarks()
  drawCropSelection()
  if (props.magnifier !== false) drawMagnifier()
}

/** 屏幕坐标 → **转正后**位图的像素坐标（裁剪框按这个坐标交给后端）。 */
function screenToRotatedPx(sx: number, sy: number) {
  const { w, h } = rotatedSize()
  const cx = cw.value / 2 + tx.value
  const cy = ch.value / 2 + ty.value
  return {
    x: (sx - cx) / scale.value + w / 2,
    y: (sy - cy) / scale.value + h / 2
  }
}

/** 转正后位图的第 (x,y) 个像素 → 画布上的屏幕坐标。 */
function rotatedToScreen(x: number, y: number) {
  const { w, h } = rotatedSize()
  const cx = cw.value / 2 + tx.value
  const cy = ch.value / 2 + ty.value
  return {
    x: cx + (x - w / 2) * scale.value,
    y: cy + (y - h / 2) * scale.value
  }
}

/** 徽章（组号）在屏幕上的矩形：点它就是「换组」。 */
let badgeBoxes: { index: number; x: number; y: number; w: number; h: number }[] = []

/** 已经提交的裁剪框：半透明填充 + 虚线边框 + 左上角组号徽章。 */
function drawMarks() {
  if (!ctx) return
  badgeBoxes = []
  const marks = props.cropMarks ?? []
  if (marks.length === 0) return
  ctx.save()
  marks.forEach((mark, index) => {
    const at = rotatedToScreen(mark.x, mark.y)
    const w = mark.w * scale.value
    const h = mark.h * scale.value
    if (w < 1 || h < 1) return
    ctx!.fillStyle = `${mark.color}22`
    ctx!.fillRect(at.x, at.y, w, h)
    ctx!.strokeStyle = mark.color
    ctx!.lineWidth = 1
    ctx!.setLineDash([5, 3])
    ctx!.strokeRect(at.x + 0.5, at.y + 0.5, w, h)
    ctx!.setLineDash([])

    // 组号徽章：宽高按字数算，够放「12」这种两位组号
    const text = mark.label
    ctx!.font = 'bold 10px var(--font-mono, monospace)'
    const bw = Math.max(16, ctx!.measureText(text).width + 8)
    ctx!.fillStyle = mark.color
    ctx!.fillRect(at.x, at.y, bw, 14)
    ctx!.fillStyle = '#ffffff'
    ctx!.textBaseline = 'middle'
    ctx!.fillText(text, at.x + 4, at.y + 7.5)
    badgeBoxes.push({ index, x: at.x, y: at.y, w: bw, h: 14 })
  })
  ctx.restore()
}

/** 点到了哪个组号徽章（没点到就是 -1）。 */
function badgeAt(x: number, y: number): number {
  const hit = badgeBoxes.find(
    (box) => x >= box.x && x <= box.x + box.w && y >= box.y && y <= box.y + box.h
  )
  return hit ? hit.index : -1
}

/** 读一个 CSS 变量（画布拿不到 var()，只能算一次颜色）。 */
function cssVar(name: string, fallback: string): string {
  const value = getComputedStyle(document.documentElement).getPropertyValue(name).trim()
  return value || fallback
}

/**
 * 十字参考带（旧版 `image_view::paint_snapshot` 的做法）。
 *
 * 为什么要「带」不是「线」：扫描件上本来就横一道竖一道，1px 虚线压在图上根本找不到；
 * 旧版是两条 18px 宽、12% 透明的色带跟着光标走，把所在那一行/那一列**高亮**出来，
 * 中间再套一个定位小方框 —— 比尺寸、对位都靠它。
 *
 * 钉住（单击）之后带子固定在那个点上（颜色变成提醒色、带四个小刻度），
 * 两只手分别在不同图上定位时互不干扰：每张图有自己的光标 / 钉住点。
 */
function drawCrosshair() {
  if (!ctx || !bitmap) return
  const pinned = pinnedPoint.value
  const at = pinned ? rotatedToScreen(pinned.x, pinned.y) : pointer.value
  if (!at) return
  const half = BAND_HALF
  const accent = cssVar('--accent', '#4a69bd')
  const attention = cssVar('--spec-attention', '#d93b30')
  const tint = pinned ? attention : accent
  // 12% 透明（旧版 BAND_ALPHA = 0x1e ≈ 12%）：压在图上是「淡淡一条」，不挡字
  const band = `${tint}1f`
  ctx.save()
  ctx.fillStyle = band
  ctx.fillRect(0, at.y - half, cw.value, half * 2)
  ctx.fillRect(at.x - half, 0, half * 2, ch.value)

  // 定位方框（旧版 LOCATOR = 11）
  const locator = LOCATOR
  ctx.strokeStyle = tint
  ctx.lineWidth = 1
  ctx.strokeRect(at.x - locator + 0.5, at.y - locator + 0.5, locator * 2, locator * 2)
  if (pinned) {
    // 四个小刻度：一眼看出这个十字是「钉住的」
    ctx.fillStyle = tint
    for (const [dx, dy, w, h] of [
      [-locator - 8, -1, 8, 2],
      [locator, -1, 8, 2],
      [-1, -locator - 8, 2, 8],
      [-1, locator, 2, 8]
    ]) {
      ctx.fillRect(at.x + dx, at.y + dy, w, h)
    }
  }
  ctx.restore()
}

/** 参考线：横线 / 竖线，位置存在**转正后位图像素**里（旋转 90° 也不会画歪）。 */
function drawGuides() {
  if (!ctx || !bitmap) return
  const f = frameOfBitmap()
  ctx.save()
  ctx.strokeStyle = '#00897b'
  ctx.lineWidth = 1
  if (guideH.value !== null) {
    const y = rotatedToScreen(0, guideH.value).y
    ctx.beginPath()
    ctx.moveTo(f.x, Math.round(y) + 0.5)
    ctx.lineTo(f.x + f.w, Math.round(y) + 0.5)
    ctx.stroke()
  }
  if (guideV.value !== null) {
    const x = rotatedToScreen(guideV.value, 0).x
    ctx.beginPath()
    ctx.moveTo(Math.round(x) + 0.5, f.y)
    ctx.lineTo(Math.round(x) + 0.5, f.y + f.h)
    ctx.stroke()
  }
  ctx.restore()
}

/** 当前图片在画布上的绘制矩形。 */
function frameOfBitmap() {
  if (!bitmap) return { x: 0, y: 0, w: 0, h: 0 }
  const { w, h } = rotatedSize()
  const cx = cw.value / 2 + tx.value
  const cy = ch.value / 2 + ty.value
  return {
    x: cx - (w * scale.value) / 2,
    y: cy - (h * scale.value) / 2,
    w: w * scale.value,
    h: h * scale.value
  }
}

function drawCropSelection() {
  if (!ctx || !selRect.value) return
  // 框存的是像素坐标：画的时候再换成屏幕坐标（滚轮挪了画面也不会画错）
  const a = rotatedToScreen(selRect.value.x, selRect.value.y)
  const b = rotatedToScreen(
    selRect.value.x + selRect.value.w,
    selRect.value.y + selRect.value.h
  )
  const rect = { x: a.x, y: a.y, w: b.x - a.x, h: b.y - a.y }
  ctx.save()
  ctx.fillStyle = 'rgba(74,105,189,0.12)'
  ctx.fillRect(rect.x, rect.y, rect.w, rect.h)
  ctx.strokeStyle = '#4a69bd'
  ctx.lineWidth = 1
  ctx.setLineDash([5, 3])
  ctx.strokeRect(rect.x + 0.5, rect.y + 0.5, rect.w, rect.h)
  ctx.restore()
}

function drawMagnifier() {
  if (!ctx || !bitmap || !pointer.value || cropMode.value || dragging.value || selecting.value) return
  const size = 128
  const m = 3
  const { x: mx, y: my } = pointer.value
  if (mx < 0 || my < 0 || mx > cw.value || my > ch.value) return
  const p = screenToSource(mx, my)
  if (p.x < 0 || p.y < 0 || p.x > bitmap.width || p.y > bitmap.height) return

  const left = Math.min(Math.max(mx - size / 2, 2), cw.value - size - 2)
  const top = Math.min(Math.max(my - size / 2, 2), ch.value - size - 2)

  ctx.save()
  ctx.beginPath()
  ctx.rect(left, top, size, size)
  ctx.clip()
  ctx.fillStyle = '#ffffff'
  ctx.fillRect(left, top, size, size)
  ctx.translate(mx, my)
  ctx.rotate((rot.value * Math.PI) / 180)
  ctx.scale(m * scale.value, m * scale.value)
  ctx.translate(-p.x, -p.y)
  ctx.drawImage(bitmap, 0, 0, bitmap.width, bitmap.height)
  ctx.restore()

  ctx.save()
  ctx.strokeStyle = '#212121'
  ctx.lineWidth = 1
  ctx.strokeRect(left + 0.5, top + 0.5, size, size)
  // 中心十字，说明放大镜在看哪个像素
  ctx.strokeStyle = 'rgba(217,59,48,0.8)'
  ctx.beginPath()
  ctx.moveTo(mx - 6, my)
  ctx.lineTo(mx + 6, my)
  ctx.moveTo(mx, my - 6)
  ctx.lineTo(mx, my + 6)
  ctx.stroke()
  ctx.restore()
}

async function load() {
  error.value = ''
  if (bitmap) {
    bitmap.close()
    bitmap = null
  }
  hasImage.value = false
  if (!props.src) {
    hasImage.value = false
    schedule()
    return
  }
  loading.value = true
  try {
    const bytes = await imageBytes(props.src)
    bitmap = await createImageBitmap(new Blob([bytes]))
    hasImage.value = true
    rot.value = props.rotation || 0
    fit()
  } catch (err) {
    error.value = errorText(err)
    hasImage.value = false
    emit('error', error.value)
  } finally {
    loading.value = false
    schedule()
  }
}

function localPoint(event: MouseEvent) {
  const rect = canvas.value?.getBoundingClientRect()
  return { x: event.clientX - (rect?.left ?? 0), y: event.clientY - (rect?.top ?? 0) }
}

function onWheel(event: WheelEvent) {
  if (!bitmap) return
  event.preventDefault()
  const p = localPoint(event)
  if (event.ctrlKey) {
    zoomAt(event.deltaY < 0 ? 1.15 : 1 / 1.15, p.x, p.y)
    return
  }
  tx.value -= event.deltaX
  ty.value -= event.deltaY
  clampPan()
  schedule()
}

function onPointerDown(event: PointerEvent) {
  if (!bitmap) return
  const p = localPoint(event)
  dragDist = 0
  if (event.button === 0 && cropMode.value) {
    // 点在组号徽章上 = 换组，不另起一个框
    const badge = badgeAt(p.x, p.y)
    if (badge >= 0) {
      emit('crop-badge', badge)
      schedule()
      return
    }
    selecting.value = true
    const at = screenToRotatedPx(p.x, p.y)
    selStart.value = at
    selEnd.value = at
  } else if (event.button === 0) {
    dragging.value = true
  } else {
    return
  }
  canvas.value?.setPointerCapture(event.pointerId)
}

function onPointerMove(event: PointerEvent) {
  const p = localPoint(event)
  pointer.value = p
  if (bitmap) {
    const at = screenToSource(p.x, p.y)
    readout.value = `x ${Math.round(at.x)}  y ${Math.round(at.y)}`
  }
  if (selecting.value) {
    // 每次移动都按**当前**的缩放/平移换算：滚轮挪了画面，框的端点也跟着落在
    // 新的像素位置上（起点不动，等于把框拉长）
    selEnd.value = clampToImage(screenToRotatedPx(p.x, p.y))
  } else if (dragging.value) {
    dragDist += Math.abs(event.movementX) + Math.abs(event.movementY)
    tx.value += event.movementX
    ty.value += event.movementY
    clampPan()
  }
  schedule()
}

/** 把像素坐标夹进图内（框拖出图外时不能留下负坐标）。 */
function clampToImage(point: { x: number; y: number }) {
  const { w, h } = rotatedSize()
  return {
    x: Math.min(w, Math.max(0, point.x)),
    y: Math.min(h, Math.max(0, point.y))
  }
}

function onPointerUp(event: PointerEvent) {
  canvas.value?.releasePointerCapture(event.pointerId)
  const wasDragging = dragging.value
  dragging.value = false
  if (selecting.value) {
    selecting.value = false
    const rect = selRect.value
    // 框完立刻把「正在框」的选区清掉：框已经交给父组件记成一块了，
    // 再留一圈虚线会让人以为还没框完（以前就是这个毛病）。
    selStart.value = null
    selEnd.value = null
    // 像素坐标下至少要有 4 像素，而且屏幕上也得拖开一点，免得手抖点一下就出一块
    if (rect && rect.w * scale.value >= 4 && rect.h * scale.value >= 4 && rect.w >= 2 && rect.h >= 2) {
      emit('crop', rect)
    }
  } else if (!cropMode.value && wasDragging && dragDist < 4) {
    // 单击（没拖动）= 钉住 / 松开十字。钉住的那张图和别的图互不影响。
    if (pinnedPoint.value) {
      pinnedPoint.value = null
      emit('status', '已松开十字')
    } else {
      const p = localPoint(event)
      pinnedPoint.value = clampToImage(screenToRotatedPx(p.x, p.y))
      emit('status', '已钉住十字（再单击一次松开；拖动仍然是移动图片）')
    }
  }
  schedule()
}

function onLeave() {
  pointer.value = null
  schedule()
}

function rotateBy(delta: number) {
  const next = ((rot.value + delta) % 360 + 360) % 360
  rot.value = next
  emit('rotate', next)
  fit()
}

/** 加一条参考线（位置取光标；没有光标就用钉住的十字，跟旧版一样）。 */
function addGuide(horizontal: boolean) {
  if (!bitmap) return
  const { w, h } = rotatedSize()
  const point =
    pinnedPoint.value ??
    (pointer.value
      ? clampToImage(screenToRotatedPx(pointer.value.x, pointer.value.y))
      : { x: w / 2, y: h / 2 })
  if (horizontal) guideH.value = Math.round(point.y)
  else guideV.value = Math.round(point.x)
  schedule()
  emit(
    'status',
    `${horizontal ? '水平' : '竖直'}参考线：${Math.round(horizontal ? point.y : point.x)} px（C 清）`
  )
}

function clearGuides() {
  guideH.value = null
  guideV.value = null
  schedule()
  emit('status', '参考线已清除')
}

/** 缩放（+ / -）。 */
function zoomBy(delta: number) {
  zoomAt(delta > 0 ? 1.25 : 1 / 1.25, cw.value / 2, ch.value / 2)
}

function resetSelection() {
  selStart.value = null
  selEnd.value = null
  schedule()
}

function resize() {
  const el = host.value
  const cv = canvas.value
  if (!el || !cv) return
  const rect = el.getBoundingClientRect()
  cw.value = Math.max(1, Math.floor(rect.width))
  ch.value = Math.max(1, Math.floor(rect.height))
  const dpr = window.devicePixelRatio || 1
  cv.width = Math.floor(cw.value * dpr)
  cv.height = Math.floor(ch.value * dpr)
  cv.style.width = `${cw.value}px`
  cv.style.height = `${ch.value}px`
  schedule()
}

onMounted(() => {
  const cv = canvas.value
  if (cv) ctx = cv.getContext('2d')
  resize()
  observer = new ResizeObserver(resize)
  if (host.value) observer.observe(host.value)
  void load()
})

onBeforeUnmount(() => {
  observer?.disconnect()
  bitmap?.close()
  if (frame) cancelAnimationFrame(frame)
})

watch(() => props.src, () => void load())
// 路径不变但文件被覆盖（裁剪 / 撤回 / 回滚）：靠这个数字触发重新读盘
watch(
  () => props.revision,
  () => void load()
)
watch(
  () => props.rotation,
  (value) => {
    if (value !== rot.value) {
      rot.value = value
      fit()
    }
  }
)

defineExpose({ fit, actualSize, resetSelection, addGuide, clearGuides, zoomBy, rotateBy, reload: load })
</script>

<template>
  <div ref="host" class="viewer">
    <canvas
      ref="canvas"
      :class="{ crop: cropMode }"
      @wheel="onWheel"
      @pointerdown="onPointerDown"
      @pointermove="onPointerMove"
      @pointerup="onPointerUp"
      @pointerleave="onLeave"
      @dblclick="onDoubleClick"
      @contextmenu.prevent
    />

    <div v-if="!src" class="empty hint">
      <span>{{ title }}没有图</span>
      <slot name="empty" />
    </div>
    <div v-else-if="loading" class="empty hint">读取中…</div>
    <div v-else-if="error" class="empty err">{{ error }}</div>

    <div class="hud">
      <span class="tag">{{ title }}</span>
      <span class="zoom mono">{{ zoomText }}</span>
      <span v-if="readout" class="zoom mono readout">{{ readout }}</span>
      <span class="fill" />
      <button class="hbtn" title="逆时针转 90°" :disabled="!hasImage" @click="rotateBy(-90)">↺</button>
      <button class="hbtn" title="顺时针转 90°" :disabled="!hasImage" @click="rotateBy(90)">↻</button>
      <button class="hbtn" title="适应窗口" :disabled="!hasImage" @click="fit()">⤢</button>
      <button class="hbtn" title="看大图" :disabled="!hasImage" @click="emit('preview')">⤡</button>
      <button class="hbtn" title="原始大小 100%" :disabled="!hasImage" @click="actualSize()">1:1</button>
      <button
        class="hbtn"
        :class="{ on: cropMode }"
        title="框选裁剪：进裁剪模式后拖几块，再「生成并挂图」"
        :disabled="!hasImage"
        @click="emit('toggle-crop')"
      >
        ⛶
      </button>
      <slot name="tools" />
    </div>
  </div>
</template>

<style scoped>
.viewer {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  background: var(--sheet-bg);
}

canvas {
  display: block;
  position: absolute;
  inset: 0;
  cursor: grab;
}

canvas:active {
  cursor: grabbing;
}

canvas.crop {
  cursor: crosshair;
}

.empty {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 8px;
  pointer-events: none;
}

.empty.err {
  color: var(--danger);
  font-size: 12px;
  padding: 20px;
  text-align: center;
}

.hud {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 26px;
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 0 6px;
  background: color-mix(in srgb, var(--panel) 82%, transparent);
  border-top: 1px solid var(--border);
  font-size: 11px;
}

.tag {
  color: var(--muted);
  max-width: 40%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.zoom {
  color: var(--accent-deep);
}

.fill {
  flex: 1;
}

.hbtn {
  height: 18px;
  min-width: 22px;
  padding: 0 4px;
  font-size: 11px;
  line-height: 1;
  border-radius: 3px;
  background: transparent;
  border: 1px solid transparent;
  color: var(--muted);
}

.hbtn:hover:not(:disabled) {
  border-color: var(--border);
  background: var(--panel);
}

.hbtn.on {
  background: var(--accent-soft);
  color: var(--accent-deep);
  border-color: var(--accent);
}
</style>
