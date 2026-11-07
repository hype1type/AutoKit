/**
 * PDF 页面的视口：缩放 / 平移 / 旋转、页面比例 ⇄ 画布坐标、画布尺寸与每帧绘制。
 *
 * 从 `PdfCropPane.vue` 里整块搬出来的。搬之前那一坨是 711 行脚本里最长的一段，
 * 而且和「框选」「挂图」两件事没有任何耦合 —— 它只关心「这一页画在屏幕上的哪儿」，
 * 输入是位图、输出是坐标。框存的是页面比例，所以视口怎么变都不影响裁剪结果，
 * 这也是它敢单独拎出来的原因。
 *
 * 三条约定：
 * 1. **只读位图，不读草稿**：`rects` / `live` 用 getter 传进来，因为框归组件管。
 *    这里只负责按当前几何把它们画到画布上。
 * 2. **`geometry` 只算一次**：绘制和「屏幕 → 比例」共用同一个 computed，
 *    两边各算一套就一定会差一点（旋转 90° 时最明显）。
 * 3. `fitScale` 由 `computeGeometry` 按整页适应算，所以 `zoom = 1` 就是整页，
 *    窗口一变自动重新适应 —— 不需要额外记一个基准倍率。
 */
import { computed, onBeforeUnmount, onMounted, reactive, ref } from 'vue'

import {
  clampPan as clampPanTo,
  clampZoom,
  computeGeometry,
  pageToScreen as pageToScreenIn,
  panOverflow,
  screenToPage as screenToPageIn,
  type Geometry,
  type Point,
  type RatioRect
} from '../ui/pdfGeometry'
import { drawScene, type SceneRect } from '../ui/pdfDraw'

/** `CropCanvas.vue` 用 `defineExpose` 给出的两个元素。 */
interface CanvasView {
  host: HTMLElement | null
  canvas: HTMLCanvasElement | null
}

export interface PdfViewportDeps {
  /** 当前页的位图（后端 2.6 倍渲染出来的那张）。 */
  bitmap: () => ImageBitmap | null
  /** 本页已提交的框（别的页上的框不画）。 */
  rects: () => SceneRect[]
  /** 拖动中的虚线框；松手就没。 */
  live: () => RatioRect | null
}

