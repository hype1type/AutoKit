<script setup lang="ts">
/**
 * 看大图**独立窗口**的根组件（和 PDF 取图一个路数：单独一个系统窗口）。
 *
 * 为什么不再是盖在主窗口上的一层：看大图是为了对位、量尺寸，常常要把主窗口里的
 * 数据当参照一起看，盖住了就什么也看不见；顺带还能拖到副屏、主窗口继续翻条目。
 *
 * 内容由主窗口传进来：建窗时后端已经存好「这组图 + 停在第几张 + 标题」，
 * 这里 `imageWindowContext()` 取一次；之后再点「看大图」不会开第二个窗口，
 * 后端广播 `carre:image-open`，这里换图（标题条是系统的，后端顺手改掉）。
 *
 * 一个图片块 / 一条编号常常挂好几张图，所以 ← → 在**这一组**里换；
 * Esc 关窗口。缩放手感与标准件图片栏一致：滚轮以鼠标为锚，双击 1:1。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { ArrowLeft, ArrowRight, Aim, ZoomIn, ZoomOut } from '@element-plus/icons-vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { listen } from '@tauri-apps/api/event'

import { imageBytes } from './api/image'
import { imageWindowContext, type ImageWindowContext } from './api/imageWindow'
import { uiState } from './api/settings'
import { makeBlobUrl, releaseBlobUrl } from './ui/blobUrl'
import { reportError } from './ui/errors'
import { useHotkeys } from './ui/hotkeys'

const paths = ref<string[]>([])
const title = ref('')
const index = ref(0)
const url = ref('')
/** 内部倍数：1 = 整页适应窗口。 */
const zoom = ref(1)
const natural = ref({ w: 0, h: 0 })
const stage = ref<HTMLDivElement | null>(null)
const stageSize = ref({ w: 0, h: 0 })
let observer: ResizeObserver | null = null
/** 平移：放大到超过窗口时拖动看图。 */
const offset = ref({ x: 0, y: 0 })
const dragging = ref(false)
let dragFrom = { x: 0, y: 0 }
let dragOrigin = { x: 0, y: 0 }
/** 这次按下累计移动了多少像素（区分「拖动平移」和「单击钉十字」）。 */
let dragDist = 0

/** 鼠标在舞台里的位置（屏幕坐标，舞台左上角为原点）。 */
const pointer = ref<{ x: number; y: number } | null>(null)
/** 钉住的点：**图片归一化坐标**（0..1），缩放平移后仍压在同一个像素上。 */
const pin = ref<{ u: number; v: number } | null>(null)

/** 整页适应时「原图 1 像素 = 屏幕多少像素」的比例。 */
const fitScale = computed(() => {
  const { w, h } = natural.value
  const box = stageSize.value
  if (w <= 0 || h <= 0 || box.w <= 0 || box.h <= 0) return 1
  return Math.min(box.w / w, box.h / h, 1)
})

/** 屏幕上真实的显示比例（1 = 原始大小）。 */
const displayScale = computed(() => fitScale.value * zoom.value)
const percentText = computed(() => `${Math.round(displayScale.value * 100)}%`)
/** 图片在舞台里「适应窗口」时的显示尺寸（缩放前）。 */
const layoutBox = computed(() => {
  const { w, h } = natural.value
  const fit = fitScale.value
  return { w: w * fit, h: h * fit }
})

/** 图片中心在舞台里的位置（拖动平移是在这个点上叠加）。 */
const imageCenter = computed(() => ({
  x: stageSize.value.w / 2 + offset.value.x,
  y: stageSize.value.h / 2 + offset.value.y
}))

/** 钉住点换算回舞台坐标。 */
const pinnedAt = computed(() => {
  const at = pin.value
  if (!at) return null
  const box = layoutBox.value
  const center = imageCenter.value
  return {
    x: center.x + (at.u - 0.5) * box.w * zoom.value,
    y: center.y + (at.v - 0.5) * box.h * zoom.value
  }
})

/**
 * 十字参考条画在哪儿：钉住优先，否则跟鼠标。
 * `pinned` 决定画法（钉住时颜色变提醒色 + 带四向刻度）。
 */
const guide = computed(() => {
  const at = pinnedAt.value ?? pointer.value
  if (!at) return null
  return { x: at.x, y: at.y, pinned: pinnedAt.value !== null }
})

