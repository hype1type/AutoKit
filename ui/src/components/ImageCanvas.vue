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
 *
 * 这里只剩「状态 + 事件」：坐标换算是 `ui/imageView.ts` 的纯函数（三套坐标系
 * 混一次就会整体偏一格，只有肉眼能发现），画法是 `ui/imageDraw.ts`。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'

import { imageBytes } from '../api/image'
import { errorText } from '../api/ipc'
import CanvasHud from './image/CanvasHud.vue'
import {
  badgeAt as hitBadge,
  drawBitmap,
  drawCropSelection,
  drawCrosshair,
  drawMagnifier,
  drawMarks,
  type BadgeBox,
  type CropMark
} from '../ui/imageDraw'
import {
  clampPan as clampPanTo,
  MAX_SCALE,
  MIN_SCALE,
  clampToImage,
  clientToCanvas,
  fitView,
  rectBetween,
  rotatedSize,
  rotatedToScreen as toScreen,
  screenToRotated,
  screenToSource,
  zoomAt as zoomFrame,
  type Point,
  type Size,
  type ViewFrame
} from '../ui/imageView'
import { switchCursorPin } from '../ui/imageCursor'
import { usePinchZoom } from '../composables/usePinchZoom'

const props = withDefaults(defineProps<{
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
  /** 平台不允许框选裁剪时传 false：HUD 不显示裁剪按钮，画布上的拖拽也不再出框。 */
  allowCrop?: boolean
  /**
   * 重新读盘的信号。
   *
   * 裁剪 / 撤回 / 从历史回滚之后**文件路径没变**（同一个 `{编号}-{槽位}-裁剪.png`
   * 被原地覆盖），只改 `src` 是看不出变化的。父组件把这个数字加一，这里就重读一次。
   */
  revision?: number
  /** 已经提交的裁剪框（**转正后**的像素坐标），画在图上，带组号徽章。 */
  cropMarks?: CropMark[]
  /**
   * 光标状态的归属键（目录里用「编号/槽位」）。
   *
   * 同一张画布切槽位时，钉住的十字必须各槽位分开；不传时退回按图片路径分开。
   */
  stateKey?: string
}>(), { allowCrop: true })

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

const host = ref<HTMLDivElement | null>(null)
const canvas = ref<HTMLCanvasElement | null>(null)

let bitmap: ImageBitmap | null = null
let ctx: CanvasRenderingContext2D | null = null
let observer: ResizeObserver | null = null
let frame = 0

const cw = ref(1)
const ch = ref(1)
/** 用户手动缩放过：面板尺寸变化时不再自动 fit（尊重手动视图）。 */
const manualZoom = ref(false)
const scale = ref(1)
const tx = ref(0)
const ty = ref(0)
const rot = ref(props.rotation || 0)
const loading = ref(false)
const error = ref('')

const cropMode = computed(() => props.cropMode === true)
/** 光标在源图上的坐标（旧版每栏底部的读数）。 */
const readout = ref('')
const dragging = ref(false)
const selecting = ref(false)
/** 双指捏合进行中：画布上不画跟随十字 / 钉住的十字 / 放大镜。 */
let pinching = false
/**
 * 正在拖的裁剪框：两端都存在**转正后位图的像素坐标**里（不是屏幕坐标）。
 *
 * 为什么不能存屏幕坐标：长图要一边滚一边拉，滚轮会把画面挪走，屏幕坐标锚不住
 * 一开始点的那一点 —— 框会跟着画面漂，长图根本框不准。存像素坐标以后，
 * 滚轮滚到哪儿，框的上沿都还钉在原处，松手算出来的就是那一整段。
 */