export function usePdfViewport(deps: PdfViewportDeps) {
  const view = ref<CanvasView | null>(null)
  const host = computed(() => view.value?.host ?? null)
  const canvas = computed(() => view.value?.canvas ?? null)
  let ctx2d: CanvasRenderingContext2D | null = null

  /** 画布 CSS 尺寸（由 ResizeObserver 维护）。 */
  const cw = ref(1)
  const ch = ref(1)

  /** 相对「整页适应」的缩放倍率：整页 = 1。 */
  const zoom = ref(1)
  const fitMode = ref(true)
  /** 显示旋转（只转显示，不改文件）：0 / 90 / 180 / 270，顺时针。 */
  const rotation = ref(0)
  /** 页面中心相对画布中心的偏移（CSS 像素）。 */
  const pan = reactive<Point>({ x: 0, y: 0 })

  let observer: ResizeObserver | null = null
  let drawHandle: number | null = null

  /**
   * 页面在画布上的落点。旋转 + 缩放 + 平移都只在这儿算一次，绘制和
   * 「屏幕坐标 → 页面比例」共用它，两边不会各算一套而对不上。
   */
  const geometry = computed<Geometry>(() => {
    const bmp = deps.bitmap()
    return computeGeometry({
      cw: cw.value,
      ch: ch.value,
      zoom: zoom.value,
      panX: pan.x,
      panY: pan.y,
      rotation: rotation.value,
      srcW: bmp?.width ?? 0,
      srcH: bmp?.height ?? 0
    })
  })

  /** 页面比例（0~1）→ 画布 CSS 坐标。越界的比例也照算，拖动时夹框要用。 */
  function pageToScreen(u: number, v: number): Point {
    const bmp = deps.bitmap()
    if (!bmp) return { x: 0, y: 0 }
    return pageToScreenIn(u, v, geometry.value, bmp.width, bmp.height)
  }

  /** 画布 CSS 坐标 → 页面比例（可能越界，调用方自己夹到 0~1）。 */
  function screenToPage(x: number, y: number): Point {
    const bmp = deps.bitmap()
    if (!bmp) return { x: 0, y: 0 }
    return screenToPageIn(x, y, geometry.value, bmp.width, bmp.height)
  }

  /** 别让页面被整块推出视野之外，不然用户找不到图了。 */
  function clampPan(): void {
    clampPanTo(pan, geometry.value, cw.value, ch.value)
  }

  /** 滚轮到底能滚多远：页面超出画布的那一半（不足一屏就是 0，滚不动）。 */
  const overflow = computed(() => panOverflow(geometry.value, cw.value, ch.value))

  // -------------------------------------------------------------------------
  // 绘制
  // -------------------------------------------------------------------------

  /** 主题强调色：拖动中的虚线框用它（canvas 读不到 CSS 变量，只能取计算样式）。 */
  function cssVar(name: string, fallback: string): string {
    const value = getComputedStyle(document.documentElement).getPropertyValue(name).trim()
    return value || fallback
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
    const bmp = deps.bitmap()
    if (!c || !bmp) {
      // 没有位图时也得把上一页擦掉，否则换 PDF 会留着旧图
      if (c) {
        const dpr = window.devicePixelRatio || 1
        c.setTransform(dpr, 0, 0, dpr, 0, 0)
        c.clearRect(0, 0, cw.value, ch.value)
      }
      return
    }
    drawScene({
      ctx: c,
      dpr: window.devicePixelRatio || 1,
      cw: cw.value,
      ch: ch.value,
      bitmap: bmp,
      geometry: geometry.value,
      rects: deps.rects(),
      live: deps.live(),
      accent: cssVar('--accent', '#4a69bd')
    })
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

  // -------------------------------------------------------------------------
  // 缩放 / 旋转
  // -------------------------------------------------------------------------

  function fitPage(): void {
    fitMode.value = true
    zoom.value = 1
    pan.x = 0
    pan.y = 0
    scheduleDraw()
  }

  /** 以画布上某个点为锚点缩放：锚点底下的页面内容不动，眼睛才不丢位置。 */
  function zoomAt(factor: number, anchorX: number, anchorY: number): void {
    if (!deps.bitmap()) return
    const anchor = screenToPage(anchorX, anchorY)
    fitMode.value = false
    zoom.value = clampZoom(zoom.value * factor)
    const after = pageToScreen(anchor.x, anchor.y)
    pan.x += anchorX - after.x
    pan.y += anchorY - after.y
    clampPan()
    scheduleDraw()
  }

  function zoomStep(direction: number): void {
    zoomAt(direction > 0 ? 1.25 : 0.8, cw.value / 2, ch.value / 2)
  }

  /**
   * 顺指针转 90°。宽高对调了，转完一定重新按整页适应，不然只剩半页在外面。
   * 「有框就不许转」是业务判断，留在面板里。
   */
  function turn(): void {
    rotation.value = (rotation.value + 90) % 360
    fitPage()
  }

  // 画布的尺寸要在挂载后才能量，所以观察器也在这儿装。
  onMounted(() => {
    if (canvas.value) ctx2d = canvas.value.getContext('2d')
    applySize()
    observer = new ResizeObserver(applySize)
    if (host.value) observer.observe(host.value)
  })

  onBeforeUnmount(() => {
    observer?.disconnect()
    observer = null
    if (drawHandle !== null) {
      cancelAnimationFrame(drawHandle)
      drawHandle = null
    }
    ctx2d = null
  })

  return {
    view,
    fitMode,
    geometry,
    /** 平移量由右键拖动直接改（指针每帧写一次，走 reactive 比 emit 省事）。 */
    pan,
    cw,
    ch,
    overflow,
    pageToScreen,
    screenToPage,
    clampPan,
    fitPage,
    zoomAt,
    zoomStep,
    turn,
    scheduleDraw
  }
}