const current = computed(() => paths.value[index.value] ?? '')
const counter = computed(() =>
  paths.value.length > 1 ? `${index.value + 1} / ${paths.value.length}` : ''
)
/** 这一组只有一张：翻页没有意义（按钮灰着并说明原因）。 */
const single = computed(() => paths.value.length <= 1)

function measure() {
  const el = stage.value
  if (!el) return
  const rect = el.getBoundingClientRect()
  stageSize.value = { w: Math.max(1, rect.width), h: Math.max(1, rect.height) }
}

function localPoint(event: MouseEvent) {
  const rect = stage.value?.getBoundingClientRect()
  return { x: event.clientX - (rect?.left ?? 0), y: event.clientY - (rect?.top ?? 0) }
}

function onMove(event: MouseEvent) {
  const at = localPoint(event)
  pointer.value = at
  if (!dragging.value) return
  dragDist += Math.abs(event.movementX) + Math.abs(event.movementY)
  offset.value = {
    x: dragOrigin.x + (event.clientX - dragFrom.x),
    y: dragOrigin.y + (event.clientY - dragFrom.y)
  }
}

function startDrag(event: MouseEvent) {
  if ((event.target as HTMLElement).closest('.no-drag')) return
  dragging.value = true
  dragDist = 0
  dragFrom = { x: event.clientX, y: event.clientY }
  dragOrigin = { ...offset.value }
}

function endDrag() {
  dragging.value = false
}

/** 单击：钉住 / 松开十字。点在图片外就松开。 */
function onClick(event: MouseEvent) {
  if (dragDist >= 4) return
  if (pin.value) {
    pin.value = null
    return
  }
  const box = layoutBox.value
  const center = imageCenter.value
  if (box.w <= 0 || box.h <= 0) return
  const at = localPoint(event)
  const u = (at.x - center.x) / (box.w * zoom.value) + 0.5
  const v = (at.y - center.y) / (box.h * zoom.value) + 0.5
  if (u < 0 || u > 1 || v < 0 || v > 1) return
  pin.value = { u, v }
}

/** 离开舞台：收起跟随的参考条，顺便结束拖动（鼠标在窗口外松开也算）。 */
function leave() {
  endDrag()
  pointer.value = null
}

/** 1:1：图上 1 像素对屏幕 1 像素。 */
function actualSize() {
  const fit = fitScale.value
  zoom.value = fit > 0 && fit < 1 ? 1 / fit : 1
  offset.value = { x: 0, y: 0 }
}

/** 适应窗口。 */
function fitWindow() {
  zoom.value = 1
  offset.value = { x: 0, y: 0 }
}

/** 以某个舞台坐标为锚缩放：锚点下面那个像素不动（和图片栏一致）。 */
function zoomAt(factor: number, at: { x: number; y: number }) {
  const box = layoutBox.value
  const center = imageCenter.value
  const next = Math.min(16, Math.max(0.1, zoom.value * factor))
  if (box.w <= 0 || box.h <= 0) {
    zoom.value = next
    return
  }
  // 锚点在图片上的位置（相对中心、按缩放前的量算）
  const dx = (at.x - center.x) / zoom.value
  const dy = (at.y - center.y) / zoom.value
  zoom.value = next
  offset.value = {
    x: at.x - stageSize.value.w / 2 - dx * next,
    y: at.y - stageSize.value.h / 2 - dy * next
  }
}

/** 滚轮 / 按钮缩放：按倍数走，以鼠标位置（没有就用窗口中心）为基准。 */
function zoomBy(factor: number) {
  const at = pointer.value ?? { x: stageSize.value.w / 2, y: stageSize.value.h / 2 }
  zoomAt(factor, at)
}

let loadSeq = 0

/**
 * 读当前这张。
 *
 * `reset` = 缩放/平移/十字全部归零：**换一组图**时用（新的一组，位置没有参照意义）；
 * 在同一组里翻页时**不归零** —— 对位、量尺寸往往要拿同一比例看前后几张，
 * 每翻一张就打回「适应窗口」等于每次重来。
 */