const selStart = ref<Point | null>(null)
const selEnd = ref<Point | null>(null)
const pointer = ref<Point | null>(null)
/** 钉住的十字（转正后位图像素）：单击图片钉住、再点一次松开（旧版「单击固定」）。 */
const pinnedPoint = ref<Point | null>(null)
/** 各槽位自己的钉住点：切槽位时换回那一槽的光标，不把上一槽的带过来。 */
const pinnedByKey = new Map<string, Point>()
const cursorKey = computed(() => `${props.stateKey ?? ''}\u0000${props.src ?? ''}`)
/** 这次按下累计移动了多少像素（用来区分「拖动平移」和「单击钉十字」，旧版阈值 3px）。 */
let dragDist = 0
/** 上次绘制算出来的组号徽章（点它 = 换组）。 */
let badgeBoxes: BadgeBox[] = []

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
  return rectBetween(a, b)
})

/** 当前的视图状态（每帧现取，避免缓存出一份过期的缩放 / 平移）。 */
function viewFrame(): ViewFrame {
  return { cw: cw.value, ch: ch.value, scale: scale.value, tx: tx.value, ty: ty.value, rot: rot.value }
}

/** 转正之后的图尺寸。 */
function rotated(): Size {
  return rotatedSize(bitmap?.width ?? 0, bitmap?.height ?? 0, rot.value)
}

/** 源图尺寸（没转过的那张，读数与放大镜用）。 */
function source(): Size {
  return { w: bitmap?.width ?? 0, h: bitmap?.height ?? 0 }
}

function fit() {
  if (!bitmap) return
  manualZoom.value = false
  const size = rotated()
  if (size.w === 0 || size.h === 0) return
  const next = fitView(cw.value, ch.value, size)
  scale.value = next.scale
  tx.value = next.tx
  ty.value = next.ty
  schedule()
}

/** 别让图被拖出视野（允许拖到「只剩一小条」）。 */
function clampPan() {
  const { tx: x, ty: y } = clampPanTo(tx.value, ty.value, rotated(), scale.value, cw.value, ch.value)
  tx.value = x
  ty.value = y
}

function actualSize() {
  manualZoom.value = true
  scale.value = 1
  tx.value = 0
  ty.value = 0
  clampPan()
  schedule()
}

function zoomAt(factor: number, atX: number, atY: number) {
  const next = zoomFrame(viewFrame(), factor, { x: atX, y: atY }, rotated())
  scale.value = next.scale
  tx.value = next.tx
  ty.value = next.ty
  schedule()
}

/**
 * 缩放到绝对值 nextScale，并保持画布内点 (atX, atY) 下的图像不动（双指捏合用）。
 *
 * 双指手势回调给的是相对画布外框的视觉像素；页面字号用了 CSS zoom 时，视觉像素和
 * canvas 本地 CSS 像素差一个 canvasScale，要先换算再交给 zoomAt。
 */
function zoomTo(nextScale: number, atX: number, atY: number) {
  if (!bitmap || scale.value <= 0) return
  manualZoom.value = true
  const sc = canvasScale()
  zoomAt(nextScale / scale.value, atX / sc.x, atY / sc.y)
}

/** 屏幕坐标 → 源图像素坐标（已按旋转角反算）。 */
function toSource(sx: number, sy: number) {
  if (!bitmap) return { x: 0, y: 0 }
  return screenToSource(viewFrame(), source(), { x: sx, y: sy })
}

/** 屏幕坐标 → **转正后**位图像素（裁剪框按这个坐标交给后端）。 */
function toRotatedPx(sx: number, sy: number) {
  return screenToRotated(viewFrame(), rotated(), { x: sx, y: sy })
}

/** 转正后位图像素 → 画布上的屏幕坐标。 */
function toScreenPx(x: number, y: number) {
  return toScreen(viewFrame(), rotated(), { x, y })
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

  const view = viewFrame()
  const size = rotated()
  const src = source()
  drawBitmap(ctx, bitmap, src, view)

  // 顺序和旧版一致：十字带 → 已提交的裁剪框 → 正在拖的选区 → 放大镜。
  // 裁剪框必须压在十字带上面，不然边界被高亮带盖住就判断不了。
  const pinned = pinching ? null : pinnedPoint.value
  const at = pinned ? toScreenPx(pinned.x, pinned.y) : pinching ? null : pointer.value
  if (at) drawCrosshair(ctx, view, at, pinned !== null)

  badgeBoxes = drawMarks(ctx, view, size, props.cropMarks ?? [])
  if (selRect.value) drawCropSelection(ctx, view, size, selRect.value)

  const showMagnifier =
    !pinching && props.magnifier !== false && !cropMode.value && !dragging.value && !selecting.value
  if (showMagnifier && pointer.value) drawMagnifier(ctx, view, bitmap, src, pointer.value)
}