async function load(reset = true) {
  const path = current.value
  if (!path) {
    url.value = ''
    return
  }
  // 连按几下 ← → 时只认最后一次：前面那几张晚回来不能盖掉后面的
  const seq = ++loadSeq
  try {
    const bytes = await imageBytes(path)
    if (seq !== loadSeq) return
    releaseBlobUrl(url.value)
    url.value = makeBlobUrl(bytes)
    if (!reset) return
    zoom.value = 1
    offset.value = { x: 0, y: 0 }
    pin.value = null
  } catch (err) {
    if (seq === loadSeq) reportError(err, '读取大图失败')
  }
}

function onImageLoad(event: Event) {
  const img = event.target as HTMLImageElement
  natural.value = { w: img.naturalWidth || 1, h: img.naturalHeight || 1 }
  measure()
}

/**
 * 在这一组图里换一张（按钮和 ← → 都走这里）。
 *
 * **必须接着把图读出来** —— 只改 `index` 的话计数变了、图还是原来那张
 * （1.19.0 就是这个毛病：看着像「翻页没反应」）。
 */
function step(delta: number) {
  if (paths.value.length <= 1) return
  index.value = (index.value + delta + paths.value.length) % paths.value.length
  void load(false)
}

/** 关窗口：走系统那套（和点标题栏的 × 一样，窗口事件照常触发）。 */
function close() {
  void getCurrentWindow().close()
}

/** 换一组图（主窗口又点了一次「看大图」，后端广播过来的）。 */
function adopt(ctx: ImageWindowContext) {
  paths.value = ctx.paths
  title.value = ctx.title
  index.value = Math.min(ctx.start, Math.max(0, ctx.paths.length - 1))
  void load()
  void nextTick(measure)
}

useHotkeys(() => [
  { key: 'arrowleft', inEditable: true, handler: () => step(-1) },
  { key: 'arrowright', inEditable: true, handler: () => step(1) },
  { key: 'escape', inEditable: true, handler: () => close() }
])

let unlisten: (() => void) | null = null

onMounted(async () => {
  // 跟主窗口一个主题（PDF 取图窗口也是这么做的）
  try {
    const ui = await uiState()
    document.documentElement.dataset.theme = ui.themeDark ? 'dark' : ''
    document.documentElement.classList.toggle('dark', ui.themeDark)
    document.documentElement.dataset.scheme = ui.colorScheme || 'blue'
  } catch {
    /* 读不到主题就用默认亮色 */
  }

  try {
    adopt(await imageWindowContext())
  } catch (err) {
    reportError(err, '读取看图上下文失败')
  }

  // 监听「换了组图」：窗口只开一个，再点大图是换内容不是再开窗口
  try {
    unlisten = await listen<ImageWindowContext>('carre:image-open', (event) => adopt(event.payload))
  } catch {
    /* 监听不上就退化成「窗口里显示建窗时那组图」 */
  }

  observer = new ResizeObserver(measure)
  void nextTick(() => {
    if (stage.value) observer?.observe(stage.value)
    measure()
  })
})

onBeforeUnmount(() => {
  unlisten?.()
  observer?.disconnect()
  releaseBlobUrl(url.value)
})
</script>

<template>
  <div class="viewer">
    <div class="bar">
      <span v-if="title" class="title">{{ title }}</span>
      <span v-if="counter" class="counter mono">{{ counter }}</span>
      <span class="hint mono path" :title="current">{{ current }}</span>
      <span class="fill" />
      <span class="hint tip">
        单击钉住十字 · 再单击松开 · 滚轮缩放 · 双击 1:1<template v-if="!single">
          · ← → 换图</template
        >
      </span>
    </div>

    <div
      ref="stage"
      class="stage"
      :class="{ dragging, pinned: pin !== null }"
      @mousemove="onMove"
      @mousedown.prevent="startDrag"
      @mouseup="endDrag"
      @mouseleave="leave"
      @wheel.prevent="zoomBy($event.deltaY < 0 ? 1.15 : 1 / 1.15)"
      @dblclick="actualSize()"
      @click="onClick"
    >
      <img
        v-if="url"
        :src="url"
        class="pic"
        :style="{
          width: `${layoutBox.w}px`,
          height: `${layoutBox.h}px`,
          transform: `translate(${offset.x}px, ${offset.y}px) scale(${zoom})`
        }"
        alt=""
        draggable="false"
        @load="onImageLoad"
      />
      <div v-else class="hint empty">没有图</div>

      <!-- 十字参考条：两条半透明色带 + 中间定位方框（钉住时换色并带四向刻度） -->
      <template v-if="guide">
        <div class="band h" :class="{ on: guide.pinned }" :style="{ top: `${guide.y}px` }" />
        <div class="band v" :class="{ on: guide.pinned }" :style="{ left: `${guide.x}px` }" />
        <div
          class="locator"
          :class="{ on: guide.pinned }"
          :style="{ left: `${guide.x}px`, top: `${guide.y}px` }"
        />
      </template>
    </div>

    <footer class="bar foot">
      <!-- 只有一张时按钮是灰的：带 title 说明，免得又以为「翻页坏了」 -->
      <el-button
        :icon="ArrowLeft"
        :disabled="paths.length <= 1"
        :title="single ? '这组只有一张' : '上一张（←）'"
        @click="step(-1)"
      >
        上一张
      </el-button>
      <el-button
        :icon="ArrowRight"
        :disabled="paths.length <= 1"
        :title="single ? '这组只有一张' : '下一张（→）'"
        @click="step(1)"
      >
        下一张
      </el-button>
      <span class="sep" />
      <el-button :icon="ZoomOut" @click="zoomBy(1 / 1.25)" />
      <span class="zoom mono">{{ percentText }}</span>
      <el-button :icon="ZoomIn" @click="zoomBy(1.25)" />
      <el-button @click="actualSize">1:1</el-button>
      <el-button @click="fitWindow">适应窗口</el-button>
      <span class="sep" />
      <el-button
        :icon="Aim"
        :type="pin ? 'primary' : 'default'"
        :plain="!!pin"
        :title="pin ? '点一下松开钉住的十字' : '在图片上单击即可钉住十字'"
        @click="pin = null"
      >
        {{ pin ? '松开十字' : '未钉十字' }}
      </el-button>
      <span class="fill" />
    </footer>
  </div>
</template>

<style scoped>
.viewer {
  display: flex;
  flex-direction: column;
  width: 100%;
  height: 100%;
  min-height: 0;
  background: var(--bg);
}

.bar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  background: var(--panel);
  border-bottom: 1px solid var(--border);
  flex: none;
}

.foot {
  border-bottom: none;
  border-top: 1px solid var(--border);
}

.title {
  font-weight: var(--font-weight-semibold);
  font-size: var(--font-size-md);
  max-width: 26%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.counter,
.zoom {
  font-size: var(--font-size-sm);
  color: var(--muted);
  min-width: 44px;
  text-align: center;
}

.path {
  font-size: var(--font-size-xs);
  max-width: 32%;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}

.tip {
  font-size: var(--font-size-xs);
}

.fill {
  flex: 1;
}

.sep {
  width: 1px;
  height: 18px;
  background: var(--border);
  margin: 0 4px;
}

.stage {
  position: relative;
  flex: 1;
  min-height: 0;
  overflow: hidden;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--sheet-bg);
  cursor: grab;
  user-select: none;
}

.stage.dragging {
  cursor: grabbing;
}

.stage.pinned {
  cursor: crosshair;
}

.pic {
  flex: none;
  transform-origin: center center;
  background: var(--color-surface);
  box-shadow: var(--shadow-md);
  pointer-events: none;
}

.empty {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
}

/* 参考带：与标准件图片栏同宽同透明度（那里的 18px / 12%），一眼看得出是同一套 */
.band {
  position: absolute;
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  pointer-events: none;
}

.band.h {
  left: 0;
  right: 0;
  height: 18px;
  transform: translateY(-9px);
}

.band.v {
  top: 0;
  bottom: 0;
  width: 18px;
  transform: translateX(-9px);
}

.band.on {
  background: color-mix(in srgb, var(--color-warning) 16%, transparent);
}

.locator {
  position: absolute;
  width: 22px;
  height: 22px;
  margin: -11px 0 0 -11px;
  border: 1px solid color-mix(in srgb, var(--accent) 70%, transparent);
  pointer-events: none;
}

.locator.on {
  border-color: var(--color-warning);
  border-width: 2px;
}

/* 钉住时四个方向各一小段刻度：一眼看出「这条已经固定住了」 */
.locator.on::before,
.locator.on::after {
  content: '';
  position: absolute;
  background: var(--color-warning);
}

.locator.on::before {
  left: 9px;
  top: -7px;
  width: 2px;
  height: 36px;
}

.locator.on::after {
  top: 9px;
  left: -7px;
  height: 2px;
  width: 36px;
}
</style>