/** 点到了哪个组号徽章（没点到就是 -1）。 */
function badgeAt(x: number, y: number): number {
  return hitBadge(badgeBoxes, { x, y })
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
    // 首帧时容器可能还没量出宽度（cw=1），先同步一次尺寸再 fit
    resize()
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

/** 双击 = 看大图（旧版是图片栏标题上的「看大图」按钮，这里两种都留）；开独立窗口。 */
function onDoubleClick() {
  if (bitmap) emit('preview')
}

function localPoint(event: MouseEvent): Point {
  const cv = canvas.value
  const rect = cv?.getBoundingClientRect()
  if (!rect) return { x: 0, y: 0 }
  return clientToCanvas(
    { x: event.clientX, y: event.clientY },
    rect,
    { w: cw.value, h: ch.value }
  )
}

/** 视觉坐标与画布本地坐标的缩放比（页面字号用了 CSS zoom 时不为 1）。 */
function canvasScale(): Point {
  const cv = canvas.value
  const rect = cv?.getBoundingClientRect()
  if (!cv || !rect) return { x: 1, y: 1 }
  return {
    x: cw.value > 0 && rect.width > 0 ? rect.width / cw.value : 1,
    y: ch.value > 0 && rect.height > 0 ? rect.height / ch.value : 1
  }
}

function onWheel(event: WheelEvent) {
  if (!bitmap) return
  event.preventDefault()
  const p = localPoint(event)
  if (event.ctrlKey) {
    zoomAt(event.deltaY < 0 ? 1.15 : 1 / 1.15, p.x, p.y)
    return
  }
  const scale = canvasScale()
  tx.value -= event.deltaX / scale.x
  ty.value -= event.deltaY / scale.y
  clampPan()
  schedule()
}

function onPointerDown(event: PointerEvent) {
  if (!bitmap || pinching) return
  const p = localPoint(event)
  dragDist = 0
  if (event.button === 0 && cropMode.value && props.allowCrop !== false) {
    // 点在组号徽章上 = 换组，不另起一个框
    const badge = badgeAt(p.x, p.y)
    if (badge >= 0) {
      emit('crop-badge', badge)
      schedule()
      return
    }
    selecting.value = true
    const at = toRotatedPx(p.x, p.y)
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
  // 双指捏合期间第一根手指仍会继续派发 pointermove；不能把跟随十字 / 放大镜又点亮。
  if (pinching) {
    schedule()
    return
  }
  const p = localPoint(event)
  pointer.value = p
  if (bitmap) {
    const at = toSource(p.x, p.y)
    readout.value = `x ${Math.round(at.x)}  y ${Math.round(at.y)}`
  }
  if (selecting.value) {
    // 每次移动都按**当前**的缩放/平移换算：滚轮挪了画面，框的端点也跟着落在
    // 新的像素位置上（起点不动，等于把框拉长）
    selEnd.value = clampToImage(toRotatedPx(p.x, p.y), rotated())
  } else if (dragging.value) {
    dragDist += Math.abs(event.movementX) + Math.abs(event.movementY)
    const moveScale = canvasScale()
    tx.value += event.movementX / moveScale.x
    ty.value += event.movementY / moveScale.y
    clampPan()
  }
  schedule()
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
      pinnedPoint.value = clampToImage(toRotatedPx(p.x, p.y), rotated())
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

/** 缩放（+ / -）。 */
function zoomBy(delta: number) {
  manualZoom.value = true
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
  // 用 clientWidth / clientHeight（本地 CSS 像素），不要用缩放后的 getBoundingClientRect：
  // 页面字号 zoom 时后者会把画布缓冲和样式同时再放大一次，指针坐标就全偏了。
  cw.value = Math.max(1, Math.floor(el.clientWidth))
  ch.value = Math.max(1, Math.floor(el.clientHeight))
  const dpr = window.devicePixelRatio || 1
  cv.width = Math.floor(cw.value * dpr)
  cv.height = Math.floor(ch.value * dpr)
  cv.style.width = `${cw.value}px`
  cv.style.height = `${ch.value}px`
  // 面板宽度变了（拖分隔条 / 拉窗口）：没手动缩放过就跟着重新按宽度适应，
  // 否则「默认宽度自适应」只在第一次打开时对，之后一直停在小尺寸。
  if (!manualZoom.value && bitmap) fit()
  schedule()
}

// 平板触摸：双指捏合缩放 / 平移；捏合开始时取消单指拖图 / 裁剪框选。
// 这里不接 usePinchZoom 的 getPan/setViewport 高性能路径：那套按「平移是左上角原点」
// 换算锚点，而 ImageCanvas 的 tx/ty 是图心相对画布中心的偏移，混用会让缩放中心跑偏。
// 走 zoomAtPoint + panBy 的增量路径，锚点统一由 imageView.zoomAt 的图心公式计算。
usePinchZoom({
  target: () => host.value,
  enabled: () => Boolean(bitmap),
  getZoom: () => scale.value,
  minZoom: MIN_SCALE,
  maxZoom: MAX_SCALE,
  zoomAtPoint: zoomTo,
  panBy: (dx, dy) => {
    const sc = canvasScale()
    tx.value += dx / sc.x
    ty.value += dy / sc.y
    clampPan()
    schedule()
  },
  onPinchStart: () => {
    pinching = true
    dragging.value = false
    selecting.value = false
    selStart.value = null
    selEnd.value = null
    pointer.value = null
    schedule()
  },
  onPinchEnd: () => {
    pinching = false
    schedule()
  }
})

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
// 换槽位：上一槽的钉住点存起来，当前槽恢复自己的；跟鼠标的十字 / 读数立即清掉，
// 不能把上一张图的光标状态留在新图上。每个槽位的光标彼此独立。
watch(cursorKey, (next, previous) => {
  pinnedPoint.value = switchCursorPin(
    pinnedByKey,
    previous ?? '',
    pinnedPoint.value,
    next
  )
  pointer.value = null
  readout.value = ''
  selStart.value = null
  selEnd.value = null
  dragging.value = false
  selecting.value = false
  schedule()
})
// 路径不变但文件被覆盖（裁剪 / 撤回 / 回滚）：靠这个数字触发重新读盘
// 图换了 / 槽位交换了，旧像素坐标的钉住点已不可信，一并清掉。
watch(
  () => props.revision,
  () => {
    pinnedByKey.clear()
    pinnedPoint.value = null
    pointer.value = null
    readout.value = ''
    void load()
  }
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

defineExpose({ fit, actualSize, resetSelection, zoomBy, rotateBy, reload: load })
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

    <CanvasHud
      :title="title"
      :zoom="zoomText"
      :readout="readout"
      :has-image="hasImage"
      :crop-mode="cropMode && allowCrop !== false"
      :allow-crop="allowCrop !== false"
      @rotate="rotateBy"
      @fit="fit()"
      @actual-size="actualSize()"
      @preview="emit('preview')"
      @toggle-crop="emit('toggle-crop')"
    >
      <template #tools><slot name="tools" /></template>
    </CanvasHud>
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
  /* 双指缩放由 usePinchZoom 接管，不让 WebView 把整页拿去捏合缩放 */
  touch-action: none;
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
  font-size: var(--font-size-sm);
  padding: 20px;
  text-align: center;
}
</style>
